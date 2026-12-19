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
//! Routes so far: `GET /api/v1/hello` (no authentication) and `GET /livez`. Subcommands so far:
//! `serve`, `import-v03`, `backup`, `verify`, `restore`; to come: `user`.

pub mod config;
pub mod instance;

use std::future::Future;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use paigares_core::Core;
use paigares_model::{ApiError, AuthMethod, CoreRole, ErrorCode, Id, ServerHello};

pub use config::{Config, Listen};

/// Oldest app version this server accepts: 0.4 is the first release of the rebuild (plan,
/// "Releases statt großem Wurf"). Raised before a migration that older apps cannot read; never
/// above the server's own version.
pub const MIN_CLIENT: &str = "0.4.0-alpha.0";

/// What the handlers share.
#[derive(Debug)]
pub struct AppState {
    core: Core,
    hello: ServerHello,
}

impl AppState {
    /// The state for a configuration: reads the instance id from `server.data_dir`, or creates
    /// it on the first start.
    pub fn open(config: &Config) -> std::io::Result<Arc<AppState>> {
        let instance = instance::load_or_create(&config.server.data_dir)?;
        Ok(AppState::new(config, instance))
    }

    /// The state for a configuration and a known instance id.
    pub fn new(config: &Config, instance: Id) -> Arc<AppState> {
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
        Arc::new(AppState { core, hello })
    }

    /// The core of this server.
    pub fn core(&self) -> &Core {
        &self.core
    }
}

/// The HTTP routes.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/hello", get(hello))
        .route("/livez", get(livez))
        .fallback(not_found)
        .with_state(state)
}

async fn hello(State(state): State<Arc<AppState>>) -> Json<ServerHello> {
    let mut hello = state.hello.clone();
    hello.time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    Json(hello)
}

/// Liveness only: the process answers. Readiness (`/readyz`: database writable, disk free,
/// migrations done) comes with the store.
async fn livez() -> &'static str {
    "ok\n"
}

async fn not_found() -> Response {
    error_response(ApiError::new(ErrorCode::NotFound))
}

/// An error as the JSON envelope with the code's HTTP status.
pub fn error_response(error: ApiError) -> Response {
    let status =
        StatusCode::from_u16(error.code.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(error.into_envelope())).into_response()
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
