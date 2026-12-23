//! Runs `llama-server` as a child process and keeps it running (ADR-0012).
//!
//! The server starts when the first crop is read, listens on a unix socket in a directory only
//! this user can enter (loopback TCP with a random API key where there are no unix sockets or
//! the path is too long), runs at nice 10, and is started again when it has crashed. Five
//! failures within a minute open a circuit breaker for a minute, so a broken installation does
//! not spin.
//!
//! Thread count is a start flag of llama-server: max(1, cores / 2) during a pen session, all
//! cores otherwise. When that changes, the server is restarted before the next crop, never in
//! the middle of one.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use paigares_model::CancelToken;
use paigares_model::reading::ReaderFailure;

use crate::RecError;
use crate::http::{self, Endpoint, HttpError, Request};

/// How long a started llama-server may take to load its model (0.3's value).
pub const START_TIMEOUT: Duration = Duration::from_secs(600);
/// Failures within [`BREAKER_WINDOW`] that open the circuit breaker.
pub const BREAKER_FAILURES: usize = 5;
/// The window of the circuit breaker, and how long it stays open.
pub const BREAKER_WINDOW: Duration = Duration::from_secs(60);
/// Failures in a row, without a reply between them, after which the server counts as failing
/// ([`Supervisor::failing`]). One is a hiccup: the retry half a second later starts a new one.
pub const FAILING_AFTER: u32 = 2;
/// The log of llama-server starts over when it is larger than this.
const MAX_LOG: u64 = 4 << 20;
/// How long a server gets to end after a reply broke off, before its health is asked again.
const SUSPECT_GRACE: Duration = Duration::from_millis(250);
/// A unix socket path has to fit `sun_path` (104 bytes on macOS, 108 on Linux).
const MAX_SOCKET_PATH: usize = 100;
/// Where a package keeps the reader's llama-server and its libraries, inside the app's own
/// resource directory (`crates/app/tauri.llama.json`): never on the `PATH`, so it neither hides
/// nor meets a llama.cpp somebody installed.
const PACKAGED_DIR: &str = "llama";

/// How to reach the child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// A unix socket where there are unix sockets, else loopback TCP.
    Auto,
    /// Loopback TCP with an API key, also on unix.
    Tcp,
}

/// What the supervisor needs to start one model.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// The llama-server binary.
    pub binary: PathBuf,
    /// The weights.
    pub model: PathBuf,
    /// The image projector.
    pub mmproj: PathBuf,
    /// Flags from the manifest (runtime and model).
    pub args: Vec<String>,
    /// A directory for the socket, the log and the pid file; created for this user only.
    pub run_dir: PathBuf,
    /// Unix socket or TCP.
    pub transport: Transport,
    /// Logical cores to plan threads with.
    pub cores: usize,
    /// How long loading the model may take.
    pub start_timeout: Duration,
}

impl ServerConfig {
    /// A configuration with the defaults: transport by platform, the machine's cores, ten
    /// minutes to load.
    pub fn new(
        binary: PathBuf,
        model: PathBuf,
        mmproj: PathBuf,
        args: Vec<String>,
        run_dir: PathBuf,
    ) -> ServerConfig {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        ServerConfig {
            binary,
            model,
            mmproj,
            args,
            run_dir,
            transport: Transport::Auto,
            cores,
            start_timeout: START_TIMEOUT,
        }
    }
}

/// Threads for llama-server: half the cores while the pen is in use, all of them otherwise.
pub const fn threads_for(cores: usize, pen_session: bool) -> usize {
    if pen_session {
        let half = cores / 2;
        if half == 0 { 1 } else { half }
    } else if cores == 0 {
        1
    } else {
        cores
    }
}

/// Where a running server is reached.
#[derive(Clone, Debug)]
pub struct Access {
    /// The address.
    pub endpoint: Endpoint,
    /// The API key of a TCP server.
    pub key: Option<String>,
}

/// What the supervisor is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerState {
    /// Not started yet, or stopped.
    Stopped,
    /// Loading the model.
    Starting,
    /// Answering.
    Ready,
    /// The last start failed or the breaker is open; the text says why.
    Failed(String),
}

