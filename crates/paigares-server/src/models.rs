//! The two recognition models, each served by its own llama-server (llama.cpp, MIT).
//!
//! text: Qwen3-VL-2B-Instruct (Apache-2.0) reads lines of German or English notes with math in between.
//! math: Uni-MuMER-Qwen3-VL-2B (Apache-2.0), trained on handwritten formulas, re-reads lines that are
//!       only a formula.
//!
//! Paigares starts the servers itself and stops them when it exits (and when a [`Model`] is dropped).
//! If one is already running on its port with the right model (started by hand, say), it is used as
//! it is.
//!
//! Ported from server/models.py.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::export::{is_executable, which};

pub const HF: &str = "https://huggingface.co";

/// How long a started llama-server may take to load its model.
pub const START_TIMEOUT: Duration = Duration::from_secs(600);
/// chat()'s default: for the answer, and for the model to become ready first.
pub const CHAT_TIMEOUT: Duration = Duration::from_secs(180);
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
/// After SIGTERM, how long llama-server gets before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Text,
    Math,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Text => "text",
            Role::Math => "math",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One model of a set: its Hugging Face repository, the model file and the image projector, with sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFiles {
    pub repo: &'static str,
    pub model: &'static str,
    pub model_bytes: u64,
    pub mmproj: &'static str,
    pub mmproj_bytes: u64,
}

const QWEN: &str = "Qwen/Qwen3-VL-2B-Instruct-GGUF";
const UNIMUMER: &str = "mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF";

/// Which files make up each size, as (size, text model, math model); "standard" reads best, "small"
/// needs about half the memory.
pub const MODEL_SETS: [(&str, ModelFiles, ModelFiles); 2] = [
    (
        "standard",
        ModelFiles {
            repo: QWEN,
            model: "Qwen3VL-2B-Instruct-Q8_0.gguf",
            model_bytes: 1834427424,
            mmproj: "mmproj-Qwen3VL-2B-Instruct-F16.gguf",
            mmproj_bytes: 819394848,
        },
        ModelFiles {
            repo: UNIMUMER,
            model: "Uni-MuMER-Qwen3-VL-2B.Q8_0.gguf",
            model_bytes: 1834428608,
            mmproj: "Uni-MuMER-Qwen3-VL-2B.mmproj-f16.gguf",
            mmproj_bytes: 819395616,
        },
    ),
    (
        "small",
        ModelFiles {
            repo: QWEN,
            model: "Qwen3VL-2B-Instruct-Q4_K_M.gguf",
            model_bytes: 1107409952,
            mmproj: "mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf",
            mmproj_bytes: 445053216,
        },
        ModelFiles {
            repo: UNIMUMER,
            model: "Uni-MuMER-Qwen3-VL-2B.Q4_K_M.gguf",
            model_bytes: 1107411136,
            mmproj: "Uni-MuMER-Qwen3-VL-2B.mmproj-Q8_0.gguf",
            mmproj_bytes: 445053984,
        },
    ),
];

/// Earlier names of the sets (Paigares started out in German): still accepted on the command line and
/// in the config.
pub const SIZE_ALIASES: [(&str, &str); 1] = [("klein", "small")];

/// The names of the sets, for the command line's choices.
pub fn sizes() -> impl Iterator<Item = &'static str> {
    MODEL_SETS.iter().map(|(size, _, _)| *size)
}

/// A set's name; the German version's names ("klein") still work.
pub fn size_name(size: &str) -> &str {
    SIZE_ALIASES.iter().find(|(old, _)| *old == size).map_or(size, |(_, new)| new)
}

/// The files of one model of a set; None for a size that does not exist (aliases are not resolved).
pub fn model_files(role: Role, size: &str) -> Option<&'static ModelFiles> {
    let (_, text, math) = MODEL_SETS.iter().find(|(s, _, _)| *s == size)?;
    Some(match role {
        Role::Text => text,
        Role::Math => math,
    })
}

/// [(url, filename, bytes)] for one model of a set.
pub fn files_for(role: Role, size: &str) -> Option<Vec<(String, String, u64)>> {
    let f = model_files(role, size)?;
    let url = |name: &str| format!("{HF}/{}/resolve/main/{name}", f.repo);
    Some(vec![
        (url(f.model), f.model.to_string(), f.model_bytes),
        (url(f.mmproj), f.mmproj.to_string(), f.mmproj_bytes),
    ])
}

