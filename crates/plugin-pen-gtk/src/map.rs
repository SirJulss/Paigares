//! The pure part of the helper: event time mapping, the phase state machine, batching and the
//! wire format. No GTK types live here, so everything is unit-tested on every platform; the GTK
//! adapter (`linux.rs`) only fills [`RawEvent`]s.
//!
//! # Wire format (version 1)
//!
//! One Channel message is a flat JSON array of numbers, never strings, so it is safe to splice
//! into the JavaScript that Tauri evaluates:
//!
//! ```text
//! [v, phase, tool, flags, id, t0, flush, n,  x, y, p, tx, ty, dt,  x, y, p, tx, ty, dt, …]
//! ```
//!
//! - `v` = [`WIRE_VERSION`];
//! - `phase`: 0 hover, 1 down, 2 move, 3 up, 4 cancel, 5 proximity in, 6 proximity out,
//!   7 fingers that scrolled lifted from the touchpad (the pen has no part in it);
//! - `tool`: 0 pen, 1 eraser end;
//! - `flags`: bit 0 barrel button held, bit 1 pressure valid, bit 2 tilt valid;
//! - `id`: the pointer, new on every proximity in;
//! - `t0`, `flush`: ms on the helper's monotonic clock (the first sample, the send time);
//! - `n` samples of [`SAMPLE_FIELDS`] numbers: `x`, `y` in viewport CSS px, `p` pressure
//!   0 to 65535, `tx`, `ty` tilt in degrees, `dt` ms after `t0`.
//!
//! Proximity messages carry no samples. Down and up messages carry exactly one sample.

use std::fmt::Write as _;

/// Version of the wire format; the TypeScript receiver drops anything else.
pub const WIRE_VERSION: u32 = 1;
/// Numbers before the first sample.
pub const HEADER_FIELDS: usize = 8;
/// Numbers per sample.
pub const SAMPLE_FIELDS: usize = 6;
/// A batch never holds more samples than this, so a message stays far below the 8 KiB under
/// which Tauri evaluates Channel messages directly (above it they take a second IPC round trip
/// and block every later message).
pub const MAX_SAMPLES: usize = 48;
/// A batch is sent once it spans this much event time, in ms (plan: batches every ≤ 8 ms).
pub const MAX_SPAN_MS: f64 = 8.0;
/// Positions beyond this many CSS px are clamped, which bounds the message size.
const MAX_COORD: f64 = 1.0e6;

/// Flag bit: the barrel (side) button is held.
pub const FLAG_BARREL: u32 = 1;
/// Flag bit: the samples carry pressure.
pub const FLAG_PRESSURE: u32 = 2;
/// Flag bit: the samples carry tilt.
pub const FLAG_TILT: u32 = 4;

/// Which end of the pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen = 0,
    Eraser = 1,
}

/// What GDK reported, reduced to what the state machine needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Motion,
    /// A button went down: 1 is the tip, anything else a barrel button.
    Press(u32),
    Release(u32),
    ProximityIn,
    ProximityOut,
    /// The system took the pointer away (GDK grab broken).
    Cancel,
}

/// One GDK event of a pen, already in viewport CSS px and on the monotonic clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawEvent {
    pub kind: Kind,
    pub tool: Tool,
    /// Viewport CSS px; `None` for proximity events.
    pub pos: Option<(f64, f64)>,
    /// GDK's normalized pressure, 0 to 1.
    pub pressure: Option<f64>,
    /// GDK's normalized tilt, -1 to 1 per axis.
    pub tilt: Option<(f64, f64)>,
    /// ms on the helper's monotonic clock ([`EventClock::map`]).
    pub time: f64,
}

/// The phase of a message; the numbers are the wire values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hover = 0,
    Down = 1,
    Move = 2,
    Up = 3,
    Cancel = 4,
    ProximityIn = 5,
    ProximityOut = 6,
}

/// The phase that is not the pen's ([`scroll_end`]).
const SCROLL_END: u32 = 7;

/// Degrees per unit of GDK's normalized tilt. GDK3 maps the device's declared tilt range onto
/// -1..1. On Wayland (tablet-v2) the range is -90..90 degrees; on X11 the driver declares it
/// (xf86-input-wacom: -64..63). Both values wait for SP-PEN-LINUX to be measured.
pub fn tilt_range_deg(backend: Backend) -> f64 {
    match backend {
        Backend::Wayland | Backend::Other => 90.0,
        Backend::X11 => 64.0,
    }
}