struct Running {
    child: Child,
    access: Access,
    threads: usize,
    /// `/health` has answered once.
    ready: bool,
    /// A reply broke off: the process may be dying.
    suspect: bool,
}

/// One llama-server child.
pub struct Supervisor {
    cfg: ServerConfig,
    /// Serialises starts and restarts; held while the model loads.
    start: Mutex<()>,
    /// The child; locked only briefly, so `stop` and `status` never wait for a start.
    running: Mutex<Option<Running>>,
    state: Mutex<ServerState>,
    failures: Mutex<Failures>,
    pen_session: AtomicBool,
    stopping: AtomicBool,
    starts: AtomicU64,
}

/// What went wrong with the server so far.
#[derive(Default)]
struct Failures {
    /// The last [`BREAKER_FAILURES`] failures, for the breaker.
    times: VecDeque<Instant>,
    /// Failures of the server since its last reply.
    in_a_row: u32,
    /// How it failed the last time.
    last: Option<ReaderFailure>,
}

/// Why there is no server.
struct NoServer {
    error: RecError,
    /// Set when the server itself is at fault, not a missing file, a cancelled crop or a stop.
    failure: Option<ReaderFailure>,
}

impl NoServer {
    fn failed(what: String, failure: ReaderFailure) -> NoServer {
        NoServer {
            error: RecError::Backend(what),
            failure: Some(failure),
        }
    }

    fn other(error: RecError) -> NoServer {
        NoServer {
            error,
            failure: None,
        }
    }
}

