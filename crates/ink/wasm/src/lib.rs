//! # paigares-ink-wasm
//!
//! The WebAssembly interface of `paigares-ink` for the ink engine (`@paigares/ink`).
//!
//! It is a handful of plain exports over two byte buffers inside the module's memory, with no
//! generated JavaScript: the caller writes a request into the input buffer ([`abi::pg_in`]),
//! calls a function with a few numbers, and reads the result from the output buffer
//! ([`abi::pg_out`], [`abi::pg_out_len`]). All values are little-endian. A function returns a
//! count or length that is 0 or more, or one of the negative [`Status`] codes.
//!
//! One module instance serves one thread: the main thread has one for the live stroke and the
//! page index, every tile worker has its own for outlines.
//!
//! ## Layouts
//!
//! - **Transform:** six `f32` `a b c d e f` as in the ink batch format.
//! - **Rectangle:** four `f32` `x0 y0 x1 y1` in page units; `x1 < x0` means empty.
//! - **Path:** `f32` commands as in [`paigares_ink::path`].
//! - **Sample:** six `i32` `x y pressure tilt_x tilt_y t`: quanta, 0 to 1023, degrees, and
//!   0.5 ms since pen-down.
//!
//! | Export | Input | Output |
//! |---|---|---|
//! | `pg_outline(len, has_xf, width)` | stroke v1, then a transform if `has_xf`; `width` > 0 overrides the stored width | 12 `f32`: ink rectangle, tool, colour byte, r, g, b, tone, point count, opacity; then the path |
//! | `pg_live_begin(tool, colour, width, input, channels, t0)` | – (`channels`: bit 0 pressure, bit 1 tilt) | – |
//! | `pg_live_push(n, predicted)` | `n + predicted` samples | 12 `f32`: rectangle of the committed path, rectangle of the tip, length of the committed path in `f32`, length of the tip, samples taken, samples in the stroke; then both paths. Returns the samples taken |
//! | `pg_live_end()` | – | the stroke in format v1. Returns its length |
//! | `pg_live_cancel()` | – | – |
//! | `pg_scene_put(page, handle, len, has_xf, width)` | as `pg_outline` | ink rectangle |
//! | `pg_scene_remove(page, handle)`, `pg_scene_drop(page)` | – | – |
//! | `pg_scene_transform(page, handle, has_xf)` | a transform if `has_xf` | ink rectangle |
//! | `pg_scene_hit(page, ax, ay, bx, by, r)` | – | `u32` handles. Returns their number |
//! | `pg_scene_erase(page, ax, ay, bx, by, r, next_handle)` | – | per cut stroke: `u32` parent, `u32` piece count, then per piece `u32` handle, `u32` length, ink rectangle, the stroke padded to 4 bytes. Returns the number of cut strokes |
//! | `pg_scene_lasso(page, points)` | `points` pairs of `f32` | `u32` handles. Returns their number |
//! | `pg_scene_pick(page, x, y, slack)` | – | one `u32` handle when it returns 1 |
//! | `pg_scene_bounds(page, handles)` | `handles` `u32`; `0xffff_ffff` for the whole page | ink rectangle when it returns 1 |
//! | `pg_selftest(seed, rounds)` | – | `u64` digest of [`paigares_ink::selftest::digest`] |

use std::collections::BTreeMap;

use paigares_ink::geom::{Affine, Capsule, P2, Rect};
use paigares_ink::path::PathBuf;
use paigares_ink::pipeline::{LiveStroke, outline_path};
use paigares_ink::profile::profile;
use paigares_ink::scene::Scene;
use paigares_ink::{Colour, HighlighterId, InkId, InputKind, Point, Stroke, Tool, decode};

pub mod abi;

/// The interface version, returned by `pg_abi`. Raised with every change to an export or a
/// layout.
pub const ABI: u32 = 1;

/// `handles` value of `pg_scene_bounds` for the whole page.
pub const ALL: u32 = u32::MAX;

/// Why a call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Status {
    /// The input buffer is shorter than the call needs.
    ShortInput = -1,
    /// The stroke does not decode.
    BadStroke = -2,
    /// The transform is not finite, too large or flat.
    BadTransform = -3,
    /// No live stroke was begun.
    NoLiveStroke = -4,
    /// A value is out of range: an unknown tool or colour, a width of 0, a stroke without
    /// samples.
    BadValue = -5,
    /// The page or stroke is not in the index.
    Unknown = -6,
}

type Res<T> = Result<T, Status>;