/// The GDK backend the window runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Wayland,
    X11,
    Other,
}

impl Backend {
    /// The name the `status` command reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Backend::Wayland => "wayland",
            Backend::X11 => "x11",
            Backend::Other => "other",
        }
    }

    /// From the GObject type name of the `GdkDisplay`.
    pub fn from_display_type(name: &str) -> Backend {
        match name {
            "GdkWaylandDisplay" => Backend::Wayland,
            "GdkX11Display" => Backend::X11,
            _ => Backend::Other,
        }
    }
}

/// Maps GDK event times (u32 ms on a compositor-defined clock) onto the helper's monotonic ms.
///
/// The offset is the minimum of `now − event time` over the last 1 to 2 s: the event that waited
/// least in the queues gives the best estimate, so queueing jitter does not shift the times. A
/// mapped time is never later than the moment it is mapped. The u32 wraps every 49.7 days; the
/// clock unwraps it.
#[derive(Debug, Default)]
pub struct EventClock {
    last_raw: Option<u32>,
    unwrapped: i64,
    /// (start, minimum offset) of the current and the previous window.
    current: Option<(f64, f64)>,
    previous: Option<(f64, f64)>,
}

/// Length of one window of the offset estimator, in ms; the minimum covers two of them.
const CLOCK_WINDOW_MS: f64 = 1000.0;

impl EventClock {
    /// The monotonic time of an event with GDK time `raw`, mapped at monotonic time `now`.
    /// `raw == 0` (`GDK_CURRENT_TIME`, synthetic events) maps to `now`.
    pub fn map(&mut self, raw: u32, now: f64) -> f64 {
        if raw == 0 {
            return now;
        }
        match self.last_raw {
            None => self.unwrapped = i64::from(raw),
            Some(last) => {
                // The difference as a signed 32-bit value survives the wrap at 2^32.
                let delta = raw.wrapping_sub(last).cast_signed();
                self.unwrapped += i64::from(delta);
            }
        }
        self.last_raw = Some(raw);
        #[expect(clippy::cast_precision_loss, reason = "ms below 2^53 stay exact")]
        let event = self.unwrapped as f64;
        let offset = now - event;
        match self.current {
            Some((start, min)) if now - start < CLOCK_WINDOW_MS => {
                self.current = Some((start, min.min(offset)));
            }
            current => {
                self.previous = current;
                self.current = Some((now, offset));
            }
        }
        let mut best = self.current.map_or(offset, |(_, min)| min);
        if let Some((start, min)) = self.previous
            && now - start < 2.0 * CLOCK_WINDOW_MS
        {
            best = best.min(min);
        }
        event + best
    }
}

/// One sample as it goes on the wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    /// 0 to 65535.
    pub pressure: Option<u16>,
    /// Degrees.
    pub tilt: Option<(f64, f64)>,
    /// Monotonic ms.
    pub time: f64,
}

/// A run of samples with the same phase, tool, flags and pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub phase: Phase,
    pub tool: Tool,
    pub flags: u32,
    pub id: u32,
    /// Monotonic ms of the first sample, or of the event for a message without samples.
    pub t0: f64,
    pub samples: Vec<Sample>,
}

impl Batch {
    /// The batch as a version-1 message, stamped with the send time `flush`.
    pub fn encode(&self, flush: f64) -> String {
        let mut out = String::with_capacity(48 + self.samples.len() * 40);
        let t0 = self.t0;
        let _ = write!(
            out,
            "[{WIRE_VERSION},{},{},{},{},",
            self.phase as u32, self.tool as u32, self.flags, self.id
        );
        num(&mut out, t0, 3);
        out.push(',');
        num(&mut out, flush, 3);
        let _ = write!(out, ",{}", self.samples.len());
        for s in &self.samples {
            out.push(',');
            num(&mut out, s.x.clamp(-MAX_COORD, MAX_COORD), 3);
            out.push(',');
            num(&mut out, s.y.clamp(-MAX_COORD, MAX_COORD), 3);
            let _ = write!(out, ",{},", s.pressure.unwrap_or(0));
            let (tx, ty) = s.tilt.unwrap_or((0.0, 0.0));
            num(&mut out, tx.clamp(-90.0, 90.0), 1);
            out.push(',');
            num(&mut out, ty.clamp(-90.0, 90.0), 1);
            out.push(',');
            num(&mut out, (s.time - t0).clamp(0.0, MAX_COORD), 3);
        }
        out.push(']');
        out
    }
}