/// llama-server flags per model. Uni-MuMER saw 65,536 to 262,144 px images in training (64 to 256
/// tokens). --poll 0: idle threads sleep instead of spinning, so the two servers do not slow each
/// other down.
pub fn flags(role: Role) -> &'static [&'static str] {
    match role {
        Role::Text => &["-c", "4096", "--image-max-tokens", "1024", "--poll", "0"],
        Role::Math => &["-c", "2048", "--image-min-tokens", "64", "--image-max-tokens", "256", "--poll", "0"],
    }
}

pub fn find_llama_server(hint: Option<&Path>) -> Option<PathBuf> {
    let env = std::env::var_os("PAIGARES_LLAMA_SERVER").map(PathBuf::from);
    for c in [hint.map(Path::to_path_buf), env].into_iter().flatten() {
        if c.is_file() && is_executable(&c) {
            return Some(fs::canonicalize(&c).unwrap_or(c));
        }
    }
    if let Some(p) = ["llama-server", "llama.cpp-server"].into_iter().find_map(which) {
        return Some(p);
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"));
    [data.join("paigares/llama.cpp/build/bin"), "/usr/local/bin".into(), "/opt/llama.cpp/bin".into()]
        .into_iter()
        .map(|d| d.join("llama-server"))
        .find(|p| p.is_file())
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// A model is not ready or did not answer (Python's ModelError; the API answers 503).
    #[error("{0}")]
    Unavailable(String),
    /// What the caller sent cannot be read: a bad image, an unknown kind or mode (Python's
    /// ValueError; the API answers 400).
    #[error("{0}")]
    BadRequest(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Missing,
    Stopped,
    Starting,
    Ready,
    Error,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Missing => "missing",
            State::Stopped => "stopped",
            State::Starting => "starting",
            State::Ready => "ready",
            State::Error => "error",
        }
    }
}

struct Shared {
    state: State,
    detail: String,
    proc: Option<Child>,
}

/// One llama-server: started, watched until it answers, asked, stopped. Shared as `Arc<Model>`.
pub struct Model {
    pub role: Role,
    pub model_path: PathBuf,
    pub mmproj_path: PathBuf,
    pub port: u16,
    pub binary: Option<PathBuf>,
    pub log_path: PathBuf,
    pub extra: Vec<String>,
    shared: Mutex<Shared>,
    /// start() runs once at a time: it probes the port before deciding to spawn.
    start_lock: tokio::sync::Mutex<()>,
    http: reqwest::Client,
}

impl Model {
    pub fn new(
        role: Role,
        model_path: PathBuf,
        mmproj_path: PathBuf,
        port: u16,
        binary: Option<PathBuf>,
        log_path: PathBuf,
        extra: Vec<String>,
    ) -> Model {
        // llama-server is on this computer: never through a proxy from the environment
        let http = reqwest::Client::builder().no_proxy().build().unwrap_or_default();
        Model {
            role,
            model_path,
            mmproj_path,
            port,
            binary,
            log_path,
            extra,
            shared: Mutex::new(Shared { state: State::Stopped, detail: String::new(), proc: None }),
            start_lock: tokio::sync::Mutex::new(()),
            http,
        }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn state(&self) -> State {
        self.lock().state
    }

    pub fn detail(&self) -> String {
        self.lock().detail.clone()
    }

    /// The process id of the llama-server this model started, while it runs.
    pub fn pid(&self) -> Option<u32> {
        self.lock().proc.as_ref().map(Child::id)
    }

    /// llama-server's arguments (after the program itself).
    pub fn args(&self) -> Vec<String> {
        let mut a: Vec<String> = vec![
            "-m".into(),
            self.model_path.to_string_lossy().into_owned(),
            "--mmproj".into(),
            self.mmproj_path.to_string_lossy().into_owned(),
            "--host".into(),
            "127.0.0.1".into(),
            "--port".into(),
            self.port.to_string(),
            "-np".into(),
            "1".into(),
            "--no-webui".into(),
        ];
        a.extend(flags(self.role).iter().map(|f| f.to_string()));
        a.extend(self.extra.iter().cloned());
        a
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, state: State, detail: impl Into<String>) {
        let mut g = self.lock();
        g.state = state;
        g.detail = detail.into();
    }

    async fn get(&self, path: &str) -> Result<reqwest::Response, reqwest::Error> {
        self.http.get(format!("{}{path}", self.url())).timeout(PROBE_TIMEOUT).send().await
    }

    /// Some(true): our model answers on the port. Some(false): something else does. None: nothing there.
    async fn serving_us(&self) -> Option<bool> {
        let resp = self.get("/v1/models").await.ok()?;
        if !resp.status().is_success() {
            return Some(resp.status().as_u16() == 503); // 503: still loading
        }
        let data: Value = serde_json::from_slice(&resp.bytes().await.ok()?).ok()?;
        let list = data.get("data").or_else(|| data.get("models"));
        let ids: Vec<String> = list
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|m| format!("{} {}", py_str(m.get("id")), py_str(m.get("model"))))
            .collect();
        let ids = ids.join(" ");
        let name = self.model_path.file_name().unwrap_or_default().to_string_lossy();
        let stem = self.model_path.file_stem().unwrap_or_default().to_string_lossy();
        Some(ids.contains(name.as_ref()) || ids.contains(stem.as_ref()))
    }

