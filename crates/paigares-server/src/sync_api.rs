//! Sync over the network, the home server's side.
//!
//! A device pairs once with a code the server shows (`paigares pair`, the server's own window, or a
//! device that is already paired) and gets a device number and a token. With the token it sends its
//! changes (`push`), fetches everyone else's (`pull`), exchanges imported PDFs, has LaTeX turned
//! into PDFs, and, if the server runs the models (`--ai`), has handwriting read there.
//!
//! A browser logs in with a code the same way and gets a cookie instead (see `app::access`): it may
//! look at the notebooks, and write in them only when the server runs the models.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::Router;
use paigares_core::replica::{Role, is_book_id};
use paigares_core::store::{StoreError, dumps, write_atomic};
use paigares_core::sync::{MAX_DEVICE, Op};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::app::{ApiError, ApiResult, AppState, MAX_NOTEBOOK, blocking, drain, header_str, json_body, json_response, ok, pdf_body, send_file};

const CODE_LIFE: Duration = Duration::from_secs(600);
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // no 0/O, 1/I
const MAX_FAILED_PAIRINGS: u32 = 20;
const PULL_LIMIT: usize = 5000;

type St = State<Arc<AppState>>;

// ------------------------------------------------------------------ paired devices

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Device {
    pub dev: u32,
    pub name: String,
    /// SHA-256 of the token, never the token itself.
    pub token: String,
    pub paired: String,
    #[serde(default)]
    pub seen: String,
}

/// devices.json: the paired devices, and the numbers of removed ones, which are not given out again
/// (a removed device may still hold strokes drawn offline under its number).
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    devices: Vec<Device>,
    #[serde(default)]
    retired: Vec<u32>,
    #[serde(default)]
    browsers: Vec<Browser>,
}

/// A browser logged in to the server's pages.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Browser {
    /// the first 8 hex digits of the token's hash, to name it when removing it
    pub id: String,
    pub name: String,
    /// SHA-256 of the cookie's token.
    pub token: String,
    pub paired: String,
    #[serde(default)]
    pub seen: String,
}

struct Inner {
    saved: Saved,
    codes: Vec<(String, Instant)>,
    failed: u32,
}

/// The devices paired with this server, kept in `.sync/devices.json`, and the pairing codes waiting
/// to be used (in memory only: a restart voids them).
pub struct Devices {
    path: PathBuf,
    inner: Mutex<Inner>,
}

fn random_bytes() -> [u8; 32] {
    let (a, b) = (uuid::Uuid::new_v4().into_bytes(), uuid::Uuid::new_v4().into_bytes());
    let mut out = [0; 32];
    out[..16].copy_from_slice(&a);
    out[16..].copy_from_slice(&b);
    out
}

fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// "K7QM-4XPA" and "k7qm4xpa" are the same code.
fn normalize_code(code: &str) -> String {
    code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

impl Devices {
    pub fn open(path: PathBuf) -> io::Result<Devices> {
        let saved = match fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Saved::default(),
            Err(e) => return Err(e),
        };
        Ok(Devices { path, inner: Mutex::new(Inner { saved, codes: vec![], failed: 0 }) })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self, g: &Inner) -> io::Result<()> {
        write_atomic(&self.path, &dumps(&g.saved))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// A new pairing code, good for ten minutes and one device, written XXXX-XXXX.
    pub fn new_code(&self) -> String {
        let r = random_bytes();
        let code: String = r[..8].iter().map(|b| CODE_ALPHABET[usize::from(*b) % CODE_ALPHABET.len()] as char).collect();
        let mut g = self.lock();
        let now = Instant::now();
        g.codes.retain(|(_, t)| *t > now);
        g.codes.push((code.clone(), now + CODE_LIFE));
        g.failed = 0;
        format!("{}-{}", &code[..4], &code[4..])
    }

    /// Use up a code; false if it is wrong or expired. Too many wrong codes void all codes.
    fn take_code(g: &mut Inner, code: &str) -> bool {
        let code = normalize_code(code);
        let now = Instant::now();
        g.codes.retain(|(_, t)| *t > now);
        let Some(i) = g.codes.iter().position(|(c, _)| *c == code) else {
            g.failed += 1;
            if g.failed >= MAX_FAILED_PAIRINGS {
                g.codes.clear();
            }
            return false;
        };
        g.codes.remove(i);
        true
    }

    /// Use a code: the new device's number and its token.
    pub fn pair(&self, code: &str, name: &str) -> io::Result<Option<(u32, String)>> {
        let mut g = self.lock();
        if !Self::take_code(&mut g, code) {
            return Ok(None);
        }
        let taken = |d: u32| g.saved.devices.iter().any(|x| x.dev == d) || g.saved.retired.contains(&d);
        let Some(dev) = (1..=MAX_DEVICE).find(|d| !taken(*d)) else {
            return Err(io::Error::other("no device numbers left"));
        };
        let token = hex::encode(random_bytes());
        let name: String = name.trim().chars().take(80).collect();
        let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string();
        g.saved.devices.push(Device { dev, name: if name.is_empty() { format!("Device {dev}") } else { name }, token: sha256_hex(&token), paired: now.clone(), seen: now });
        self.write(&g)?;
        Ok(Some((dev, token)))
    }

    /// The device a token belongs to.
    pub fn check(&self, token: &str) -> Option<u32> {
        let h = sha256_hex(token);
        let mut g = self.lock();
        let d = g.saved.devices.iter_mut().find(|d| d.token == h)?;
        let dev = d.dev;
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if !d.seen.starts_with(&today) {
            d.seen = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string();
            let _ = self.write(&g);
        }
        Some(dev)
    }

    /// Use a code for a browser: the token for its cookie.
    pub fn pair_browser(&self, code: &str, name: &str) -> io::Result<Option<String>> {
        let mut g = self.lock();
        if !Self::take_code(&mut g, code) {
            return Ok(None);
        }
        let token = hex::encode(random_bytes());
        let hash = sha256_hex(&token);
        let name: String = name.trim().chars().take(80).collect();
        let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string();
        let b = Browser { id: hash[..8].to_owned(), name: if name.is_empty() { "Browser".into() } else { name }, token: hash, paired: now.clone(), seen: now };
        g.saved.browsers.push(b);
        self.write(&g)?;
        Ok(Some(token))
    }

    /// Does this cookie token belong to a logged-in browser?
    pub fn check_browser(&self, token: &str) -> bool {
        if token.is_empty() {
            return false;
        }
        let h = sha256_hex(token);
        let mut g = self.lock();
        let Some(b) = g.saved.browsers.iter_mut().find(|b| b.token == h) else { return false };
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if !b.seen.starts_with(&today) {
            b.seen = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string();
            let _ = self.write(&g);
        }
        true
    }

    /// Log a browser out (by its token) or remove it (by its id).
    pub fn remove_browser(&self, token_or_id: &str) -> io::Result<bool> {
        let h = sha256_hex(token_or_id);
        let mut g = self.lock();
        let before = g.saved.browsers.len();
        g.saved.browsers.retain(|b| b.token != h && b.id != token_or_id);
        let gone = g.saved.browsers.len() != before;
        if gone {
            self.write(&g)?;
        }
        Ok(gone)
    }

    pub fn list(&self) -> Vec<Value> {
        self.lock().saved.devices.iter().map(|d| json!({"device": d.dev, "name": d.name, "paired": d.paired, "seen": d.seen})).collect()
    }

    pub fn browsers(&self) -> Vec<Value> {
        self.lock().saved.browsers.iter().map(|b| json!({"id": b.id, "name": b.name, "paired": b.paired, "seen": b.seen})).collect()
    }

    pub fn remove(&self, dev: u32) -> io::Result<bool> {
        let mut g = self.lock();
        let before = g.saved.devices.len();
        g.saved.devices.retain(|d| d.dev != dev);
        let gone = g.saved.devices.len() != before;
        if gone {
            g.saved.retired.push(dev);
            self.write(&g)?;
        }
        Ok(gone)
    }
}

// ------------------------------------------------------------------ routes

/// Addresses other computers may use; each checks the device token itself.
pub fn remote_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/sync/pair", post(api_pair))
        .route("/api/sync/hello", get(api_hello))
        .route("/api/sync/push", post(api_push))
        .route("/api/sync/pull", get(api_pull))
        .route("/api/sync/books/{book}/files", get(api_files))
        .route("/api/sync/books/{book}/files/{name}", get(api_file_get).put(api_file_put))
        .route("/api/sync/recognize", post(api_recognize))
        .route("/api/sync/invite", post(api_invite))
        .route("/api/sync/latex", post(api_latex))
}

