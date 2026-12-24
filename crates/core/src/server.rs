//! A device and its home server: checking an address, pairing, the sync connection and the
//! paired devices (`paigares_model::server` names the operations; plan "Sync, Server und
//! Zusammenarbeit", `docs/screens/pair.md`).
//!
//! The core owns the whole exchange. The transport is `paigares_sync::transport`: it resolves
//! and checks the address (plain HTTP only to loopback, TLS only with a pinned certificate),
//! sends the HTTP requests and runs the sync connection on a thread of its own. This module
//! decides what to ask and what to keep:
//!
//! - **What is kept:** the home server's address, name and fingerprint, this device's id there
//!   and the change cursor, in the device's own key-value store (`sync.server`); the device
//!   token in a file of its own, `device-token`, for the owner alone (0600), so that it is
//!   never part of a backup of the database. No operation answers the token.
//! - **Calls** (`server.*`) run off the core's queue ([`crate::Core::runs_alone`]): they wait
//!   for the network, never with the engine held.
//! - **The connection** starts with [`Core::server_start`] when the device is paired, and
//!   after `server.connect`. It ends for good when the server removed the device or needs a
//!   newer app; `server.connect` starts a new one.
//! - **Events:** `server_changed` only when the standing changes (paired, connected, offline,
//!   removed), never while documents are merely exchanged.
//!
//! Locks, in this order: `lifecycle` (one start or stop of the connection at a time), then the
//! state, then nothing. The engine is never taken while the state is locked, and the
//! connection's thread never takes `lifecycle`, so stopping it under that lock cannot hang.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use paigares_model::hub::{
    DeviceInfo, DeviceRevoke, Devices, PairCode, PairExchange, Paired, parse_code,
};
use paigares_model::ops::{Event, Operation};
use paigares_model::server::{
    PairCodeShown, PairLink, PairedDevice, PairedDevices, SERVER_ADDRESS_MAX, ServerCheck,
    ServerConnect, ServerDeviceRevoke, ServerDevices, ServerIdentity, ServerPairCode, ServerRetry,
    ServerState, ServerStatus, ServerStatusGet,
};
use paigares_model::{
    ApiError, DeviceId, DocId, ErrorCode, ErrorEnvelope, Id, ReadingRoute, ServerHello,
};
use paigares_sync::transport::{
    self, Connect, Device, Fingerprint, Link, LinkStatus, Resolve, SystemResolver, Target, Timing,
    TransportError,
};
use paigares_sync::{ClientConfig, Cursor, Imported, Replicas, Source, VersionVector};
use serde::{Deserialize, Serialize};

use crate::engine::{Engine, internal};
use crate::sync::Account;
use crate::{Core, Reply, Request};

/// The key of [`Saved`] in the device's key-value store.
const SAVED_KEY: &str = "sync.server";
/// The file of the device token inside the data directory.
pub const TOKEN_FILE: &str = "device-token";
/// Longest token file read; a token has 47 characters.
const TOKEN_MAX: u64 = 256;

/// What a paired device remembers of its home server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    /// The address with its scheme, as the transport showed it.
    address: String,
    /// The server's name at pairing.
    name: String,
    /// The server installation ([`ServerHello::instance`]).
    instance: Id,
    /// The pinned certificate, in hex; only with TLS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fingerprint: Option<String>,
    /// This device, as the server knows it.
    device: DeviceId,
    /// How far the device has the server's changes.
    #[serde(default)]
    cursor: Cursor,
    /// When everything was last in sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_synced: Option<u64>,
    /// The server removed this device: the token is gone, the name stays for the message.
    #[serde(default)]
    revoked: bool,
}

#[derive(Default)]
struct Inner {
    saved: Option<Saved>,
    token: Option<String>,
    state: Option<ServerState>,
    last_synced: Option<u64>,
    link: Option<Link>,
    /// The worker that moves PDF files beside the connection (`crate::blobs`).
    transfers: Option<crate::blobs::Transfers>,
    /// Counts the connections started; a report from an earlier one is ignored.
    generation: u64,
    /// Whether [`Core::server_start`] read what is saved.
    loaded: bool,
}

/// How long the time of the last sync may lag on disk: it is saved with the cursor, and
/// otherwise at most this often.
const LAST_SYNCED_SAVE_MS: u64 = 60_000;

/// The device's side of its home server.
pub(crate) struct ServerLink {
    inner: Mutex<Inner>,
    /// Held while the connection is started or stopped and while the saved state is read.
    lifecycle: Mutex<()>,
    /// The data directory; `None` for a core in memory, which keeps the token there too.
    dir: Option<PathBuf>,
    resolver: Arc<dyn Resolve + Send + Sync>,
    timing: Mutex<Timing>,
}