/// The message that fingers which scrolled on the touchpad lifted, sent at `now` (monotonic ms).
pub fn scroll_end(now: f64) -> String {
    let mut out = format!("[{WIRE_VERSION},{SCROLL_END},0,0,0,");
    num(&mut out, now, 3);
    out.push(',');
    num(&mut out, now, 3);
    out.push_str(",0]");
    out
}

/// Writes a finite number with at most `decimals` decimals and no trailing zeros; anything
/// that is not finite becomes 0, so the output is always valid JSON.
fn num(out: &mut String, v: f64, decimals: usize) {
    let v = if v.is_finite() { v } else { 0.0 };
    let start = out.len();
    let _ = write!(out, "{v:.decimals$}");
    if out[start..].contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
    if &out[start..] == "-0" {
        out.truncate(start);
        out.push('0');
    }
}

/// The phase state machine and batcher of one WebView.
///
/// Phase changes (proximity, down, up, cancel, tool or barrel changes) end the pending batch and
/// go out at once; motion samples collect until [`Batcher::flush`] (from a glib idle source,
/// after the current burst of input) or until a batch reaches [`MAX_SAMPLES`] or spans
/// [`MAX_SPAN_MS`].
#[derive(Debug)]
pub struct Batcher {
    tilt_range: f64,
    near: bool,
    down: bool,
    tool: Tool,
    barrel: bool,
    id: u32,
    pos: Option<(f64, f64)>,
    pressure: Option<u16>,
    tilt: Option<(f64, f64)>,
    last_time: f64,
    pending: Option<Batch>,
    ready: Vec<Batch>,
}

impl Batcher {
    /// A batcher whose tilt is `tilt_range` degrees at GDK's normalized ±1.
    pub fn new(tilt_range: f64) -> Batcher {
        Batcher {
            tilt_range,
            near: false,
            down: false,
            tool: Tool::Pen,
            barrel: false,
            id: 0,
            pos: None,
            pressure: None,
            tilt: None,
            last_time: 0.0,
            pending: None,
            ready: Vec::new(),
        }
    }

    /// Whether motion samples wait for [`Batcher::flush`].
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether the pen is touching.
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// Takes one event. Afterwards [`Batcher::drain`] returns what must go out now.
    pub fn push(&mut self, ev: RawEvent) {
        self.last_time = ev.time;
        match ev.kind {
            Kind::ProximityIn => {
                if self.near && self.tool == ev.tool {
                    return;
                }
                self.leave(ev.time);
                self.enter(ev.tool, ev.time);
            }
            Kind::ProximityOut => {
                if self.near {
                    self.leave(ev.time);
                }
            }
            Kind::Cancel => {
                if self.down {
                    self.finish();
                    self.down = false;
                    self.single(Phase::Cancel, ev.time);
                }
            }
            Kind::Press(1) => {
                self.ensure_near(ev.tool, ev.time);
                if self.down || !self.update(&ev) {
                    return;
                }
                self.finish();
                self.down = true;
                self.single(Phase::Down, ev.time);
            }
            Kind::Press(_) => {
                self.ensure_near(ev.tool, ev.time);
                self.update(&ev);
                if !self.barrel {
                    self.finish();
                    self.barrel = true;
                }
            }
            Kind::Release(1) => {
                if !self.down {
                    return;
                }
                self.update(&ev);
                self.finish();
                self.down = false;
                self.single(Phase::Up, ev.time);
            }
            Kind::Release(_) => {
                self.update(&ev);
                if self.barrel {
                    self.finish();
                    self.barrel = false;
                }
            }
            Kind::Motion => {
                self.ensure_near(ev.tool, ev.time);
                if !self.update(&ev) {
                    return;
                }
                let phase = if self.down { Phase::Move } else { Phase::Hover };
                self.append(phase, ev.time);
            }
        }
    }

    /// Ends the pending batch; the next [`Batcher::drain`] sends it.
    pub fn flush(&mut self) {
        self.finish();
    }

    /// The messages to send now, stamped with the send time `now`.
    pub fn drain(&mut self, now: f64) -> Vec<String> {
        self.ready.drain(..).map(|b| b.encode(now)).collect()
    }