/// How a child that ended by itself failed: its exit code, or 128 and the signal's number.
fn ended(status: ExitStatus) -> ReaderFailure {
    #[cfg(unix)]
    let signal = std::os::unix::process::ExitStatusExt::signal(&status);
    #[cfg(not(unix))]
    let signal: Option<i32> = None;
    ReaderFailure::Exit {
        code: status.code().or(signal.map(|n| 128 + n)).unwrap_or(-1),
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Supervisor {
    /// A supervisor that has not started anything yet.
    ///
    /// The paths become absolute here, because llama-server runs in the directory of its binary
    /// ([`Supervisor::spawn`]) and not in ours.
    pub fn new(mut cfg: ServerConfig) -> Supervisor {
        for path in [
            &mut cfg.binary,
            &mut cfg.model,
            &mut cfg.mmproj,
            &mut cfg.run_dir,
        ] {
            if let Ok(absolute) = std::path::absolute(&*path) {
                *path = absolute;
            }
        }
        Supervisor {
            cfg,
            start: Mutex::new(()),
            running: Mutex::new(None),
            state: Mutex::new(ServerState::Stopped),
            failures: Mutex::default(),
            pen_session: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            starts: AtomicU64::new(0),
        }
    }

    /// The configuration.
    pub fn config(&self) -> &ServerConfig {
        &self.cfg
    }

    /// What the server is doing.
    pub fn state(&self) -> ServerState {
        lock(&self.state).clone()
    }

    /// How often a server was started.
    pub fn starts(&self) -> u64 {
        self.starts.load(Ordering::Relaxed)
    }

    /// The process id of the running child.
    pub fn pid(&self) -> Option<u32> {
        lock(&self.running).as_ref().map(|r| r.child.id())
    }

    /// Tells the supervisor whether the pen is in use. Never blocks: the thread count changes
    /// with the next crop.
    pub fn set_pen_session(&self, active: bool) {
        self.pen_session.store(active, Ordering::Relaxed);
    }

    fn set_state(&self, state: ServerState) {
        *lock(&self.state) = state;
    }

    /// Records a failure of the server (a crash, a failed start, no answer). `None` counts for
    /// the breaker only: a start that ended because the reader was stopped.
    fn note_failure(&self, failure: Option<ReaderFailure>) {
        let mut f = lock(&self.failures);
        f.times.push_back(Instant::now());
        while f.times.len() > BREAKER_FAILURES {
            f.times.pop_front();
        }
        if failure.is_some() {
            f.in_a_row = f.in_a_row.saturating_add(1);
            f.last = failure;
        }
    }

    /// The server replied to a crop: whatever failed before is over.
    pub fn note_reply(&self) {
        let mut f = lock(&self.failures);
        f.in_a_row = 0;
        f.last = None;
    }

    /// How the server failed the last time, once it failed [`FAILING_AFTER`] times without a
    /// reply between. Stays while the next one starts, until a crop gets its reply.
    pub fn failing(&self) -> Option<ReaderFailure> {
        let f = lock(&self.failures);
        f.last.filter(|_| f.in_a_row >= FAILING_AFTER)
    }

    /// `Some(seconds)` while the circuit breaker is open.
    fn breaker_open(&self) -> Option<u64> {
        let f = &lock(&self.failures).times;
        if f.len() < BREAKER_FAILURES {
            return None;
        }
        let (first, last) = (*f.front()?, *f.back()?);
        if last.duration_since(first) > BREAKER_WINDOW {
            return None;
        }
        let since = last.elapsed();
        (since < BREAKER_WINDOW).then(|| (BREAKER_WINDOW - since).as_secs().max(1))
    }

    /// Makes sure a server with the right thread count is answering, starting or restarting it
    /// if needed, and returns how to reach it. Blocks while the model loads; `cancel` ends the
    /// wait (the server keeps loading for the next crop).
    pub fn ensure_ready(&self, cancel: &CancelToken) -> Result<Access, RecError> {
        let _one_at_a_time = lock(&self.start);
        self.stopping.store(false, Ordering::Relaxed);
        self.let_a_suspect_end();
        let want = threads_for(self.cfg.cores, self.pen_session.load(Ordering::Relaxed));
        let mut waiting_for = None;
        {
            let mut running = lock(&self.running);
            if let Some(r) = running.as_mut() {
                match r.child.try_wait() {
                    Ok(None) if r.threads == want && r.ready => return Ok(r.access.clone()),
                    // still loading from a start whose crop was cancelled
                    Ok(None) if r.threads == want => waiting_for = Some(r.access.clone()),
                    Ok(None) => {}
                    // it ended by itself: a crash
                    Ok(Some(status)) => self.note_failure(Some(ended(status))),
                    Err(_) => self.note_failure(None),
                }
                if waiting_for.is_none()
                    && let Some(mut old) = running.take()
                {
                    stop_child(&mut old.child);
                    self.remove_socket(&old.access);
                }
            }
        }
        if waiting_for.is_none()
            && let Some(seconds) = self.breaker_open()
        {
            let why = format!("llama-server keeps failing; next try in {seconds} s");
            self.set_state(ServerState::Failed(why.clone()));
            return Err(RecError::Unavailable(why));
        }
        self.set_state(ServerState::Starting);
        let started = match waiting_for {
            Some(access) => match self.wait_ready(access, cancel) {
                // The server we were waiting for is gone (it crashed after a broken reply, or
                // while it was still loading): start a new one now.
                Err(NoServer {
                    failure: failure @ Some(ReaderFailure::Exit { .. }),
                    ..
                }) => {
                    self.note_failure(failure);
                    self.start(want).and_then(|a| self.wait_ready(a, cancel))
                }
                other => other,
            },
            None => self.start(want).and_then(|a| self.wait_ready(a, cancel)),
        };
        match started {
            Ok(access) => {
                self.set_state(ServerState::Ready);
                Ok(access)
            }
            Err(NoServer { error, failure }) => {
                if error == RecError::Cancelled {
                    return Err(error);
                }
                if !matches!(error, RecError::Unavailable(_)) {
                    self.note_failure(failure);
                }
                self.set_state(ServerState::Failed(error.to_string()));
                Err(error)
            }
        }
    }

    /// A reply broke off or the connection failed: the server may be dying. The next
    /// [`Supervisor::ensure_ready`] checks its health again instead of trusting it.
    pub fn suspect(&self) {
        if let Some(r) = lock(&self.running).as_mut() {
            r.ready = false;
            r.suspect = true;
        }
    }

    /// After a broken reply the process often is still on its way out and may even answer
    /// `/health` once more. Gives it a moment to end, so the check that follows sees it gone.
    fn let_a_suspect_end(&self) {
        let until = Instant::now() + SUSPECT_GRACE;
        loop {
            {
                let mut running = lock(&self.running);
                let Some(r) = running.as_mut().filter(|r| r.suspect) else {
                    return;
                };
                if !matches!(r.child.try_wait(), Ok(None)) || Instant::now() >= until {
                    r.suspect = false;
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Spawns a server.
    fn start(&self, threads: usize) -> Result<Access, NoServer> {
        let backend = |what: String| NoServer::failed(what, ReaderFailure::Start);
        for (what, path) in [
            ("llama-server", &self.cfg.binary),
            ("the model", &self.cfg.model),
            ("the image projector", &self.cfg.mmproj),
        ] {
            if !path.is_file() {
                let missing = RecError::Unavailable(format!("{what} is missing"));
                return Err(NoServer::other(missing));
            }
        }
        create_private_dir(&self.cfg.run_dir)
            .map_err(|e| backend(format!("cannot create the run directory: {e}")))?;
        self.reap_orphan();
        let access = self
            .choose_access()
            .map_err(|e| backend(format!("no address: {e}")))?;
        let child = self
            .spawn(threads, &access)
            .map_err(|e| backend(format!("llama-server could not be started: {e}")))?;
        self.starts.fetch_add(1, Ordering::Relaxed);
        let _ = fs::write(self.pid_file(), child.id().to_string());
        let running = Running {
            child,
            access: access.clone(),
            threads,
            ready: false,
            suspect: false,
        };
        *lock(&self.running) = Some(running);
        Ok(access)
    }

    /// Waits until the spawned server answers `/health`.
    fn wait_ready(&self, access: Access, cancel: &CancelToken) -> Result<Access, NoServer> {
        // Measured from here, not from the start of the process: a server that has run for an
        // hour and is only checked again gets the same patience as a new one.
        let waiting_since = Instant::now();
        let stopped = || NoServer::other(RecError::Backend("the reader was stopped".into()));
        let mut pause = Duration::from_millis(20);
        loop {
            if self.stopping.load(Ordering::Relaxed) {
                return Err(stopped());
            }
            if cancel.is_cancelled() {
                return Err(NoServer::other(RecError::Cancelled));
            }
            {
                let mut running = lock(&self.running);
                let Some(r) = running.as_mut() else {
                    return Err(stopped());
                };
                if let Ok(Some(status)) = r.child.try_wait() {
                    let old = running.take();
                    drop(running);
                    if let Some(old) = old {
                        self.remove_socket(&old.access);
                    }
                    return Err(NoServer::failed(
                        format!("llama-server exited while starting ({status})"),
                        ended(status),
                    ));
                }
            }
            if healthy(&access, cancel) {
                if let Some(r) = lock(&self.running).as_mut() {
                    r.ready = true;
                }
                return Ok(access);
            }
            if waiting_since.elapsed() >= self.cfg.start_timeout {
                self.stop_child_now();
                let late = "llama-server did not become ready in time";
                return Err(NoServer::failed(late.into(), ReaderFailure::Answer));
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(250));
        }
    }

    fn pid_file(&self) -> PathBuf {
        self.cfg.run_dir.join("llama-server.pid")
    }

    fn log_file(&self) -> PathBuf {
        self.cfg.run_dir.join("llama-server.log")
    }

    /// A unix socket in the run directory, or a free loopback port with a fresh API key.
    fn choose_access(&self) -> std::io::Result<Access> {
        #[cfg(unix)]
        if self.cfg.transport == Transport::Auto {
            let socket = self.cfg.run_dir.join("llama.sock");
            if socket.as_os_str().len() <= MAX_SOCKET_PATH {
                match fs::remove_file(&socket) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                return Ok(Access {
                    endpoint: Endpoint::Unix(socket),
                    key: None,
                });
            }
        }
        let _ = MAX_SOCKET_PATH;
        // Ask the system for a free port and give it to llama-server. Another program could
        // take it in between; then the start fails and is retried with another port. The API
        // key keeps other local programs from reading through this port.
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        let mut random = [0u8; 24];
        getrandom::fill(&mut random)
            .map_err(|e| std::io::Error::other(format!("no randomness: {e}")))?;
        let key = crate::sha256::hex(&random);
        let endpoint = Endpoint::Tcp(SocketAddr::from((Ipv4Addr::LOCALHOST, port)));
        Ok(Access {
            endpoint,
            key: Some(key),
        })
    }

    fn remove_socket(&self, access: &Access) {
        #[cfg(unix)]
        if let Endpoint::Unix(path) = &access.endpoint {
            let _ = fs::remove_file(path);
        }
        let _ = access;
        let _ = fs::remove_file(self.pid_file());
    }

    /// llama-server's arguments, after the program itself.
    pub fn args(&self, threads: usize, access: &Access) -> Vec<String> {
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let mut a = vec![
            "-m".to_string(),
            path(&self.cfg.model),
            "--mmproj".into(),
            path(&self.cfg.mmproj),
        ];
        match &access.endpoint {
            #[cfg(unix)]
            Endpoint::Unix(socket) => a.extend(["--host".to_string(), path(socket)]),
            Endpoint::Tcp(addr) => a.extend([
                "--host".to_string(),
                addr.ip().to_string(),
                "--port".into(),
                addr.port().to_string(),
            ]),
        }
        a.extend(["-t".to_string(), threads.to_string()]);
        a.extend(self.cfg.args.iter().cloned());
        a
    }

    fn spawn(&self, threads: usize, access: &Access) -> std::io::Result<Child> {
        let log_path = self.log_file();
        if fs::metadata(&log_path).is_ok_and(|m| m.len() > MAX_LOG) {
            let _ = fs::remove_file(&log_path);
        }
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)?;
        let args = self.args(threads, access);
        let configure = |cmd: &mut Command| {
            cmd.stdin(Stdio::null());
            // llama-server loads its CPU backends (`libggml-*.so`) from its own directory and
            // from the working directory, and takes the one that fits the processor best. The
            // app's working directory may be a folder of downloads, so the child gets its own.
            if let Some(home) = self.cfg.binary.parent() {
                cmd.current_dir(home);
            }
            // The key goes through the environment: arguments show in the process list.
            match &access.key {
                Some(key) => cmd.env("LLAMA_API_KEY", key),
                None => cmd.env_remove("LLAMA_API_KEY"),
            };
        };
        // nice 10 (ADR-0012). `nice` replaces itself with llama-server, so the child's pid is
        // the server's. Where there is no `nice`, the server runs at normal priority with its
        // own `--prio -1`.
        #[cfg(unix)]
        {
            let mut cmd = Command::new("nice");
            cmd.args(["-n", "10"]).arg(&self.cfg.binary).args(&args);
            cmd.stdout(log.try_clone()?).stderr(log.try_clone()?);
            configure(&mut cmd);
            match cmd.spawn() {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                other => return other,
            }
        }
        let mut cmd = Command::new(&self.cfg.binary);
        cmd.args(&args).stdout(log.try_clone()?).stderr(log);
        configure(&mut cmd);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
        }
        cmd.spawn()
    }

    /// A llama-server left behind by an earlier run of the app that was killed: it still holds
    /// gigabytes of memory. Its pid is in the pid file; it is only stopped when that process
    /// really is a llama-server on this model (Linux, where the command line can be read).
    fn reap_orphan(&self) {
        let pid = fs::read_to_string(self.pid_file())
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok());
        let _ = fs::remove_file(self.pid_file());
        #[cfg(target_os = "linux")]
        if let Some(pid) = pid.filter(|pid| *pid > 1 && *pid != std::process::id())
            && let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline"))
        {
            let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).collect();
            let has = |want: &Path| args.contains(&want.as_os_str().as_encoded_bytes());
            if has(&self.cfg.binary) && has(&self.cfg.model) && has(&self.cfg.mmproj) {
                let _ = Command::new("kill")
                    .arg(pid.to_string())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pid;
    }

    fn stop_child_now(&self) {
        let old = lock(&self.running).take();
        if let Some(mut old) = old {
            stop_child(&mut old.child);
            self.remove_socket(&old.access);
        }
    }

    /// The server is alive but does not answer (a crop ran into the longest timeout): kills
    /// it, counts a failure, and lets the next crop start a new one.
    pub fn restart_stuck(&self) {
        self.note_failure(Some(ReaderFailure::Answer));
        self.stop_child_now();
    }

    /// Stops the server; the next crop starts it again.
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Relaxed);
        self.stop_child_now();
        self.set_state(ServerState::Stopped);
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        self.stop_child_now();
    }
}

/// Ends the child and reaps it. llama-server keeps no state worth a graceful exit, so this is
/// a plain kill.
fn stop_child(child: &mut Child) {
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Whether `/health` answers 200 with `"status":"ok"`; while the model loads it answers 503.
fn healthy(access: &Access, cancel: &CancelToken) -> bool {
    let request = Request {
        method: "GET",
        path: "/health",
        body: None,
        bearer: access.key.as_deref(),
        max_body: 4 * 1024,
    };
    let deadline = Instant::now() + Duration::from_secs(2);
    let reply = http::send(&access.endpoint, request, deadline, cancel);
    let body: Result<(u16, Vec<u8>), HttpError> = reply.and_then(|r| Ok((r.status, r.read_all()?)));
    match body {
        Ok((200, body)) => serde_json::from_slice::<serde_json::Value>(&body)
            .is_ok_and(|v| v.get("status").and_then(|s| s.as_str()) == Some("ok")),
        _ => false,
    }
}

/// Creates the directory with access for this user only (unix), so no other user can reach the
/// socket or read the log. An existing directory is tightened.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        // A link would let whoever placed it choose where the socket and the log go.
        if !fs::symlink_metadata(dir)?.is_dir() {
            return Err(std::io::Error::other("the run directory is a link"));
        }
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    fs::create_dir_all(dir)
}

/// Finds a llama-server binary: `PAIGARES_LLAMA_SERVER` (whoever sets it means it), the one of
/// the app's package under `resources` (the app's resource directory), the `PATH`, then the
/// places 0.3's installer used (unix only). A place without an executable file is passed over.
/// Only absolute paths are returned, so nothing is ever run from the working directory.
pub fn find_llama_server(resources: Option<&Path>) -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name);
    first_executable(llama_server_candidates(resources, &var))
}