impl std::fmt::Debug for ServerLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServerLink")
    }
}

fn key(code: ErrorCode, key: &str) -> ApiError {
    ApiError::new(code).with_key(key)
}

fn transport_error(e: TransportError) -> ApiError {
    match e {
        TransportError::Address => key(ErrorCode::BadRequest, "error.pair_address"),
        TransportError::Insecure => key(ErrorCode::BadRequest, "error.pair_https"),
        TransportError::PlainWithPin => key(ErrorCode::BadRequest, "error.pair_link"),
        TransportError::Certificate => key(ErrorCode::BadRequest, "error.pair_certificate"),
        TransportError::Fingerprint => key(ErrorCode::Forbidden, "error.pair_fingerprint"),
        TransportError::Unreachable(_)
        | TransportError::Protocol(_)
        | TransportError::Refused { .. } => key(ErrorCode::Unavailable, "error.pair_unreachable"),
    }
}

/// The error of a home server's answer; `None` when the body is not an error envelope.
fn server_error(body: &[u8]) -> Option<ApiError> {
    serde_json::from_slice::<ErrorEnvelope>(body)
        .ok()
        .map(|e| e.error)
}

/// The name a device gives itself at pairing: its platform, never the host name, which can
/// hold a person's name (`docs/screens/pair.md`).
fn device_name(os: &str) -> &'static str {
    match os {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        "android" => "Android",
        "ios" => "iOS",
        _ => "Paigares",
    }
}

/// The platform for `Hello` and pairing: lower-case letters and digits.
fn platform() -> String {
    let os: String = std::env::consts::OS
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .take(paigares_model::hub::PLATFORM_MAX)
        .collect();
    if os.is_empty() { "unknown".into() } else { os }
}

/// Writes the token for its owner alone: a new file with mode 0600, moved into place. The
/// second line names the server installation the token belongs to, so a token is never
/// presented to another server (a start after a pairing that was cut short).
fn write_token(dir: &Path, token: &str, instance: Id) -> std::io::Result<()> {
    use std::io::Write;
    let path = dir.join(TOKEN_FILE);
    let part = dir.join(format!("{TOKEN_FILE}.part"));
    let _ = std::fs::remove_file(&part);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&part)?;
    file.write_all(format!("{token}\n{instance}\n").as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&part, &path)?;
    if let Ok(dir) = std::fs::File::open(dir) {
        let _ = dir.sync_all();
    }
    Ok(())
}

