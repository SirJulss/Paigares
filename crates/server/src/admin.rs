//! The administration socket: how `paigares user`, `pair` and `device` reach the running
//! server.
//!
//! The server's database allows one process, so the command line cannot open it while the
//! server runs; it asks the server instead. The socket is `<data_dir>/admin/paigares.sock` in
//! a directory of mode 0700, so only the account the server runs as can connect: the file
//! system is the authentication, nothing listens on the network for it. 0.3 trusted any
//! loopback connection for the same job, which let every local program pair itself.
//!
//! One request per connection, one JSON line each way: a [`HubCall`] in, `{"ok": <answer>}`
//! or `{"error": <ApiError>}` out.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use paigares_model::hub::{DeviceInfo, HubCall};
use paigares_model::{ApiError, ErrorCode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

use crate::sync::Sync;

/// The directory of the socket inside the data directory.
pub const DIR: &str = "admin";

/// The socket's file name.
pub const SOCKET: &str = "paigares.sock";

/// Longest request line.
pub const REQUEST_MAX: u64 = 64 * 1024;

/// The socket of the server whose data is in `data_dir`.
pub fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR).join(SOCKET)
}

/// The answer on the socket.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// The operation's answer.
    Ok(serde_json::Value),
    /// Why it failed.
    Error(ApiError),
}

/// Why the command line got no answer.
#[derive(Debug, thiserror::Error)]
pub enum AdminError {
    /// No server answers on the socket.
    #[error("no server answers on {path}: start it with `paigares serve` ({source})")]
    NotRunning {
        /// The socket.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The connection broke or the answer is not one.
    #[error("the server's answer is broken: {0}")]
    Broken(String),
    /// The server refused the operation.
    #[error("{0}")]
    Refused(ApiError),
}

/// Asks the server whose data is in `data_dir` to run `call` (the command line's side).
#[cfg(unix)]
pub fn call(data_dir: &Path, call: &HubCall) -> Result<serde_json::Value, AdminError> {
    let path = socket_path(data_dir);
    let mut stream = std::os::unix::net::UnixStream::connect(&path)
        .map_err(|source| AdminError::NotRunning { path, source })?;
    let broken = |e: std::io::Error| AdminError::Broken(e.to_string());
    let mut line = serde_json::to_vec(call).map_err(|e| AdminError::Broken(e.to_string()))?;
    line.push(b'\n');
    stream.write_all(&line).map_err(broken)?;
    let mut answer = String::new();
    BufReader::new(stream.take(REQUEST_MAX))
        .read_line(&mut answer)
        .map_err(broken)?;
    match serde_json::from_str(&answer).map_err(|e| AdminError::Broken(e.to_string()))? {
        Reply::Ok(value) => Ok(value),
        Reply::Error(e) => Err(AdminError::Refused(e)),
    }
}

/// The command line on a system without unix sockets.
#[cfg(not(unix))]
pub fn call(data_dir: &Path, _call: &HubCall) -> Result<serde_json::Value, AdminError> {
    Err(AdminError::NotRunning {
        path: socket_path(data_dir),
        source: std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "the administration socket needs a unix system",
        ),
    })
}

/// Creates the socket's directory for the server's account alone and binds the socket. A
/// stale socket from a crashed run is replaced; a live one means another server runs on the
/// same data.
#[cfg(unix)]
pub async fn bind(data_dir: &Path) -> std::io::Result<tokio::net::UnixListener> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    let dir = data_dir.join(DIR);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let meta = std::fs::symlink_metadata(&dir)?;
    if !meta.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} is not a directory", dir.display()),
        ));
    }
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    match crate::bind(&crate::Listen::Unix(dir.join(SOCKET))).await? {
        crate::Bound::Unix(listener, path) => {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
            Ok(listener)
        }
        crate::Bound::Tcp(_) => Err(std::io::Error::other("not a unix socket")),
    }
}

/// Answers requests on the socket until the server stops; removes the socket then.
#[cfg(unix)]
pub async fn serve(listener: tokio::net::UnixListener, sync: Arc<Sync>, path: PathBuf) {
    let stop = crate::sync::stopped(sync.stopped());
    tokio::pin!(stop);
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let sync = sync.clone();
                tokio::spawn(async move {
                    if let Err(e) = answer(stream, &sync).await {
                        tracing::debug!("administration request failed: {e}");
                    }
                });
            }
            () = &mut stop => break,
        }
    }
    let _ = std::fs::remove_file(&path);
}

#[cfg(unix)]
async fn answer(stream: tokio::net::UnixStream, sync: &Sync) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut line = String::new();
    tokio::io::BufReader::new(read.take(REQUEST_MAX))
        .read_line(&mut line)
        .await?;
    let reply = match serde_json::from_str::<HubCall>(&line) {
        Err(e) => Reply::Error(
            ApiError::new(ErrorCode::BadRequest)
                .with_key("error.bad_arguments")
                .with_param("reason", e.to_string()),
        ),
        Ok(call) => {
            let result = sync
                .with(move |s| {
                    let result = s.store().call(&call);
                    // Every device the revocation reached loses its open connections.
                    if let (HubCall::DeviceRevoke(_), Ok(value)) = (&call, &result)
                        && let Ok(devices) =
                            serde_json::from_value::<Vec<DeviceInfo>>(value.clone())
                    {
                        for d in devices {
                            s.revoked(d.id);
                        }
                    }
                    result
                })
                .await
                .and_then(|r| r);
            match result {
                Ok(value) => Reply::Ok(value),
                Err(e) => Reply::Error(e),
            }
        }
    };
    let mut out = serde_json::to_vec(&reply).map_err(std::io::Error::other)?;
    out.push(b'\n');
    write.write_all(&out).await?;
    write.shutdown().await
}
