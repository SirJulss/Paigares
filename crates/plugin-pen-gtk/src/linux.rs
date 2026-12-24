//! The GTK adapter: one `event` handler on the WebView that turns pen events into
//! [`RawEvent`]s for the [`Batcher`] and sends the messages through a [`Sender`], and one on
//! its toplevel for the pen's proximity.
//!
//! Everything here runs on the GTK main thread: in `with_webview`, in the signal handler, or in
//! a glib idle source on the default main context.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::cursor;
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
    /// Hears when the pen touches the page and when it lifts ([`crate::Contact`]).
    contact: Option<crate::Contact>,
    /// What `contact` was last told.
    touching: bool,
}

impl Helper {
    /// What to tell [`crate::Contact`] now, if the pen's contact changed: `down` is whether
    /// the pen touches. The caller calls the hook after it let go of the helper.
    pub(crate) fn contact_change(&mut self, down: bool) -> Option<crate::Contact> {
        if down == self.touching {
            return None;
        }
        self.touching = down;
        self.contact.clone()
    }
}

thread_local! {
    /// The helper of each WebView by its label. Only the GTK main thread has any.
    static HELPERS: RefCell<HashMap<String, Weak<RefCell<Helper>>>> = RefCell::default();
}

/// Makes the helper of the WebView `label` reachable for [`announce`].
pub(crate) fn register(label: &str, helper: &Rc<RefCell<Helper>>) {
    HELPERS.with_borrow_mut(|all| {
        all.insert(label.to_owned(), Rc::downgrade(helper));
    });
}

/// Tells the receiver that has just subscribed for the WebView `label` that the pen is in
/// range, if it is. The batcher announces a pen once, and that proximity-in went to nobody
/// when the pen came before the subscriber (it opened the lecture).
pub(crate) fn announce(label: &str) {
    let Some(helper) = HELPERS.with_borrow(|all| all.get(label).and_then(Weak::upgrade)) else {
        return;
    };
    let (msgs, send) = {
        let mut h = helper.borrow_mut();
        if !h.enabled.load(Ordering::Relaxed) {
            return;
        }
        let now = mono_ms();
        h.batcher.announce(now);
        (h.batcher.drain(now), Rc::clone(&h.send))
    };
    if !msgs.is_empty() {
        send(msgs);
    }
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
    contact: Option<crate::Contact>,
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
        contact,
        touching: false,
    }));
    let h = Rc::clone(&helper);
    widget.connect_event(move |w, ev| on_event(&h, w, ev));
    watch_toplevel(widget, &helper);
    let h = Rc::clone(&helper);
    widget.connect_hierarchy_changed(move |w, _| watch_toplevel(w, &h));
    helper
}

/// Reads the pen's proximity from the widget's toplevel as well. GDK puts proximity events on
/// the GdkWindow of the surface (the toplevel's) and retargets only button, motion and touch
/// events to child windows, so GTK hands them to the toplevel widget alone
/// (`gtk_main_do_event`); the X11 backend sends none. Without this the helper never learns that
/// the pen left range.
fn watch_toplevel(widget: &gtk::Widget, helper: &Rc<RefCell<Helper>>) {
    let Some(top) = widget.toplevel().filter(|t| t.is_toplevel() && t != widget) else {
        return;
    };
    top.add_events(gdk::EventMask::PROXIMITY_IN_MASK | gdk::EventMask::PROXIMITY_OUT_MASK);
    let h = Rc::clone(helper);
    let weak = widget.downgrade();
    top.connect_event(move |top, ev| {
        // Everything else reaches the widget's own handler. A proximity event that came
        // through the widget first is taken twice; the batcher ignores the second.
        if matches!(
            ev.event_type(),
            gdk::EventType::ProximityIn | gdk::EventType::ProximityOut
        ) && let Some(w) = weak.upgrade()
            && w.toplevel().as_ref() == Some(top)
        {
            on_event(&h, &w, ev);
        }
        glib::Propagation::Proceed
    });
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
        // Switched off in the middle of a contact: nobody will report its end.
        let lifted = this.borrow_mut().contact_change(false);
        if let Some(hook) = lifted {
            hook(false);
        }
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
    if kind == Kind::ProximityIn
        && let (Some(win), Some(device)) = (w.window(), ev.device())
    {
        cursor::say_again(&win, &device);
    }

    let now = mono_ms();
    let zoom = css_zoom(w);
    let (msgs, send, contact) = {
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
        let down = h.batcher.is_down();
        let contact = h.contact_change(down).map(|hook| (hook, down));
        (h.batcher.drain(now), Rc::clone(&h.send), contact)
    };
    // The contact first: it only sets a flag, and whoever listens holds back before the
    // samples are even drawn.
    if let Some((hook, down)) = contact {
        hook(down);
    }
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
