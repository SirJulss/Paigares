//! Sync over the network, a device's side: pairing with the home server, then sending this device's
//! changes and fetching everyone else's, every half minute and soon after each change. Also has the
//! server read handwriting (when it runs the models) and typeset LaTeX (when this device has no TeX).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::Router;
use paigares_core::replica::{Entry, Replica, Role};
use paigares_core::store::{StoreError, dumps, write_atomic};
use paigares_core::sync::Op;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::app::{ApiError, ApiResult, AppState, json_body, ok};

const PUSH_BATCH: usize = 2000;
const EVERY: Duration = Duration::from_secs(30);
const SETTLE: Duration = Duration::from_millis(1500);
pub const DEFAULT_PORT: u16 = 8765;

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("this device is not paired with a server")]
    NotPaired,
    #[error("{1}")]
    Server(u16, String),
    #[error("cannot reach the server: {0}")]
    Net(String),
    #[error("{0}")]
    Local(String),
}

impl From<io::Error> for SyncError {
    fn from(e: io::Error) -> Self {
        SyncError::Local(e.to_string())
    }
}

impl From<StoreError> for SyncError {
    fn from(e: StoreError) -> Self {
        SyncError::Local(e.to_string())
    }
}

impl From<SyncError> for ApiError {
    fn from(e: SyncError) -> Self {
        match e {
            SyncError::Server(code, m) => ApiError::new(if code == 401 || code == 403 { code } else { 502 }, m),
            SyncError::NotPaired => ApiError::new(409, e.to_string()),
            e => ApiError::new(503, e.to_string()),
        }
    }
}

/// The server this device is paired with, kept in `.sync/server.json` (only readable by its user).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Remote {
    pub url: String,
    pub token: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize)]
struct Status {
    #[serde(rename = "lastSync")]
    last_sync: Option<String>,
    error: Option<String>,
    busy: bool,
    /// Does the server run the models? None until it said so.
    #[serde(rename = "serverAi")]
    server_ai: Option<bool>,
}

pub struct SyncClient {
    replica: Arc<Replica>,
    http: reqwest::Client,
    path: PathBuf,
    remote: Mutex<Option<Remote>>,
    status: Mutex<Status>,
    running: tokio::sync::Mutex<()>,
    wake: Arc<tokio::sync::Notify>,
}

/// "nas", "100.64.0.3:8765", "http://nas.tail1234.ts.net:8765/" -> a base URL without a trailing
/// slash; without a scheme it is http on port 8765 unless a port is given.
pub fn server_url(input: &str) -> Result<String, SyncError> {
    let t = input.trim().trim_end_matches('/');
    if t.is_empty() {
        return Err(SyncError::Local("enter the server's address".into()));
    }
    let with_scheme = if t.contains("://") { t.to_owned() } else { format!("http://{t}") };
    let mut u = reqwest::Url::parse(&with_scheme).map_err(|e| SyncError::Local(format!("not an address: {e}")))?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
        return Err(SyncError::Local("the address must be http:// or https:// and a host name".into()));
    }
    if !t.contains("://") && u.port().is_none() {
        let _ = u.set_port(Some(DEFAULT_PORT));
    }
    Ok(u.as_str().trim_end_matches('/').to_owned())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Consecutive entries of the same book go together.
fn by_book(entries: Vec<Entry>) -> Vec<(String, Vec<Op>)> {
    let mut out: Vec<(String, Vec<Op>)> = vec![];
    for e in entries {
        match out.last_mut() {
            Some((b, ops)) if *b == e.book => ops.push(e.op),
            _ => out.push((e.book, vec![e.op])),
        }
    }
    out
}

async fn run_blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, SyncError> + Send + 'static) -> Result<T, SyncError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| SyncError::Local(e.to_string()))?
}

impl SyncClient {
    pub fn open(replica: Arc<Replica>) -> io::Result<Arc<SyncClient>> {
        let path = replica.store.root.join(".sync").join("server.json");
        let remote = match fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).ok(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(io::Error::other)?;
        let wake = Arc::new(tokio::sync::Notify::new());
        let w = wake.clone();
        replica.on_change(move || w.notify_one());
        Ok(Arc::new(SyncClient {
            replica,
            http,
            path,
            remote: Mutex::new(remote),
            status: Mutex::new(Status::default()),
            running: tokio::sync::Mutex::new(()),
            wake,
        }))
    }