fn code(r: Res<i32>) -> i32 {
    r.unwrap_or_else(|e| e as i32)
}

/// Everything one module instance holds.
#[derive(Default)]
pub struct State {
    input: Vec<u8>,
    output: Vec<u8>,
    path: PathBuf,
    tip: PathBuf,
    live: Option<LiveStroke>,
    scenes: BTreeMap<u32, Scene>,
}

/// Reads little-endian values from the input buffer.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        if self.bytes.len() < n {
            return Err(Status::ShortInput);
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(head)
    }

    fn four(&mut self) -> Res<[u8; 4]> {
        let b = self.take(4)?;
        Ok([b[0], b[1], b[2], b[3]])
    }

    fn f32(&mut self) -> Res<f32> {
        self.four().map(f32::from_le_bytes)
    }

    fn u32(&mut self) -> Res<u32> {
        self.four().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Res<i32> {
        self.four().map(i32::from_le_bytes)
    }

    fn transform(&mut self, present: bool) -> Res<Option<Affine>> {
        if !present {
            return Ok(None);
        }
        let mut m = [0f32; 6];
        for v in &mut m {
            *v = self.f32()?;
        }
        Affine::from_f32(m).map(Some).ok_or(Status::BadTransform)
    }

    fn stroke(&mut self, len: usize) -> Res<Stroke> {
        decode(self.take(len)?).map_err(|_| Status::BadStroke)
    }

    fn sample(&mut self) -> Res<Point> {
        let x = self.i32()?;
        let y = self.i32()?;
        let pressure = self.i32()?.clamp(0, i32::from(u16::MAX)) as u16;
        let tilt_x = self.i32()?.clamp(-90, 90) as i8;
        let tilt_y = self.i32()?.clamp(-90, 90) as i8;
        let t = self.i32()?.max(0) as u32;
        Ok(Point {
            x,
            y,
            pressure,
            tilt_x,
            tilt_y,
            t,
        })
    }
}

fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_rect(out: &mut Vec<u8>, r: Option<Rect>) {
    match r.filter(|r| !r.is_empty()) {
        // Rounded outwards, so the f32 box never cuts ink off.
        Some(r) => {
            put_f32(out, (r.x0 as f32).next_down());
            put_f32(out, (r.y0 as f32).next_down());
            put_f32(out, (r.x1 as f32).next_up());
            put_f32(out, (r.y1 as f32).next_up());
        }
        None => {
            for v in [0.0, 0.0, -1.0, -1.0] {
                put_f32(out, v);
            }
        }
    }
}

fn put_path(out: &mut Vec<u8>, path: &PathBuf) {
    for v in &path.cmds {
        put_f32(out, *v);
    }
}

fn width_override(width: u32) -> Res<Option<u16>> {
    match width {
        0 => Ok(None),
        w => u16::try_from(w).map(Some).map_err(|_| Status::BadValue),
    }
}

fn colour_of(code: u32) -> Res<Colour> {
    let code = u8::try_from(code).map_err(|_| Status::BadValue)?;
    InkId::from_code(code)
        .map(Colour::Ink)
        .or_else(|| HighlighterId::from_code(code).map(Colour::Highlighter))
        .ok_or(Status::BadValue)
}

fn capsule(ends: [f64; 4], r: f64) -> Res<Capsule> {
    if ends.iter().any(|v| !v.is_finite()) || !r.is_finite() || r < 0.0 {
        return Err(Status::BadValue);
    }
    Ok(Capsule {
        a: P2::new(ends[0], ends[1]),
        b: P2::new(ends[2], ends[3]),
        r,
    })
}

impl State {
    /// Sizes the input buffer and returns its address.
    pub fn input_ptr(&mut self, len: usize) -> *mut u8 {
        self.input.clear();
        self.input.resize(len, 0);
        self.input.as_mut_ptr()
    }

    /// The input buffer, for callers on the Rust side (tests).
    pub fn input_mut(&mut self, len: usize) -> &mut [u8] {
        self.input.clear();
        self.input.resize(len, 0);
        &mut self.input
    }

    /// The output of the last call.
    pub fn output(&self) -> &[u8] {
        &self.output
    }

