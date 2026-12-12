//! The web server: the pen UI, the notebook API and recognition.
//!
//! Every address is for this computer only, except the sync addresses devices use with their token
//! (sync_api) and, on a home server, the pages for browsers that logged in with a pairing code (see
//! [`access`]). Writes go through the replica, so other devices get them.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::body::{Body, Bytes};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as UrlPath, Query, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use paigares_core::replica::{Replica, Role};
use paigares_core::store::StoreError;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use crate::export;
use crate::models::{Model, ModelError};
use crate::recognize::Recognizer;
use crate::sync_api::{self, Devices};
use crate::sync_client::{self, SyncClient};

pub(crate) const MAX_JSON: usize = 16 << 20; // recognition images, LaTeX
pub(crate) const MAX_NOTEBOOK: usize = 128 << 20; // a whole notebook in one body: old clients saving, imports, sync
const MAX_PDF: u64 = 300 << 20; // imported PDFs, the handwriting export
const DRAIN: usize = 1 << 20; // an unread body up to this size is read and dropped before an error

pub struct AppState {
    pub replica: Arc<Replica>,
    /// None where there are no models (a phone): a paired device then asks its server.
    pub recognizer: Option<Arc<Recognizer>>,
    pub models: Vec<(&'static str, Arc<Model>)>,
    /// The home server's paired devices.
    pub devices: Option<Arc<Devices>>,
    /// A device's connection to its home server.
    pub client: Option<Arc<SyncClient>>,
    pub version: String,
    pub static_dir: PathBuf,
    /// A home server without models: its notebooks can be looked at, not changed.
    pub read_only: bool,
    /// This device has its handwriting read by its home server, though it may have models itself.
    pub use_server: AtomicBool,
    /// Where that choice is kept (config.json); None: it is not kept.
    pub config_file: Option<PathBuf>,
}

/// The cookie of a browser logged in to a home server's pages.
const SESSION_COOKIE: &str = "paigares_session";

type St = State<Arc<AppState>>;

// ------------------------------------------------------------------ errors

/// Everything a handler can fail with, as {"error": ...} and the status code the UI expects.
pub enum ApiError {
    Http(StatusCode, String),
    Conflict(Value),
}

impl ApiError {
    pub(crate) fn new(code: u16, msg: impl Into<String>) -> Self {
        ApiError::Http(StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR), msg.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Http(code, msg) => json_response(code, &json!({"error": msg})),
            ApiError::Conflict(rev) => {
                json_response(StatusCode::CONFLICT, &json!({"error": "This notebook was changed in another window.", "rev": rev}))
            }
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NotFound => ApiError::new(404, "not found"),
            StoreError::Conflict(rev) => ApiError::Conflict(rev),
            StoreError::Invalid(m) => ApiError::new(400, m),
            StoreError::Io(e) => {
                eprintln!("Paigares: {e}");
                ApiError::new(500, format!("OSError: {e}"))
            }
        }
    }
}

impl From<ModelError> for ApiError {
    fn from(e: ModelError) -> Self {
        match e {
            ModelError::BadRequest(m) => ApiError::new(400, m),
            e => ApiError::new(503, e.to_string()),
        }
    }
}

pub(crate) type ApiResult = Result<Response, ApiError>;

pub(crate) fn json_response(code: StatusCode, v: &Value) -> Response {
    let mut r = (code, serde_json::to_vec(v).unwrap_or_default()).into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"));
    r
}

pub(crate) fn ok(v: Value) -> ApiResult {
    Ok(json_response(StatusCode::OK, &v))
}

/// Blocking file work off the async threads.
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, StoreError> + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| ApiError::new(500, e.to_string()))?.map_err(ApiError::from)
}

// ------------------------------------------------------------------ request bodies

/// A JSON object body. Too large: 413, not JSON: 415, broken: 400; an empty body is {}.
pub(crate) async fn json_body(headers: &HeaderMap, body: Body, limit: usize) -> Result<serde_json::Map<String, Value>, ApiError> {
    if content_length(headers).is_some_and(|n| n > limit as u64) {
        drain(body).await;
        return Err(ApiError::new(413, "too large"));
    }
    if !header_str(headers, header::CONTENT_TYPE).starts_with("application/json") {
        drain(body).await;
        return Err(ApiError::new(415, "expected JSON"));
    }
    let raw = axum::body::to_bytes(body, limit).await.map_err(|_| ApiError::new(413, "too large"))?;
    let v: Value = if raw.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&raw).map_err(|e| ApiError::new(400, format!("not valid JSON: {e}")))?
    };
    match v {
        Value::Object(o) => Ok(o),
        _ => Err(ApiError::new(400, "expected a JSON object")),
    }
}