    async fn healthy(&self) -> bool {
        match self.get("/health").await {
            Ok(r) if r.status().is_success() => {
                r.json::<Value>().await.is_ok_and(|v| v.get("status").and_then(Value::as_str) == Some("ok"))
            }
            _ => false,
        }
    }

    /// Start (in the background) unless it is up already. Safe to call again.
    pub async fn start(self: &Arc<Self>) {
        {
            let _one_at_a_time = self.start_lock.lock().await;
            if matches!(self.state(), State::Starting | State::Ready) {
                return;
            }
            if !(self.model_path.is_file() && self.mmproj_path.is_file()) {
                return self.set(State::Missing, "model files missing: paigares setup");
            }
            match self.serving_us().await {
                Some(false) => return self.set(State::Error, format!("port {} is taken by another program", self.port)),
                Some(true) => {}
                None => {
                    // one of ours that never answered goes before a new one starts (Python left it running)
                    let stale = self.lock().proc.take();
                    if let Some(mut stale) = stale {
                        let _ = tokio::task::spawn_blocking(move || stop_child(&mut stale)).await;
                    }
                    if let Err(detail) = self.spawn() {
                        return self.set(State::Error, detail);
                    }
                }
            }
            self.set(State::Starting, "");
        }
        tokio::spawn(watch_start(Arc::downgrade(self)));
    }