fn remove_token(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(TOKEN_FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Reads the token and the installation it belongs to; `None` when there is none or the file
/// is not a token of ours: a link, a directory, something long, or (on Unix) a file that
/// others may read. The checks are made on the opened file, which is never a followed link.
fn read_token(dir: &Path) -> Option<(String, Id)> {
    use std::io::Read;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(dir.join(TOKEN_FILE)).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > TOKEN_MAX {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return None;
        }
    }
    let mut text = String::new();
    file.take(TOKEN_MAX).read_to_string(&mut text).ok()?;
    let mut lines = text.lines();
    let token = lines.next()?.trim();
    let instance: Id = lines.next()?.trim().parse().ok()?;
    token
        .starts_with(paigares_model::hub::TOKEN_PREFIX)
        .then(|| (token.to_owned(), instance))
}

impl ServerLink {
    pub(crate) fn new(dir: Option<PathBuf>) -> ServerLink {
        ServerLink {
            inner: Mutex::new(Inner::default()),
            lifecycle: Mutex::new(()),
            dir,
            resolver: Arc::new(SystemResolver),
            timing: Mutex::new(Timing::default()),
        }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lifecycle(&self) -> MutexGuard<'_, ()> {
        self.lifecycle.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn status(&self) -> ServerStatus {
        let inner = self.inner();
        match (&inner.saved, inner.state) {
            (Some(saved), Some(state)) => ServerStatus {
                state,
                name: Some(saved.name.clone()),
                address: Some(saved.address.clone()),
                device: Some(saved.device),
                last_synced: inner.last_synced,
            },
            _ => ServerStatus::none(),
        }
    }

    /// Writes or removes the token file. What the running core uses changes separately, in
    /// one step with the server it belongs to.
    fn store_token(&self, token: Option<(&str, Id)>) -> Result<(), ApiError> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        match token {
            Some((token, instance)) => write_token(dir, token, instance),
            None => remove_token(dir),
        }
        .map_err(internal)
    }

    /// The saved server with its token, for a request; `error.server_none` when not paired.
    fn paired(&self) -> Result<(Saved, String), ApiError> {
        let inner = self.inner();
        match (&inner.saved, &inner.token) {
            (Some(saved), Some(token)) if !saved.revoked => Ok((saved.clone(), token.clone())),
            _ => Err(key(ErrorCode::Conflict, "error.server_none")),
        }
    }

    fn target(&self, address: &str, fingerprint: Option<&str>) -> Result<Target, ApiError> {
        resolve(self.resolver.as_ref(), address, fingerprint).map_err(transport_error)
    }

    fn saved_target(&self, saved: &Saved) -> Result<Target, ApiError> {
        self.target(&saved.address, saved.fingerprint.as_deref())
    }
}

/// Resolves and checks an address with its fingerprint in hex.
fn resolve(
    resolver: &dyn Resolve,
    address: &str,
    fingerprint: Option<&str>,
) -> Result<Target, TransportError> {
    if address.len() > SERVER_ADDRESS_MAX {
        return Err(TransportError::Address);
    }
    let pin = match fingerprint {
        Some(text) => Some(Fingerprint::parse(text).ok_or(TransportError::Address)?),
        None => None,
    };
    Target::resolve(address, pin, resolver)
}

/// `GET /api/v1/hello` at each checked address in turn, until a Paigares home server
/// answers. Answers it with the target narrowed to that one address: everything after
/// (pairing, what is saved, every reconnect) goes there and nowhere else, so a name like
/// `localhost` cannot later lead to another program on the device's other loopback address.
fn hello(target: &Target) -> Result<(ServerHello, Target), ApiError> {
    let mut last = key(ErrorCode::Unavailable, "error.pair_unreachable");
    for addr in target.addrs() {
        let Some(one) = target.only(*addr) else {
            continue;
        };
        match hello_at(&one) {
            Ok(hello) => return Ok((hello, one)),
            // A wrong certificate or version is an answer; another address will not differ.
            Err(e) if e.msg_key != "error.pair_unreachable" => return Err(e),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// `GET /api/v1/hello`, checked: a Paigares home server this app can talk to.
fn hello_at(target: &Target) -> Result<ServerHello, ApiError> {
    let unreachable = || key(ErrorCode::Unavailable, "error.pair_unreachable");
    let answer =
        transport::request(target, "GET", "/api/v1/hello", None, None).map_err(transport_error)?;
    if answer.status != 200 {
        return Err(unreachable());
    }
    let hello: ServerHello = serde_json::from_slice(&answer.body).map_err(|_| unreachable())?;
    if hello.server != ServerHello::SERVER {
        return Err(unreachable());
    }
    if hello.protocol > paigares_model::PROTOCOL
        || !paigares_sync::semver::accepts(&hello.min_client, env!("CARGO_PKG_VERSION"))
    {
        return Err(key(ErrorCode::UpgradeRequired, "error.pair_version_app"));
    }
    if hello.protocol < paigares_model::PROTOCOL {
        return Err(key(ErrorCode::UpgradeRequired, "error.pair_version_server"));
    }
    paigares_model::hub::check_name(&hello.name).map_err(|_| unreachable())?;
    Ok(hello)
}

/// The documents of a core for the sync connection, and where it reports to. It holds the
/// core weakly: when the core goes, the connection ends.
struct CoreDevice {
    engine: Weak<Mutex<Engine>>,
    server: Weak<ServerLink>,
    generation: u64,
}

impl CoreDevice {
    fn with<T>(&self, f: impl FnOnce(&mut Engine) -> T) -> Option<T> {
        let engine = self.engine.upgrade()?;
        let mut engine = engine.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut engine))
    }
}

impl Source for CoreDevice {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        self.with(|e| e.version(doc)).flatten()
    }

    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        self.with(|e| e.export_since(doc, since))
            .unwrap_or_else(|| Err("the core is gone".into()))
    }
}

impl Replicas for CoreDevice {
    fn held(&mut self) -> Vec<DocId> {
        self.with(|e| e.held()).unwrap_or_default()
    }

    fn import(&mut self, doc: DocId, bytes: &[u8]) -> Imported {
        self.with(|e| crate::sync::import(e, doc, bytes))
            .unwrap_or_else(|| Imported::Failed("the core is gone".into()))
    }
}

impl Device for CoreDevice {
    fn now_ms(&mut self) -> u64 {
        self.with(|e| e.now_ms()).unwrap_or(0)
    }

    fn take_changed(&mut self) -> Vec<DocId> {
        self.with(|e| e.take_changed()).unwrap_or_default()
    }