/// Addresses for the server's own window and `paigares pair`.
pub fn local_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/sync/codes", post(api_new_code))
        .route("/api/sync/devices", get(api_devices))
        .route("/api/sync/devices/{dev}", delete(api_remove_device))
        .route("/api/sync/browsers/{id}", delete(api_remove_browser))
}

pub(crate) fn devices(st: &AppState) -> Result<&Arc<Devices>, ApiError> {
    match (&st.devices, st.replica.role()) {
        (Some(d), Role::Hub) => Ok(d),
        _ => Err(ApiError::new(404, "this Paigares is not a sync server (start it with --hub)")),
    }
}

/// The device whose token came with the request.
fn device(st: &AppState, headers: &HeaderMap) -> Result<u32, ApiError> {
    let devs = devices(st)?;
    let token = header_str(headers, header::AUTHORIZATION).strip_prefix("Bearer ").unwrap_or("").trim();
    if token.is_empty() {
        return Err(ApiError::new(401, "pair this device first"));
    }
    devs.check(token).ok_or_else(|| ApiError::new(401, "this device is not paired (any more): pair it again"))
}

/// A pairing code: the server makes one itself; a paired device asks its server for one.
async fn api_new_code(State(st): St) -> ApiResult {
    if let Ok(d) = devices(&st) {
        return ok(json!({"code": d.new_code(), "minutes": CODE_LIFE.as_secs() / 60}));
    }
    match st.client.as_ref().filter(|c| c.paired()) {
        Some(c) => ok(c.invite().await?),
        None => Err(ApiError::new(409, "pair this device with a home server first")),
    }
}

async fn api_devices(State(st): St) -> ApiResult {
    let d = devices(&st)?;
    ok(json!({"devices": d.list(), "browsers": d.browsers()}))
}

async fn api_remove_browser(State(st): St, UrlPath(id): UrlPath<String>) -> ApiResult {
    let devs = devices(&st)?.clone();
    if id.len() != 8 || !blocking(move || devs.remove_browser(&id).map_err(StoreError::Io)).await? {
        return Err(ApiError::new(404, "no such browser"));
    }
    ok(json!({"ok": true}))
}

/// A paired device asks for a code, to pair another device or log in a browser.
async fn api_invite(State(st): St, headers: HeaderMap) -> ApiResult {
    device(&st, &headers)?;
    let code = devices(&st)?.new_code();
    ok(json!({"code": code, "minutes": CODE_LIFE.as_secs() / 60}))
}

/// {tex, lua} -> the PDF (application/pdf), or {ok: false, engine, log} as JSON. For devices
/// without TeX.
async fn api_latex(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    if let Err(e) = device(&st, &headers) {
        drain(body).await;
        return Err(e);
    }
    let b = json_body(&headers, body, crate::app::MAX_JSON).await?;
    let Some(tex) = b.get("tex").and_then(Value::as_str) else {
        return Err(ApiError::new(400, "tex missing"));
    };
    let lua = b.get("lua").and_then(Value::as_bool).unwrap_or(false);
    let tmp = tempfile::Builder::new().prefix("paigares-remote-").tempdir().map_err(|e| ApiError::new(500, e.to_string()))?;
    let path = tmp.path().join("doc.tex");
    tokio::fs::write(&path, tex).await.map_err(|e| ApiError::new(500, e.to_string()))?;
    let r = crate::export::compile_pdf(&path, lua, &st.static_dir, crate::export::TIMEOUT).await;
    if r.get("ok").and_then(Value::as_bool) != Some(true) {
        let mut r = r;
        if let Some(o) = r.as_object_mut() {
            o.remove("pdf");
        }
        return ok(r);
    }
    let pdf = tokio::fs::read(tmp.path().join("doc.pdf")).await.map_err(|e| ApiError::new(500, e.to_string()))?;
    let engine = r.get("engine").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut resp = (StatusCode::OK, pdf).into_response();
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/pdf"));
    if let Ok(v) = header::HeaderValue::from_str(&engine) {
        h.insert("x-engine", v);
    }
    Ok(resp)
}