    pub fn paired(&self) -> bool {
        lock(&self.remote).is_some()
    }

    pub fn status(&self) -> Value {
        let remote = lock(&self.remote).clone();
        let st = lock(&self.status).clone();
        json!({
            "role": self.replica.role(),
            "paired": remote.is_some(),
            "server": remote.as_ref().map(|r| r.url.clone()),
            "name": remote.as_ref().map(|r| r.name.clone()),
            "device": self.replica.device(),
            "pending": self.replica.log_since(0, None, usize::MAX).0.len(),
            "lastSync": st.last_sync,
            "error": st.error,
            "busy": st.busy,
            "serverAi": st.server_ai,
        })
    }

    /// Does the home server read handwriting? None: not known yet.
    pub fn server_ai(&self) -> Option<bool> {
        lock(&self.status).server_ai
    }

    pub fn last_error(&self) -> Option<String> {
        lock(&self.status).error.clone()
    }

    /// A pairing code from the server, for another device or a browser.
    pub async fn invite(&self) -> Result<Value, SyncError> {
        let remote = lock(&self.remote).clone().ok_or(SyncError::NotPaired)?;
        self.call(&remote, reqwest::Method::POST, "/api/sync/invite", None).await
    }

    /// Have the server typeset a .tex: Ok(Ok((pdf, engine))), or Ok(Err({ok: false, engine, log}))
    /// when TeX failed there.
    pub async fn latex(&self, tex: &str, lua: bool) -> Result<Result<(Vec<u8>, String), Value>, SyncError> {
        let remote = lock(&self.remote).clone().ok_or(SyncError::NotPaired)?;
        let r = self.http.post(format!("{}/api/sync/latex", remote.url)).bearer_auth(&remote.token).json(&json!({"tex": tex, "lua": lua})).send().await;
        let r = r.map_err(|e| SyncError::Net(if e.is_timeout() { "no answer in time".into() } else { e.without_url().to_string() }))?;
        let pdf = r.headers().get(reqwest::header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/pdf"));
        if r.status().is_success() && pdf {
            let engine = r.headers().get("x-engine").and_then(|v| v.to_str().ok()).unwrap_or("TeX").to_owned();
            let data = r.bytes().await.map_err(|e| SyncError::Net(e.to_string()))?;
            return Ok(Ok((data.to_vec(), engine)));
        }
        let v = answer(Ok(r)).await?;
        Ok(Err(v))
    }

    /// Pair with the server at `url` using a code it showed, then sync.
    pub async fn pair(&self, url: &str, code: &str, name: &str) -> Result<(), SyncError> {
        let url = server_url(url)?;
        let r = self.http.post(format!("{url}/api/sync/pair")).json(&json!({"code": code, "name": name})).send().await;
        let v = answer(r).await?;
        let (Some(dev), Some(token)) = (v["device"].as_u64(), v["token"].as_str()) else {
            return Err(SyncError::Local("the server gave an unexpected answer".into()));
        };
        let remote = Remote { url, token: token.to_owned(), name: name.to_owned() };
        let (replica, path, saved) = (self.replica.clone(), self.path.clone(), remote.clone());
        run_blocking(move || {
            write_atomic(&path, &dumps(&saved))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            }
            replica.set_role(Role::Device, dev as u32)?;
            replica.start_over()?;
            Ok(())
        })
        .await?;
        *lock(&self.remote) = Some(remote);
        self.sync_now().await
    }