    fn take_missing(&mut self) -> Vec<DocId> {
        let mut missing = Vec::new();
        while let Some(found) = self.with(|e| e.scan_for_missing()).flatten() {
            missing.extend(found);
        }
        missing
    }

    fn cursor_moved(&mut self, cursor: Cursor) {
        let Some(server) = self.server.upgrade() else {
            return;
        };
        let saved = {
            let mut inner = server.inner();
            if inner.generation != self.generation {
                return;
            }
            let last = inner.last_synced;
            let Some(saved) = &mut inner.saved else {
                return;
            };
            saved.cursor = cursor;
            saved.last_synced = last;
            saved.clone()
        };
        // A failed save costs one list of documents after the next start, nothing else.
        let _ = self.with(|e| save(e, Some(&saved), None));
    }

    fn status(&mut self, status: LinkStatus) {
        let Some(server) = self.server.upgrade() else {
            return;
        };
        let now = self.now_ms();
        let (changed, revoked, synced) = {
            let mut inner = server.inner();
            if inner.generation != self.generation || inner.saved.is_none() {
                return;
            }
            let state = match status {
                LinkStatus::Connecting => ServerState::Connecting,
                LinkStatus::Online | LinkStatus::Synced => ServerState::Connected,
                LinkStatus::Offline => ServerState::Offline,
                LinkStatus::Revoked => ServerState::Revoked,
                LinkStatus::Upgrade => ServerState::Outdated,
            };
            let mut synced = None;
            if status == LinkStatus::Synced {
                inner.last_synced = Some(now);
                // On disk too, now and then: after a restart without network the person
                // still reads when the device was last in sync.
                if let Some(saved) = &mut inner.saved
                    && saved
                        .last_synced
                        .is_none_or(|at| now.saturating_sub(at) >= LAST_SYNCED_SAVE_MS)
                {
                    saved.last_synced = Some(now);
                    synced = Some(saved.clone());
                }
            }
            let changed = inner.state != Some(state);
            inner.state = Some(state);
            let revoked = if status == LinkStatus::Revoked {
                if let Some(saved) = &mut inner.saved {
                    saved.revoked = true;
                }
                inner.saved.clone()
            } else {
                None
            };
            (changed, revoked, synced)
        };
        if let Some(saved) = &synced {
            let _ = self.with(|e| save(e, Some(saved), None));
        }
        if let Some(saved) = &revoked {
            // The token is dead: it goes, the server's name stays for the message.
            let _ = server.store_token(None);
            server.inner().token = None;
            let _ = self.with(|e| save(e, Some(saved), None));
        }
        if changed {
            let status = server.status();
            let _ = self.with(|e| save(e, None, Some(Event::ServerChanged { status })));
            // Connected, or no longer: the files go on, or wait.
            let signal = server.inner().transfers.as_ref().map(|t| t.signal());
            if let Some(signal) = signal {
                signal.wake();
            }
        }
    }

    fn alive(&mut self) -> bool {
        self.engine.strong_count() > 0 && self.server.strong_count() > 0
    }
}

/// The home server as the blob worker reaches it: only while this connection is up, at the
/// address resolved and checked afresh, as for every connection.
struct BlobReach {
    server: Weak<ServerLink>,
    generation: u64,
}

impl BlobReach {
    /// What is saved and the token, while this connection is up.
    fn paired(&self) -> Option<(Arc<ServerLink>, Saved, String)> {
        let server = self.server.upgrade()?;
        let (saved, token) = {
            let inner = server.inner();
            if inner.generation != self.generation || inner.state != Some(ServerState::Connected) {
                return None;
            }
            (inner.saved.clone()?, inner.token.clone()?)
        };
        Some((server, saved, token))
    }
}

impl crate::blobs::Reach for BlobReach {
    fn connected(&mut self) -> bool {
        self.paired().is_some()
    }

    fn server(&mut self) -> Option<(Target, String)> {
        let (server, saved, token) = self.paired()?;
        let target = resolve(
            server.resolver.as_ref(),
            &saved.address,
            saved.fingerprint.as_deref(),
        )
        .ok()?;
        Some((target, token))
    }
}

/// One group of the engine: writes what the device remembers (`Some`) and sends an event.
fn save(engine: &mut Engine, saved: Option<&Saved>, event: Option<Event>) -> Result<(), ApiError> {
    engine.begin();
    if let Some(saved) = saved {
        engine.kv_put(SAVED_KEY, serde_json::to_vec(saved).map_err(internal)?);
    }
    if let Some(event) = event {
        engine.emit(event);
    }
    engine.end()
}