    /// `pg_outline`.
    pub fn outline(&mut self, stroke_len: usize, has_xf: bool, width: u32) -> i32 {
        self.output.clear();
        code((|| {
            let mut r = Reader { bytes: &self.input };
            let stroke = r.stroke(stroke_len)?;
            let xf = r.transform(has_xf)?;
            let width = width_override(width)?;
            self.path.clear();
            outline_path(&stroke, xf, width, &mut self.path);
            let out = &mut self.output;
            put_rect(out, self.path.bounds());
            let (rgb, tone) = match stroke.colour {
                Colour::Custom(c) => ([c.r, c.g, c.b], c.tone.code()),
                _ => ([0; 3], 0),
            };
            let opacity =
                profile(stroke.render_profile).map_or(1.0, |p| p.tool(stroke.tool).opacity);
            for v in [
                f32::from(stroke.tool.code()),
                f32::from(stroke.colour.code()),
                f32::from(rgb[0]),
                f32::from(rgb[1]),
                f32::from(rgb[2]),
                f32::from(tone),
                stroke.points.len() as f32,
                opacity as f32,
            ] {
                put_f32(out, v);
            }
            put_path(out, &self.path);
            Ok((self.path.cmds.len()) as i32)
        })())
    }

    /// `pg_live_begin`.
    pub fn live_begin(
        &mut self,
        tool: u32,
        colour: u32,
        width: u32,
        input: u32,
        channels: u32,
        t0: f64,
    ) -> i32 {
        self.output.clear();
        self.live = None;
        code((|| {
            let tool = u8::try_from(tool)
                .ok()
                .and_then(Tool::from_code)
                .ok_or(Status::BadValue)?;
            let colour = colour_of(colour)?;
            let width = u16::try_from(width).map_err(|_| Status::BadValue)?;
            if input > 3 || !t0.is_finite() || t0 < 0.0 {
                return Err(Status::BadValue);
            }
            let live = LiveStroke::begin(
                tool,
                colour,
                width,
                InputKind::from_bits(input as u8),
                channels & 1 != 0,
                channels & 2 != 0,
                t0 as u64,
            )
            .map_err(|_| Status::BadValue)?;
            self.live = Some(live);
            Ok(0)
        })())
    }

    /// `pg_live_push`.
    pub fn live_push(&mut self, n: usize, predicted: usize) -> i32 {
        self.output.clear();
        code((|| {
            let live = self.live.as_mut().ok_or(Status::NoLiveStroke)?;
            let mut r = Reader { bytes: &self.input };
            let mut samples = Vec::with_capacity(n + predicted);
            for _ in 0..n + predicted {
                samples.push(r.sample()?);
            }
            let taken = live.push(&samples[..n]);
            self.path.clear();
            live.commit(&mut self.path);
            self.tip.clear();
            // After a full stroke the caller starts the next one; a prediction would be wrong.
            let ahead = if taken == n { &samples[n..] } else { &[] };
            live.tip(ahead, &mut self.tip);
            let out = &mut self.output;
            put_rect(out, self.path.bounds());
            put_rect(out, self.tip.bounds());
            put_f32(out, self.path.cmds.len() as f32);
            put_f32(out, self.tip.cmds.len() as f32);
            put_f32(out, taken as f32);
            put_f32(out, live.len() as f32);
            put_path(out, &self.path);
            put_path(out, &self.tip);
            Ok(taken as i32)
        })())
    }

    /// `pg_live_end`.
    pub fn live_end(&mut self) -> i32 {
        self.output.clear();
        code((|| {
            let live = self.live.take().ok_or(Status::NoLiveStroke)?;
            let (_, bytes) = live.finish().map_err(|_| Status::BadValue)?;
            self.output = bytes;
            Ok(self.output.len() as i32)
        })())
    }

    /// `pg_scene_put`.
    pub fn scene_put(
        &mut self,
        page: u32,
        handle: u32,
        stroke_len: usize,
        has_xf: bool,
        width: u32,
    ) -> i32 {
        self.output.clear();
        code((|| {
            let mut r = Reader { bytes: &self.input };
            let stroke = r.stroke(stroke_len)?;
            let xf = r.transform(has_xf)?;
            let width = width_override(width)?;
            let bounds = self
                .scenes
                .entry(page)
                .or_default()
                .put(handle, stroke, xf, width);
            put_rect(&mut self.output, Some(bounds));
            Ok(0)
        })())
    }

    /// `pg_scene_remove`.
    pub fn scene_remove(&mut self, page: u32, handle: u32) -> i32 {
        self.output.clear();
        match self.scenes.get_mut(&page) {
            Some(scene) => i32::from(scene.remove(handle)),
            None => 0,
        }
    }