/// Before answering without having read the body: a small one is read and dropped so the
/// connection stays usable (a large one is left, and the connection closes).
pub(crate) async fn drain(body: Body) {
    let _ = axum::body::to_bytes(body, DRAIN).await;
}

pub(crate) fn header_str(h: &HeaderMap, name: HeaderName) -> &str {
    h.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

fn content_length(h: &HeaderMap) -> Option<u64> {
    h.get(header::CONTENT_LENGTH)?.to_str().ok()?.trim().parse().ok()
}

/// A raw PDF request body, streamed into a temporary file in folder (so it can be renamed into
/// place) while hashing it. -> (temporary file, sha256 hex)
pub(crate) async fn pdf_body(headers: &HeaderMap, body: Body, folder: &Path) -> Result<(tempfile::TempPath, String), ApiError> {
    let ctype = header_str(headers, header::CONTENT_TYPE).split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let fail = |code, msg: &str| ApiError::new(code, msg);
    if ctype != "application/pdf" {
        drain(body).await;
        return Err(fail(415, "expected a PDF (Content-Type: application/pdf)"));
    }
    let Some(len) = content_length(headers) else {
        drain(body).await;
        return Err(fail(411, "Content-Length missing"));
    };
    if len > MAX_PDF {
        return Err(fail(413, "PDF too large (300 MB at most)"));
    }
    if len < 5 {
        drain(body).await;
        return Err(fail(400, "not a PDF file"));
    }
    tokio::fs::create_dir_all(folder).await.map_err(|e| ApiError::new(500, e.to_string()))?;
    let tmp = tempfile::Builder::new()
        .prefix(".upload-")
        .suffix(".tmp")
        .tempfile_in(folder)
        .map_err(|e| ApiError::new(500, e.to_string()))?;
    let (std_file, path) = tmp.into_parts();
    let mut file = tokio::fs::File::from_std(std_file);
    let mut digest = Sha256::new();
    let mut head = Vec::with_capacity(5);
    let mut got: u64 = 0;
    let mut stream = body.into_data_stream();
    use futures_util::StreamExt;
    while let Some(chunk) = stream.next().await {
        let chunk: Bytes = chunk.map_err(|_| fail(400, "upload cut off"))?;
        got += chunk.len() as u64;
        if got > MAX_PDF {
            return Err(fail(413, "PDF too large (300 MB at most)"));
        }
        if head.len() < 5 {
            head.extend_from_slice(&chunk[..chunk.len().min(5 - head.len())]);
            if head.len() == 5 && head != b"%PDF-" {
                return Err(fail(400, "not a PDF file"));
            }
        }
        digest.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| ApiError::new(500, e.to_string()))?;
    }
    if got != len {
        return Err(fail(400, "upload cut off"));
    }
    if head != b"%PDF-" {
        return Err(fail(400, "not a PDF file"));
    }
    file.flush().await.map_err(|e| ApiError::new(500, e.to_string()))?;
    file.sync_all().await.map_err(|e| ApiError::new(500, e.to_string()))?;
    Ok((path, hex::encode(digest.finalize())))
}

// ------------------------------------------------------------------ files out

fn base_headers(r: &mut Response, cache: &'static str) {
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
}