/// Forgets the server: an empty value stands for "not paired".
fn forget(engine: &mut Engine, event: Event) -> Result<(), ApiError> {
    engine.begin();
    engine.kv_put(SAVED_KEY, Vec::new());
    engine.emit(event);
    engine.end()
}

impl Core {
    fn server(&self) -> &Arc<ServerLink> {
        &self.server
    }

    /// Sets how fast the sync connection reconnects, for connections started from now on.
    /// The product's values unless a test needs them shorter.
    pub fn set_sync_timing(&self, timing: Timing) {
        *self.server.timing.lock().unwrap_or_else(|e| e.into_inner()) = timing;
    }

    /// Reads what the device remembers of its home server and, when it is paired, starts the
    /// sync connection. [`Core::spawn`] calls it; a core used without its thread (tests,
    /// tools) calls it itself. Calling it again changes nothing; a call that comes while
    /// another one reads waits for it.
    pub fn server_start(&self) {
        let _lifecycle = self.server.lifecycle();
        if self.server.inner().loaded {
            return;
        }
        let saved: Option<Saved> = self
            .engine()
            .kv_get(SAVED_KEY)
            .ok()
            .flatten()
            .filter(|bytes| !bytes.is_empty())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        // The token counts only for the server installation it was written for: after a
        // pairing that was cut short, the file may hold another server's.
        let token = match (&saved, &self.server.dir) {
            (Some(saved), Some(dir)) => read_token(dir)
                .filter(|(_, instance)| *instance == saved.instance)
                .map(|(token, _)| token),
            // A core in memory has nothing saved at its start.
            _ => None,
        };
        let usable = {
            let mut inner = self.server.inner();
            inner.loaded = true;
            let Some(saved) = saved else {
                return;
            };
            inner.last_synced = saved.last_synced;
            // Paired by the data, but the token is gone (deleted, or a restored copy of the
            // database): the device has to pair again, as after a removal.
            let usable = token.is_some() && !saved.revoked;
            inner.state = Some(if usable {
                ServerState::Connecting
            } else {
                ServerState::Revoked
            });
            inner.token = token;
            inner.saved = Some(saved);
            usable
        };
        if usable {
            self.link_start();
        }
    }

    /// Starts the sync connection for what is saved. The caller holds `lifecycle` and has
    /// stopped an earlier connection.
    fn link_start(&self) {
        let server = self.server();
        let Ok((saved, token)) = server.paired() else {
            return;
        };
        let generation = {
            let mut inner = server.inner();
            inner.generation += 1;
            inner.generation
        };
        let (peer, timing) = (
            self.engine().random_u64(),
            *server.timing.lock().unwrap_or_else(|e| e.into_inner()),
        );
        let config = ClientConfig::new(
            env!("CARGO_PKG_VERSION"),
            &platform(),
            peer,
            ReadingRoute::Auto,
        );
        let device = CoreDevice {
            engine: Arc::downgrade(&self.engine),
            server: Arc::downgrade(server),
            generation,
        };
        // The address is resolved and checked again before every connection: a name that
        // does not resolve now is found later, and one that now points beyond this device
        // over plain HTTP is not followed.
        let (resolver, address, fingerprint) = (
            server.resolver.clone(),
            saved.address.clone(),
            saved.fingerprint.clone(),
        );
        let connect = Connect {
            target: Box::new(move || resolve(resolver.as_ref(), &address, fingerprint.as_deref())),
            token,
            instance: Some(saved.instance),
        };
        match transport::spawn(connect, config, saved.cursor, timing, device) {
            Ok(link) => {
                let waker = link.waker();
                // The files of the documents travel beside the connection.
                let transfers = crate::blobs::Transfers::spawn(
                    Arc::downgrade(&self.engine),
                    BlobReach {
                        server: Arc::downgrade(server),
                        generation,
                    },
                );
                let signal = transfers.as_ref().map(|t| t.signal());
                self.engine().on_changed(Some(Box::new(move || {
                    waker.changed();
                    if let Some(signal) = &signal {
                        signal.wake();
                    }
                })));
                let mut inner = server.inner();
                inner.link = Some(link);
                inner.transfers = transfers;
            }
            // No thread to be had: offline until `server.retry` or the next start.
            Err(_) => {
                let changed = {
                    let mut inner = server.inner();
                    let changed = inner.state != Some(ServerState::Offline);
                    inner.state = Some(ServerState::Offline);
                    changed
                };
                if changed {
                    let status = server.status();
                    let _ = save(
                        &mut self.engine(),
                        None,
                        Some(Event::ServerChanged { status }),
                    );
                }
            }
        }
    }