    /// Stop syncing with the server; the notebooks stay on this device.
    pub async fn forget(&self) -> Result<(), SyncError> {
        let (replica, path) = (self.replica.clone(), self.path.clone());
        run_blocking(move || {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
            replica.set_role(Role::Alone, 0)?;
            Ok(())
        })
        .await?;
        *lock(&self.remote) = None;
        *lock(&self.status) = Status::default();
        Ok(())
    }

    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// Sync in the background: every half minute, and shortly after each change.
    pub fn spawn(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                let _ = tokio::time::timeout(EVERY, me.wake.notified()).await;
                if !me.paired() {
                    continue;
                }
                tokio::time::sleep(SETTLE).await;
                let _ = me.sync_now().await;
            }
        });
    }

    /// Send this device's changes, fetch the others', exchange imported PDFs.
    pub async fn sync_now(&self) -> Result<(), SyncError> {
        let _one = self.running.lock().await;
        lock(&self.status).busy = true;
        let r = self.sync_inner().await;
        let mut st = lock(&self.status);
        st.busy = false;
        match &r {
            Ok(()) => {
                st.last_sync = Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string());
                st.error = None;
            }
            Err(e) => st.error = Some(e.to_string()),
        }
        r
    }

    async fn sync_inner(&self) -> Result<(), SyncError> {
        let remote = lock(&self.remote).clone().ok_or(SyncError::NotPaired)?;
        let hello = self.call(&remote, reqwest::Method::GET, "/api/sync/hello", None).await?;
        lock(&self.status).server_ai = hello.get("ai").and_then(Value::as_bool);
        let mut touched = BTreeSet::new();
        for _round in 0..3 {
            self.push(&remote, &mut touched).await?;
            if self.pull(&remote, &mut touched).await? {
                for book in touched {
                    self.files(&remote, &book).await?;
                }
                return Ok(());
            }
        }
        Err(SyncError::Local("the server keeps starting over; try again later".into()))
    }

    async fn push(&self, remote: &Remote, touched: &mut BTreeSet<String>) -> Result<(), SyncError> {
        loop {
            let (entries, upto) = self.replica.log_since(0, None, PUSH_BATCH);
            if entries.is_empty() {
                return Ok(());
            }
            let books: Vec<Value> = by_book(entries)
                .into_iter()
                .map(|(book, ops)| {
                    touched.insert(book.clone());
                    json!({"book": book, "ops": ops})
                })
                .collect();
            self.call(remote, reqwest::Method::POST, "/api/sync/push", Some(json!({"books": books}))).await?;
            let replica = self.replica.clone();
            run_blocking(move || Ok(replica.ack(upto)?)).await?;
        }
    }

    /// Fetch what others changed; false if the server is new to this device and everything has to
    /// be sent again first.
    async fn pull(&self, remote: &Remote, touched: &mut BTreeSet<String>) -> Result<bool, SyncError> {
        loop {
            let (server, since) = self.replica.pulled();
            let since = if server.is_some() { since } else { 0 };
            let v = self.call(remote, reqwest::Method::GET, &format!("/api/sync/pull?since={since}"), None).await?;
            let sid = v["server"].as_str().unwrap_or("").to_owned();
            if server.as_deref().is_some_and(|s| s != sid) || v["reset"] == json!(true) {
                let replica = self.replica.clone();
                run_blocking(move || Ok(replica.start_over()?)).await?;
                return Ok(false);
            }
            let upto = v["upto"].as_u64().unwrap_or(0);
            let groups: Vec<(String, Vec<Op>)> = if let Some(books) = v.get("books") {
                serde_json::from_value::<Vec<BookOps>>(books.clone()).map_err(|e| SyncError::Local(e.to_string()))?.into_iter().map(|b| (b.book, b.ops)).collect()
            } else {
                by_book(serde_json::from_value(v["entries"].clone()).map_err(|e| SyncError::Local(e.to_string()))?)
            };
            touched.extend(groups.iter().map(|(b, _)| b.clone()));
            let more = v["more"] == json!(true);
            let replica = self.replica.clone();
            run_blocking(move || {
                for (book, ops) in groups {
                    replica.apply(&book, &ops)?;
                }
                replica.set_pulled(&sid, upto)?;
                Ok(())
            })
            .await?;
            if !more {
                return Ok(true);
            }
        }
    }

    /// Imported PDFs are named by their content: whatever one side lacks, the other sends.
    async fn files(&self, remote: &Remote, book: &str) -> Result<(), SyncError> {
        let Some(slug) = self.replica.slug_of(book) else { return Ok(()) };
        let dir = self.replica.store.root.join(&slug).join("files");
        let theirs = match self.call(remote, reqwest::Method::GET, &format!("/api/sync/books/{book}/files"), None).await {
            Ok(v) => v["files"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect::<BTreeSet<_>>(),
            Err(SyncError::Server(404, _)) => return Ok(()),
            Err(e) => return Err(e),
        };
        let mine: BTreeSet<String> = fs::read_dir(&dir)
            .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.len() == 24 && n.ends_with(".pdf")).collect())
            .unwrap_or_default();
        for name in mine.difference(&theirs) {
            let data = tokio::fs::read(dir.join(name)).await?;
            let r = self
                .http
                .put(format!("{}/api/sync/books/{book}/files/{name}", remote.url))
                .bearer_auth(&remote.token)
                .header(reqwest::header::CONTENT_TYPE, "application/pdf")
                .body(data)
                .send()
                .await;
            answer(r).await?;
        }
        for name in theirs.difference(&mine) {
            if !(name.len() == 24 && name.ends_with(".pdf") && name[..20].bytes().all(|b| b.is_ascii_hexdigit())) {
                continue;
            }
            let r = self.http.get(format!("{}/api/sync/books/{book}/files/{name}", remote.url)).bearer_auth(&remote.token).send().await;
            let r = r.map_err(|e| SyncError::Net(e.to_string()))?;
            if !r.status().is_success() {
                continue;
            }
            let data = r.bytes().await.map_err(|e| SyncError::Net(e.to_string()))?;
            if !hex::encode(Sha256::digest(&data)).starts_with(&name[..20]) {
                continue;
            }
            let target = dir.join(name);
            run_blocking(move || Ok(write_atomic(&target, &data)?)).await?;
        }
        Ok(())
    }

    /// Have the server read handwriting: the same request and answer as /api/recognize.
    pub async fn recognize(&self, body: &serde_json::Map<String, Value>) -> Result<Value, SyncError> {
        let remote = lock(&self.remote).clone().ok_or(SyncError::NotPaired)?;
        self.call(&remote, reqwest::Method::POST, "/api/sync/recognize", Some(Value::Object(body.clone()))).await
    }

    async fn call(&self, remote: &Remote, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value, SyncError> {
        let mut req = self.http.request(method, format!("{}{path}", remote.url)).bearer_auth(&remote.token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        answer(req.send().await).await
    }
}

#[derive(Deserialize)]
struct BookOps {
    book: String,
    ops: Vec<Op>,
}

/// The JSON of a successful answer; the server's {"error": ...} otherwise.
async fn answer(r: reqwest::Result<reqwest::Response>) -> Result<Value, SyncError> {
    let r = r.map_err(|e| SyncError::Net(if e.is_timeout() { "no answer in time".into() } else { e.without_url().to_string() }))?;
    let code = r.status().as_u16();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if (200..300).contains(&code) {
        return Ok(v);
    }
    let msg = v["error"].as_str().map_or_else(|| format!("the server answered {code}"), str::to_owned);
    Err(SyncError::Server(code, msg))
}

// ------------------------------------------------------------------ the app's own addresses

/// For the window's settings: the sync state, pairing, syncing now, unpairing. Local only.
pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/sync/state", get(api_state))
        .route("/api/sync/connect", post(api_connect))
        .route("/api/sync/now", post(api_now))
        .route("/api/sync/forget", post(api_forget))
}