    fn spawn(&self) -> Result<(), String> {
        let Some(binary) = &self.binary else {
            return Err("llama-server not found (see README)".into());
        };
        let run = || -> std::io::Result<Child> {
            if let Some(dir) = self.log_path.parent() {
                fs::create_dir_all(dir)?;
            }
            let log = OpenOptions::new().create(true).append(true).open(&self.log_path)?;
            let mut cmd = Command::new(binary);
            cmd.args(self.args()).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
            // A session of its own (Python: start_new_session=True), so Ctrl+C in a terminal reaches
            // only Paigares, which then stops the server itself.
            #[cfg(unix)]
            // SAFETY: setsid() is async-signal-safe and touches no memory of the parent.
            unsafe {
                use std::os::unix::process::CommandExt;
                cmd.pre_exec(|| {
                    libc::setsid();
                    Ok(())
                });
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn()
        };
        let child = run().map_err(|e| format!("llama-server could not be started: {e}"))?;
        self.lock().proc = Some(child);
        Ok(())
    }

    /// The exit code once the started llama-server has ended (-signal when it was killed).
    fn exited(&self) -> Option<i32> {
        let mut g = self.lock();
        let status = g.proc.as_mut()?.try_wait().ok()??;
        Some(returncode(status))
    }

    /// Stop the llama-server this model started (SIGTERM, after 10 s SIGKILL). One started by hand
    /// is left running.
    pub async fn stop(&self) {
        let child = self.lock().proc.take();
        if let Some(mut child) = child {
            let _ = tokio::task::spawn_blocking(move || stop_child(&mut child)).await;
        }
        self.lock().state = State::Stopped;
    }

    pub async fn wait_ready(&self, timeout: Duration) -> bool {
        let t0 = Instant::now();
        while self.state() == State::Starting && t0.elapsed() < timeout {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        self.state() == State::Ready
    }

    /// One image and a prompt -> the model's reply and llama-server's timings
    /// ({prompt_n, predicted_n, ms}). Image first, as in Uni-MuMER's training.
    pub async fn chat(
        &self,
        image_png_b64: &str,
        prompt: &str,
        system: Option<&str>,
        max_tokens: u32,
        timeout: Duration,
    ) -> Result<(String, Value), ModelError> {
        if self.state() != State::Ready && !self.wait_ready(timeout).await {
            let g = self.lock();
            let why = if g.detail.is_empty() { g.state.as_str() } else { g.detail.as_str() };
            return Err(ModelError::Unavailable(format!("{} model not ready: {why}", self.role)));
        }
        let mut msgs = Vec::new();
        if let Some(system) = system.filter(|s| !s.is_empty()) {
            msgs.push(json!({"role": "system", "content": system}));
        }
        msgs.push(json!({"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image_png_b64}")}},
            {"type": "text", "text": prompt},
        ]}));
        let body = json!({"messages": msgs, "temperature": 0, "max_tokens": max_tokens, "stream": false, "cache_prompt": true});
        let fail = |e: &dyn std::error::Error| ModelError::Unavailable(format!("{}: {}", self.role, error_chain(e)));
        let resp = self
            .http
            .post(format!("{}/v1/chat/completions", self.url()))
            .json(&body)
            .timeout(timeout)
            .send()
            .await
            .map_err(|e| fail(&e))?;
        let status = resp.status();
        let raw = resp.bytes().await.map_err(|e| fail(&e))?;
        if !status.is_success() {
            let head = &raw[..raw.len().min(300)];
            return Err(ModelError::Unavailable(format!("{}: HTTP {} {}", self.role, status.as_u16(), py_bytes_repr(head))));
        }
        let data: Value = serde_json::from_slice(&raw).map_err(|e| fail(&e))?;
        let message = data.pointer("/choices/0/message").filter(|m| m.is_object()).ok_or_else(|| {
            ModelError::Unavailable(format!("{}: no reply in llama-server's answer", self.role))
        })?;
        let text = message.get("content").and_then(Value::as_str).unwrap_or("").to_string();
        let t = data.get("timings").cloned().unwrap_or(Value::Null);
        let n = |k: &str| t.get(k).cloned().unwrap_or(Value::Null);
        let ms = |k: &str| t.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let ms = (ms("prompt_ms") + ms("predicted_ms")).round_ties_even() as i64;
        Ok((text, json!({"prompt_n": n("prompt_n"), "predicted_n": n("predicted_n"), "ms": ms})))
    }

    /// {state, detail, model, port} for /api/status. A model in error whose port now serves it (started
    /// by hand after Paigares gave up, say) counts as ready again.
    pub async fn status(&self) -> Value {
        let (state, has_proc) = {
            let g = self.lock();
            (g.state, g.proc.is_some())
        };
        if state == State::Error && !has_proc && self.serving_us().await == Some(true) {
            self.lock().state = State::Ready;
        }
        let g = self.lock();
        json!({
            "state": g.state.as_str(),
            "detail": g.detail,
            "model": self.model_path.file_name().unwrap_or_default().to_string_lossy(),
            "port": self.port,
        })
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let shared = self.shared.get_mut().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut child) = shared.proc.take() {
            stop_child(&mut child);
        }
    }
}

/// Watch a starting llama-server until it answers /health, exits, or ten minutes pass. Holds only a
/// weak reference, so dropping the model still stops its server.
async fn watch_start(model: Weak<Model>) {
    let t0 = Instant::now();
    while t0.elapsed() < START_TIMEOUT {
        let Some(m) = model.upgrade() else { return };
        if m.state() != State::Starting {
            return; // stopped meanwhile
        }
        if let Some(code) = m.exited() {
            let detail = format!("llama-server exited (code {code}), see {}", m.log_path.display());
            return set_if_starting(&m, State::Error, detail);
        }
        if m.healthy().await {
            return set_if_starting(&m, State::Ready, "");
        }
        drop(m);
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    if let Some(m) = model.upgrade() {
        set_if_starting(&m, State::Error, "llama-server did not start");
    }
}

fn set_if_starting(m: &Model, state: State, detail: impl Into<String>) {
    let mut g = m.lock();
    if g.state == State::Starting {
        g.state = state;
        g.detail = detail.into();
    }
}

fn stop_child(child: &mut Child) {
    if !matches!(child.try_wait(), Ok(None)) {
        return; // ended (and reaped) already
    }
    #[cfg(unix)]
    // SAFETY: kill() has no memory effects; the pid is our child, not yet reaped, so not reused.
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(not(unix))]
    let _ = child.kill();
    let t0 = Instant::now();
    while matches!(child.try_wait(), Ok(None)) && t0.elapsed() < STOP_GRACE {
        std::thread::sleep(Duration::from_millis(50));
    }
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Python's Popen.returncode: the exit code, or minus the signal that ended the process.
fn returncode(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.code().unwrap_or_else(|| -status.signal().unwrap_or(0))
    }
    #[cfg(not(unix))]
    status.code().unwrap_or(-1)
}