    /// Ends the sync connection and waits for its thread. The caller holds `lifecycle`.
    fn link_stop(&self) {
        let (link, transfers) = {
            let mut inner = self.server.inner();
            inner.generation += 1;
            (inner.link.take(), inner.transfers.take())
        };
        self.engine().on_changed(None);
        if let Some(transfers) = transfers {
            transfers.stop();
        }
        if let Some(link) = link {
            link.stop();
        }
    }

    /// Whether a call is one of the home server's, which waits for the network.
    pub(crate) fn is_server_call(name: &str) -> bool {
        [
            ServerStatusGet::NAME,
            ServerCheck::NAME,
            ServerConnect::NAME,
            ServerRetry::NAME,
            ServerPairCode::NAME,
            ServerDevices::NAME,
            ServerDeviceRevoke::NAME,
        ]
        .contains(&name)
    }

    /// Runs a `server.*` call.
    pub(crate) fn server_call(&self, request: &Request) -> Result<Reply, ApiError> {
        fn json<T: Serialize>(value: T) -> Result<Reply, ApiError> {
            serde_json::to_value(value)
                .map(Reply::Json)
                .map_err(internal)
        }
        self.server_start();
        let name = request.name.as_str();
        if name == ServerStatusGet::NAME {
            let _: ServerStatusGet = Self::args(request)?;
            json(self.server.status())
        } else if name == ServerCheck::NAME {
            json(self.server_check(&Self::args(request)?)?)
        } else if name == ServerConnect::NAME {
            json(self.server_connect(&Self::args(request)?)?)
        } else if name == ServerRetry::NAME {
            let _: ServerRetry = Self::args(request)?;
            json(self.server_retry())
        } else if name == ServerPairCode::NAME {
            let _: ServerPairCode = Self::args(request)?;
            json(self.server_pair_code()?)
        } else if name == ServerDevices::NAME {
            let _: ServerDevices = Self::args(request)?;
            json(self.server_devices()?)
        } else if name == ServerDeviceRevoke::NAME {
            json(self.server_revoke(&Self::args(request)?)?)
        } else {
            Err(internal("not a server call"))
        }
    }

    fn server_check(&self, args: &ServerCheck) -> Result<ServerIdentity, ApiError> {
        if args.address.len() > SERVER_ADDRESS_MAX {
            return Err(key(ErrorCode::BadRequest, "error.pair_address"));
        }
        let (address, code, fingerprint) = match PairLink::parse(&args.address) {
            Some(link) => (link.address, Some(link.code), link.fingerprint),
            None => (args.address.clone(), None, args.fingerprint.clone()),
        };
        let target = self.server.target(&address, fingerprint.as_deref())?;
        let (hello, target) = hello(&target)?;
        // Through a group like any query: listing the library may clear what an earlier run
        // left behind, and that has to be saved, not just done in memory.
        let courses = self
            .run(&paigares_model::ops::LibraryList {}, None)?
            .courses
            .len();
        Ok(ServerIdentity {
            name: hello.name,
            address: target.shown().to_owned(),
            host: target.authority().to_owned(),
            code,
            fingerprint: target.pin().map(|p| p.to_string()),
            courses: u32::try_from(courses).unwrap_or(u32::MAX),
        })
    }