/// Streams the file from disk; with ranges, a single "Range: bytes=a-b" gets 206 and just that part.
pub(crate) async fn send_file(
    f: &Path,
    ctype: &'static str,
    extra: &[(HeaderName, String)],
    cache: &'static str,
    ranges: bool,
    headers: &HeaderMap,
) -> ApiResult {
    let mut fh = tokio::fs::File::open(f).await.map_err(|_| ApiError::new(404, "not found"))?;
    let size = fh.metadata().await.map_err(|e| ApiError::new(500, e.to_string()))?.len();
    let (mut start, mut end, mut code) = (0u64, size.saturating_sub(1), StatusCode::OK);
    let mut out_headers: Vec<(HeaderName, String)> = extra.to_vec();
    if ranges {
        out_headers.push((header::ACCEPT_RANGES, "bytes".into()));
        if let Some((a, b)) = parse_range(header_str(headers, header::RANGE)) {
            if a.is_none() {
                start = size.saturating_sub(b.unwrap_or(0)); // the last n bytes
            } else {
                start = a.unwrap_or(0);
                end = b.map_or(size.saturating_sub(1), |b| b.min(size.saturating_sub(1)));
            }
            if start >= size || (a.is_none() && b == Some(0)) {
                let mut r = (StatusCode::RANGE_NOT_SATISFIABLE, Body::empty()).into_response();
                r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
                r.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes */{size}")).unwrap());
                base_headers(&mut r, "no-store");
                return Ok(r);
            }
            code = StatusCode::PARTIAL_CONTENT;
            out_headers.push((header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")));
        }
    }
    let len = if size == 0 { 0 } else { end - start + 1 };
    fh.seek(std::io::SeekFrom::Start(start)).await.map_err(|e| ApiError::new(500, e.to_string()))?;
    let body = Body::from_stream(tokio_util::io::ReaderStream::new(fh.take(len)));
    let mut r = (code, body).into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    r.headers_mut().insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    for (k, v) in out_headers {
        if let Ok(v) = HeaderValue::from_str(&v) {
            r.headers_mut().insert(k, v);
        }
    }
    base_headers(&mut r, cache);
    Ok(r)
}

/// "bytes=a-b", "bytes=a-", "bytes=-n" -> (a, b); anything else (or b < a) -> None: send it all.
fn parse_range(h: &str) -> Option<(Option<u64>, Option<u64>)> {
    let spec = h.trim().strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let num = |s: &str| -> Option<Option<u64>> {
        if s.is_empty() {
            Some(None)
        } else if s.bytes().all(|c| c.is_ascii_digit()) {
            s.parse().ok().map(Some)
        } else {
            None
        }
    };
    let (a, b) = (num(a)?, num(b)?);
    if a.is_none() && b.is_none() {
        return None;
    }
    if let (Some(a), Some(b)) = (a, b)
        && b < a
    {
        return None;
    }
    Some((a, b))
}

fn bytes_response(code: StatusCode, body: Vec<u8>, ctype: &str, extra: &[(HeaderName, String)]) -> Response {
    let mut r = (code, body).into_response();
    if let Ok(v) = HeaderValue::from_str(ctype) {
        r.headers_mut().insert(header::CONTENT_TYPE, v);
    }
    for (k, v) in extra {
        if let Ok(v) = HeaderValue::from_str(v) {
            r.headers_mut().insert(k.clone(), v);
        }
    }
    r
}

// ------------------------------------------------------------------ the router

pub fn router(state: Arc<AppState>) -> Router {
    let local = Router::new()
        .route("/api/status", get(api_status))
        .route("/api/notebooks", get(api_list).post(api_create))
        .route("/api/notebooks/{slug}", get(api_get).put(api_put).delete(api_delete))
        .route("/api/notebooks/{slug}/rev", get(api_rev))
        .route("/api/notebooks/{slug}/pdf", post(api_pdf).get(api_file_pdf))
        .route("/api/notebooks/{slug}/tex", get(api_file_tex))
        .route("/api/notebooks/{slug}/files", post(api_file_add))
        .route("/api/notebooks/{slug}/files/{name}", get(api_file_get))
        .route("/api/notebooks/{slug}/export", post(api_export_put).get(api_export_get))
        .route("/api/notebooks/{slug}/open", post(api_open))
        .route("/api/search", get(api_search))
        .route("/api/trash", get(api_trash))
        .route("/api/trash/{name}/restore", post(api_restore))
        .route("/api/trash/{name}", axum::routing::delete(api_forget))
        .route("/api/recognize", post(api_recognize))
        .route("/api/settings/recognition", post(api_recognition_place))
        .route("/api/web/login", post(api_web_login))
        .route("/api/web/logout", post(api_web_logout))
        .merge(sync_api::local_routes())
        .merge(sync_client::routes())
        .fallback(fallback)
        .layer(middleware::from_fn_with_state(state.clone(), access));
    sync_api::remote_routes()
        .layer(middleware::from_fn(no_store))
        .merge(local)
        .layer(DefaultBodyLimit::disable())
        .with_state(state)
}

/// Sync answers are never cached.
async fn no_store(req: Request, next: Next) -> Response {
    let mut r = next.run(req).await;
    base_headers(&mut r, "no-store");
    r
}

/// Addresses only the computer itself may use, never a browser elsewhere: pairing codes, the device
/// list, opening a folder, this device's own sync and recognition settings.
fn server_only(path: &str) -> bool {
    path.starts_with("/api/sync/") || path.starts_with("/api/settings/") || (path.starts_with("/api/notebooks/") && path.ends_with("/open"))
}

/// What a read-only home server still lets one do that is not a GET: make pairing codes, remove
/// devices and browsers, typeset a PDF, open a folder, log in and out.
fn allowed_read_only(path: &str) -> bool {
    path == "/api/sync/codes"
        || path.starts_with("/api/sync/devices/")
        || path.starts_with("/api/sync/browsers/")
        || path.starts_with("/api/web/")
        || (path.starts_with("/api/notebooks/") && (path.ends_with("/pdf") || path.ends_with("/open")))
}

fn cookie<'a>(h: &'a HeaderMap, name: &str) -> &'a str {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| kv.trim().strip_prefix(name)?.strip_prefix('='))
        .unwrap_or("")
}

