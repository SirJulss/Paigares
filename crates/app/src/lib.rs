//! # paigares-app
//!
//! The Tauri 2 shell around the core and the Svelte UI, for Linux, Windows, macOS and Android.
//! It stays under 1,000 lines and holds no business logic (plan "Architektur"):
//!
//! - `call`, `call_bin`, `subscribe` and `unsubscribe`: the app's only commands
//!   (`docs/api/test1.md`, "Transport"). Every feature is a command or query of the core,
//!   reached through the UI's typed `TauriBackend`. `call` carries JSON; `call_bin` takes a call
//!   frame as the raw request body and answers JSON or the raw bytes of an ink batch;
//!   `subscribe` delivers core events over a channel;
//! - the core on its own thread ([`CoreHandle`]): a command queues its call and awaits the
//!   answer, so neither the main thread nor the WebView ever waits for the disk;
//! - the data in the platform's data directory under the app id (`library.sqlite`), or in the
//!   directory [`DATA_DIR_ENV`] names (tests, support). A build that loads its UI from the dev
//!   server never opens that library: it keeps its own next to it ([`library_dir`]);
//! - a window's sessions and subscriptions end when the window closes or reloads;
//! - a window asks its page before it closes, which keeps it while strokes are not saved
//!   ([`closing`]);
//! - a page whose process has ended (a crash of the web engine) is loaded again ([`recovery`]);
//! - a file dropped on a window goes to the core as a grant ([`CoreHandle::grant_file`]); the
//!   page gets a token, never reads a path;
//! - the window shows the app's own pages only: every other navigation is refused
//!   ([`own_page`]), because the CSP does not cover `location.href`;
//! - `pg://`: a GET-only scheme for blobs and thumbnails, served to this app's own WebView only;
//! - plugin wiring: dialog, fs, clipboard-manager, single-instance (desktop), deep-link and
//!   opener, plus our pen helper on Linux and the Android plugin. The plugins are registered,
//!   but a capability grants a plugin command only once a feature of the UI calls it
//!   (`capabilities/`, `tests/capabilities.rs`); for Test 1 none of them is granted.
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

#[cfg(desktop)]
pub mod closing;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod recovery;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod samples;

use std::path::PathBuf;

use paigares_core::{Core, CoreHandle, Reply, Request as CoreRequest};
use paigares_model::ops::{Event, Topic};
use paigares_model::wire::FRAME_MAX;
use paigares_model::{ApiError, CoreRole, ErrorCode};
use tauri::http::{Method, Request, Response, StatusCode, header};
use tauri::ipc::{Channel, InvokeBody};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Runtime, State, Webview, WindowEvent};

/// Names another data directory than the platform's (`PAIGARES_DATA_DIR=/path paigares-next`):
/// the real-app tests give every run its own, and support can look at a copy of a library.
pub const DATA_DIR_ENV: &str = "PAIGARES_DATA_DIR";

/// In a debug build only: the file "Datei wählen" answers with, instead of opening the system
/// file dialog (`PAIGARES_TEST_PDF=/path/slides.pdf`). The real-app tests import a PDF with it
/// (`e2e/app`); the file is opened and checked by the core as any chosen file. A release build
/// never reads it.
pub const PICK_PDF_ENV: &str = "PAIGARES_TEST_PDF";

/// WebKitGTK's switch to paint with Skia on the CPU while the GPU still composites: any value but
/// `0` turns it on (`WebProcessGLib.cpp`, WebKitGTK 2.54). On R1 (Intel Iris Xe with i915 and
/// Mesa 26.3, WebKitGTK 2.54.4, niri) painting on the GPU drew the editor's page in shifted and
/// doubled pieces as soon as a canvas changed: when a lecture was opened, scrolled or written in
/// (14 December 2026). The DMA-BUF atlas, linear tile textures, a linear buffer format, buffers
/// without GBM, shared-memory transport and Mesa without render compression did not help;
/// without the DMA-BUF renderer the page was right but slow. Painting on the CPU draws it right
/// and keeps writing smooth.
pub const WEBKIT_CPU_PAINTING_ENV: &str = "WEBKIT_SKIA_ENABLE_CPU_RENDERING";