fn first_executable(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    candidates
        .into_iter()
        .find(|p| is_executable(p))
        .map(|p| fs::canonicalize(&p).unwrap_or(p))
}

/// The places [`find_llama_server`] looks at, in order. Relative entries of the environment
/// and a relative resource directory are skipped: they would depend on the working directory.
fn llama_server_candidates(
    resources: Option<&Path>,
    var: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let exe = std::env::consts::EXE_SUFFIX;
    let mut out = Vec::new();
    // The variable names a file on purpose; make it absolute.
    if let Some(named) = var("PAIGARES_LLAMA_SERVER")
        && let Ok(named) = std::path::absolute(named)
    {
        out.push(named);
    }
    if let Some(resources) = resources.filter(|d| d.is_absolute()) {
        out.push(
            resources
                .join(PACKAGED_DIR)
                .join(format!("llama-server{exe}")),
        );
    }
    if let Some(path) = var("PATH") {
        for dir in std::env::split_paths(&path).filter(|d| d.is_absolute()) {
            for name in ["llama-server", "llama.cpp-server"] {
                out.push(dir.join(format!("{name}{exe}")));
            }
        }
    }
    if cfg!(unix) {
        let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let data =
            absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|h| h.join(".local/share")));
        if let Some(data) = data {
            out.push(data.join("paigares/llama.cpp/build/bin/llama-server"));
        }
        out.push("/usr/local/bin/llama-server".into());
        out.push("/opt/llama.cpp/bin/llama-server".into());
    }
    out
}