fn is_local_host(host: &str) -> bool {
    let host = host.rsplit_once(':').map_or(host, |(a, p)| if p.bytes().all(|c| c.is_ascii_digit()) { a } else { host });
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// Who may do what.
/// - This computer (the request comes from a loopback address, with Host 127.0.0.1 or localhost;
///   other names are refused, against DNS rebinding): everything; writes only from its own pages
///   (Origin).
/// - Another computer, only on a home server: the UI's files, logging in with a pairing code, and,
///   with the login cookie, the notebooks; never the addresses in [`server_only`].
/// - A home server without models changes nothing, whoever asks ([`allowed_read_only`] aside).
///
/// Every answer gets no-store and nosniff unless it says otherwise.
async fn access(State(st): St, req: Request, next: Next) -> Response {
    let h = req.headers();
    let path = req.uri().path().to_owned();
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    let host = header_str(h, header::HOST).to_owned();
    let origin = header_str(h, header::ORIGIN).to_owned();
    // without the peer's address (a router served without connect info, as in tests) the Host decides
    let from_here = req.extensions().get::<ConnectInfo<std::net::SocketAddr>>().is_none_or(|c| c.0.ip().is_loopback());
    let refusal = if from_here && is_local_host(&host) {
        (write && !origin.is_empty() && !matches!(origin_host(&origin).as_deref(), Some("127.0.0.1" | "localhost" | "::1" | "[::1]")))
            .then(|| ApiError::new(403, "local requests only"))
    } else {
        match st.devices.as_ref().filter(|_| st.replica.role() == Role::Hub) {
            None => Some(ApiError::new(403, "local requests only")),
            Some(_) if !path.starts_with("/api/") => write.then(|| ApiError::new(404, "unknown address")),
            Some(_) if server_only(&path) => Some(ApiError::new(403, "only on the server itself")),
            Some(_) if write && !origin.is_empty() && origin.split_once("://").map(|x| x.1) != Some(host.as_str()) => {
                Some(ApiError::new(403, "writes only from this server's own pages"))
            }
            Some(d) if path != "/api/web/login" && !d.check_browser(cookie(h, SESSION_COOKIE)) => {
                Some(ApiError::Http(StatusCode::UNAUTHORIZED, "log in with a pairing code".into()))
            }
            Some(_) => None,
        }
    };
    let refusal = refusal.or_else(|| {
        (write && st.read_only && !allowed_read_only(&path))
            .then(|| ApiError::new(403, "this home server only shows the notebooks: start it with --ai to write here"))
    });
    if let Some(e) = refusal {
        let (_, body) = req.into_parts();
        drain(body).await;
        let mut r = e.into_response();
        base_headers(&mut r, "no-store");
        return r;
    }
    let mut r = next.run(req).await;
    let hs = r.headers_mut();
    hs.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    hs.entry(header::X_CONTENT_TYPE_OPTIONS).or_insert(HeaderValue::from_static("nosniff"));
    r
}

/// {code, name} -> sets the login cookie of a browser on another computer.
async fn api_web_login(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    let devs = sync_api::devices(&st)?.clone();
    let b = json_body(&headers, body, 4096).await?;
    let code = b.get("code").and_then(Value::as_str).unwrap_or("").to_owned();
    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let token = blocking(move || devs.pair_browser(&code, &name).map_err(StoreError::Io)).await?;
    let Some(token) = token else {
        return Err(ApiError::new(403, "wrong or expired code: make a new one"));
    };
    let secure = if header_str(&headers, HeaderName::from_static("x-forwarded-proto")) == "https" { "; Secure" } else { "" };
    let cookie = format!("{SESSION_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000{secure}");
    let mut r = json_response(StatusCode::OK, &json!({"ok": true}));
    if let Ok(v) = HeaderValue::from_str(&cookie) {
        r.headers_mut().insert(header::SET_COOKIE, v);
    }
    Ok(r)
}

async fn api_web_logout(State(st): St, headers: HeaderMap) -> ApiResult {
    let token = cookie(&headers, SESSION_COOKIE).to_owned();
    if let (Ok(devs), false) = (sync_api::devices(&st), token.is_empty()) {
        let devs = devs.clone();
        blocking(move || devs.remove_browser(&token).map_err(StoreError::Io)).await?;
    }
    let mut r = json_response(StatusCode::OK, &json!({"ok": true}));
    r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("paigares_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0"));
    Ok(r)
}

