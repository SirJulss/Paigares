//! # paigares-server
//!
//! The home server: one binary, `paigares`, with the same core as the apps in the hub role
//! (plan "Sync, Server und Zusammenarbeit", architecture §7). It relays sync over one WebSocket
//! per client, holds accounts and access control, serves the web UI and, in mode (a), reads
//! handwriting with open models. It contains no business logic of its own.
//!
//! Reachable only inside a tailnet or a WireGuard network, never on the open internet:
//! - `listen` is a unix socket shared with the tailscale sidecar (mode 0660), or a loopback
//!   address for local runs;
//! - Tailscale identity headers are trusted only on that socket;
//! - `tls_listen` (later) serves apps on a WireGuard address with a pinned self-signed
//!   certificate.
//!
//! Routes so far: `GET /api/v1/hello` (no authentication), `POST /api/v1/pair` (a pairing
//! code for a device token), `POST /api/v1/pair/code` (a paired device asks for a code to
//! show), `GET /api/v1/devices` and `POST /api/v1/devices/revoke` (a paired device lists and
//! removes the account's devices), `GET /api/v1/sync` (the WebSocket of a paired device,
//! [`sync`]), `GET` and `PUT /api/v1/blobs/<hash>` with `GET /api/v1/blobs/<hash>/upload` and
//! `POST /api/v1/blobs/<hash>/check` (a paired device fetches and brings PDF files in pieces,
//! [`blobs`]) and `GET /livez`. The command line reaches the running server through its administration
//! socket ([`admin`]) for `user`, `pair` and `device`; `import-v03`, `backup`, `verify` and
//! `restore` work on a data directory.
//!
//! Test 2 runs the server only on loopback or a unix socket (plan, "Entscheidungen beim Bau",
//! SP-TAILNET, and the owner's loopback exception of 19 December 2026): [`bind`] refuses every
//! address outside 127.0.0.0/8 and ::1, whatever the configuration says. Addresses are IPs,
//! never host names, so the check is on the address that is bound, not on a name like
//! `localhost`.

pub mod admin;
pub mod blobs;
pub mod config;
pub mod instance;
pub mod sync;

use std::future::Future;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::Router;
use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::StatusCode;
use axum::http::header::{HOST, ORIGIN, RETRY_AFTER};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use paigares_core::{Core, HubCore, HubOptions, MemoryBacking, SystemEnv};
use paigares_model::hub::{DeviceAuth, DeviceRevoke, Devices, PairExchange};
use paigares_model::{ApiError, AuthMethod, CoreRole, ErrorCode, ErrorParam, Id, ServerHello};

pub use config::{Config, Listen};

/// Oldest app version this server accepts: 0.4 is the first release of the rebuild (plan,
/// "Releases statt großem Wurf"). Raised before a migration that older apps cannot read; never
/// above the server's own version.
pub const MIN_CLIENT: &str = "0.4.0-alpha.0";

/// The largest body of `POST /api/v1/pair`.
pub const PAIR_BODY_MAX: usize = 4 * 1024;

/// What the handlers share.
#[derive(Debug)]
pub struct AppState {
    core: Core,
    hello: ServerHello,
    sync: Arc<sync::Sync>,
    /// Where the data lives; `None` for a server in memory (tests).
    data_dir: Option<PathBuf>,
    /// One look at a stored file at a time ([`blobs::check`]).
    blob_checks: Arc<tokio::sync::Semaphore>,
}

impl AppState {
    /// The state for a configuration: opens the server's database in `server.data_dir` (the
    /// documents, the account and the devices) and reads the instance id there, creating both
    /// on the first start.
    pub fn open(config: &Config) -> std::io::Result<Arc<AppState>> {
        let dir = &config.server.data_dir;
        // The database first: it creates the directory for the server's account alone.
        let hub = HubCore::open_dir(dir).map_err(|e| {
            std::io::Error::other(format!(
                "cannot open the server's database: {e} {:?}",
                e.params
            ))
        })?;
        let instance = instance::load_or_create(dir)?;
        Ok(AppState::with_hub(config, instance, hub, Some(dir.clone())))
    }

    /// The state for a configuration and a known instance id, with everything in memory.
    pub fn new(config: &Config, instance: Id) -> Arc<AppState> {
        let hub = match HubCore::open(
            Box::new(MemoryBacking::new()),
            Arc::new(SystemEnv),
            HubOptions::default(),
        ) {
            Ok(hub) => hub,
            Err(e) => unreachable!("an empty hub in memory always opens: {e}"),
        };
        AppState::with_hub(config, instance, hub, None)
    }