/// Finds a program on the `PATH`. Relative entries are skipped, as for llama-server.
pub(crate) fn find_on_path(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(program))
        .find(|p| is_executable(p))
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    meta.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_follow_the_pen() {
        assert_eq!(threads_for(8, true), 4);
        assert_eq!(threads_for(8, false), 8);
        assert_eq!(threads_for(1, true), 1);
        assert_eq!(threads_for(3, true), 1);
        assert_eq!(threads_for(0, false), 1);
    }

    fn config(dir: &Path) -> ServerConfig {
        let file = |name: &str| {
            let p = dir.join(name);
            fs::write(&p, b"x").unwrap();
            p
        };
        let args = vec!["-np".to_string(), "1".into()];
        let mut cfg = ServerConfig::new(
            file("llama-server"),
            file("m.gguf"),
            file("p.gguf"),
            args,
            dir.join("run"),
        );
        cfg.cores = 8;
        cfg
    }

    #[cfg(unix)]
    #[test]
    fn arguments_name_model_socket_threads_then_the_manifest_s_flags() {
        let dir = tempfile::tempdir().unwrap();
        let sup = Supervisor::new(config(dir.path()));
        create_private_dir(&sup.cfg.run_dir).unwrap();
        let access = sup.choose_access().unwrap();
        assert!(access.key.is_none());
        let args = sup.args(4, &access);
        let s = |p: PathBuf| p.to_string_lossy().into_owned();
        assert_eq!(
            args,
            [
                "-m".to_string(),
                s(dir.path().join("m.gguf")),
                "--mmproj".into(),
                s(dir.path().join("p.gguf")),
                "--host".into(),
                s(dir.path().join("run/llama.sock")),
                "-t".into(),
                "4".into(),
                "-np".into(),
                "1".into(),
            ]
        );
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&sup.cfg.run_dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "only this user reaches the socket");
    }

    #[test]
    fn tcp_is_loopback_with_a_key_that_is_not_an_argument() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(dir.path());
        cfg.transport = Transport::Tcp;
        let sup = Supervisor::new(cfg);
        let access = sup.choose_access().unwrap();
        let key = access.key.clone().expect("a key");
        assert_eq!(key.len(), 48);
        // on Windows there is no other kind of endpoint
        #[allow(clippy::infallible_destructuring_match)]
        let addr = match &access.endpoint {
            Endpoint::Tcp(addr) => addr,
            #[cfg(unix)]
            Endpoint::Unix(_) => panic!("asked for TCP"),
        };
        assert!(addr.ip().is_loopback());
        let args = sup.args(2, &access);
        assert!(
            args.windows(2)
                .any(|w| w[0] == "--host" && w[1] == "127.0.0.1")
        );
        assert!(!args.iter().any(|a| a.contains(&key)));
        assert_ne!(
            sup.choose_access().unwrap().key,
            Some(key),
            "a new key per start"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_run_directory_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(dir.path());
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.path().join("link")).unwrap();
        cfg.run_dir = dir.path().join("link");
        let sup = Supervisor::new(cfg);
        let err = sup.ensure_ready(&CancelToken::new()).unwrap_err();
        assert!(
            matches!(err, RecError::Backend(ref m) if m.contains("is a link")),
            "{err:?}"
        );
        assert_eq!(sup.starts(), 0);
    }

    /// Nothing relative to the working directory, and no unix places on Windows.
    #[test]
    fn llama_server_is_only_looked_for_at_absolute_places() {
        let none = |_: &str| None;
        let found = llama_server_candidates(None, &none);
        assert!(found.iter().all(|p| p.is_absolute()), "{found:?}");
        if cfg!(unix) {
            assert_eq!(
                found.len(),
                2,
                "without HOME only the two system places: {found:?}"
            );
        } else {
            assert!(found.is_empty(), "{found:?}");
        }
        let relative = |name: &str| match name {
            "HOME" => Some("".into()),
            "XDG_DATA_HOME" => Some("data".into()),
            "PATH" => Some(std::env::join_paths(["bin", "."]).unwrap()),
            _ => None,
        };
        let found = llama_server_candidates(Some(Path::new("lib")), &relative);
        assert!(found.iter().all(|p| p.is_absolute()), "{found:?}");
        assert!(
            !found
                .iter()
                .any(|p| p.to_string_lossy().contains("paigares")),
            "{found:?}"
        );
    }

    /// The variable, then the package's own, then the `PATH`, then the places of 0.3; a place
    /// without an executable file falls through to the next.
    #[cfg(unix)]
    #[test]
    fn the_packaged_llama_server_comes_after_the_variable_and_before_the_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let program = |path: &str| {
            let p = root.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, b"#!/bin/sh\n").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let resources = root.join("lib/Paigares Next");
        let named = program("named/my-llama");
        let packaged = program("lib/Paigares Next/llama/llama-server");
        let on_path = program("bin/llama-server");
        let old = program("home/.local/share/paigares/llama.cpp/build/bin/llama-server");
        let var = |name: &str| match name {
            "PAIGARES_LLAMA_SERVER" => Some(named.clone().into_os_string()),
            "PATH" => Some(root.join("bin").into_os_string()),
            "HOME" => Some(root.join("home").into_os_string()),
            _ => None,
        };
        let candidates = || llama_server_candidates(Some(&resources), &var);
        assert_eq!(
            candidates()[..5],
            [
                named.clone(),
                packaged.clone(),
                on_path.clone(),
                root.join("bin/llama.cpp-server"),
                old.clone(),
            ]
        );
        for expected in [&named, &packaged, &on_path, &old] {
            assert_eq!(first_executable(candidates()).as_ref(), Some(expected));
            fs::remove_file(expected).unwrap();
        }
        // A file that is there but cannot be run is no llama-server either.
        fs::write(&packaged, b"x").unwrap();
        fs::set_permissions(&packaged, fs::Permissions::from_mode(0o644)).unwrap();
        program("bin/llama-server");
        assert_eq!(first_executable(candidates()), Some(on_path));
    }

    #[test]
    fn missing_files_fail_without_a_spawn() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        fs::remove_file(&cfg.model).unwrap();
        let sup = Supervisor::new(cfg);
        let err = sup.ensure_ready(&CancelToken::new()).unwrap_err();
        assert_eq!(err, RecError::Unavailable("the model is missing".into()));
        // a missing file is no crash: it does not count for the breaker
        for _ in 0..6 {
            let _ = sup.ensure_ready(&CancelToken::new());
        }
        assert_eq!(sup.breaker_open(), None);
        assert_eq!(sup.starts(), 0);
        assert!(matches!(sup.state(), ServerState::Failed(_)));
    }

    #[test]
    fn the_breaker_opens_after_five_failures_in_a_minute() {
        let dir = tempfile::tempdir().unwrap();
        let sup = Supervisor::new(config(dir.path()));
        for _ in 0..4 {
            sup.note_failure(Some(ReaderFailure::Start));
        }
        assert_eq!(sup.breaker_open(), None);
        sup.note_failure(Some(ReaderFailure::Start));
        assert!(sup.breaker_open().is_some());
        let err = sup.ensure_ready(&CancelToken::new()).unwrap_err();
        assert!(
            matches!(err, RecError::Unavailable(ref m) if m.contains("keeps failing")),
            "{err:?}"
        );
        assert_eq!(sup.starts(), 0);
    }
    /// One failure is a hiccup, the second in a row is a program that keeps failing, and only a
    /// reply ends that. A reader that was stopped while it loaded did not fail.
    #[test]
    fn the_second_failure_in_a_row_counts_as_failing_until_a_reply() {
        let dir = tempfile::tempdir().unwrap();
        let sup = Supervisor::new(config(dir.path()));
        for _ in 0..3 {
            sup.note_failure(None);
        }
        sup.note_failure(Some(ReaderFailure::Start));
        assert_eq!(sup.failing(), None);
        let exit = ReaderFailure::Exit { code: 127 };
        sup.note_failure(Some(exit));
        assert_eq!(sup.failing(), Some(exit));
        sup.set_state(ServerState::Starting);
        assert_eq!(sup.failing(), Some(exit));
        sup.note_reply();
        assert_eq!(sup.failing(), None);
        sup.note_failure(Some(ReaderFailure::Answer));
        assert_eq!(sup.failing(), None);
    }

    /// As a shell shows it: the code, or 128 and the signal that ended the program.
    #[cfg(unix)]
    #[test]
    fn an_ended_program_names_its_code_or_its_signal() {
        let run = |script: &str| {
            let status = Command::new("sh").args(["-c", script]).status().unwrap();
            ended(status)
        };
        assert_eq!(run("exit 127"), ReaderFailure::Exit { code: 127 });
        assert_eq!(run("kill -ILL $$"), ReaderFailure::Exit { code: 132 });
    }
}
