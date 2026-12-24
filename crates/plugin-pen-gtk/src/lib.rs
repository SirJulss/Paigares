//! # tauri-plugin-paigares-pen
//!
//! WebKitGTK drops what a pen reports: WebKitGTK 2.52 never reads a GDK axis or device tool, so
//! the pen arrives as a mouse, without pressure or tilt, and the eraser end draws like the tip.
//! This plugin reads the pen next to the WebView instead (plan "Eingabe und Darstellung",
//! architecture §10, ADR-0002; spike SP-PEN-LINUX, `docs/spikes/sp-pen-linux.md`):
//!
//! - one GTK `event` handler on the `webkit2gtk::WebView` (through `with_webview`) that lets
//!   every event propagate except the pen's barrel buttons, and one on its toplevel for the
//!   pen's proximity, which GTK delivers only there;
//! - GDK motion compression off on the whole window chain, so no sample is merged;
//! - pressure, tilt, the eraser end, barrel buttons and proximity from the raw `GdkEvent`;
//! - batches over a Tauri `Channel`: phase changes at once, motion after the current burst of
//!   input and at the latest every 8 ms or 48 samples ([`map`] documents the wire format);
//! - event times mapped onto the monotonic clock; JavaScript maps that clock onto
//!   `performance.now()` with the `now` command (ping offset).
//!
//! Two things that WebKitGTK keeps from the page come along: a pinch on the touchpad, and the
//! moment in which fingers that scrolled on it lift.
//!
//! The receiver is `packages/ink/src/input/linux-helper.ts`. Touch still comes through the DOM.
//! On other platforms the commands answer but no handler is attached.
//!
//! `PAIGARES_PEN_GTK=0` in the environment switches the helper off for support cases.

pub mod map;

#[cfg(target_os = "linux")]
mod cursor;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod pinch;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime, State, Webview};

/// The plugin's name, also the prefix of its permissions.
pub const NAME: &str = "paigares-pen";

/// Milliseconds on the helper's monotonic clock (`CLOCK_MONOTONIC` through [`Instant`], counted
/// from the first call). Event times and the `now` command use it.
pub fn mono_ms() -> f64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// What the helper knows about the system; the answer of the `status` command.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// `wayland`, `x11` or `other` (also on other platforms).
    pub backend: &'static str,
    /// The seat has a tablet stylus (GDK seat capability).
    pub tablet_seat: bool,
    /// The helper forwards pen events.
    pub enabled: bool,
    /// `PAIGARES_PEN_GTK=0` switched it off; `set_enabled` cannot turn it on.
    pub forced_off: bool,
}

/// Hears when the pen touches the page (`true`) and when it lifts (`false`), on the GTK main
/// thread, before the samples go to the WebView. It must return at once: set a flag, nothing
/// more. The app uses it to keep background work off the machine while the pen is down.
pub type Contact = Arc<dyn Fn(bool) + Send + Sync>;

/// State shared by the commands and the GTK handlers.
struct Shared {
    enabled: Arc<AtomicBool>,
    forced_off: bool,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    contact: Option<Contact>,
    channels: Mutex<HashMap<String, Channel<InvokeResponseBody>>>,
    backend: Mutex<&'static str>,
    tablet_seat: AtomicBool,
}

impl Shared {
    fn new(contact: Option<Contact>) -> Shared {
        let forced_off = std::env::var("PAIGARES_PEN_GTK").is_ok_and(|v| v.trim() == "0");
        Shared {
            enabled: Arc::new(AtomicBool::new(!forced_off)),
            forced_off,
            contact,
            channels: Mutex::new(HashMap::new()),
            backend: Mutex::new("other"),
            tablet_seat: AtomicBool::new(false),
        }
    }

    fn channel(&self, label: &str) -> Option<Channel<InvokeResponseBody>> {
        self.channels
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(label)
            .cloned()
    }

    fn status(&self) -> Status {
        Status {
            backend: *self
                .backend
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            tablet_seat: self.tablet_seat.load(Ordering::Relaxed),
            enabled: self.enabled.load(Ordering::Relaxed),
            forced_off: self.forced_off,
        }
    }
}

/// Starts sending this WebView's pen batches to `channel`; replaces an earlier channel (reload).
#[tauri::command]
fn subscribe<R: Runtime>(
    webview: Webview<R>,
    state: State<'_, Shared>,
    channel: Channel<InvokeResponseBody>,
) {
    state
        .channels
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(webview.label().to_owned(), channel);
    // The helper announces a pen once. A subscriber that comes while the pen is in range (it
    // opened the lecture) hears of it now, or it would take the pen's emulated mouse for a
    // real one between contacts.
    #[cfg(target_os = "linux")]
    {
        let label = webview.label().to_owned();
        let _ = webview.run_on_main_thread(move || linux::announce(&label));
    }
}