/// Python's str() of a JSON value; a missing key is "".
fn py_str(v: Option<&Value>) -> String {
    match v {
        None => String::new(),
        Some(Value::Null) => "None".into(),
        Some(Value::Bool(b)) => (if *b { "True" } else { "False" }).into(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

/// Python's repr() of bytes, as in the error message for an HTTP error.
fn py_bytes_repr(b: &[u8]) -> String {
    let quote = if b.contains(&b'\'') && !b.contains(&b'"') { b'"' } else { b'\'' };
    let mut s = String::from("b");
    s.push(quote as char);
    for &c in b {
        match c {
            b'\\' => s.push_str("\\\\"),
            b'\t' => s.push_str("\\t"),
            b'\n' => s.push_str("\\n"),
            b'\r' => s.push_str("\\r"),
            c if c == quote => {
                s.push('\\');
                s.push(c as char);
            }
            0x20..=0x7e => s.push(c as char),
            c => s.push_str(&format!("\\x{c:02x}")),
        }
    }
    s.push(quote as char);
    s
}

/// An error with its causes: reqwest's own message leaves out why a connection failed.
fn error_chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        s.push_str(&format!(": {c}"));
        cause = c.source();
    }
    s
}

#[cfg(test)]
pub(crate) mod fake {
    //! A stand-in for llama-server: /health, /v1/models and chat completions with scripted replies.

    use std::sync::atomic::{AtomicU16, Ordering};
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::body::Bytes;
    use axum::extract::State;
    use axum::http::{Method, StatusCode, Uri};
    use axum::response::{IntoResponse, Response};
    use serde_json::{Value, json};

    pub struct Fake {
        model: String,
        replies: Vec<(String, String)>,
        pub calls: Mutex<Vec<Value>>,
        /// Status codes to answer with: /v1/models, /health and chat.
        pub models_status: AtomicU16,
        pub health_status: AtomicU16,
        pub chat_status: AtomicU16,
    }

    pub struct FakeLlama {
        pub port: u16,
        pub state: Arc<Fake>,
    }

    impl FakeLlama {
        pub async fn start(model: &str, replies: &[(&str, &str)]) -> FakeLlama {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
            FakeLlama::serve(listener, model, replies)
        }

        /// On a socket bound before: nothing answers on it until now.
        pub fn serve(listener: tokio::net::TcpListener, model: &str, replies: &[(&str, &str)]) -> FakeLlama {
            let port = listener.local_addr().expect("an address").port();
            let state = Arc::new(Fake {
                model: model.into(),
                replies: replies.iter().map(|(k, r)| (k.to_string(), r.to_string())).collect(),
                calls: Mutex::new(Vec::new()),
                models_status: AtomicU16::new(200),
                health_status: AtomicU16::new(200),
                chat_status: AtomicU16::new(200),
            });
            let app = Router::new().fallback(answer).with_state(state.clone());
            tokio::spawn(async move { axum::serve(listener, app).await });
            FakeLlama { port, state }
        }

        pub fn calls(&self) -> Vec<Value> {
            self.state.calls.lock().unwrap().clone()
        }

        pub fn clear(&self) {
            self.state.calls.lock().unwrap().clear();
        }
    }

    async fn answer(State(f): State<Arc<Fake>>, method: Method, uri: Uri, body: Bytes) -> Response {
        let code = |a: &AtomicU16| StatusCode::from_u16(a.load(Ordering::SeqCst)).unwrap();
        if method == Method::GET {
            if uri.path() == "/health" {
                return (code(&f.health_status), axum::Json(json!({"status": "ok"}))).into_response();
            }
            return (code(&f.models_status), axum::Json(json!({"data": [{"id": f.model}]}))).into_response();
        }
        let body: Value = serde_json::from_slice(&body).unwrap();
        f.calls.lock().unwrap().push(body.clone());
        if code(&f.chat_status) != StatusCode::OK {
            return (code(&f.chat_status), "boom 'x'").into_response();
        }
        let task = body["messages"].as_array().unwrap().last().unwrap()["content"][1]["text"].as_str().unwrap().to_string();
        let reply = f.replies.iter().find(|(k, _)| task.contains(k.as_str())).map_or("NONE", |(_, r)| r.as_str());
        let timings = json!({"prompt_n": 10, "predicted_n": 5, "prompt_ms": 1, "predicted_ms": 1});
        axum::Json(json!({"choices": [{"message": {"content": reply}}], "timings": timings})).into_response()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::Ordering;

    use super::fake::FakeLlama;
    use super::*;

    const TEXT_NAME: &str = "Qwen3VL-2B-Instruct-Q8_0.gguf";

    /// Model files that exist (contents do not matter) in a fresh folder.
    fn files(dir: &Path, name: &str) -> (PathBuf, PathBuf) {
        let (m, p) = (dir.join(name), dir.join("p"));
        fs::write(&m, b"x").unwrap();
        fs::write(&p, b"x").unwrap();
        (m, p)
    }

    fn model(dir: &Path, port: u16, binary: Option<PathBuf>) -> Arc<Model> {
        let (m, p) = files(dir, TEXT_NAME);
        Arc::new(Model::new(Role::Text, m, p, port, binary, dir.join("logs/text.log"), vec![]))
    }

    /// A port nothing listens on.
    fn closed_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    /// An executable shell script standing in for llama-server.
    fn script(dir: &Path, body: &str) -> PathBuf {
        let p = dir.join("fake-llama-server");
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn alive(pid: u32) -> bool {
        // SAFETY: signal 0 only checks that the process exists.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }

    #[test]
    fn file_lists() {
        let base = "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/main";
        assert_eq!(
            files_for(Role::Text, "standard").unwrap(),
            vec![
                (format!("{base}/Qwen3VL-2B-Instruct-Q8_0.gguf"), "Qwen3VL-2B-Instruct-Q8_0.gguf".into(), 1834427424),
                (format!("{base}/mmproj-Qwen3VL-2B-Instruct-F16.gguf"), "mmproj-Qwen3VL-2B-Instruct-F16.gguf".into(), 819394848),
            ]
        );
        let base = "https://huggingface.co/mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF/resolve/main";
        assert_eq!(
            files_for(Role::Math, "small").unwrap(),
            vec![
                (format!("{base}/Uni-MuMER-Qwen3-VL-2B.Q4_K_M.gguf"), "Uni-MuMER-Qwen3-VL-2B.Q4_K_M.gguf".into(), 1107411136),
                (format!("{base}/Uni-MuMER-Qwen3-VL-2B.mmproj-Q8_0.gguf"), "Uni-MuMER-Qwen3-VL-2B.mmproj-Q8_0.gguf".into(), 445053984),
            ]
        );
        let total: u64 = [Role::Text, Role::Math].iter().flat_map(|r| files_for(*r, "standard").unwrap()).map(|f| f.2).sum();
        assert_eq!(total, 5307646496);
        assert_eq!(sizes().collect::<Vec<_>>(), ["standard", "small"]);
        assert_eq!(files_for(Role::Text, "huge"), None);
    }

    /// GermanNamesTest.test_small_models_old_name, the part about the models.
    #[test]
    fn small_models_old_name() {
        assert_eq!(size_name("klein"), "small");
        assert_eq!(size_name("small"), "small");
        assert_eq!(size_name("standard"), "standard");
        assert_eq!(files_for(Role::Text, size_name("klein")).unwrap()[0].1, "Qwen3VL-2B-Instruct-Q4_K_M.gguf");
        assert_eq!(files_for(Role::Text, "klein"), None, "only through size_name, as in Python");
    }

    #[test]
    fn arguments() {
        let m = Model::new(
            Role::Text,
            "/m/a.gguf".into(),
            "/m/p.gguf".into(),
            8881,
            None,
            "/l".into(),
            vec!["-ngl".into(), "0".into()],
        );
        let want = "-m /m/a.gguf --mmproj /m/p.gguf --host 127.0.0.1 --port 8881 -np 1 --no-webui \
                    -c 4096 --image-max-tokens 1024 --poll 0 -ngl 0";
        assert_eq!(m.args().join(" "), want);
        let m = Model::new(Role::Math, "/m/b.gguf".into(), "/m/q.gguf".into(), 8882, None, "/l".into(), vec![]);
        let want = "-m /m/b.gguf --mmproj /m/q.gguf --host 127.0.0.1 --port 8882 -np 1 --no-webui \
                    -c 2048 --image-min-tokens 64 --image-max-tokens 256 --poll 0";
        assert_eq!(m.args().join(" "), want);
    }

    #[tokio::test]
    async fn starts_llama_server_and_stops_it() {
        let dir = tempfile::tempdir().unwrap();
        let argv = dir.path().join("argv");
        let bin = script(
            dir.path(),
            &format!(
                "echo to-stdout; echo to-stderr >&2\nfor a in \"$@\"; do echo \"$a\"; done > {argv:?}.tmp\n\
                 cut -d' ' -f6 /proc/$$/stat >> {argv:?}.tmp\nmv {argv:?}.tmp {argv:?}\nexec sleep 30"
            ),
        );
        let m = model(dir.path(), closed_port(), Some(bin));
        m.start().await;
        assert_eq!(m.state(), State::Starting);
        let pid = m.pid().expect("a process");
        for _ in 0..100 {
            if argv.exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let got = fs::read_to_string(&argv).unwrap();
        let mut lines: Vec<&str> = got.lines().collect();
        let sid = lines.pop().unwrap().trim().to_string();
        assert_eq!(lines, m.args(), "the arguments, one by one");
        assert_eq!(sid, pid.to_string(), "a session of its own");
        let log = fs::read_to_string(&m.log_path).unwrap();
        assert!(log.contains("to-stdout") && log.contains("to-stderr"), "{log}");
        m.start().await; // starting already: nothing happens
        assert_eq!(m.pid(), Some(pid));
        m.stop().await;
        assert_eq!((m.state(), m.pid()), (State::Stopped, None));
        assert!(!alive(pid), "llama-server stopped");
    }

    #[tokio::test]
    async fn drop_stops_llama_server() {
        let dir = tempfile::tempdir().unwrap();
        let m = model(dir.path(), closed_port(), Some(script(dir.path(), "exec sleep 30")));
        m.start().await;
        let pid = m.pid().unwrap();
        assert!(alive(pid));
        drop(m);
        assert!(!alive(pid));
    }

    /// Started again after it never answered: the old llama-server is stopped, a new one started.
    #[tokio::test]
    async fn restart_stops_the_stale_server() {
        let dir = tempfile::tempdir().unwrap();
        let m = model(dir.path(), closed_port(), Some(script(dir.path(), "exec sleep 30")));
        m.start().await;
        let old = m.pid().unwrap();
        m.set(State::Error, "llama-server did not start");
        m.start().await;
        let new = m.pid().unwrap();
        assert_ne!(old, new);
        assert!(!alive(old) && alive(new));
        assert_eq!(m.state(), State::Starting);
    }

    #[tokio::test]
    async fn early_exit_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let m = model(dir.path(), closed_port(), Some(script(dir.path(), "exit 3")));
        m.start().await;
        assert!(!m.wait_ready(Duration::from_secs(10)).await);
        assert_eq!(m.state(), State::Error);
        assert_eq!(m.detail(), format!("llama-server exited (code 3), see {}", m.log_path.display()));
    }

    #[tokio::test]
    async fn missing_files_and_binary() {
        let dir = tempfile::tempdir().unwrap();
        let m = Model::new(Role::Math, dir.path().join("nope.gguf"), dir.path().join("p"), 1, None, "/l".into(), vec![]);
        let m = Arc::new(m);
        m.start().await;
        assert_eq!(
            m.status().await,
            json!({"state": "missing", "detail": "model files missing: paigares setup", "model": "nope.gguf", "port": 1})
        );
        let m = model(dir.path(), closed_port(), None);
        m.start().await;
        assert_eq!((m.state(), m.detail()), (State::Error, "llama-server not found (see README)".into()));
        let err = m.chat("AAAA", "x", None, 256, Duration::from_secs(1)).await.unwrap_err();
        assert_eq!(err, ModelError::Unavailable("text model not ready: llama-server not found (see README)".into()));
        let m = model(dir.path(), closed_port(), None);
        let err = m.chat("AAAA", "x", None, 256, Duration::from_secs(1)).await.unwrap_err();
        assert_eq!(err.to_string(), "text model not ready: stopped");
    }

    #[tokio::test]
    async fn port_taken_by_another_program() {
        let dir = tempfile::tempdir().unwrap();
        let other = FakeLlama::start("some-other-model.gguf", &[]).await;
        let m = model(dir.path(), other.port, None);
        m.start().await;
        assert_eq!((m.state(), m.detail()), (State::Error, format!("port {} is taken by another program", other.port)));
        assert_eq!(m.status().await["state"], "error");
    }

    /// ServerTest.setUpClass and test_status_and_static: a llama-server already running with our
    /// model is used as it is.
    #[tokio::test]
    async fn uses_a_running_server() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLlama::start(TEXT_NAME, &[]).await;
        let m = model(dir.path(), fake.port, None);
        m.start().await;
        assert!(m.wait_ready(Duration::from_secs(10)).await, "{}", m.status().await);
        assert_eq!(m.pid(), None, "nothing started");
        assert_eq!(m.status().await, json!({"state": "ready", "detail": "", "model": TEXT_NAME, "port": fake.port}));
        let keys: Vec<String> = m.status().await.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["state", "detail", "model", "port"]);
    }

    #[tokio::test]
    async fn loading_server_counts_as_ours() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLlama::start("anything", &[]).await;
        fake.state.models_status.store(503, Ordering::SeqCst);
        fake.state.health_status.store(503, Ordering::SeqCst);
        let m = model(dir.path(), fake.port, None);
        m.start().await;
        assert_eq!(m.state(), State::Starting);
        assert!(!m.wait_ready(Duration::from_millis(700)).await);
        fake.state.health_status.store(200, Ordering::SeqCst);
        assert!(m.wait_ready(Duration::from_secs(10)).await);
    }

    /// An error with no process of ours, and then our model answers on the port: ready (the detail
    /// stays, as in Python).
    #[tokio::test]
    async fn status_notices_a_server_started_later() {
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let m = model(dir.path(), listener.local_addr().unwrap().port(), None);
        m.start().await; // the port does not answer yet: nothing there, and no llama-server to start
        assert_eq!(m.status().await["state"], "error");
        let _fake = FakeLlama::serve(listener, TEXT_NAME, &[]);
        let s = m.status().await;
        assert_eq!((s["state"].as_str(), s["detail"].as_str()), (Some("ready"), Some("llama-server not found (see README)")));
    }

    #[tokio::test]
    async fn chat_sends_what_python_sends() {
        let dir = tempfile::tempdir().unwrap();
        let fake = FakeLlama::start(TEXT_NAME, &[("line", "$x ^ 2$")]).await;
        let m = model(dir.path(), fake.port, None);
        m.start().await;
        assert!(m.wait_ready(Duration::from_secs(10)).await);
        let (text, timings) = m.chat("iVBO", "Transcribe this handwritten line.", Some("Rules ä"), 320, CHAT_TIMEOUT).await.unwrap();
        assert_eq!(text, "$x ^ 2$");
        assert_eq!(timings, json!({"prompt_n": 10, "predicted_n": 5, "ms": 2}));
        // json.dumps(body, separators=(",", ":"), ensure_ascii=False) of the Python body
        let want = r#"{"messages":[{"role":"system","content":"Rules ä"},{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:image/png;base64,iVBO"}},{"type":"text","text":"Transcribe this handwritten line."}]}],"temperature":0,"max_tokens":320,"stream":false,"cache_prompt":true}"#;
        assert_eq!(serde_json::to_string(&fake.calls()[0]).unwrap(), want);
        m.chat("iVBO", "x", Some(""), 256, CHAT_TIMEOUT).await.unwrap();
        assert_eq!(fake.calls()[1]["messages"].as_array().unwrap().len(), 1, "an empty system text is left out");
        fake.state.chat_status.store(500, Ordering::SeqCst);
        let err = m.chat("iVBO", "x", None, 256, CHAT_TIMEOUT).await.unwrap_err();
        assert_eq!(err.to_string(), "text: HTTP 500 b\"boom 'x'\"");
    }

    #[test]
    fn python_reprs() {
        assert_eq!(py_bytes_repr(b"a'b"), "b\"a'b\"");
        assert_eq!(py_bytes_repr(b"a'\"\\\n\x00\xff"), "b'a\\'\"\\\\\\n\\x00\\xff'");
        assert_eq!(py_str(Some(&json!(null))), "None");
        assert_eq!(py_str(Some(&json!(1.5))), "1.5");
        assert_eq!(py_str(None), "");
        assert_eq!((2.5f64).round_ties_even(), 2.0, "Python's round()");
    }

    #[test]
    fn llama_server_from_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let bin = script(dir.path(), "exit 0");
        assert_eq!(find_llama_server(Some(&bin)), Some(fs::canonicalize(&bin).unwrap()));
        let plain = dir.path().join("not-executable");
        fs::write(&plain, b"x").unwrap();
        assert_ne!(find_llama_server(Some(&plain)), Some(plain));
    }
}