/// The variables the app sets for WebKitGTK before it starts.
///
/// - [`WEBKIT_CPU_PAINTING_ENV`], only when the environment does not set it already, so
///   `WEBKIT_SKIA_ENABLE_CPU_RENDERING=0` still paints on the GPU.
/// - With [`DATA_DIR_ENV`] set: `XDG_DATA_HOME` and `XDG_CACHE_HOME` inside that directory, so
///   WebKit keeps its own storage (local storage with the chosen language, caches) next to the
///   library instead of in the platform's data directory of the installed app. Without this a
///   test run on the owner's computer wrote into the real app's WebKit storage (14 December
///   2026). A relative directory is made absolute against the working directory.
pub fn webkit_env_defaults(
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Vec<(&'static str, std::ffi::OsString)> {
    let mut set = Vec::new();
    if get(WEBKIT_CPU_PAINTING_ENV).is_none() {
        set.push((WEBKIT_CPU_PAINTING_ENV, "1".into()));
    }
    if let Some(dir) = data_dir_override(get(DATA_DIR_ENV)) {
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        set.push(("XDG_DATA_HOME", dir.join("webkit-data").into_os_string()));
        set.push(("XDG_CACHE_HOME", dir.join("webkit-cache").into_os_string()));
    }
    set
}

/// Applies [`webkit_env_defaults`] to the process environment, for the WebKit processes the app
/// starts later.
///
/// # Safety
///
/// Call it first in `main`, before Tauri, GTK, WebKit or any other thread starts: it changes the
/// process environment, which no other thread may read or write at the same time.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub unsafe fn prepare_webkit_env() {
    for (name, value) in webkit_env_defaults(|name| std::env::var_os(name)) {
        // SAFETY: the caller guarantees that no other thread exists yet (see "Safety" above).
        unsafe { std::env::set_var(name, value) };
    }
}

/// The answer when the core's thread is gone: the app is shutting down.
fn unavailable() -> ApiError {
    ApiError::new(ErrorCode::Unavailable)
}