    /// Says once more that the pen is in range, for a receiver that subscribed after the
    /// proximity-in went out; nothing while no pen is near. Motion that waits goes out first.
    pub fn announce(&mut self, time: f64) {
        if self.near {
            self.empty(Phase::ProximityIn, time);
        }
    }

    /// The batches to send now, unencoded (tests and the synthetic path).
    pub fn drain_batches(&mut self) -> Vec<Batch> {
        std::mem::take(&mut self.ready)
    }

    fn ensure_near(&mut self, tool: Tool, time: f64) {
        if self.near && self.tool == tool {
            return;
        }
        // Without proximity events (some X11 drivers), or the other end of the pen: a new
        // pointer. A contact of the old tool cannot continue.
        self.leave(time);
        self.enter(tool, time);
    }

    fn enter(&mut self, tool: Tool, time: f64) {
        self.near = true;
        self.tool = tool;
        self.id = self.id.wrapping_add(1);
        self.empty(Phase::ProximityIn, time);
    }

    fn leave(&mut self, time: f64) {
        if !self.near {
            return;
        }
        self.finish();
        if self.down {
            // Out of range without an up: the system lost the contact.
            self.down = false;
            self.single(Phase::Cancel, time);
        }
        self.near = false;
        self.barrel = false;
        self.pressure = None;
        self.tilt = None;
        self.empty(Phase::ProximityOut, time);
    }

    /// Takes position and axes from the event; false while no position is known.
    fn update(&mut self, ev: &RawEvent) -> bool {
        if let Some((x, y)) = ev.pos
            && x.is_finite()
            && y.is_finite()
        {
            self.pos = Some((x, y));
        }
        if let Some(p) = ev.pressure.filter(|p| p.is_finite()) {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=65535 first"
            )]
            let p = (p.clamp(0.0, 1.0) * 65535.0).round() as u16;
            self.pressure = Some(p);
        }
        if let Some((a, b)) = ev.tilt.filter(|(a, b)| a.is_finite() && b.is_finite()) {
            self.tilt = Some((
                a.clamp(-1.0, 1.0) * self.tilt_range,
                b.clamp(-1.0, 1.0) * self.tilt_range,
            ));
        }
        self.pos.is_some()
    }

    fn flags(&self) -> u32 {
        let mut flags = 0;
        if self.barrel {
            flags |= FLAG_BARREL;
        }
        if self.pressure.is_some() {
            flags |= FLAG_PRESSURE;
        }
        if self.tilt.is_some() {
            flags |= FLAG_TILT;
        }
        flags
    }

    fn sample(&self, time: f64) -> Option<Sample> {
        let (x, y) = self.pos?;
        Some(Sample {
            x,
            y,
            pressure: self.pressure,
            tilt: self.tilt,
            time,
        })
    }

    fn batch(&self, phase: Phase, t0: f64, samples: Vec<Sample>) -> Batch {
        Batch {
            phase,
            tool: self.tool,
            flags: self.flags(),
            id: self.id,
            t0,
            samples,
        }
    }

    fn finish(&mut self) {
        if let Some(b) = self.pending.take() {
            self.ready.push(b);
        }
    }

    /// A message without samples (proximity).
    fn empty(&mut self, phase: Phase, time: f64) {
        self.finish();
        let b = self.batch(phase, time, Vec::new());
        self.ready.push(b);
    }

    /// A message with the one current sample (down, up, cancel).
    fn single(&mut self, phase: Phase, time: f64) {
        let samples = self.sample(time).into_iter().collect();
        let b = self.batch(phase, time, samples);
        self.ready.push(b);
    }

    fn append(&mut self, phase: Phase, time: f64) {
        let Some(sample) = self.sample(time) else {
            return;
        };
        let flags = self.flags();
        let fits = self.pending.as_ref().is_some_and(|b| {
            b.phase == phase
                && b.tool == self.tool
                && b.flags == flags
                && b.id == self.id
                && time - b.t0 < MAX_SPAN_MS
        });
        if !fits {
            self.finish();
            self.pending = Some(self.batch(phase, time, Vec::with_capacity(8)));
        }
        if let Some(b) = self.pending.as_mut() {
            b.samples.push(sample);
            if b.samples.len() >= MAX_SAMPLES {
                self.finish();
            }
        }
    }
}

#[cfg(test)]
mod tests;
