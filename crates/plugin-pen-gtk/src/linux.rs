//! The GTK adapter: one `event` handler on the WebView that turns pen events into
//! [`RawEvent`]s for the [`Batcher`] and sends the messages through a [`Sender`].
//!
//! Everything here runs on the GTK main thread: in `with_webview`, in the signal handler, or in
//! a glib idle source on the default main context.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::map::{Backend, Batcher, EventClock, Kind, RawEvent, Tool, tilt_range_deg};
use crate::mono_ms;

/// Where the messages of one WebView go (the Tauri channel, or a test's list).
pub(crate) type Sender = Rc<dyn Fn(Vec<String>)>;

/// The flush runs after the current burst of input events (`GDK_PRIORITY_EVENTS` = 0) and
/// before the next redraw (`GDK_PRIORITY_REDRAW` = 120), so samples that arrived together go
/// out together and no timer delays them.
const FLUSH_PRIORITY: i32 = 1;

/// The helper of one WebView.
pub(crate) struct Helper {
    batcher: Batcher,
    clock: EventClock,
    idle_pending: bool,
    enabled: Arc<AtomicBool>,
    send: Sender,
}

/// The GDK backend of the default display.
pub(crate) fn backend() -> Backend {
    gdk::Display::default().map_or(Backend::Other, |d| {
        Backend::from_display_type(d.type_().name())
    })
}

/// Whether the default seat has a tablet stylus.
pub(crate) fn tablet_seat() -> bool {
    gdk::Display::default()
        .and_then(|d| d.default_seat())
        .is_some_and(|s| {
            s.capabilities()
                .contains(gdk::SeatCapabilities::TABLET_STYLUS)
        })
}

/// Hooks the helper onto `widget`: event mask, compression off, the `event` handler.
pub(crate) fn attach(
    widget: &gtk::Widget,
    enabled: Arc<AtomicBool>,
    send: Sender,
) -> Rc<RefCell<Helper>> {
    widget.add_events(
        gdk::EventMask::POINTER_MOTION_MASK
            | gdk::EventMask::BUTTON_PRESS_MASK
            | gdk::EventMask::BUTTON_RELEASE_MASK
            | gdk::EventMask::PROXIMITY_IN_MASK
            | gdk::EventMask::PROXIMITY_OUT_MASK,
    );
    no_compression(widget);
    widget.connect_realize(no_compression);
    let helper = Rc::new(RefCell::new(Helper {
        batcher: Batcher::new(tilt_range_deg(backend())),
        clock: EventClock::default(),
        idle_pending: false,
        enabled,
        send,
    }));
    let h = Rc::clone(&helper);
    widget.connect_event(move |w, ev| on_event(&h, w, ev));
    helper
}

/// Switches motion compression off on every GdkWindow from the widget's window up to the
/// toplevel: GDK3 merges motion events per frame otherwise ("paint programs need to see all
/// motion events").
fn no_compression(widget: &gtk::Widget) {
    let mut win = widget.window();
    while let Some(w) = win {
        w.set_event_compression(false);
        win = w.parent();
    }
    if let Some(top) = widget.toplevel().and_then(|t| t.window()) {
        top.set_event_compression(false);
    }
}

/// Pen or eraser end; `None` for anything else (mouse, touch, a puck).
fn tool_of(ev: &gdk::Event) -> Option<Tool> {
    use gdk::DeviceToolType as T;
    if let Some(t) = ev.device_tool() {
        match t.tool_type() {
            T::Eraser => return Some(Tool::Eraser),
            T::Pen | T::Pencil | T::Brush | T::Airbrush => return Some(Tool::Pen),
            T::Mouse | T::Lens => return None,
            _ => {}
        }
    }
    // X11 with xf86-input-libinput has no device tool; the device source still tells.
    match ev.source_device()?.source() {
        gdk::InputSource::Pen => Some(Tool::Pen),
        gdk::InputSource::Eraser => Some(Tool::Eraser),
        _ => None,
    }
}