fn origin_host(origin: &str) -> Option<String> {
    let rest = origin.split_once("://")?.1;
    let hostport = rest.split('/').next()?;
    if let Some(v6) = hostport.strip_prefix('[') {
        return Some(v6.split(']').next()?.to_owned());
    }
    Some(hostport.rsplit_once(':').map_or(hostport, |(h, _)| h).to_ascii_lowercase())
}

/// Static files of the UI; anything else is unknown.
async fn fallback(State(st): St, req: Request) -> ApiResult {
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        drain(req.into_body()).await;
        return Err(ApiError::new(404, "unknown address"));
    }
    let raw = req.uri().path();
    let path = percent_decode(raw);
    if path.starts_with("/api/") {
        return Err(ApiError::new(404, "unknown address"));
    }
    let rel = if path == "/" || path.is_empty() { "index.html".to_owned() } else { path.trim_start_matches('/').to_owned() };
    let root = st.static_dir.canonicalize().map_err(|_| ApiError::new(404, "not found"))?;
    let f = root.join(&rel).canonicalize().map_err(|_| ApiError::new(404, "not found"))?;
    if !f.starts_with(&root) || !f.is_file() {
        return Err(ApiError::new(404, "not found"));
    }
    let mime = mime_guess::from_path(&f).first_raw().unwrap_or("application/octet-stream");
    let mime = match f.extension().and_then(|e| e.to_str()) {
        Some("js" | "mjs") => "text/javascript",
        Some("woff2") => "font/woff2",
        _ => mime,
    };
    let ctype = if mime.starts_with("text/") || mime.ends_with("javascript") { format!("{mime}; charset=utf-8") } else { mime.to_owned() };
    let data = tokio::fs::read(&f).await.map_err(|_| ApiError::new(404, "not found"))?;
    Ok(bytes_response(StatusCode::OK, data, &ctype, &[]))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn check_slug(slug: &str) -> Result<(), ApiError> {
    if slug.is_empty() || !slug.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
        return Err(ApiError::new(404, "unknown address"));
    }
    Ok(())
}

// ------------------------------------------------------------------ API

/// Where handwriting is read: "device" (this computer's models), "server" (the home server's) or
/// "none".
fn recognition_place(st: &AppState) -> &'static str {
    let paired = st.client.as_ref().is_some_and(|c| c.paired());
    if paired && (st.use_server.load(Ordering::Relaxed) || st.recognizer.is_none()) {
        "server"
    } else if st.recognizer.is_some() {
        "device"
    } else {
        "none"
    }
}

async fn api_status(State(st): St) -> ApiResult {
    let mut models = serde_json::Map::new();
    let place = recognition_place(&st);
    match place {
        "device" => {
            for (role, m) in &st.models {
                models.insert((*role).to_owned(), m.status().await);
            }
        }
        "server" => {
            let (state, detail) = match st.client.as_ref().and_then(|c| c.server_ai()) {
                Some(true) => ("ready", "read by the home server".to_owned()),
                Some(false) => ("missing", "the home server runs no models: start it with --ai".to_owned()),
                None => ("starting", st.client.as_ref().and_then(|c| c.last_error()).unwrap_or_else(|| "asking the home server".into())),
            };
            models.insert("server".into(), json!({"state": state, "detail": detail}));
        }
        _ if !st.read_only => {
            models.insert("text".into(), json!({"state": "missing", "detail": "no models on this device: pair it with a home server that runs them (Settings, Sync)"}));
        }
        _ => {}
    }
    ok(json!({
        "version": st.version,
        "models": models,
        "recognition": place,
        "canChooseRecognition": st.recognizer.is_some() && st.client.is_some(),
        "role": st.replica.role(),
        "readOnly": st.read_only,
        "latex": export::engine_name(false),
        "lualatex": export::engine_name(true).is_some_and(|e| e == "lualatex"),
        "data": st.replica.store.root.display().to_string(),
        "device": st.replica.device(),
    }))
}