    fn server_connect(&self, args: &ServerConnect) -> Result<ServerStatus, ApiError> {
        let failed = |_| key(ErrorCode::Unavailable, "error.pair_failed");
        // A text that cannot be a code is answered here, without a request.
        let Some(code) = parse_code(&args.code) else {
            return Err(key(ErrorCode::BadRequest, "error.pair_code_malformed"));
        };
        let target = self
            .server
            .target(&args.address, args.fingerprint.as_deref())?;
        let (hello, target) = hello(&target)?;
        let os = std::env::consts::OS;
        let body = serde_json::to_vec(&PairExchange {
            code,
            name: device_name(os).to_owned(),
            platform: platform(),
        })
        .map_err(internal)?;
        let answer = transport::request(&target, "POST", "/api/v1/pair", None, Some(body))
            .map_err(|e| match transport_error(e) {
                e if e.msg_key == "error.pair_unreachable" => {
                    key(ErrorCode::Unavailable, "error.pair_failed")
                }
                e => e,
            })?;
        if answer.status != 200 {
            return Err(match server_error(&answer.body) {
                // The server's own words about the code, with `tries_left` and the wait.
                Some(e) if e.msg_key.starts_with("error.pair_") => e,
                _ => key(ErrorCode::Unavailable, "error.pair_failed"),
            });
        }
        let paired: Paired = serde_json::from_slice(&answer.body).map_err(failed)?;
        if !paired.token.starts_with(paigares_model::hub::TOKEN_PREFIX) {
            return Err(key(ErrorCode::Unavailable, "error.pair_failed"));
        }

        // The server accepted the code. From here on the device changes, in an order that
        // leaves an earlier pairing working if a step fails: the account first (adopting it
        // again later is harmless), then the token, then what is remembered.
        let _lifecycle = self.server.lifecycle();
        self.link_stop();
        let before = {
            let inner = self.server.inner();
            match (&inner.saved, &inner.token) {
                (Some(saved), Some(token)) => Some((token.clone(), saved.instance)),
                _ => None,
            }
        };
        let saved = Saved {
            address: target.shown().to_owned(),
            name: hello.name,
            instance: hello.instance,
            fingerprint: target.pin().map(|p| p.to_string()),
            device: paired.device,
            cursor: Cursor::default(),
            last_synced: None,
            revoked: false,
        };
        let kept = self
            .adopt_account(Account {
                user: paired.account.user,
                library: paired.account.library,
                private: paired.account.private,
            })
            .and_then(|_| {
                self.server
                    .store_token(Some((&paired.token, hello.instance)))
            })
            .and_then(|()| save(&mut self.engine(), Some(&saved), None));
        if let Err(e) = kept {
            // Back to the pairing from before, if there was one. The running core never saw
            // the new token; if the old token's file cannot be written back, the file names
            // the new server and the next start will not present it to the old one.
            let restored = match &before {
                Some((token, instance)) => self.server.store_token(Some((token, *instance))),
                None => self.server.store_token(None),
            };
            if restored.is_ok() {
                self.link_start();
            }
            return Err(e);
        }
        {
            // The server and its token change in one step: no call in between sends one
            // server's token to the other.
            let mut inner = self.server.inner();
            inner.saved = Some(saved);
            inner.token = Some(paired.token);
            inner.state = Some(ServerState::Connecting);
            inner.last_synced = None;
        }
        let status = self.server.status();
        let _ = save(
            &mut self.engine(),
            None,
            Some(Event::ServerChanged {
                status: status.clone(),
            }),
        );
        self.link_start();
        Ok(status)
    }

    fn server_retry(&self) -> ServerStatus {
        let _lifecycle = self.server.lifecycle();
        let running = {
            let inner = self.server.inner();
            match &inner.link {
                Some(link) if !link.ended() => {
                    link.retry();
                    true
                }
                _ => false,
            }
        };
        // No connection runs (no thread was to be had at the start): start one, unless the
        // device has to pair again or the app is too old.
        let state = self.server.inner().state;
        if !running && !matches!(state, Some(ServerState::Outdated)) {
            self.link_stop();
            self.link_start();
        }
        self.server.status()
    }

