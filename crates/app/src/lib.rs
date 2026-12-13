//! # paigares-app
//!
//! The Tauri 2 shell around the core and the Svelte UI, for Linux, Windows, macOS and Android.
//! It stays under 1,000 lines and holds no business logic (plan "Architektur"):
//!
//! - `call` and `subscribe`: the only two app commands; every feature is a command or query of
//!   the core, reached through the UI's typed `TauriBackend`;
//! - `pg://`: a GET-only scheme for blobs and thumbnails, served to this app's own WebView only;
//! - plugin wiring: dialog, fs (only files the person picked in a dialog), clipboard-manager
//!   (write text), single-instance (desktop), deep-link (fills the pairing screen, never connects
//!   on its own) and opener (https only), plus our pen helper on Linux and the Android plugin.
//!   No shell plugin, no localhost plugin, no HTTP server: other local programs cannot reach the
//!   notes (0.3 trusted any loopback client).
//!
//! The CSP in `tauri.conf.json` is the plan's. `dangerousDisableAssetCspModification` is set for
//! `style-src` only: Tauri would otherwise add hashes to `style-src`, and a hash makes browsers
//! ignore `'unsafe-inline'`, which KaTeX needs for its style attributes. `script-src` keeps
//! Tauri's nonces.
//!
//! The releases 0.4 to 0.9 and every pre-release run as `io.github.sirjulss.paigares.dev`
//! ("Paigares Next"), so Paigares 0.3 stays installed next to them as the fallback; 1.0 takes over
//! `io.github.sirjulss.paigares`.

use paigares_core::Core;
use paigares_model::{ApiError, CoreRole, ErrorCode};
use tauri::http::{Method, Request, Response, StatusCode, header};

/// Runs a core command or query by name.
#[tauri::command]
async fn call(
    core: tauri::State<'_, Core>,
    name: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, ApiError> {
    core.call(&name, &args)
}

/// Subscribes to core events on a channel. Arrives with the core's event bus in M1.
#[tauri::command]
async fn subscribe(
    topics: Vec<String>,
    events: tauri::ipc::Channel<serde_json::Value>,
) -> Result<(), ApiError> {
    let _ = (topics, events);
    Err(ApiError::new(ErrorCode::NotImplemented))
}

/// Answers `pg://` requests: GET only; blobs and thumbnails come with the store.
fn pg_respond(request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let (status, allow) = if request.method() == Method::GET {
        (StatusCode::NOT_FOUND, None)
    } else {
        (StatusCode::METHOD_NOT_ALLOWED, Some("GET"))
    };
    let mut response = Response::builder()
        .status(status)
        .header(header::CACHE_CONTROL, "no-store");
    if let Some(allow) = allow {
        response = response.header(header::ALLOW, allow);
    }
    response.body(Vec::new()).unwrap_or_default()
}

/// Starts the app.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    // Single-instance must be the first plugin: a second start focuses the running window and
    // hands over its deep link.
    #[cfg(desktop)]
    {
        use tauri::Manager;
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }));
    }
    builder = builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "linux")]
    {
        builder = builder.plugin(tauri_plugin_paigares_pen::init());
    }
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(tauri_plugin_paigares_android::init());
    }
    let result = builder
        .manage(Core::new(CoreRole::Device))
        .register_uri_scheme_protocol("pg", |_ctx, request| pg_respond(&request))
        .invoke_handler(tauri::generate_handler![call, subscribe])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Paigares could not start: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pg_scheme_is_get_only() {
        let get = Request::get("pg://localhost/blob/x")
            .body(Vec::new())
            .unwrap();
        assert_eq!(pg_respond(&get).status(), StatusCode::NOT_FOUND);
        let post = Request::post("pg://localhost/blob/x")
            .body(Vec::new())
            .unwrap();
        let response = pg_respond(&post);
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[header::ALLOW], "GET");
    }
}