fn on_event(this: &Rc<RefCell<Helper>>, w: &gtk::Widget, ev: &gdk::Event) -> glib::Propagation {
    use gdk::EventType as E;
    let et = ev.event_type();
    let button = ev.button();
    let kind = match et {
        E::MotionNotify => Some(Kind::Motion),
        E::ButtonPress => button.map(Kind::Press),
        E::ButtonRelease => button.map(Kind::Release),
        E::ProximityIn => Some(Kind::ProximityIn),
        E::ProximityOut => Some(Kind::ProximityOut),
        E::GrabBroken => Some(Kind::Cancel),
        // GDK sends these after a second or third press; the press itself was handled.
        E::DoubleButtonPress | E::TripleButtonPress => None,
        _ => return glib::Propagation::Proceed,
    };
    if !this.borrow().enabled.load(Ordering::Relaxed) {
        return glib::Propagation::Proceed;
    }
    let tool = match (tool_of(ev), kind) {
        (Some(t), _) => t,
        // Grab-broken and proximity-out may come without the pen's device; the batcher only
        // acts on them while a pen is near, so a mouse never triggers anything.
        (None, Some(Kind::Cancel | Kind::ProximityOut)) => Tool::Pen,
        (None, _) => return glib::Propagation::Proceed,
    };
    let is_button = matches!(
        et,
        E::ButtonPress | E::DoubleButtonPress | E::TripleButtonPress | E::ButtonRelease
    );
    // Any pen button but the tip is a barrel button. Neither WebKit nor wry may see it: no
    // context menu, no middle-click paste, no history.back() for button 8.
    let propagation = if is_button && button != Some(1) {
        glib::Propagation::Stop
    } else {
        glib::Propagation::Proceed
    };
    let Some(kind) = kind else {
        return propagation;
    };

    let now = mono_ms();
    let zoom = css_zoom(w);
    let (msgs, send) = {
        let mut h = this.borrow_mut();
        // GDK reads axes through the event's device; without one it only logs criticals.
        let axis = |a| ev.device().and_then(|_| ev.axis(a));
        let raw = RawEvent {
            kind,
            tool,
            pos: widget_coords(w, ev).map(|(x, y)| (x / zoom, y / zoom)),
            pressure: axis(gdk::AxisUse::Pressure),
            tilt: axis(gdk::AxisUse::Xtilt).zip(axis(gdk::AxisUse::Ytilt)),
            time: h.clock.map(ev.time(), now),
        };
        h.batcher.push(raw);
        if h.batcher.has_pending() && !h.idle_pending {
            h.idle_pending = true;
            schedule_flush(this);
        }
        (h.batcher.drain(now), Rc::clone(&h.send))
    };
    // Sending evaluates JavaScript; no borrow is held meanwhile.
    if !msgs.is_empty() {
        send(msgs);
    }
    propagation
}

fn schedule_flush(this: &Rc<RefCell<Helper>>) {
    let weak = Rc::downgrade(this);
    glib::idle_add_local_full(glib::Priority::from(FLUSH_PRIORITY), move || {
        if let Some(h) = weak.upgrade() {
            let (msgs, send) = {
                let mut h = h.borrow_mut();
                h.idle_pending = false;
                h.batcher.flush();
                (h.batcher.drain(mono_ms()), Rc::clone(&h.send))
            };
            if !msgs.is_empty() {
                send(msgs);
            }
        }
        glib::ControlFlow::Break
    });
}

/// The event position in the widget's logical pixels.
fn widget_coords(w: &gtk::Widget, ev: &gdk::Event) -> Option<(f64, f64)> {
    let (mut x, mut y) = ev.coords()?;
    let Some(mut win) = ev.window() else {
        // Synthetic events without a window: their coordinates are the widget's.
        return Some((x, y));
    };
    let target = w.window()?;
    while win != target {
        (x, y) = win.coords_to_parent(x, y);
        win = win.parent()?;
    }
    if !w.has_window() {
        let a = w.allocation();
        x -= f64::from(a.x());
        y -= f64::from(a.y());
    }
    Some((x, y))
}

/// WebKit's page zoom: CSS px = logical px / zoom, the same formula wry uses for its synthetic
/// mouse events. The app keeps it at 1; this keeps the mapping right if it ever changes.
fn css_zoom(w: &gtk::Widget) -> f64 {
    use webkit2gtk::{SettingsExt, WebViewExt};
    let Some(wv) = w.downcast_ref::<webkit2gtk::WebView>() else {
        return 1.0;
    };
    let text_only = WebViewExt::settings(wv).is_some_and(|s| s.is_zoom_text_only());
    match wv.zoom_level() {
        z if z > 0.0 && z.is_finite() && !text_only => z,
        _ => 1.0,
    }
}

/// For tests under Xvfb: whether the helper waits for its idle flush.
#[cfg(test)]
pub(crate) fn idle_pending(h: &Rc<RefCell<Helper>>) -> bool {
    h.borrow().idle_pending
}