/// {place: "device" | "server"}: have handwriting read here or by the home server. Models that are
/// no longer needed stop (freeing their memory) and start again when chosen.
async fn api_recognition_place(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    let b = json_body(&headers, body, 4096).await?;
    let server = match b.get("place").and_then(Value::as_str) {
        Some("server") => true,
        Some("device") => false,
        _ => return Err(ApiError::new(400, "place: device or server")),
    };
    if st.recognizer.is_none() {
        return Err(ApiError::new(409, "this device has no models of its own"));
    }
    st.use_server.store(server, Ordering::Relaxed);
    for (_, m) in &st.models {
        let m = m.clone();
        if server {
            tokio::spawn(async move { m.stop().await });
        } else {
            tokio::spawn(async move { m.start().await });
        }
    }
    if let Some(f) = st.config_file.clone() {
        blocking(move || {
            let mut cfg = match std::fs::read(&f) {
                Ok(b) => serde_json::from_slice::<serde_json::Map<String, Value>>(&b).unwrap_or_default(),
                Err(_) => serde_json::Map::new(),
            };
            cfg.insert("recognition".into(), json!(if server { "server" } else { "device" }));
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&f, serde_json::to_string_pretty(&cfg).unwrap_or_default())?;
            Ok(())
        })
        .await?;
    }
    ok(json!({"recognition": recognition_place(&st)}))
}

async fn api_list(State(st): St) -> ApiResult {
    let r = st.replica.clone();
    ok(json!({"notebooks": blocking(move || r.store.list()).await?}))
}

async fn api_create(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    let b = json_body(&headers, body, MAX_NOTEBOOK).await?;
    let title = match b.get("title") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(v) if !v.is_null() && v != &json!(false) && v != &json!(0) => v.to_string(),
        _ => "Notes".into(),
    };
    let r = st.replica.clone();
    let nb = blocking(move || r.create(&title, b.get("notebook"))).await?;
    Ok(json_response(StatusCode::CREATED, &nb))
}

async fn api_get(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    check_slug(&slug)?;
    let r = st.replica.clone();
    ok(blocking(move || r.get(&slug)).await?)
}

/// Just the revision, for an open window to notice changes from elsewhere.
async fn api_rev(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    check_slug(&slug)?;
    let r = st.replica.clone();
    let meta = blocking(move || r.store.meta(&slug)).await?;
    ok(json!({"rev": meta.get("rev").cloned().unwrap_or(Value::Null)}))
}

/// {rev, meta, order, pages: {id: page, only the changed ones}, tex?}; the old form
/// {rev, notebook: {..., pages: [...]}, tex?} still works and writes every page.
async fn api_put(State(st): St, UrlPath(slug): UrlPath<String>, headers: HeaderMap, body: Body) -> ApiResult {
    check_slug(&slug)?;
    let b = json_body(&headers, body, MAX_NOTEBOOK).await?;
    let replica = st.replica.clone();
    let static_dir = st.static_dir.clone();
    let rev = blocking(move || {
        let rev = b.get("rev");
        let rev = if let Some(Value::Object(nb)) = b.get("notebook") {
            replica.put(&slug, nb, rev)?
        } else if ["meta", "order", "pages"].iter().any(|k| b.get(*k).is_some_and(|v| !v.is_null())) {
            replica.save(&slug, rev, b.get("meta"), b.get("order"), b.get("pages"))?
        } else {
            return Err(StoreError::Invalid("notebook missing".into()));
        };
        if let Some(Value::String(tex)) = b.get("tex") {
            replica.store.put_tex(&slug, tex, &export::pixel_files(tex, &static_dir))?;
        }
        Ok(rev)
    })
    .await?;
    ok(json!({"rev": rev}))
}

async fn api_delete(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    check_slug(&slug)?;
    let r = st.replica.clone();
    let name = blocking(move || r.trash(&slug)).await?;
    ok(json!({"ok": true, "trashed": name}))
}

/// The notebooks in the trash: {trash: [{name, title, pages, deleted}]}
async fn api_trash(State(st): St) -> ApiResult {
    let r = st.replica.clone();
    ok(json!({"trash": blocking(move || r.store.trashed()).await?}))
}

/// Delete one for good.
async fn api_forget(State(st): St, UrlPath(name): UrlPath<String>) -> ApiResult {
    let r = st.replica.clone();
    blocking(move || r.store.forget(&name)).await?;
    ok(json!({"ok": true}))
}

/// Bring one back -> {slug}
async fn api_restore(State(st): St, UrlPath(name): UrlPath<String>) -> ApiResult {
    let r = st.replica.clone();
    ok(json!({"slug": blocking(move || r.restore(&name)).await?}))
}