fn client(st: &AppState) -> Result<&Arc<SyncClient>, ApiError> {
    st.client.as_ref().ok_or_else(|| ApiError::new(404, "this Paigares does not sync with a server"))
}

async fn api_state(State(st): State<Arc<AppState>>) -> ApiResult {
    match (&st.client, &st.devices) {
        (Some(c), _) => ok(c.status()),
        (None, Some(d)) => ok(json!({"role": "hub", "server": st.replica.id(), "devices": d.list()})),
        _ => ok(json!({"role": st.replica.role(), "paired": false})),
    }
}

/// {url, code, name}
async fn api_connect(State(st): State<Arc<AppState>>, headers: HeaderMap, body: Body) -> ApiResult {
    let b = json_body(&headers, body, 4096).await?;
    let s = |k: &str| b.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let c = client(&st)?;
    c.pair(&s("url"), &s("code"), &s("name")).await?;
    ok(c.status())
}

async fn api_now(State(st): State<Arc<AppState>>) -> ApiResult {
    let c = client(&st)?;
    c.sync_now().await?;
    ok(c.status())
}

async fn api_forget(State(st): State<Arc<AppState>>) -> ApiResult {
    let c = client(&st)?;
    c.forget().await?;
    ok(c.status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_addresses() {
        assert_eq!(server_url("nas").unwrap(), "http://nas:8765");
        assert_eq!(server_url(" 100.64.0.3:9000/ ").unwrap(), "http://100.64.0.3:9000");
        assert_eq!(server_url("https://nas.tail1234.ts.net").unwrap(), "https://nas.tail1234.ts.net");
        assert_eq!(server_url("http://nas.local:8765/").unwrap(), "http://nas.local:8765");
        assert!(server_url("").is_err() && server_url("ftp://x").is_err());
    }
}