    /// `pg_scene_drop`.
    pub fn scene_drop(&mut self, page: u32) -> i32 {
        self.output.clear();
        i32::from(self.scenes.remove(&page).is_some())
    }

    /// `pg_scene_transform`.
    pub fn scene_transform(&mut self, page: u32, handle: u32, has_xf: bool) -> i32 {
        self.output.clear();
        code((|| {
            let xf = Reader { bytes: &self.input }.transform(has_xf)?;
            let scene = self.scenes.get_mut(&page).ok_or(Status::Unknown)?;
            let bounds = scene.set_transform(handle, xf).ok_or(Status::Unknown)?;
            put_rect(&mut self.output, Some(bounds));
            Ok(0)
        })())
    }

    /// `pg_scene_hit`.
    pub fn scene_hit(&mut self, page: u32, ends: [f64; 4], r: f64) -> i32 {
        self.output.clear();
        code((|| {
            let eraser = capsule(ends, r)?;
            let Some(scene) = self.scenes.get(&page) else {
                return Ok(0);
            };
            let hit = scene.hit(&eraser);
            for h in &hit {
                put_u32(&mut self.output, *h);
            }
            Ok(hit.len() as i32)
        })())
    }

    /// `pg_scene_erase`.
    pub fn scene_erase(&mut self, page: u32, ends: [f64; 4], r: f64, next_handle: u32) -> i32 {
        self.output.clear();
        code((|| {
            let eraser = capsule(ends, r)?;
            let Some(scene) = self.scenes.get_mut(&page) else {
                return Ok(0);
            };
            let cuts = scene.erase(&eraser, next_handle);
            let out = &mut self.output;
            for cut in &cuts {
                put_u32(out, cut.parent);
                put_u32(out, cut.pieces.len() as u32);
                for piece in &cut.pieces {
                    put_u32(out, piece.handle);
                    put_u32(out, piece.bytes.len() as u32);
                    put_rect(out, Some(piece.bounds));
                    out.extend_from_slice(&piece.bytes);
                    out.resize(out.len().next_multiple_of(4), 0);
                }
            }
            Ok(cuts.len() as i32)
        })())
    }

    /// `pg_scene_lasso`.
    pub fn scene_lasso(&mut self, page: u32, points: usize) -> i32 {
        self.output.clear();
        code((|| {
            let mut r = Reader { bytes: &self.input };
            let mut polygon = Vec::with_capacity(points);
            for _ in 0..points {
                let x = f64::from(r.f32()?);
                let y = f64::from(r.f32()?);
                if !x.is_finite() || !y.is_finite() {
                    return Err(Status::BadValue);
                }
                polygon.push(P2::new(x, y));
            }
            let Some(scene) = self.scenes.get(&page) else {
                return Ok(0);
            };
            let selected = scene.lasso(&polygon);
            for h in &selected {
                put_u32(&mut self.output, *h);
            }
            Ok(selected.len() as i32)
        })())
    }

    /// `pg_scene_pick`.
    pub fn scene_pick(&mut self, page: u32, x: f64, y: f64, slack: f64) -> i32 {
        self.output.clear();
        if !(x.is_finite() && y.is_finite() && slack.is_finite() && slack >= 0.0) {
            return Status::BadValue as i32;
        }
        match self
            .scenes
            .get(&page)
            .and_then(|s| s.pick(P2::new(x, y), slack))
        {
            Some(h) => {
                put_u32(&mut self.output, h);
                1
            }
            None => 0,
        }
    }

    /// `pg_scene_bounds`.
    pub fn scene_bounds(&mut self, page: u32, handles: u32) -> i32 {
        self.output.clear();
        code((|| {
            let Some(scene) = self.scenes.get(&page) else {
                return Ok(0);
            };
            let bounds = if handles == ALL {
                scene.bounds_of(None)
            } else {
                let mut r = Reader { bytes: &self.input };
                let mut list = Vec::with_capacity(handles as usize);
                for _ in 0..handles {
                    list.push(r.u32()?);
                }
                scene.bounds_of(Some(&list))
            };
            if bounds.is_empty() {
                return Ok(0);
            }
            put_rect(&mut self.output, Some(bounds));
            Ok(1)
        })())
    }

    /// `pg_selftest`.
    pub fn selftest(&mut self, seed: u32, rounds: u32) -> i32 {
        self.output.clear();
        let digest = paigares_ink::selftest::digest(seed, rounds);
        self.output.extend_from_slice(&digest.to_le_bytes());
        8
    }
}