async fn api_remove_device(State(st): St, UrlPath(dev): UrlPath<u32>) -> ApiResult {
    let devs = devices(&st)?.clone();
    if !blocking(move || devs.remove(dev).map_err(StoreError::Io)).await? {
        return Err(ApiError::new(404, "no such device"));
    }
    ok(json!({"ok": true}))
}

/// {code, name} -> {server, device, token}
async fn api_pair(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    let devs = devices(&st)?.clone();
    let b = json_body(&headers, body, 4096).await?;
    let code = b.get("code").and_then(Value::as_str).unwrap_or("").to_owned();
    let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let paired = blocking(move || devs.pair(&code, &name).map_err(StoreError::Io)).await?;
    let Some((dev, token)) = paired else {
        return Err(ApiError::new(403, "wrong or expired code: make a new one on the server"));
    };
    ok(json!({"server": st.replica.id(), "device": dev, "token": token}))
}

async fn api_hello(State(st): St, headers: HeaderMap) -> ApiResult {
    let dev = device(&st, &headers)?;
    let latex = crate::export::engine_name(false).is_some();
    ok(json!({"server": st.replica.id(), "device": dev, "version": st.version, "ai": st.recognizer.is_some(), "latex": latex}))
}

#[derive(Deserialize)]
struct BookOps {
    book: String,
    ops: Vec<Op>,
}

/// {books: [{book, ops}]} -> {applied}
async fn api_push(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    if let Err(e) = device(&st, &headers) {
        drain(body).await;
        return Err(e);
    }
    let b = json_body(&headers, body, MAX_NOTEBOOK).await?;
    let books: Vec<BookOps> = serde_json::from_value(b.get("books").cloned().unwrap_or(json!([])))
        .map_err(|e| ApiError::new(400, format!("books: {e}")))?;
    let replica = st.replica.clone();
    let applied = blocking(move || {
        let mut n = 0;
        for b in books {
            n += replica.apply(&b.book, &b.ops)?;
        }
        Ok(n)
    })
    .await?;
    ok(json!({"applied": applied}))
}

#[derive(Deserialize)]
struct PullQuery {
    since: Option<u64>,
    limit: Option<usize>,
}

/// ?since=seq -> {server, upto, entries: [{seq, book, op}], more}; since=0 (or missing) gives every
/// notebook whole: {server, upto, books: [{book, ops}]}; a since the server never reached (it lost
/// its data, or it is another server) gives {server, reset: true}.
async fn api_pull(State(st): St, headers: HeaderMap, Query(q): Query<PullQuery>) -> ApiResult {
    let dev = device(&st, &headers)?;
    let since = q.since.unwrap_or(0);
    let limit = q.limit.unwrap_or(PULL_LIMIT).clamp(1, PULL_LIMIT);
    let replica = st.replica.clone();
    let server = replica.id();
    blocking(move || {
        if since == 0 {
            let (books, upto) = replica.snapshot()?;
            let books: Vec<Value> = books.into_iter().map(|(book, ops)| json!({"book": book, "ops": ops})).collect();
            return Ok(json!({"server": server, "upto": upto, "books": books}));
        }
        if since > replica.last_seq() {
            return Ok(json!({"server": server, "reset": true}));
        }
        let (entries, upto) = replica.log_since(since, Some(dev), limit);
        Ok(json!({"server": server, "upto": upto, "entries": entries, "more": upto < replica.last_seq()}))
    })
    .await
    .and_then(ok)
}

fn book_folder(st: &AppState, book: &str) -> Result<PathBuf, ApiError> {
    if !is_book_id(book) {
        return Err(ApiError::new(404, "unknown address"));
    }
    let slug = st.replica.slug_of(book).ok_or_else(|| ApiError::new(404, "no such notebook"))?;
    Ok(st.replica.store.folder(&slug)?.join("files"))
}

/// A stored PDF's name: the first 20 hex digits of its SHA-256, then .pdf.
fn is_file_name(name: &str) -> bool {
    name.len() == 24 && name.ends_with(".pdf") && name[..20].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

async fn api_files(State(st): St, headers: HeaderMap, UrlPath(book): UrlPath<String>) -> ApiResult {
    device(&st, &headers)?;
    let dir = book_folder(&st, &book)?;
    let mut names: Vec<String> = match fs::read_dir(&dir) {
        Ok(rd) => rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| is_file_name(n)).collect(),
        Err(_) => vec![],
    };
    names.sort();
    ok(json!({"files": names}))
}

