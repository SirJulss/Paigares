//! # tauri-plugin-paigares-android
//!
//! What the Android WebView cannot do on its own (plan "Eingabe und Darstellung", architecture
//! §10; the Kotlin side follows with the spikes):
//!
//! 1. **S Pen button as eraser.** The button reaches the WebView as a plain left button, so the
//!    plugin rewrites the tool type to `TOOL_TYPE_ERASER` while `BUTTON_STYLUS_PRIMARY` is held,
//!    keeping every historical sample (`addBatch`).
//! 2. **Gesture exclusion.** `setSystemGestureExclusionRects` follows the pen as a ±100 dp band on
//!    each edge, so the back gesture never takes a stroke.
//! 3. **Renderer recovery.** wry's `RustWebViewClient` does not handle `onRenderProcessGone`; the
//!    plugin adds it through wry's class extension, returns true, and restarts on the same page
//!    and scroll position. The core keeps every acknowledged stroke (SP-RENDERER).
//! 4. **Share sheet and file picks.** `content://` URIs are read in Kotlin and streamed to the
//!    core in chunks.
//! 5. **Background uploads** of board photos through WorkManager, also with the screen off.
//! 6. **llama-server** started from `nativeLibraryDir` for on-device reading (SP-LLAMA-ANDROID).
//!
//! On other platforms the plugin does nothing.

use tauri::Runtime;
use tauri::plugin::{Builder, TauriPlugin};

/// The plugin's name, also the prefix of its permissions.
pub const NAME: &str = "paigares-android";

/// The plugin. Register it on Android; elsewhere it is an empty plugin.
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