async fn api_pdf(State(st): St, UrlPath(slug): UrlPath<String>, headers: HeaderMap, body: Body) -> ApiResult {
    check_slug(&slug)?;
    let b = json_body(&headers, body, MAX_JSON).await?;
    let r = st.replica.clone();
    let static_dir = st.static_dir.clone();
    let tex = blocking(move || match b.get("tex") {
        Some(Value::String(tex)) => r.store.put_tex(&slug, tex, &export::pixel_files(tex, &static_dir)),
        _ => {
            let p = r.store.dir(&slug)?.join(format!("{slug}.tex"));
            if !p.is_file() {
                return Err(StoreError::Invalid("no .tex exported yet".into()));
            }
            Ok(p)
        }
    })
    .await
    .map_err(|e| match e {
        ApiError::Http(c, m) if m == "no .tex exported yet" && c == StatusCode::BAD_REQUEST => ApiError::new(404, m),
        e => e,
    })?;
    let lua = tokio::fs::read_to_string(&tex).await.is_ok_and(|t| t.contains("{minecraftex}"));
    if export::engine_name(lua).is_none()
        && let Some(c) = st.client.as_ref().filter(|c| c.paired())
    {
        // no TeX here (a phone): the home server typesets it
        let source = tokio::fs::read_to_string(&tex).await.map_err(|e| ApiError::new(500, e.to_string()))?;
        return match c.latex(&source, lua).await? {
            Ok((pdf, engine)) => {
                tokio::fs::write(tex.with_extension("pdf"), pdf).await.map_err(|e| ApiError::new(500, e.to_string()))?;
                ok(json!({"ok": true, "engine": format!("{engine} on the home server")}))
            }
            Err(r) => Ok(json_response(StatusCode::UNPROCESSABLE_ENTITY, &r)),
        };
    }
    let mut r = export::compile_pdf(&tex, lua, &st.static_dir, export::TIMEOUT).await;
    let good = r.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if let Some(o) = r.as_object_mut() {
        o.remove("pdf");
    }
    Ok(json_response(if good { StatusCode::OK } else { StatusCode::UNPROCESSABLE_ENTITY }, &r))
}

async fn api_file_pdf(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    export_file(st, slug, "pdf").await
}

async fn api_file_tex(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    export_file(st, slug, "tex").await
}

async fn export_file(st: Arc<AppState>, slug: String, ext: &str) -> ApiResult {
    check_slug(&slug)?;
    let f = st.replica.store.dir(&slug)?.join(format!("{slug}.{ext}"));
    let data = tokio::fs::read(&f).await.map_err(|_| ApiError::new(404, "not created yet"))?;
    let ctype = if ext == "pdf" { "application/pdf" } else { "text/x-tex; charset=utf-8" };
    Ok(bytes_response(
        StatusCode::OK,
        data,
        ctype,
        &[(header::CONTENT_DISPOSITION, format!("inline; filename=\"{slug}.{ext}\""))],
    ))
}

/// An imported PDF as the raw body; stored under the start of its SHA-256.
async fn api_file_add(State(st): St, UrlPath(slug): UrlPath<String>, headers: HeaderMap, body: Body) -> ApiResult {
    check_slug(&slug)?;
    let folder = match st.replica.store.folder(&slug) {
        Ok(f) => f.join("files"),
        Err(e) => {
            drain(body).await;
            return Err(e.into());
        }
    };
    let (tmp, digest) = pdf_body(&headers, body, &folder).await?;
    let replica = st.replica.clone();
    let (name, size, new) = blocking(move || {
        let path = tmp.keep().map_err(|e| StoreError::Io(e.error))?;
        let r = replica.store.add_file(&slug, &path, &digest);
        if r.is_err() {
            let _ = std::fs::remove_file(&path);
        }
        r
    })
    .await?;
    Ok(json_response(if new { StatusCode::CREATED } else { StatusCode::OK }, &json!({"name": name, "size": size})))
}

async fn api_file_get(State(st): St, UrlPath((slug, name)): UrlPath<(String, String)>, headers: HeaderMap) -> ApiResult {
    check_slug(&slug)?;
    let f = st.replica.store.file(&slug, &name)?;
    send_file(&f, "application/pdf", &[], "private, max-age=31536000, immutable", true, &headers).await
}