/// Runs a core command or query that carries no bytes.
#[tauri::command]
async fn call<R: Runtime>(
    webview: Webview<R>,
    core: State<'_, CoreHandle>,
    name: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, ApiError> {
    let request = CoreRequest {
        owner: Some(webview.label().to_owned()),
        name,
        args,
        payload: Vec::new(),
    };
    match core
        .call(request)
        .await
        .unwrap_or_else(|| Err(unavailable()))?
    {
        Reply::Json(value) => Ok(value),
        // An ink batch has no JSON form; `OPS[name].bytesOut` sends those through `call_bin`.
        Reply::Bytes(_) => Err(ApiError::new(ErrorCode::BadRequest)
            .with_key("error.bad_arguments")
            .with_param("reason", "this operation answers bytes: use call_bin")),
    }
}

/// Runs a core operation that carries bytes. The raw request body is a call frame; the answer
/// is JSON, or the raw bytes of an ink batch.
#[tauri::command]
async fn call_bin<R: Runtime>(
    webview: Webview<R>,
    core: State<'_, CoreHandle>,
    request: tauri::ipc::Request<'_>,
) -> Result<tauri::ipc::Response, ApiError> {
    let malformed = || {
        ApiError::new(ErrorCode::BadRequest)
            .with_key("error.frame_invalid")
            .with_param("reason", "magic")
            .with_param("offset", 0usize)
    };
    let owner = Some(webview.label().to_owned());
    let call = match request.body() {
        // Decoded straight from the body: a frame above `FRAME_MAX` is refused before a byte
        // of it is copied.
        InvokeBody::Raw(bytes) => CoreRequest::from_frame(owner, bytes)?,
        // Where the WebView cannot send a request body (the custom protocol is blocked, or
        // WebKitGTK is older than 2.40), Tauri falls back to postMessage and the bytes arrive
        // as a JSON array of numbers.
        InvokeBody::Json(serde_json::Value::Array(items)) => {
            if items.len() > FRAME_MAX {
                return Err(ApiError::new(ErrorCode::PayloadTooLarge)
                    .with_key("error.frame_invalid")
                    .with_param("reason", "too_large")
                    .with_param("offset", 0usize));
            }
            let frame = items
                .iter()
                .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(malformed)?;
            CoreRequest::from_frame(owner, &frame)?
        }
        InvokeBody::Json(_) => return Err(malformed()),
    };
    match core
        .call(call)
        .await
        .unwrap_or_else(|| Err(unavailable()))?
    {
        Reply::Json(value) => Ok(tauri::ipc::Response::new(value.to_string())),
        Reply::Bytes(bytes) => Ok(tauri::ipc::Response::new(bytes)),
    }
}

/// Subscribes the window to core events of `topics`; answers the subscription id.
#[tauri::command]
async fn subscribe<R: Runtime>(
    webview: Webview<R>,
    core: State<'_, CoreHandle>,
    topics: Vec<Topic>,
    events: Channel<Event>,
) -> Result<u32, ApiError> {
    let owner = Some(webview.label().to_owned());
    // Called on the core's thread after a save: hand the event to the channel and return.
    let sink = Box::new(move |event: &Event| {
        let _ = events.send(event.clone());
    });
    core.subscribe(topics, owner, sink)
        .await
        .ok_or_else(unavailable)?
}

/// Ends a subscription; unknown ids are ignored.
#[tauri::command]
async fn unsubscribe(core: State<'_, CoreHandle>, id: u32) -> Result<(), ApiError> {
    core.unsubscribe(id);
    Ok(())
}

/// The directory [`DATA_DIR_ENV`] names; an empty value counts as unset.
fn data_dir_override(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Where the library lives when [`DATA_DIR_ENV`] names nothing: the platform's data directory
/// of the app, except in a dev build. A build without Tauri's `custom-protocol` feature (a
/// plain `cargo build -p paigares-app`, `tauri dev`) loads its UI from the dev server's address
/// and gives whatever answers there the app's IPC. Such a build has the same app id, so it
/// would open the real notes; it gets a directory of its own next to them instead.
fn library_dir(platform: PathBuf, dev_build: bool) -> PathBuf {
    if !dev_build {
        return platform;
    }
    let mut name = platform.file_name().unwrap_or_default().to_owned();
    name.push("-dev-build");
    platform.with_file_name(name)
}

/// Said instead of tao's panic when GTK finds no display, as over SSH.
#[cfg(target_os = "linux")]
pub const NO_SCREEN: &str = "Paigares found no screen for its window. Start it in the session on \
                             the computer itself, not over SSH.";

/// The app's configuration and its built-in UI, compiled in once.
fn context() -> tauri::Context {
    tauri::generate_context!()
}

/// Opens the core on `data_dir` (tests, [`DATA_DIR_ENV`]) or the platform's data directory and
/// hands it to the app, on its own thread. Opening recovers after a crash. If it fails (the disk
/// is gone, another process holds the database), the app does not start rather than show an
/// empty library.
fn start_core<R: Runtime>(
    app: &tauri::AppHandle<R>,
    data_dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = match data_dir {
        Some(dir) => dir,
        None => library_dir(app.path().app_data_dir()?, cfg!(dev)),
    };
    let core = Core::open(CoreRole::Device, &dir)?;
    core.set_save_dialog(std::sync::Arc::new(SaveFile(app.clone())));
    core.set_open_dialog(std::sync::Arc::new(OpenPdf(app.clone())));
    if let Ok(resources) = app.path().resource_dir() {
        core.set_resource_dir(resources);
    }
    app.manage(core.spawn());
    Ok(())
}

/// The system save dialog of an export (ADR-0017: the core grants the chosen file, the page
/// never names a path). The core calls it off the main thread, so it may block.
struct SaveFile<R: Runtime>(tauri::AppHandle<R>);

impl<R: Runtime> paigares_core::SaveDialog for SaveFile<R> {
    fn choose(&self, name: &str) -> Option<PathBuf> {
        use tauri_plugin_dialog::DialogExt;
        let mut dialog = self.0.dialog().file().set_file_name(name);
        if let Ok(dir) = self.0.path().download_dir() {
            dialog = dialog.set_directory(dir);
        }
        dialog.blocking_save_file()?.into_path().ok()
    }
}

/// The system file dialog of "Datei wählen" (`pdf.choose`, ADR-0049): one PDF, over the window
/// that asked. The core opens the chosen file and gives the page a token, never the path
/// (ADR-0017). It calls this off its queue and off the main thread, so it may block.
struct OpenPdf<R: Runtime>(tauri::AppHandle<R>);

impl<R: Runtime> paigares_core::OpenDialog for OpenPdf<R> {
    fn choose_pdf(&self, window: &str) -> Option<PathBuf> {
        use tauri_plugin_dialog::DialogExt;
        // The real-app tests cannot press a button of the system dialog.
        if cfg!(debug_assertions)
            && let Some(path) = std::env::var_os(PICK_PDF_ENV)
        {
            return Some(PathBuf::from(path));
        }
        let dialog = self.0.dialog().file().add_filter("PDF", &["pdf", "PDF"]);
        // Over the window that asked; a phone's picker has no parent window.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let dialog = match self.0.get_webview_window(window) {
            Some(parent) => dialog.set_parent(&parent),
            None => dialog,
        };
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let _ = window;
        dialog.blocking_pick_file()?.into_path().ok()
    }
}

/// Whether the window may go to `url`: the app's own pages only. Those are `tauri://localhost`
/// (Linux, macOS, iOS), `http(s)://tauri.localhost` (Windows, Android), the empty page a
/// WebView starts from, and in a dev build the dev server (`dev_url`). Everything else is
/// refused: the CSP confines what a page fetches, not where the window navigates, and a page
/// from elsewhere would sit in the app's window with no way back.
fn own_page(url: &tauri::Url, dev_url: Option<&tauri::Url>) -> bool {
    let host = url.host_str().unwrap_or_default();
    match url.scheme() {
        "tauri" => host == "localhost",
        "http" | "https" if host == "tauri.localhost" => true,
        "about" => url.path() == "blank",
        _ => dev_url.is_some_and(|dev| {
            (url.scheme(), url.host_str(), url.port_or_known_default())
                == (dev.scheme(), dev.host_str(), dev.port_or_known_default())
        }),
    }
}

/// The navigation rule of [`own_page`] as a plugin, the one place Tauri asks before a window
/// created from `tauri.conf.json` navigates.
fn navigation<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("paigares-navigation")
        .on_navigation(|webview, url| {
            let dev_url = webview.config().build.dev_url.as_ref();
            own_page(url, dev_url.filter(|_| cfg!(dev)))
        })
        .build()
}