    fn with_hub(
        config: &Config,
        instance: Id,
        hub: HubCore,
        data_dir: Option<PathBuf>,
    ) -> Arc<AppState> {
        let core = Core::new(CoreRole::Hub);
        let caps = core.capabilities();
        let mut auth = vec![AuthMethod::Token, AuthMethod::Pairing];
        if config.server.trust_tailscale_headers {
            auth.push(AuthMethod::Tailscale);
        }
        let hello = ServerHello {
            server: ServerHello::SERVER.to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol: caps.protocol,
            min_client: MIN_CLIENT.to_owned(),
            instance,
            name: config.server.name.clone(),
            kernel: caps.recognition.kernel,
            auth,
            time: 0,
        };
        let sync = Arc::new(sync::Sync::new(hub, &hello.version, MIN_CLIENT));
        Arc::new(AppState {
            blob_checks: Arc::new(tokio::sync::Semaphore::new(1)),
            core,
            hello,
            sync,
            data_dir,
        })
    }

    /// The core of this server.
    pub fn core(&self) -> &Core {
        &self.core
    }

    /// The hub with its store and connections.
    pub fn sync(&self) -> &Arc<sync::Sync> {
        &self.sync
    }
}

/// The HTTP routes.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/hello", get(hello))
        .route(
            "/api/v1/pair",
            post(pair).layer(DefaultBodyLimit::max(PAIR_BODY_MAX)),
        )
        .route("/api/v1/pair/code", post(pair_code))
        .route("/api/v1/devices", get(devices))
        .route(
            "/api/v1/devices/revoke",
            post(device_revoke).layer(DefaultBodyLimit::max(PAIR_BODY_MAX)),
        )
        .route("/api/v1/sync", get(sync::upgrade))
        .route(
            "/api/v1/blobs/{hash}",
            get(blobs::download)
                .put(blobs::upload)
                .layer(DefaultBodyLimit::disable()),
        )
        .route("/api/v1/blobs/{hash}/upload", get(blobs::upload_state))
        .route("/api/v1/blobs/{hash}/check", post(blobs::check))
        .route("/livez", get(livez))
        .fallback(not_found)
        .layer(middleware::from_fn(same_server))
        .with_state(state)
}

/// Refuses a request that a web page of another site could have sent (DNS rebinding, or a
/// page posting across sites): `Host` must name the server on loopback ([`loopback_host`]),
/// and an `Origin`, when there is one, must be the server itself. Apps send no `Origin`.
async fn same_server(request: Request, next: Next) -> Response {
    let headers = request.headers();
    // HTTP/2 carries the host in the authority of the URI.
    let host = match headers.get(HOST) {
        Some(h) => h.to_str().ok(),
        None => request.uri().authority().map(|a| a.as_str()),
    };
    let Some(host) = host.filter(|h| loopback_host(h)) else {
        return error_response(ApiError::new(ErrorCode::Forbidden).with_key("error.host_refused"));
    };
    if let Some(origin) = headers.get(ORIGIN) {
        let own = origin.to_str().ok().is_some_and(|o| {
            ["http://", "https://"].iter().any(|scheme| {
                o.strip_prefix(scheme)
                    .is_some_and(|rest| rest.eq_ignore_ascii_case(host))
            })
        });
        if !own {
            return error_response(
                ApiError::new(ErrorCode::Forbidden).with_key("error.origin_refused"),
            );
        }
    }
    next.run(request).await
}

/// Whether a `Host` header names this server on loopback: an address in 127.0.0.0/8 or `[::1]`,
/// or `localhost`, each with an optional port. A site's own name never passes, so a page that
/// rebinds its name to 127.0.0.1 is refused. `localhost` passes because no other site can carry
/// that name. The tailnet name joins with the tailnet listener (SP-TAILNET).
pub fn loopback_host(host: &str) -> bool {
    let (name, port) = match host.strip_prefix('[') {
        Some(rest) => match rest.split_once(']') {
            Some((ip, tail)) => (ip, tail),
            None => return false,
        },
        None => match host.split_once(':') {
            Some((name, _)) => (name, &host[name.len()..]),
            None => (host, ""),
        },
    };
    let port_ok = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| p.parse::<u16>().is_ok());
    let bracketed = host.starts_with('[');
    let name_ok = if bracketed {
        name.parse::<std::net::Ipv6Addr>()
            .is_ok_and(|ip| loopback_only(IpAddr::V6(ip)))
    } else {
        name.eq_ignore_ascii_case("localhost")
            || name
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|ip| ip.is_loopback())
    };
    port_ok && name_ok
}

async fn hello(State(state): State<Arc<AppState>>) -> Json<ServerHello> {
    let mut hello = state.hello.clone();
    hello.time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    Json(hello)
}