    /// One request with the device token. A `401` means the server removed this device.
    fn server_request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
        offline: &str,
    ) -> Result<Vec<u8>, ApiError> {
        let (saved, token) = self.server.paired()?;
        let offline = || key(ErrorCode::Unavailable, offline);
        let target = self.server.saved_target(&saved).map_err(|_| offline())?;
        let answer =
            transport::request(&target, method, path, Some(&token), body).map_err(|_| offline())?;
        match answer.status {
            200 => Ok(answer.body),
            401 => {
                // The connection learns the same and reports it; the person hears it now.
                if let Some(link) = &self.server.inner().link {
                    link.retry();
                }
                Err(key(ErrorCode::Unauthorized, "error.server_revoked"))
            }
            _ => Err(match server_error(&answer.body) {
                Some(e) if matches!(e.code, ErrorCode::NotFound | ErrorCode::RateLimited) => e,
                _ => offline(),
            }),
        }
    }

    fn server_pair_code(&self) -> Result<PairCodeShown, ApiError> {
        let offline = "error.pair_show_offline";
        let body = self.server_request("POST", "/api/v1/pair/code", None, offline)?;
        let code: PairCode =
            serde_json::from_slice(&body).map_err(|_| key(ErrorCode::Unavailable, offline))?;
        let (saved, _) = self.server.paired()?;
        let link = PairLink {
            address: saved.address.clone(),
            code: code.code.clone(),
            fingerprint: saved.fingerprint.clone(),
        }
        .encode();
        Ok(PairCodeShown {
            code: code.code,
            expires: code.expires,
            address: saved.address,
            link,
        })
    }

    fn server_devices(&self) -> Result<PairedDevices, ApiError> {
        let offline = "error.devices_offline";
        let body = self.server_request("GET", "/api/v1/devices", None, offline)?;
        let answer: Devices =
            serde_json::from_slice(&body).map_err(|_| key(ErrorCode::Unavailable, offline))?;
        Ok(PairedDevices {
            devices: answer
                .devices
                .into_iter()
                .filter(|d| d.revoked.is_none())
                .map(|d| PairedDevice {
                    this: d.id == answer.this,
                    id: d.id,
                    name: d.name,
                    platform: d.platform,
                    paired: d.created,
                })
                .collect(),
        })
    }

    fn server_revoke(&self, args: &ServerDeviceRevoke) -> Result<PairedDevices, ApiError> {
        let offline = "error.devices_offline";
        let (saved, _) = self.server.paired()?;
        let body = serde_json::to_vec(&DeviceRevoke {
            device: args.device,
        })
        .map_err(internal)?;
        let body = self.server_request("POST", "/api/v1/devices/revoke", Some(body), offline)?;
        let revoked: Vec<DeviceInfo> =
            serde_json::from_slice(&body).map_err(|_| key(ErrorCode::Unavailable, offline))?;
        if revoked.iter().any(|d| d.id == saved.device) {
            // This device removed itself (or the device it was paired through): it forgets
            // the server; its notes stay.
            self.server_forget(&saved)?;
            return Ok(PairedDevices {
                devices: Vec::new(),
            });
        }
        self.server_devices()
    }

    /// Ends the pairing on this side: connection, token and what was remembered.
    /// Only the pairing `removed`: one made meanwhile with another server stays.
    fn server_forget(&self, removed: &Saved) -> Result<(), ApiError> {
        let _lifecycle = self.server.lifecycle();
        let current = self.server.inner().saved.as_ref().is_some_and(|saved| {
            saved.device == removed.device && saved.instance == removed.instance
        });
        if !current {
            return Ok(());
        }
        self.link_stop();
        self.server.store_token(None)?;
        {
            let mut inner = self.server.inner();
            inner.token = None;
            inner.saved = None;
            inner.state = None;
            inner.last_synced = None;
        }
        forget(
            &mut self.engine(),
            Event::ServerChanged {
                status: ServerStatus::none(),
            },
        )
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // The connection's thread holds the core weakly and ends by itself; stopping it here
        // only makes that prompt. Never joined: a drop must not wait for the network.
        let (link, transfers) = {
            let mut inner = self.server.inner();
            (inner.link.take(), inner.transfers.take())
        };
        drop(link);
        if let Some(transfers) = transfers {
            transfers.stop();
        }
        // The read loop ends with its core: its thread, the scheduler's, and llama-server. A
        // running job is cancelled, which closes its connection; nothing here waits for a model.
        self.reader.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_file_is_for_its_owner_alone_and_only_a_token_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (Id::from_u128(1), Id::from_u128(2));
        assert_eq!(read_token(dir.path()), None);
        write_token(dir.path(), "pgd_first", a).unwrap();
        write_token(dir.path(), "pgd_second", b).unwrap();
        // The token comes with the server installation it belongs to.
        assert_eq!(read_token(dir.path()), Some(("pgd_second".to_owned(), b)));
        let file = dir.path().join(TOKEN_FILE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            // A token others may read is not used.
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(read_token(dir.path()), None);
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert!(read_token(dir.path()).is_some());
        }
        assert!(!dir.path().join(format!("{TOKEN_FILE}.part")).exists());

        // Something else under the name is never taken for a token: other text, a token
        // without its server, something long, a link.
        for junk in [
            "not a token".to_owned(),
            "pgd_alone".to_owned(),
            "pgd_token\nnot an id\n".to_owned(),
            "pgd_".repeat(200),
        ] {
            std::fs::write(&file, junk).unwrap();
            assert_eq!(read_token(dir.path()), None);
        }
        remove_token(dir.path()).unwrap();
        remove_token(dir.path()).unwrap();
        #[cfg(unix)]
        {
            let elsewhere = dir.path().join("elsewhere");
            write_token(dir.path(), "pgd_elsewhere", a).unwrap();
            std::fs::rename(&file, &elsewhere).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &file).unwrap();
            assert_eq!(read_token(dir.path()), None);
        }
    }

    #[test]
    fn a_device_names_itself_by_its_platform() {
        assert_eq!(device_name("linux"), "Linux");
        assert_eq!(device_name("macos"), "macOS");
        assert_eq!(device_name("plan9"), "Paigares");
        assert!(paigares_model::hub::check_platform(&platform()));
    }
}