/// Adds the app's commands and the clean-up of closed and reloaded windows to a builder.
fn with_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    #[cfg(desktop)]
    let builder = builder.manage(closing::Closing::default());
    builder
        .plugin(navigation())
        // A reload starts the page afresh: what the old page opened must not linger.
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(core) = webview.try_state::<CoreHandle>()
            {
                core.release(webview.label());
            }
        })
        .on_window_event(|window, event| {
            let Some(core) = window.try_state::<CoreHandle>() else {
                return;
            };
            match event {
                #[cfg(desktop)]
                WindowEvent::CloseRequested { api, .. } => closing::requested(window, api),
                WindowEvent::Destroyed => core.release(window.label()),
                // Files reach the core only from here, never as a path from the page
                // (ADR-0017): the core grants a dropped file and gives the page a token. While
                // files are dragged over the window, the page shows its drop hint.
                WindowEvent::DragDrop(tauri::DragDropEvent::Enter { .. }) => {
                    core.file_hover(window.label(), true);
                }
                WindowEvent::DragDrop(tauri::DragDropEvent::Leave) => {
                    core.file_hover(window.label(), false);
                }
                WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) => {
                    core.drop_files(paths, window.label());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            call,
            call_bin,
            subscribe,
            unsubscribe
        ])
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
    // The pen helper tells the core when the pen touches the page and when it lifts: the
    // reader starts nothing and leaves the core alone meanwhile. The core comes in `setup`.
    let pen: std::sync::Arc<std::sync::OnceLock<CoreHandle>> = std::sync::Arc::default();
    #[cfg(target_os = "linux")]
    {
        let core = pen.clone();
        builder = builder.plugin(tauri_plugin_paigares_pen::init_with_contact(Some(
            std::sync::Arc::new(move |down| {
                if let Some(core) = core.get() {
                    core.pen(down);
                }
            }),
        )));
    }
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(tauri_plugin_paigares_android::init());
    }
    // Here and not in `with_commands`: macOS makes menus on the main thread only, and the tests
    // build their app on threads of their own.
    #[cfg(target_os = "macos")]
    {
        builder = closing::quit_asks(builder);
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        builder = recovery::watch(builder);
    }
    let result = with_commands(builder)
        .setup(move |app| {
            start_core(
                app.handle(),
                data_dir_override(std::env::var_os(DATA_DIR_ENV)),
            )?;
            let _ = pen.set(app.state::<CoreHandle>().inner().clone());
            Ok(())
        })
        .register_uri_scheme_protocol("pg", |_ctx, request| pg_respond(&request))
        .build(context());
    match result {
        // The process ends without dropping the core, so the reader is told: llama-server and
        // the model in its memory must not outlive the app.
        Ok(app) => app.run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Some(core) = app.try_state::<CoreHandle>()
            {
                core.reader_stop();
            }
        }),
        Err(e) => {
            eprintln!("Paigares could not start: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use paigares_core::BackingError;
    use paigares_model::ops::first_page_id;
    use paigares_model::wire::{CallFrame, InkBatch, InkRecord};
    use paigares_model::{DocId, Id, SectionId, StrokeId};
    use tauri::ipc::{CallbackFn, InvokeResponseBody};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };
    use tauri::webview::InvokeRequest;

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

    fn invoke(
        webview: &tauri::WebviewWindow<MockRuntime>,
        cmd: &str,
        body: InvokeBody,
    ) -> Result<InvokeResponseBody, serde_json::Value> {
        get_ipc_response(
            webview,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                // The app's own origin: Windows serves the app from http://tauri.localhost, the
                // other platforms from tauri://localhost. Any other origin counts as remote, and
                // the capabilities grant nothing to a remote origin.
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .unwrap(),
                body,
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
    }

    fn json(body: InvokeResponseBody) -> serde_json::Value {
        match body {
            InvokeResponseBody::Json(text) => serde_json::from_str(&text).unwrap(),
            InvokeResponseBody::Raw(_) => panic!("expected JSON"),
        }
    }

    /// The four commands end to end over Tauri's IPC, with the mock runtime: JSON calls, a raw
    /// call frame in, raw ink bytes out, API errors as rejections, and data in the data
    /// directory.
    #[test]
    fn the_commands_reach_the_core_on_its_thread() {
        let dir = std::env::temp_dir().join(format!("paigares-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = with_commands(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        start_core(app.handle(), Some(dir.clone())).unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let call = |name: &str, args: serde_json::Value| {
            let body = serde_json::json!({"name": name, "args": args});
            invoke(&webview, "call", InvokeBody::Json(body)).map(json)
        };
        let session = call("session.open", serde_json::json!({})).unwrap()["session"].clone();
        let (course, section) = (
            DocId(Id::v7(1_797_400_000_000, [1; 10])),
            SectionId(Id::v7(1_797_400_000_000, [2; 10])),
        );
        let created = call(
            "course.create",
            serde_json::json!({"session": session, "id": course, "section": section, "title": "Analysis"}),
        )
        .unwrap();
        let page = first_page_id(section);
        assert_eq!(created["page"], serde_json::json!(page));

        // A stroke travels as the raw body of `call_bin`.
        let mut rng = paigares_testkit::Rng::new(1);
        let stroke =
            paigares_testkit::synth::stroke(&mut rng, 100.0, 100.0, 10.0, 1_797_400_000_000);
        let record = InkRecord::new(
            StrokeId(Id::v7(1_797_400_000_001, [3; 10])),
            paigares_ink::encode(&stroke).unwrap(),
        );
        let batch = InkBatch {
            page,
            rev: 0,
            records: vec![record.clone()],
        };
        let args = serde_json::json!({"session": session, "page": page}).to_string();
        let frame = CallFrame {
            name: "ink.add",
            args: args.as_bytes(),
            payload: &batch.encode(),
        }
        .encode();
        let applied = json(invoke(&webview, "call_bin", InvokeBody::Raw(frame)).unwrap());
        assert_eq!(applied["pages"][0]["rev"], 1);

        // The ink comes back as raw bytes.
        let args = serde_json::json!({"page": page}).to_string();
        let frame = CallFrame {
            name: "ink.page",
            args: args.as_bytes(),
            payload: &[],
        }
        .encode();
        let InvokeResponseBody::Raw(bytes) =
            invoke(&webview, "call_bin", InvokeBody::Raw(frame)).unwrap()
        else {
            panic!("expected bytes");
        };
        let back = InkBatch::decode(&bytes).unwrap();
        assert_eq!(back.records[0].stroke, record.stroke);
        // The postMessage fallback sends the same frame as a JSON array of numbers.
        let args = serde_json::json!({"page": page, "ids": []}).to_string();
        let frame = CallFrame {
            name: "ink.strokes",
            args: args.as_bytes(),
            payload: &[],
        }
        .encode();
        let fallback = invoke(
            &webview,
            "call_bin",
            InvokeBody::Json(serde_json::json!(frame)),
        );
        assert!(matches!(fallback, Ok(InvokeResponseBody::Raw(bytes)) if bytes.len() == 36));

        // Errors reject with the API error; bytes never travel through `call`.
        let e = call(
            "course.get",
            serde_json::json!({"course": DocId(Id::from_u128(9))}),
        )
        .unwrap_err();
        assert_eq!(e["msg_key"], "error.course_not_found");
        let e = call("ink.page", serde_json::json!({"page": page})).unwrap_err();
        assert_eq!(e["code"], "bad_request");
        let e = invoke(&webview, "call_bin", InvokeBody::Raw(b"junk".to_vec())).unwrap_err();
        assert_eq!(e["msg_key"], "error.frame_invalid");
        // A body above the largest frame is refused, as raw bytes and as the fallback's array.
        let args = serde_json::json!({"session": session, "page": page}).to_string();
        let huge = CallFrame {
            name: "ink.add",
            args: args.as_bytes(),
            payload: &vec![0u8; FRAME_MAX],
        }
        .encode();
        for body in [
            InvokeBody::Json(serde_json::Value::Array(vec![0.into(); huge.len()])),
            InvokeBody::Raw(huge),
        ] {
            let e = invoke(&webview, "call_bin", body).unwrap_err();
            assert_eq!(
                (e["code"].as_str(), e["msg_key"].as_str()),
                (Some("payload_too_large"), Some("error.frame_invalid"))
            );
            assert_eq!(e["params"]["reason"], "too_large");
        }
        let body = serde_json::json!({"id": 77});
        assert!(invoke(&webview, "unsubscribe", InvokeBody::Json(body)).is_ok());

        // A reload or a closed window ends the window's sessions.
        app.state::<CoreHandle>().release("main");
        let e = call("edit.undo", serde_json::json!({"session": session})).unwrap_err();
        assert_eq!(e["msg_key"], "error.session_unknown");
        assert!(dir.join(paigares_core::DATABASE_FILE).exists());
        drop(webview);
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_environment_can_name_the_data_directory() {
        assert_eq!(data_dir_override(None), None);
        assert_eq!(data_dir_override(Some("".into())), None);
        assert_eq!(
            data_dir_override(Some("/tmp/paigares-test".into())),
            Some(PathBuf::from("/tmp/paigares-test"))
        );
    }

    #[test]
    fn a_dev_build_never_opens_the_real_library() {
        let platform = PathBuf::from("/home/p/.local/share/io.github.sirjulss.paigares.dev");
        assert_eq!(library_dir(platform.clone(), false), platform);
        let dev = library_dir(platform.clone(), true);
        assert_eq!(dev.parent(), platform.parent());
        assert_eq!(
            dev.file_name().unwrap(),
            "io.github.sirjulss.paigares.dev-dev-build"
        );
        // What `start_core` opens in this very build without `PAIGARES_DATA_DIR`: the
        // platform's directory only if the UI is embedded (`tauri/custom-protocol`). A plain
        // `cargo test` is a dev build.
        let here = library_dir(platform.clone(), cfg!(dev));
        assert_eq!(here == platform, !cfg!(dev));
    }

    #[test]
    fn the_window_stays_on_the_apps_own_pages() {
        let url = |s: &str| s.parse::<tauri::Url>().unwrap();
        let dev = url("http://localhost:5173");
        for own in [
            "tauri://localhost",
            "tauri://localhost/index.html#/course/01JF8ZQ3M5V0D6Y4B2T9K7R1HC",
            "http://tauri.localhost/",
            "https://tauri.localhost/#/settings",
            "about:blank",
        ] {
            assert!(own_page(&url(own), None), "{own}");
        }
        for foreign in [
            "https://example.org/?d=notes",
            "http://localhost:5173/",
            "http://127.0.0.1:5173/",
            "tauri://example.org/",
            "https://tauri.localhost.example.org/",
            "http://localhost/",
            "file:///etc/passwd",
            "data:text/html,x",
            "about:srcdoc",
            "pg://localhost/blob/x",
            "paigares://pair?x=1",
        ] {
            assert!(!own_page(&url(foreign), None), "{foreign}");
        }
        // A dev build may load the dev server, and only that origin.
        assert!(own_page(
            &url("http://localhost:5173/src/main.ts"),
            Some(&dev)
        ));
        assert!(!own_page(&url("http://localhost:5174/"), Some(&dev)));
        assert!(!own_page(&url("https://localhost:5173/"), Some(&dev)));
        assert!(!own_page(&url("https://example.org/"), Some(&dev)));
    }

    /// Memory storage whose compaction fails on demand: the one thing that makes the core send
    /// `save_failed` and `saved`.
    struct Flaky(paigares_core::MemoryBacking, Arc<AtomicBool>);

    impl paigares_core::Backing for Flaky {
        fn catalogue(&mut self) -> Result<Vec<paigares_core::DocMeta>, BackingError> {
            self.0.catalogue()
        }
        fn load(&mut self, doc: DocId) -> Result<Option<paigares_core::StoredDoc>, BackingError> {
            self.0.load(doc)
        }
        fn apply(&mut self, writes: Vec<paigares_core::Write>) -> Result<(), BackingError> {
            self.0.apply(writes)
        }
        fn compact(&mut self, doc: DocId, snapshot: &[u8]) -> Result<(), BackingError> {
            if self.1.load(Ordering::Relaxed) {
                return Err(BackingError::Full("test".into()));
            }
            self.0.compact(doc, snapshot)
        }
        fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, BackingError> {
            self.0.kv_get(key)
        }
    }

    /// The core's events (`docs/api/test1.md` §7) reach a window over a Tauri channel, as the
    /// JSON the UI's `ApiEvent` describes, `save_failed` and `saved` included; a subscription
    /// ends with `unsubscribe` and with its window.
    #[test]
    fn events_reach_the_window_over_a_channel() {
        let app = with_commands(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        let full = Arc::new(AtomicBool::new(false));
        let options = paigares_core::Options {
            snapshot_updates: 1,
            ..Default::default()
        };
        let backing = Flaky(paigares_core::MemoryBacking::new(), full.clone());
        let env = Arc::new(paigares_core::SystemEnv);
        let core = Core::with(CoreRole::Device, Box::new(backing), env, options).unwrap();
        app.manage(core.spawn());
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let call = |name: &str, args: serde_json::Value| {
            let body = serde_json::json!({"name": name, "args": args});
            invoke(&webview, "call", InvokeBody::Json(body)).map(json)
        };
        let session = call("session.open", serde_json::json!({})).unwrap()["session"].clone();

        // The channel a window passes to `subscribe`; here its messages land in a queue.
        let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
        let listen = |tx: std::sync::mpsc::Sender<serde_json::Value>| {
            Channel::<Event>::new(move |body| {
                if let InvokeResponseBody::Json(text) = body {
                    let _ = tx.send(serde_json::from_str(&text).unwrap());
                }
                Ok(())
            })
        };
        let topics: Vec<Topic> = serde_json::from_value(serde_json::json!([
            {"topic": "library"}, {"topic": "trash"}, {"topic": "status"},
            {"topic": "session", "session": session},
        ]))
        .unwrap();
        let view: &Webview<MockRuntime> = webview.as_ref();
        let id = tauri::async_runtime::block_on(subscribe(
            view.clone(),
            app.state::<CoreHandle>(),
            topics,
            listen(tx.clone()),
        ))
        .unwrap();
        let next = || rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        let types = |n: usize| -> Vec<serde_json::Value> { (0..n).map(|_| next()).collect() };
        let has =
            |events: &[serde_json::Value], kind: &str| events.iter().any(|e| e["type"] == kind);

        // A change with a failing compaction: the change is saved and announced, and the status
        // topic says that background saving failed.
        full.store(true, Ordering::Relaxed);
        let (course, section) = (
            DocId(Id::v7(1_797_400_000_000, [1; 10])),
            SectionId(Id::v7(1_797_400_000_000, [2; 10])),
        );
        let create = serde_json::json!({"session": session, "id": course, "section": section, "title": "Analysis"});
        call("course.create", create).unwrap();
        let events = types(3);
        assert!(has(&events, "library_changed"), "{events:?}");
        let undo = events.iter().find(|e| e["type"] == "undo_changed").unwrap();
        assert_eq!(undo["session"], session);
        assert_eq!(undo["undo"]["can_undo"], true);
        let failed = events.iter().find(|e| e["type"] == "save_failed").unwrap();
        assert_eq!(failed["error"]["code"], "storage_full");
        assert_eq!(failed["error"]["retryable"], true);

        // Saving works again: `saved`, once.
        full.store(false, Ordering::Relaxed);
        let rename =
            serde_json::json!({"session": session, "course": course, "title": "Analysis 1"});
        call("course.rename", rename).unwrap();
        let events = types(3);
        assert!(
            has(&events, "saved") && has(&events, "library_changed"),
            "{events:?}"
        );

        // The same command over IPC, as the WebView sends it: the channel is a string.
        let body = serde_json::json!({"topics": [{"topic": "library"}], "events": "__CHANNEL__:7"});
        let second = json(invoke(&webview, "subscribe", InvokeBody::Json(body)).unwrap());
        assert_ne!(second, serde_json::json!(id));

        // After `unsubscribe` nothing arrives; a closed window ends what is left.
        let body = serde_json::json!({"id": id});
        invoke(&webview, "unsubscribe", InvokeBody::Json(body)).unwrap();
        call(
            "course.trash",
            serde_json::json!({"session": session, "course": course}),
        )
        .unwrap();
        let other = tauri::async_runtime::block_on(subscribe(
            view.clone(),
            app.state::<CoreHandle>(),
            vec![Topic::Library],
            listen(tx),
        ))
        .unwrap();
        assert_ne!(other, id);
        app.state::<CoreHandle>().release("main");
        let session = call("session.open", serde_json::json!({})).unwrap()["session"].clone();
        let create = serde_json::json!({"session": session, "id": DocId(Id::v7(1_797_400_000_001, [4; 10])),
            "section": SectionId(Id::v7(1_797_400_000_001, [5; 10])), "title": "Algebra"});
        call("course.create", create).unwrap();
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(300))
                .is_err()
        );
    }
}