/// `POST /api/v1/pair`: a new device exchanges a pairing code for its token and the account.
async fn pair(
    State(state): State<Arc<AppState>>,
    body: Result<Json<PairExchange>, JsonRejection>,
) -> Response {
    let Json(req) = match body {
        Ok(body) => body,
        Err(e) => {
            return error_response(
                ApiError::new(ErrorCode::BadRequest)
                    .with_key("error.bad_arguments")
                    .with_param("reason", e.body_text()),
            );
        }
    };
    let result = state
        .sync
        .with(move |s| s.store().pair_exchange(&req))
        .await
        .and_then(|r| r);
    match result {
        Ok(paired) => {
            tracing::info!(device = %paired.device, "a device paired");
            Json(paired).into_response()
        }
        Err(e) => error_response(e),
    }
}

/// `POST /api/v1/pair/code`: a paired device asks for a code to show (Einstellungen ›
/// Heimserver › Gerät koppeln). Needs its device token; a device paired with the code is
/// recorded as paired by this one, and revoking this one revokes it too.
async fn pair_code(State(state): State<Arc<AppState>>, headers: axum::http::HeaderMap) -> Response {
    let Some(token) = sync::bearer(&headers) else {
        return error_response(
            ApiError::new(ErrorCode::Unauthorized).with_key("error.token_missing"),
        );
    };
    let result = state
        .sync
        .with(move |s| {
            let who = s
                .store()
                .device_auth(&paigares_model::hub::DeviceAuth { token })?;
            s.store().pair_code(
                &paigares_model::hub::PairCodeCreate {},
                paigares_model::hub::PairedBy::Device(who.device),
            )
        })
        .await
        .and_then(|r| r);
    match result {
        Ok(code) => Json(code).into_response(),
        Err(e) => error_response(e),
    }
}

/// `GET /api/v1/devices`: the account's devices and which of them asks (Einstellungen ›
/// Heimserver › Geräte). Needs a device token.
async fn devices(State(state): State<Arc<AppState>>, headers: axum::http::HeaderMap) -> Response {
    let Some(token) = sync::bearer(&headers) else {
        return error_response(
            ApiError::new(ErrorCode::Unauthorized).with_key("error.token_missing"),
        );
    };
    let result = state
        .sync
        .with(move |s| {
            let who = s.store().device_auth(&DeviceAuth { token })?;
            Ok(Devices {
                this: who.device,
                devices: s.store().devices(),
            })
        })
        .await
        .and_then(|r| r);
    match result {
        Ok(devices) => Json(devices).into_response(),
        Err(e) => error_response(e),
    }
}

/// `POST /api/v1/devices/revoke`: a paired device removes a device of its account, itself
/// included ("Trennen"). As from the command line, every device paired through the removed
/// one goes with it and their connections close. Needs a device token; answers the devices it
/// removed.
async fn device_revoke(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    body: Result<Json<DeviceRevoke>, JsonRejection>,
) -> Response {
    let Some(token) = sync::bearer(&headers) else {
        return error_response(
            ApiError::new(ErrorCode::Unauthorized).with_key("error.token_missing"),
        );
    };
    let Json(req) = match body {
        Ok(body) => body,
        Err(e) => {
            return error_response(
                ApiError::new(ErrorCode::BadRequest)
                    .with_key("error.bad_arguments")
                    .with_param("reason", e.body_text()),
            );
        }
    };
    let device = req.device;
    let result = state
        .sync
        .with(move |s| {
            let who = s.store().device_auth(&DeviceAuth { token })?;
            let removed = s.revoke(&req)?;
            Ok((who, removed))
        })
        .await
        .and_then(|r| r);
    match result {
        Ok((who, removed)) => {
            tracing::info!(by = %who.device, %device, count = removed.len(), "a device removed a device");
            Json(removed).into_response()
        }
        Err(e) => error_response(e),
    }
}

/// Liveness only: the process answers. Readiness (`/readyz`: database writable, disk free,
/// migrations done) comes with the store.
async fn livez() -> &'static str {
    "ok\n"
}

async fn not_found() -> Response {
    error_response(ApiError::new(ErrorCode::NotFound))
}

/// An error as the JSON envelope with the code's HTTP status; a `429` carries `Retry-After`
/// from the parameter `retry_after_s`.
pub fn error_response(error: ApiError) -> Response {
    let status =
        StatusCode::from_u16(error.code.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let retry = match error.params.get("retry_after_s") {
        Some(ErrorParam::Int(s)) if error.code == ErrorCode::RateLimited => Some(s.to_string()),
        _ => None,
    };
    let mut response = (status, Json(error.into_envelope())).into_response();
    if let Some(s) = retry.and_then(|s| s.parse().ok()) {
        response.headers_mut().insert(RETRY_AFTER, s);
    }
    response
}

/// Whether a TCP address is one the server may listen on without TLS: loopback only
/// (127.0.0.0/8 or ::1). An IPv4-mapped IPv6 address counts as its IPv4 address.
pub fn loopback_only(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.is_loopback(),
            None => v6.is_loopback(),
        },
    }
}