async fn api_file_get(State(st): St, headers: HeaderMap, UrlPath((book, name)): UrlPath<(String, String)>) -> ApiResult {
    device(&st, &headers)?;
    if !is_file_name(&name) {
        return Err(ApiError::new(404, "not found"));
    }
    let f = book_folder(&st, &book)?.join(&name);
    send_file(&f, "application/pdf", &[], "no-store", true, &headers).await
}

/// The raw PDF; it is kept only if its SHA-256 matches its name.
async fn api_file_put(State(st): St, headers: HeaderMap, UrlPath((book, name)): UrlPath<(String, String)>, body: Body) -> ApiResult {
    let dir = match device(&st, &headers).and_then(|_| book_folder(&st, &book)) {
        Ok(d) if is_file_name(&name) => d,
        Ok(_) => {
            drain(body).await;
            return Err(ApiError::new(404, "not found"));
        }
        Err(e) => {
            drain(body).await;
            return Err(e);
        }
    };
    let (tmp, digest) = pdf_body(&headers, body, &dir).await?;
    if !digest.starts_with(&name[..20]) {
        return Err(ApiError::new(400, "the file does not match its name"));
    }
    let target = dir.join(&name);
    blocking(move || {
        if !target.is_file() {
            tmp.persist(&target).map_err(|e| StoreError::Io(e.error))?;
        }
        Ok(())
    })
    .await?;
    Ok(json_response(StatusCode::CREATED, &json!({"name": name})))
}

/// Recognition for devices without models: the same as /api/recognize here.
async fn api_recognize(State(st): St, headers: HeaderMap, body: Body) -> ApiResult {
    if let Err(e) = device(&st, &headers) {
        drain(body).await;
        return Err(e);
    }
    if st.recognizer.is_none() {
        drain(body).await;
        return Err(ApiError::new(503, "the home server reads no handwriting: start it with --ai"));
    }
    crate::app::recognize(&st, &headers, body).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_codes() {
        let tmp = tempfile::tempdir().unwrap();
        let d = Devices::open(tmp.path().join("devices.json")).unwrap();
        let code = d.new_code();
        assert_eq!((code.len(), &code[4..5]), (9, "-"));
        assert!(d.pair("WRONG-CODE", "x").unwrap().is_none());
        let (dev, token) = d.pair(&code.to_lowercase().replace('-', ""), " Tablet ").unwrap().unwrap();
        assert_eq!(dev, 1);
        assert!(d.pair(&code, "again").unwrap().is_none(), "a code works once");
        assert_eq!(d.check(&token), Some(1));
        assert_eq!(d.check("nope"), None);
        let (dev2, _) = d.pair(&d.new_code(), "").unwrap().unwrap();
        assert_eq!(dev2, 2);
        assert_eq!(d.list()[0]["name"], "Tablet");
        assert_eq!(d.list()[1]["name"], "Device 2");
        let again = Devices::open(tmp.path().join("devices.json")).unwrap();
        assert_eq!(again.check(&token), Some(1), "kept on disk, as a hash");
        assert!(!fs::read_to_string(tmp.path().join("devices.json")).unwrap().contains(&token));
        assert!(again.remove(1).unwrap());
        assert_eq!(again.check(&token), None);
        let (dev3, _) = again.pair(&again.new_code(), "").unwrap().unwrap();
        assert_eq!(dev3, 3, "a removed device's number is not given out again");
        let c = again.new_code();
        for _ in 0..MAX_FAILED_PAIRINGS {
            let _ = again.pair("AAAA-AAAA", "");
        }
        assert!(again.pair(&c, "").unwrap().is_none(), "guessing voids the codes");
        assert!(is_file_name("0123456789abcdef0123.pdf") && !is_file_name("../x.pdf"));
        let token = again.pair_browser(&again.new_code(), "Laptop").unwrap().unwrap();
        assert!(again.check_browser(&token) && !again.check_browser("nope") && !again.check_browser(""));
        assert!(again.pair_browser("AAAA-AAAA", "").unwrap().is_none());
        let id = again.browsers()[0]["id"].as_str().unwrap().to_owned();
        assert_eq!(again.list().len(), 2, "a browser is no device");
        assert!(again.remove_browser(&id).unwrap() && !again.check_browser(&token));
    }
}
