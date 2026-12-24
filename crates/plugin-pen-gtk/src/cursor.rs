//! The mouse cursor under a pen that comes back. Wayland asks a client to set a tablet tool's
//! cursor each time the tool comes near. GDK 3 forgets the tool's cursor when it leaves
//! (`tablet_tool_handle_proximity_out`) and sets one again only when the window under it or that
//! window's cursor changes. Until then the compositor shows whatever it shows by itself. On niri
//! that is the arrow once a hand has touched the screen, because a touch takes the mouse off its
//! window: the palm came down, the pen came near, and the cursor that the page had hidden stood
//! under its tip for a moment (the owner's second test on R1, 24 December 2026).

#![expect(
    unsafe_code,
    reason = "gdk-rs cannot take a device's cursor away again"
)]

use gtk::gdk;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;

/// Makes GDK say which cursor `device` has over `window`, even if it finds nothing changed. The pen has
/// a device of its own only on Wayland; elsewhere it moves the mouse's, and nothing is done.
/// Returns whether it was said.
pub(crate) fn say_again(window: &gdk::Window, device: &gdk::Device) -> bool {
    if device.device_type() != gdk::DeviceType::Master
        || device.seat().and_then(|s| s.pointer()).as_ref() == Some(device)
    {
        return false;
    }
    // A new cursor is another one than any before. It is empty, so nobody sees it in between.
    let Ok(empty) = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 1, 1) else {
        return false;
    };
    let cursor = gdk::Cursor::from_surface(&window.display(), &empty, 0.0, 0.0);
    window.set_device_cursor(device, &cursor);
    // SAFETY: both are live objects, and the function takes no cursor for "the window's own".
    unsafe {
        gdk::ffi::gdk_window_set_device_cursor(
            window.to_glib_none().0,
            device.to_glib_none().0,
            std::ptr::null_mut(),
        );
    }
    true
}