/// A bound listener, ready to serve.
pub enum Bound {
    /// TCP on a loopback address.
    Tcp(tokio::net::TcpListener),
    /// A unix socket; the file is removed when serving ends.
    #[cfg(unix)]
    Unix(tokio::net::UnixListener, std::path::PathBuf),
}

impl Bound {
    /// The address a client connects to.
    pub fn describe(&self) -> String {
        match self {
            Bound::Tcp(l) => l
                .local_addr()
                .map_or_else(|e| format!("tcp ({e})"), |a| a.to_string()),
            #[cfg(unix)]
            Bound::Unix(_, path) => format!("unix:{}", path.display()),
        }
    }
}

/// Binds the listener. A unix socket gets mode 0660 (owner and the sidecar's group only); a stale
/// socket file from a crashed run is replaced, a live one is an error. Anything else at the path
/// (a regular file, a directory, a symlink) is never touched: a typo in `server.listen` must not
/// delete data.
pub async fn bind(listen: &Listen) -> std::io::Result<Bound> {
    match listen {
        Listen::Tcp(addr) if !loopback_only(addr.ip()) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "refusing to listen on {addr}: only loopback (127.0.0.0/8, ::1) or a unix socket"
            ),
        )),
        Listen::Tcp(addr) => Ok(Bound::Tcp(tokio::net::TcpListener::bind(addr).await?)),
        #[cfg(unix)]
        Listen::Unix(path) => {
            use std::os::unix::fs::{FileTypeExt, PermissionsExt};
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // symlink_metadata does not follow links, so a symlink counts as "not a socket".
            match std::fs::symlink_metadata(path) {
                Ok(meta) if !meta.file_type().is_socket() => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        format!(
                            "{} exists and is not a socket; refusing to replace it",
                            path.display()
                        ),
                    ));
                }
                Ok(_) => {
                    if std::os::unix::net::UnixStream::connect(path).is_ok() {
                        return Err(std::io::Error::new(
                            std::io::ErrorKind::AddrInUse,
                            format!("another server answers on {}", path.display()),
                        ));
                    }
                    std::fs::remove_file(path)?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            let listener = tokio::net::UnixListener::bind(path)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660))?;
            Ok(Bound::Unix(listener, path.clone()))
        }
        #[cfg(not(unix))]
        Listen::Unix(_) => Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "unix sockets need a unix system; use a loopback address",
        )),
    }
}

/// Runs the whole server on `bound` until `shutdown` completes: the routes, the hub's timers
/// and, with a data directory on a unix system, the administration socket. Open sync
/// connections end when it stops.
pub async fn run(
    state: Arc<AppState>,
    bound: Bound,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(dir) = &state.data_dir {
        let listener = admin::bind(dir).await.map_err(|e| {
            std::io::Error::new(
                e.kind(),
                format!(
                    "cannot open the administration socket {}: {e}",
                    admin::socket_path(dir).display()
                ),
            )
        })?;
        tokio::spawn(admin::serve(
            listener,
            state.sync.clone(),
            admin::socket_path(dir),
        ));
    }
    tokio::spawn(state.sync.clone().tick());
    let sync = state.sync.clone();
    let app = router(state);
    serve(bound, app, async move {
        shutdown.await;
        sync.stop();
    })
    .await
}

/// Serves `app` on `bound` until `shutdown` completes, then finishes open requests.
pub async fn serve(
    bound: Bound,
    app: Router,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    match bound {
        Bound::Tcp(listener) => {
            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown)
                .await
        }
        #[cfg(unix)]
        Bound::Unix(listener, path) => {
            let result = axum::serve(listener, app)
                .with_graceful_shutdown(shutdown)
                .await;
            let _ = std::fs::remove_file(&path);
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::loopback_host;

    #[test]
    fn hosts_that_name_the_server_on_loopback() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:8795",
            "127.4.5.6:1",
            "[::1]",
            "[::1]:8795",
            "localhost",
            "LOCALHOST:8795",
        ] {
            assert!(loopback_host(host), "{host}");
        }
        for host in [
            "",
            "rebind.attacker.example",
            "rebind.attacker.example:8795",
            "127.0.0.1.nip.io",
            "localhost.attacker.example",
            "192.168.1.5:8795",
            "0.0.0.0:8795",
            "[::]:8795",
            "[::ffff:10.0.0.1]",
            "::1",
            "127.1",
            "127.0.0.1:",
            "127.0.0.1:99999",
            "127.0.0.1:8795:1",
            "[::1]8795",
            "[::1",
        ] {
            assert!(!loopback_host(host), "{host}");
        }
    }
}
