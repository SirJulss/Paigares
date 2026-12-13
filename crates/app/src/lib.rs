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
//! - the data in the platform's data directory under the app id (`library.sqlite`);
//! - a window's sessions and subscriptions end when the window closes or reloads;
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

use std::path::PathBuf;

use paigares_core::{Core, CoreHandle, Reply, Request as CoreRequest};
use paigares_model::ops::{Event, Topic};
use paigares_model::{ApiError, CoreRole, ErrorCode};
use tauri::http::{Method, Request, Response, StatusCode, header};
use tauri::ipc::{Channel, InvokeBody};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Runtime, State, Webview, WindowEvent};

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
    let frame: Vec<u8> = match request.body() {
        InvokeBody::Raw(bytes) => bytes.clone(),
        // Where the WebView cannot send a request body (the custom protocol is blocked, or
        // WebKitGTK is older than 2.40), Tauri falls back to postMessage and the bytes arrive
        // as a JSON array of numbers.
        InvokeBody::Json(serde_json::Value::Array(items)) => items
            .iter()
            .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(malformed)?,
        InvokeBody::Json(_) => return Err(malformed()),
    };
    let call = CoreRequest::from_frame(Some(webview.label().to_owned()), &frame)?;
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
        .ok_or_else(unavailable)
}

/// Ends a subscription; unknown ids are ignored.
#[tauri::command]
async fn unsubscribe(core: State<'_, CoreHandle>, id: u32) -> Result<(), ApiError> {
    core.unsubscribe(id);
    Ok(())
}

/// Opens the core on the platform's data directory (or `data_dir`, in tests) and hands it to
/// the app, on its own thread. Opening recovers after a crash. If it fails (the disk is gone,
/// another process holds the database), the app does not start rather than show an empty
/// library.
fn start_core<R: Runtime>(
    app: &tauri::AppHandle<R>,
    data_dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = match data_dir {
        Some(dir) => dir,
        None => app.path().app_data_dir()?,
    };
    let core = Core::open(CoreRole::Device, &dir)?;
    app.manage(core.spawn());
    Ok(())
}

/// Adds the app's commands and the clean-up of closed and reloaded windows to a builder.
fn with_commands<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        // A reload starts the page afresh: what the old page opened must not linger.
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(core) = webview.try_state::<CoreHandle>()
            {
                core.release(webview.label());
            }
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed)
                && let Some(core) = window.try_state::<CoreHandle>()
            {
                core.release(window.label());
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
    #[cfg(target_os = "linux")]
    {
        builder = builder.plugin(tauri_plugin_paigares_pen::init());
    }
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(tauri_plugin_paigares_android::init());
    }
    let result = with_commands(builder)
        .setup(|app| start_core(app.handle(), None))
        .register_uri_scheme_protocol("pg", |_ctx, request| pg_respond(&request))
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Paigares could not start: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                url: "tauri://localhost".parse().unwrap(),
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
}