/// Stops sending this WebView's pen batches.
#[tauri::command]
fn unsubscribe<R: Runtime>(webview: Webview<R>, state: State<'_, Shared>) {
    state
        .channels
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(webview.label());
}

/// The backend, whether a tablet is there, and whether the helper is on.
#[tauri::command]
fn status(state: State<'_, Shared>) -> Status {
    state.status()
}

/// The helper's monotonic clock in ms, for the ping offset in JavaScript.
#[tauri::command]
fn now() -> f64 {
    mono_ms()
}

/// The setting "Linux-Stifthelfer": `Automatisch` is on, `Aus` is off. Off forwards nothing and
/// lets the barrel buttons through to WebKit again.
#[tauri::command]
fn set_enabled(state: State<'_, Shared>, enabled: bool) -> Status {
    state
        .enabled
        .store(enabled && !state.forced_off, Ordering::Relaxed);
    state.status()
}

/// The plugin. Register it on Linux; elsewhere it attaches nothing and `status` reports
/// `other`.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    init_with_contact(None)
}

/// The plugin, with a hook that hears the pen's contact ([`Contact`]).
pub fn init_with_contact<R: Runtime>(contact: Option<Contact>) -> TauriPlugin<R> {
    Builder::new(NAME)
        .invoke_handler(tauri::generate_handler![
            subscribe,
            unsubscribe,
            status,
            now,
            set_enabled
        ])
        .setup(move |app, _api| {
            app.manage(Shared::new(contact));
            Ok(())
        })
        .on_webview_ready(on_webview_ready)
        .build()
}

#[cfg(target_os = "linux")]
fn on_webview_ready<R: Runtime>(webview: Webview<R>) {
    use std::rc::Rc;
    let label = webview.label().to_owned();
    let app = webview.app_handle().clone();
    let _ = webview.with_webview(move |platform| {
        let wv = platform.inner();
        let Some(shared) = app.try_state::<Shared>() else {
            return;
        };
        *shared
            .backend
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = linux::backend().as_str();
        shared
            .tablet_seat
            .store(linux::tablet_seat(), Ordering::Relaxed);
        let lifted = {
            let (app, label) = (app.clone(), label.clone());
            move || {
                if let Some(ch) = app
                    .try_state::<Shared>()
                    .and_then(|shared| shared.channel(&label))
                {
                    let _ = ch.send(InvokeResponseBody::Json(map::scroll_end(mono_ms())));
                }
            }
        };
        pinch::on_scroll_end(gtk::prelude::Cast::upcast_ref(&wv), lifted);
        let app = app.clone();
        let of = label.clone();
        let send: linux::Sender = Rc::new(move |msgs: Vec<String>| {
            let Some(shared) = app.try_state::<Shared>() else {
                return;
            };
            // A tablet seen once in use counts, whatever the seat said at startup.
            shared.tablet_seat.store(true, Ordering::Relaxed);
            if let Some(ch) = shared.channel(&label) {
                for m in msgs {
                    // A closed WebView drops the message; nothing to recover.
                    let _ = ch.send(InvokeResponseBody::Json(m));
                }
            }
        });
        if !pinch::keep_page_size(gtk::prelude::Cast::upcast_ref(&wv)) {
            eprintln!(
                "paigares: WebKitGTK zooms the page by itself; two fingers may enlarge the window"
            );
        }
        let helper = linux::attach(
            gtk::prelude::Cast::upcast_ref(&wv),
            Arc::clone(&shared.enabled),
            send,
            shared.contact.clone(),
        );
        linux::register(&of, &helper);
    });
}

#[cfg(not(target_os = "linux"))]
fn on_webview_ready<R: Runtime>(_webview: Webview<R>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_matches_the_crate() {
        assert_eq!(format!("tauri-plugin-{NAME}"), env!("CARGO_PKG_NAME"));
    }

    #[test]
    fn mono_clock_is_monotonic() {
        let a = mono_ms();
        let b = mono_ms();
        assert!(b >= a);
    }

    #[test]
    fn status_serializes_in_camel_case() {
        let s = Shared::new(None).status();
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"tabletSeat\":false"));
        assert!(json.contains("\"forcedOff\""));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod xvfb;
