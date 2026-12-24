//! Two fingers that spread or close: WebKitGTK magnifies the whole page then, the toolbar with
//! it, and keeps it so. The window shows a corner of the app, and nothing in the app can bring
//! the rest back, because the app itself is not zoomed (the owner's first test on R1,
//! 24 December 2026).
//!
//! WebKitGTK listens with one `GtkGestureZoom`, for touchscreens and touchpads alike, and has no
//! setting for it. The gesture hangs on the view under a name, and here it is told to hear
//! nothing. A pinch on the touchscreen reaches the page as touches, as before. One on the
//! touchpad would reach nobody, so it goes on as what a browser makes of it, Ctrl and the wheel,
//! and its drift as plain scrolling: the page zooms and moves the paper.

#![expect(
    unsafe_code,
    reason = "the gesture is only reachable as object data, and gdk-rs cannot fill a scroll event"
)]

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib::translate::{IntoGlib, ToGlibPtrMut, from_glib_none};
use gtk::prelude::*;
use gtk::{gdk, glib};

/// The name WebKitGTK's GTK 3 view keeps its gesture under (`webkitWebViewBaseConstructed` in
/// `WebKitWebViewBase.cpp`).
const GESTURE: &str = "wk-view-zoom-gesture";
/// How the page turns the wheel into zoom, `exp(-deltaY * WHEEL_ZOOM)`: `#wheel` in
/// `packages/ink/src/engine.ts`.
const WHEEL_ZOOM: f64 = 0.0025;

/// Keeps the page of `view` at its size and sends touchpad pinches to the page as wheel events.
/// `false` when WebKitGTK no longer has its gesture where it was.
pub(crate) fn keep_page_size(view: &gtk::Widget) -> bool {
    // SAFETY: the data under this name is a `GtkGesture` that lives as long as the view; WebKit
    // sets it when the view is built and nobody else uses the name. `from_glib_none` takes a
    // reference of its own.
    let gesture: Option<gtk::Gesture> = unsafe {
        view.data::<gtk::ffi::GtkGesture>(GESTURE)
            .map(|g| from_glib_none(g.as_ptr()))
    };
    if let Some(gesture) = &gesture {
        gesture.set_propagation_phase(gtk::PropagationPhase::None);
    }
    view.add_events(gdk::EventMask::TOUCHPAD_GESTURE_MASK);
    let scale = Rc::new(Cell::new(1.0));
    view.connect_event(move |view, ev| {
        let Some(pinch) = ev.downcast_ref::<gdk::EventTouchpadPinch>() else {
            return glib::Propagation::Proceed;
        };
        let (factor, drift) = step(&scale, pinch);
        if factor != 1.0 {
            wheel(view, pinch, 0.0, -factor.ln() / WHEEL_ZOOM, true);
        }
        if drift != (0.0, 0.0) {
            wheel(view, pinch, -drift.0, -drift.1, false);
        }
        glib::Propagation::Stop
    });
    gesture.is_some()
}

/// Calls `lifted` when fingers that scrolled on the touchpad lift. GTK says so with a scroll
/// event that goes nowhere; WebKitGTK rolls its own lists out from it and tells the page
/// nothing, so the paper, which the page moves itself, stood still at once.
pub(crate) fn on_scroll_end(view: &gtk::Widget, lifted: impl Fn() + 'static) {
    view.connect_event(move |_, ev| {
        if ev
            .downcast_ref::<gdk::EventScroll>()
            .is_some_and(gdk::EventScroll::is_stop)
        {
            lifted();
        }
        glib::Propagation::Proceed
    });
}

/// What this event adds: the scale it reports counts from the start of the pinch. Only an update
/// carries one. On Wayland the end of every pinch says 1 (GDK's `gesture_pinch_end`), which would
/// take the whole zoom back.
fn step(scale: &Cell<f64>, pinch: &gdk::EventTouchpadPinch) -> (f64, (f64, f64)) {
    const NOTHING: (f64, (f64, f64)) = (1.0, (0.0, 0.0));
    if phase(pinch) != gdk::ffi::GDK_TOUCHPAD_GESTURE_PHASE_UPDATE {
        scale.set(1.0);
        return NOTHING;
    }
    let now = pinch.scale();
    if !(now.is_finite() && now > 0.0) {
        return NOTHING;
    }
    (now / scale.replace(now), pinch.delta())
}

/// CSS px of a wheel event per unit of a scroll event, across and down. WebKitGTK takes 40 for a
/// touchpad and goes by the size of the view for a mouse (`webkitWebViewBaseScrollEvent`,
/// `Scrollbar::pixelsPerLineStep`). On Wayland GDK reports a pinch from the seat's pointer,
/// which counts as a mouse.
fn line_step(view: &gtk::Widget, source: Option<&gdk::Device>) -> (f64, f64) {
    if source.is_some_and(|d| d.source() != gdk::InputSource::Mouse) {
        return (40.0, 40.0);
    }
    let step = |size: i32| f64::from(size.max(1)).powf(2.0 / 3.0);
    (step(view.allocated_width()), step(view.allocated_height()))
}

fn phase(pinch: &gdk::EventTouchpadPinch) -> i32 {
    i32::from(pinch.as_ref().phase)
}

/// Hands the view a scroll event of (dx, dy) CSS px at the pinch's place.
fn wheel(view: &gtk::Widget, pinch: &gdk::EventTouchpadPinch, dx: f64, dy: f64, zoom: bool) {
    let mut ev = gdk::Event::new(gdk::EventType::Scroll);
    ev.set_device(pinch.device().as_ref());
    let source = pinch.source_device();
    ev.set_source_device(source.as_ref());
    let step = line_step(view, source.as_ref());
    let from = pinch.as_ref();
    // SAFETY: `ev` is a new event of our own of type `GDK_SCROLL`, so its union holds a
    // `GdkEventScroll`. The window field owns the reference taken here; `gdk_event_free` drops
    // it.
    unsafe {
        let raw: *mut gdk::ffi::GdkEvent = ev.to_glib_none_mut().0;
        let to = &mut (*raw).scroll;
        if !from.window.is_null() {
            glib::gobject_ffi::g_object_ref(from.window.cast());
        }
        to.window = from.window;
        to.time = from.time;
        to.x = from.x;
        to.y = from.y;
        to.x_root = from.x_root;
        to.y_root = from.y_root;
        to.state = from.state;
        if zoom {
            to.state |= gdk::ModifierType::CONTROL_MASK.into_glib();
        }
        to.direction = gdk::ffi::GDK_SCROLL_SMOOTH;
        to.delta_x = dx / step.0;
        to.delta_y = dy / step.1;
    }
    view.event(&ev);
}
