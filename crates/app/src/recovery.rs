//! The process that shows the page can end while the app goes on: a crash of the web engine, or
//! the system took its memory back. The window then stays, blank, and answers nothing. The page is
//! loaded again and opens where it was. What was saved is safe: the core and its library live in
//! the app's own process.
//!
//! Linux (WebKitGTK) and macOS say so. WebView2 on Windows does too, but Tauri does not pass it on.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tauri::{Manager, Runtime, Webview};

/// A page is loaded again at most [`MOST`] times within this time: a page that ends its process
/// each time it loads must not do so for ever.
pub const WITHIN: Duration = Duration::from_secs(60);
/// See [`WITHIN`].
pub const MOST: usize = 3;

/// When the page of each window was loaded again.
#[derive(Default)]
pub struct Reloads(Mutex<HashMap<String, Vec<Instant>>>);

impl Reloads {
    /// Whether the page of `window` may be loaded again now; counts it if so.
    pub fn allow(&self, window: &str, now: Instant) -> bool {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let times = all.entry(window.to_owned()).or_default();
        times.retain(|then| now.duration_since(*then) < WITHIN);
        let allowed = times.len() < MOST;
        if allowed {
            times.push(now);
        }
        allowed
    }
}

/// The page's process has ended: loads the page again, unless it keeps ending.
fn ended<R: Runtime>(webview: &Webview<R>, why: &str) {
    let again = webview
        .state::<Reloads>()
        .allow(webview.label(), Instant::now());
    let then = if again {
        "loading the page again"
    } else {
        "it keeps ending, so the page is not loaded again"
    };
    eprintln!("Paigares: the page's process has ended ({why}); {then}");
    if again {
        let _ = webview.reload();
    }
}

/// Watches the page's process of every window.
#[cfg(target_os = "linux")]
pub(crate) fn watch<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    use webkit2gtk::WebViewExt;
    let plugin = tauri::plugin::Builder::<R>::new("paigares-recovery")
        .on_webview_ready(|webview| {
            let page = webview.clone();
            let _ = webview.with_webview(move |platform| {
                platform
                    .inner()
                    .connect_web_process_terminated(move |_, why| {
                        ended(&page, &format!("{why:?}"));
                    });
            });
        })
        .build();
    builder.manage(Reloads::default()).plugin(plugin)
}

/// Watches the page's process of every window.
#[cfg(target_os = "macos")]
pub(crate) fn watch<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(Reloads::default())
        .on_web_content_process_terminate(|webview| ended(webview, "WebKit does not say why"))
}
