//! Synthetic GDK events through the real handler, under a display (Xvfb in CI and in the
//! sandbox: `xvfb-run cargo test -p tauri-plugin-paigares-pen`). Without a display the test
//! returns early.
//!
//! GDK devices cannot be faked, so these events carry no axes and no coordinates (GDK leaves
//! them 0 and the event has no window), and they reach the handler through the `event` signal,
//! not through GTK's dispatch. What this checks: tool classification through a real
//! `GdkDeviceTool`, phases and messages, the idle flush, swallowing of barrel buttons, the
//! on/off switch, that a mouse is ignored, and that motion compression is off.
//!
//! Proximity is the exception: those events get the GdkWindow GDK gives them (the toplevel's)
//! and go through `gtk_main_do_event`, because where GTK delivers them is what is checked.
//!
//! GTK belongs to one thread, so everything runs in one `#[test]`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::prelude::*;
use gtk::{gdk, glib};

use crate::{cursor, linux, map, pinch};

fn tool(kind: gdk::DeviceToolType) -> gdk::DeviceTool {
    glib::Object::builder::<gdk::DeviceTool>()
        .property("tool-type", kind)
        .build()
}

fn event(kind: gdk::EventType, tool: Option<&gdk::DeviceTool>) -> gdk::Event {
    let mut ev = gdk::Event::new(kind);
    ev.set_device_tool(tool);
    if tool.is_none() {
        let pointer = gdk::Display::default()
            .and_then(|d| d.default_seat())
            .and_then(|s| s.pointer());
        ev.set_device(pointer.as_ref());
        ev.set_source_device(pointer.as_ref());
    }
    ev
}

/// Emits the widget's `event` signal directly. `gtk_widget_event` would drop these events: they
/// have no GdkWindow, and gdk-rs has no safe setter for one.
fn emit(w: &gtk::DrawingArea, ev: &gdk::Event) -> bool {
    w.emit_by_name::<bool>("event", &[ev])
}

/// The event on a GdkWindow and with a device, as GDK creates it and as GTK's dispatch needs
/// it. gdk-rs has no setter for an event's window.
#[expect(
    unsafe_code,
    reason = "gdk-rs has no safe setter for an event's window"
)]
fn on_window(mut ev: gdk::Event, win: &gdk::Window) -> gdk::Event {
    use glib::translate::{ToGlibPtr, ToGlibPtrMut};
    let pointer = gdk::Display::default()
        .and_then(|d| d.default_seat())
        .and_then(|s| s.pointer());
    ev.set_device(pointer.as_ref());
    // SAFETY: `ev` is a valid, uniquely owned GdkEvent made by `gdk_event_new`, whose
    // `any.window` is null. The field owns one reference, which `gdk_event_free` drops; the
    // reference taken here is that one.
    unsafe {
        let raw: *mut gdk::ffi::GdkEvent = ev.to_glib_none_mut().0;
        let win: *mut gdk::ffi::GdkWindow = win.to_glib_none().0;
        glib::gobject_ffi::g_object_ref(win.cast());
        (*raw).any.window = win;
    }
    ev
}

fn pump() {
    let ctx = glib::MainContext::default();
    while ctx.iteration(false) {}
}

fn header(msg: &str) -> Vec<f64> {
    let v: Vec<f64> = serde_json::from_str(msg).unwrap();
    v[..8].to_vec()
}