/// The handwriting PDF the client rendered, as the raw body: <slug>/<slug>-handwriting.pdf.
async fn api_export_put(State(st): St, UrlPath(slug): UrlPath<String>, headers: HeaderMap, body: Body) -> ApiResult {
    check_slug(&slug)?;
    let folder = match st.replica.store.folder(&slug) {
        Ok(f) => f,
        Err(e) => {
            drain(body).await;
            return Err(e.into());
        }
    };
    let (tmp, _) = pdf_body(&headers, body, &folder).await?;
    let replica = st.replica.clone();
    let p = blocking(move || {
        let path = tmp.keep().map_err(|e| StoreError::Io(e.error))?;
        replica.store.put_export(&slug, &path)
    })
    .await?;
    let abs = std::path::absolute(&p).unwrap_or(p);
    ok(json!({"path": abs.display().to_string()}))
}

async fn api_export_get(State(st): St, UrlPath(slug): UrlPath<String>, headers: HeaderMap) -> ApiResult {
    check_slug(&slug)?;
    let f = st.replica.store.export_path(&slug)?;
    if !f.is_file() {
        return Err(ApiError::new(404, "not exported yet"));
    }
    let cd = format!("attachment; filename=\"{slug}-handwriting.pdf\"");
    send_file(&f, "application/pdf", &[(header::CONTENT_DISPOSITION, cd)], "no-store", false, &headers).await
}

#[derive(serde::Deserialize)]
struct SearchQuery {
    q: Option<String>,
    slug: Option<String>,
}

/// ?q=words[&slug=notebook] -> {hits: [{slug, notebook, page, pageId, kind, text, bb, score}]}
async fn api_search(State(st): St, Query(sq): Query<SearchQuery>) -> ApiResult {
    let q: String = sq.q.unwrap_or_default().chars().take(500).collect();
    let slug = sq.slug.filter(|s| !s.is_empty());
    let r = st.replica.clone();
    ok(json!({"hits": blocking(move || r.store.search(&q, slug.as_deref(), 200)).await?}))
}

async fn api_open(State(st): St, UrlPath(slug): UrlPath<String>) -> ApiResult {
    check_slug(&slug)?;
    let d = st.replica.store.dir(&slug)?;
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener)
        .arg(&d)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    ok(json!({"ok": true, "path": d.display().to_string()}))
}

async fn api_recognize(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    recognize(&st, &headers, body).await
}

/// Read handwriting with this computer's models, or else with the server's.
pub(crate) async fn recognize(st: &AppState, headers: &HeaderMap, body: Body) -> ApiResult {
    let b = json_body(headers, body, MAX_JSON).await?;
    let recognizer = match (recognition_place(st), &st.recognizer, &st.client) {
        ("server", _, Some(c)) => return ok(c.recognize(&b).await?),
        ("device", Some(r), _) => r,
        _ if st.read_only => return Err(ApiError::new(503, "this home server reads no handwriting: start it with --ai")),
        _ => return Err(ApiError::new(503, "no models on this device: pair it with a home server that runs them")),
    };
    let s = |k: &str, d: &str| -> String {
        match b.get(k) {
            Some(Value::String(v)) if !v.is_empty() => v.clone(),
            _ => d.to_owned(),
        }
    };
    let text = b.get("text").and_then(Value::as_str);
    let math = b.get("math").and_then(Value::as_str);
    let fresh = b.get("fresh").is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)) && v != &json!(0) && v != &json!(""));
    let r = recognizer.read(&s("kind", "line"), text, math, &s("lang", "en"), fresh, &s("mode", "auto")).await?;
    ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-4"), Some((Some(0), Some(4))));
        assert_eq!(parse_range("bytes=-7"), Some((None, Some(7))));
        assert_eq!(parse_range("bytes=100-"), Some((Some(100), None)));
        assert_eq!(parse_range("bytes=9-3"), None);
        assert_eq!(parse_range("bytes=-"), None);
        assert_eq!(parse_range("items=1-2"), None);
        assert_eq!(origin_host("http://127.0.0.1:8765").as_deref(), Some("127.0.0.1"));
        assert_eq!(origin_host("https://example.com").as_deref(), Some("example.com"));
        assert_eq!(origin_host("http://[::1]:80").as_deref(), Some("::1"));
        assert_eq!(percent_decode("..%2Fnotebook.json"), "../notebook.json");
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_static("a=1; paigares_session=abc; b=2"));
        assert_eq!(cookie(&h, SESSION_COOKIE), "abc");
        assert_eq!(cookie(&HeaderMap::new(), SESSION_COOKIE), "");
        assert!(is_local_host("127.0.0.1:8765") && is_local_host("localhost") && !is_local_host("nas:8765"));
        assert!(server_only("/api/sync/codes") && server_only("/api/notebooks/x/open") && !server_only("/api/notebooks/x"));
        assert!(allowed_read_only("/api/notebooks/x/pdf") && !allowed_read_only("/api/notebooks/x"));
    }
}
