//! # tauri-plugin-paigares-pen
//!
//! WebKitGTK drops what a pen reports: the pen arrives as a mouse, without pressure or tilt, and
//! the eraser end draws like the tip. This plugin reads the pen next to the WebView instead
//! (plan "Eingabe und Darstellung", architecture §10; spike SP-PEN-LINUX decides the details):
//!
//! - connect GTK `motion`, `button` and `proximity` handlers on the `webkit2gtk::WebView` (through
//!   `with_webview`) and let the events propagate;
//! - switch off GDK event compression so no sample is merged;
//! - read `GDK_AXIS_PRESSURE`, `XTILT`/`YTILT` and the device source (pen or eraser);
//! - send batches at least every 8 ms through a Tauri `Channel`, stamped with the GDK time and
//!   `CLOCK_MONOTONIC`; JavaScript maps them to `performance.now()` by a ping offset;
//! - while the helper reports the pen, the UI ignores DOM mouse events and suppresses
//!   `contextmenu` and `auxclick`, so the side button never opens a menu;
//! - without a contact size for touch, palm rejection works from proximity events only.
//!
//! Touch still comes through the DOM. The WebView zoom stays at 1 (the canvas zooms), so GTK
//! logical pixels equal CSS pixels. On other platforms the plugin does nothing.

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

/// The plugin's name, also the prefix of its permissions.
pub const NAME: &str = "paigares-pen";

/// The plugin. Register it on Linux; elsewhere it is an empty plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new(NAME).build()
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_matches_the_crate() {
        assert_eq!(
            format!("tauri-plugin-{}", super::NAME),
            env!("CARGO_PKG_NAME")
        );
    }
}