#[test]
fn synthetic_events_under_a_display() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("no display: skipped (run under xvfb-run)");
        return;
    }
    if gtk::init().is_err() {
        eprintln!("GTK could not open the display: skipped");
        return;
    }
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let area = gtk::DrawingArea::new();
    area.set_size_request(200, 100);
    window.add(&area);
    window.show_all();
    pump();

    let sent = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = Rc::clone(&sent);
    let enabled = Arc::new(AtomicBool::new(true));
    let contacts = Arc::new(std::sync::Mutex::new(Vec::<bool>::new()));
    let heard = Arc::clone(&contacts);
    let helper = linux::attach(
        area.upcast_ref(),
        Arc::clone(&enabled),
        Rc::new(move |msgs| sink.borrow_mut().extend(msgs)),
        Some(Arc::new(move |down| heard.lock().unwrap().push(down))),
    );
    let take = || std::mem::take(&mut *sent.borrow_mut());

    // Compression is off on the whole chain.
    let top = window.window().expect("realized");
    assert!(!top.does_event_compression());
    assert!(!area.window().expect("realized").does_event_compression());

    let pen = tool(gdk::DeviceToolType::Pen);
    let eraser = tool(gdk::DeviceToolType::Eraser);

    // Proximity in goes out at once; the event propagates.
    let stopped = emit(&area, &event(gdk::EventType::ProximityIn, Some(&pen)));
    assert!(!stopped);
    let msgs = take();
    assert_eq!(msgs.len(), 1);
    assert_eq!(header(&msgs[0])[1..5], [5.0, 0.0, 0.0, 1.0]);

    // Motion waits for the idle flush.
    assert!(!emit(
        &area,
        &event(gdk::EventType::MotionNotify, Some(&pen))
    ));
    assert!(take().is_empty());
    assert!(linux::idle_pending(&helper));
    pump();
    assert!(!linux::idle_pending(&helper));
    let msgs = take();
    assert_eq!(msgs.len(), 1);
    let h = header(&msgs[0]);
    assert_eq!(h[1], 0.0, "hover");
    assert_eq!(h[3], 0.0, "no axes on synthetic events");
    assert_eq!(h[7], 1.0, "one sample");

    // A synthetic press has button 0: a barrel button. WebKit must not see it.
    assert!(emit(&area, &event(gdk::EventType::ButtonPress, Some(&pen))));
    assert!(emit(
        &area,
        &event(gdk::EventType::DoubleButtonPress, Some(&pen))
    ));
    emit(&area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    let msgs = take();
    assert_eq!(header(&msgs[0])[3], 1.0, "barrel flag");
    assert!(emit(
        &area,
        &event(gdk::EventType::ButtonRelease, Some(&pen))
    ));

    // The eraser end is a new pointer.
    emit(&area, &event(gdk::EventType::MotionNotify, Some(&eraser)));
    pump();
    let msgs = take();
    let phases: Vec<(f64, f64, f64)> = msgs
        .iter()
        .map(|m| {
            let h = header(m);
            (h[1], h[2], h[4])
        })
        .collect();
    assert_eq!(phases, [(6.0, 0.0, 1.0), (5.0, 1.0, 2.0), (0.0, 1.0, 2.0)]);

    // A mouse is not ours.
    assert!(!emit(&area, &event(gdk::EventType::MotionNotify, None)));
    assert!(!emit(&area, &event(gdk::EventType::ButtonPress, None)));
    pump();
    assert!(take().is_empty());

    // Hovering, barrel buttons and a mouse are no contact: the hook heard nothing so far.
    assert!(contacts.lock().unwrap().is_empty());
    // A contact is told once when it begins. (A tip press cannot be faked: synthetic presses
    // carry button 0, so the change is made directly.)
    let hook = helper.borrow_mut().contact_change(true).expect("a hook");
    hook(true);
    assert!(helper.borrow_mut().contact_change(true).is_none());
    // The next event shows the pen is not down: the contact's end is told.
    emit(&area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    take();
    assert_eq!(*contacts.lock().unwrap(), [true, false]);
    // A helper switched off in the middle of a contact still tells its end.
    let hook = helper.borrow_mut().contact_change(true).expect("a hook");
    hook(true);
    enabled.store(false, Ordering::Relaxed);
    emit(&area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    assert_eq!(*contacts.lock().unwrap(), [true, false, true, false]);
    enabled.store(true, Ordering::Relaxed);

    // Switched off: nothing goes out and barrel buttons reach WebKit.
    enabled.store(false, Ordering::Relaxed);
    assert!(!emit(
        &area,
        &event(gdk::EventType::ButtonPress, Some(&pen))
    ));
    emit(&area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    assert!(take().is_empty());
    enabled.store(true, Ordering::Relaxed);

    // Proximity out, even without the pen's device on the event.
    emit(&area, &event(gdk::EventType::ProximityOut, None));
    let msgs = take();
    assert_eq!(header(msgs.last().unwrap())[1], 6.0);

    // Proximity out with nothing near changes nothing.
    emit(&area, &event(gdk::EventType::ProximityOut, None));
    assert!(take().is_empty());

    proximity_through_the_toplevel(&window, &area, &take);
    a_new_subscriber_hears_of_a_pen_in_range(&area, &helper, &take);
    fingers_that_lift_from_the_touchpad_are_told(&area);
    the_cursor_under_a_pen_is_said_again(&area);
    window.close();
    pump();
    a_pinch_on_the_touchpad_leaves_the_page_at_its_size();
}

/// The helper announces a pen once. Whoever subscribes while the pen is already in range (the
/// pen opened the lecture) is told so at once, through the helper registered for its WebView.
fn a_new_subscriber_hears_of_a_pen_in_range(
    area: &gtk::DrawingArea,
    helper: &Rc<RefCell<linux::Helper>>,
    take: &dyn Fn() -> Vec<String>,
) {
    let pen = tool(gdk::DeviceToolType::Pen);
    linux::register("main", helper);
    // Nothing in range (the pen left the window above): nothing to tell.
    emit(area, &event(gdk::EventType::ProximityOut, None));
    take();
    linux::announce("main");
    assert!(take().is_empty());

    emit(area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    let msgs = take();
    assert_eq!(phases(&msgs), [5.0, 0.0]);
    let id = header(&msgs[0])[4];

    linux::announce("main");
    let msgs = take();
    assert_eq!(phases(&msgs), [5.0], "the subscriber's first message");
    assert_eq!(header(&msgs[0])[4], id, "the same pointer");

    // Another WebView's subscriber hears nothing of this one's pen.
    linux::announce("other");
    assert!(take().is_empty());
    emit(area, &event(gdk::EventType::ProximityOut, None));
    take();
}

fn phases(msgs: &[String]) -> Vec<f64> {
    msgs.iter().map(|m| header(m)[1]).collect()
}

/// GDK puts a pen's proximity events on the GdkWindow of the surface (the toplevel's) and
/// retargets only button, motion and touch events to child windows; GTK then hands them to the
/// toplevel widget alone. The helper has to hear them there, or the pen never leaves.
fn proximity_through_the_toplevel(
    window: &gtk::Window,
    area: &gtk::DrawingArea,
    take: &dyn Fn() -> Vec<String>,
) {
    let pen = tool(gdk::DeviceToolType::Pen);
    let top = window.window().expect("realized");
    let child = area.window().expect("realized");
    assert_ne!(
        top, child,
        "the area has a GdkWindow of its own, like the WebView"
    );

    // The pen hovers: the helper announces it.
    emit(area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    assert_eq!(phases(&take()), [5.0, 0.0]);

    // The pen leaves range. The event belongs to the toplevel's window.
    let mut out = on_window(event(gdk::EventType::ProximityOut, Some(&pen)), &top);
    gtk::main_do_event(&mut out);
    pump();
    assert_eq!(
        phases(&take()),
        [6.0],
        "a proximity-out GDK delivers to the toplevel reaches the helper"
    );

    // It comes back: the proximity-in arrives the same way, before any motion.
    let mut back = on_window(event(gdk::EventType::ProximityIn, Some(&pen)), &top);
    gtk::main_do_event(&mut back);
    pump();
    assert_eq!(phases(&take()), [5.0]);

    // A backend that puts the event on the widget's own window: GTK hands it to the widget
    // and then to the toplevel, and the helper says it once.
    let mut out = on_window(event(gdk::EventType::ProximityOut, Some(&pen)), &child);
    gtk::main_do_event(&mut out);
    pump();
    assert_eq!(phases(&take()), [6.0]);

    // Nothing but proximity is read from the toplevel: motion that bubbles up from the widget
    // is not taken a second time.
    window.emit_by_name::<bool>("event", &[&event(gdk::EventType::MotionNotify, Some(&pen))]);
    pump();
    assert!(take().is_empty());

    // A widget that joins its window after the helper was attached is heard as well, and each
    // helper listens to its own toplevel only.
    let late = gtk::DrawingArea::new();
    let sent = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = Rc::clone(&sent);
    let _helper = linux::attach(
        late.upcast_ref(),
        Arc::new(AtomicBool::new(true)),
        Rc::new(move |msgs| sink.borrow_mut().extend(msgs)),
        None,
    );
    let other = gtk::Window::new(gtk::WindowType::Toplevel);
    other.add(&late);
    other.show_all();
    pump();
    emit(&late, &event(gdk::EventType::MotionNotify, Some(&pen)));
    emit(area, &event(gdk::EventType::MotionNotify, Some(&pen)));
    pump();
    sent.borrow_mut().clear();
    take();
    let mut out = on_window(
        event(gdk::EventType::ProximityOut, Some(&pen)),
        &other.window().expect("realized"),
    );
    gtk::main_do_event(&mut out);
    pump();
    assert_eq!(phases(&sent.borrow()), [6.0]);
    assert!(
        take().is_empty(),
        "the pen left the other window, not this one"
    );
    other.close();
    pump();
}

/// A pen on Wayland has a device of its own. GDK is told its cursor again each time it comes
/// near, and afterwards the window's own cursor holds, whichever that is.
fn the_cursor_under_a_pen_is_said_again(area: &gtk::DrawingArea) {
    let win = area.window().expect("realized");
    let display = win.display();
    let mouse = display
        .default_seat()
        .and_then(|s| s.pointer())
        .expect("a mouse");
    // On X11 the pen moves the mouse's device: its cursor stays as it is.
    assert!(!cursor::say_again(&win, &mouse));

    // A device of the backend's own type, with the properties GDK gives one.
    let mut properties = [
        ("name", "pen".to_value()),
        ("type", gdk::DeviceType::Master.to_value()),
        ("input-source", gdk::InputSource::Pen.to_value()),
        ("input-mode", gdk::InputMode::Screen.to_value()),
        ("has-cursor", true.to_value()),
        ("display", display.to_value()),
        ("device-manager", mouse.property_value("device-manager")),
    ];
    let pen = glib::Object::with_mut_values(ObjectExt::type_(&mouse), &mut properties)
        .downcast::<gdk::Device>()
        .expect("a device");
    let hidden = gdk::Cursor::for_display(&display, gdk::CursorType::BlankCursor);
    win.set_cursor(hidden.as_ref());
    assert!(cursor::say_again(&win, &pen));
    assert_eq!(win.device_cursor(&pen), None);
    assert_eq!(win.cursor(), hidden);
}

/// Fingers that scrolled lift: GTK says so with a scroll event that goes nowhere.
fn fingers_that_lift_from_the_touchpad_are_told(area: &gtk::DrawingArea) {
    let told = Rc::new(std::cell::Cell::new(0));
    let count = Rc::clone(&told);
    pinch::on_scroll_end(area.upcast_ref(), move || count.set(count.get() + 1));
    assert!(!emit(area, &scroll(false)));
    assert_eq!(told.get(), 0);
    assert!(!emit(area, &scroll(true)), "WebKitGTK hears of it too");
    assert_eq!(told.get(), 1);
    let msg = map::scroll_end(1234.5);
    assert_eq!(header(&msg), [1.0, 7.0, 0.0, 0.0, 0.0, 1234.5, 1234.5, 0.0]);
}

#[expect(unsafe_code, reason = "gdk-rs cannot fill a scroll event")]
fn scroll(stop: bool) -> gdk::Event {
    use glib::translate::ToGlibPtrMut;
    let mut ev = event(gdk::EventType::Scroll, None);
    // SAFETY: a new event of our own of type `GDK_SCROLL`.
    unsafe {
        let raw: *mut gdk::ffi::GdkEvent = ev.to_glib_none_mut().0;
        (*raw).scroll.direction = gdk::ffi::GDK_SCROLL_SMOOTH;
        (*raw).scroll.delta_y = if stop { 0.0 } else { 1.0 };
        (*raw).scroll.is_stop = u32::from(stop);
    }
    ev
}

/// Runs `script` in the page and returns what it says.
fn ask(view: &webkit2gtk::WebView, script: &str) -> String {
    use webkit2gtk::WebViewExt;
    let answer = Rc::new(RefCell::new(None));
    let to = Rc::clone(&answer);
    view.evaluate_javascript(
        script,
        None,
        None,
        None::<&gtk::gio::Cancellable>,
        move |r| {
            *to.borrow_mut() = Some(r.map_or_else(|e| e.to_string(), |v| v.to_string()));
        },
    );
    wait_until(|| answer.borrow().is_some());
    answer.take().unwrap()
}

fn wait_until(done: impl Fn() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done() {
        assert!(
            std::time::Instant::now() < end,
            "the web view does not answer"
        );
        pump();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// A touchpad pinch at (300, 200) that spreads to `scale` and drifts by (dx, dy), as GTK hands
/// it to the view.
#[expect(unsafe_code, reason = "gdk-rs cannot fill a touchpad event")]
fn pinch_to(view: &webkit2gtk::WebView, scale: f64, drift: (f64, f64)) {
    use glib::translate::ToGlibPtrMut;
    use gtk::gdk::ffi as sys;
    const STEPS: i32 = 10;
    let win = view.window().expect("realized");
    for i in 0..=STEPS {
        let at = f64::from(i) / f64::from(STEPS - 1);
        let mut ev = on_window(gdk::Event::new(gdk::EventType::TouchpadPinch), &win);
        let pointer = ev.device();
        ev.set_source_device(pointer.as_ref());
        // SAFETY: a new event of our own of type `GDK_TOUCHPAD_PINCH`.
        unsafe {
            let raw: *mut sys::GdkEvent = ev.to_glib_none_mut().0;
            let p = &mut (*raw).touchpad_pinch;
            p.phase = match i {
                0 => sys::GDK_TOUCHPAD_GESTURE_PHASE_BEGIN,
                STEPS => sys::GDK_TOUCHPAD_GESTURE_PHASE_END,
                _ => sys::GDK_TOUCHPAD_GESTURE_PHASE_UPDATE,
            } as i8;
            p.n_fingers = 2;
            p.x = 300.0;
            p.y = 200.0;
            // GDK says 1 at the start and, on Wayland, at the end of every pinch.
            p.scale = 1.0;
            if i > 0 && i < STEPS {
                p.scale = 1.0 + (scale - 1.0) * at;
                p.dx = drift.0 / f64::from(STEPS - 1);
                p.dy = drift.1 / f64::from(STEPS - 1);
            }
        }
        gtk::main_do_event(&mut ev);
        pump();
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

/// WebKitGTK magnifies the whole page on a pinch and keeps it so: the toolbar left the window
/// and nothing brought it back. The page has to stay at its size and to hear of the pinch as
/// a browser tells it, Ctrl and the wheel, with the drift as plain scrolling.
fn a_pinch_on_the_touchpad_leaves_the_page_at_its_size() {
    use webkit2gtk::WebViewExt;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(800, 600);
    let view = webkit2gtk::WebView::new();
    assert!(
        pinch::keep_page_size(view.upcast_ref()),
        "WebKitGTK keeps its gesture under another name"
    );
    window.add(&view);
    window.show_all();
    view.load_html(
        "<!doctype html><body style='margin:0;height:3000px'><script>\
         var zoom=1,x=0,y=0,at='';addEventListener('wheel',e=>{e.preventDefault();\
         if(e.ctrlKey)zoom*=Math.exp(-e.deltaY*0.0025);else{x+=e.deltaX;y+=e.deltaY}\
         at=e.clientX+','+e.clientY},{passive:false});</script>",
        None,
    );
    wait_until(|| !view.is_loading() && view.estimated_load_progress() >= 1.0);
    assert_eq!(ask(&view, "typeof zoom"), "number");

    pinch_to(&view, 1.5, (30.0, -20.0));
    wait_until(|| ask(&view, "String(zoom > 1.49 && x < -29)") == "true");
    let told = ask(
        &view,
        "[visualViewport.scale, scrollX, scrollY, zoom.toFixed(2), Math.round(x), \
         Math.round(y), at].join(' ')",
    );
    assert_eq!(told, "1 0 0 1.50 -30 20 300,200");

    // A second pinch counts from 1 again, and closing makes the paper smaller.
    pinch_to(&view, 0.5, (0.0, 0.0));
    wait_until(|| ask(&view, "String(zoom < 0.76)") == "true");
    let told = ask(&view, "visualViewport.scale + ' ' + zoom.toFixed(2)");
    assert_eq!(told, "1 0.75");
    window.close();
    pump();
}
