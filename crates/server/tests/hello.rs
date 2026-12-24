//! The server's first routes, in-process and on real sockets.

use std::collections::BTreeMap;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use paigares_model::{AuthMethod, ErrorEnvelope, Id, ServerHello};
use paigares_server::{AppState, Config, Listen, bind, router, serve};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tower::ServiceExt;

fn config(toml: &str) -> Config {
    Config::from_toml(toml, &BTreeMap::new()).unwrap()
}

/// A fixed instance id for tests that do not touch a data directory.
const INSTANCE: Id = Id::from_u128(0x0193_b2c4_d5e6_7f00_8000_0000_0000_0001);

fn state(toml: &str) -> std::sync::Arc<AppState> {
    AppState::new(&config(toml), INSTANCE)
}

fn now_ms() -> u64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

/// `a <= b` for the versions this repository uses: MAJOR.MINOR.PATCH with an optional
/// `-<channel>.<n>`, where a pre-release sorts before its release (SemVer).
fn version_le(a: &str, b: &str) -> bool {
    fn key(v: &str) -> (Vec<u64>, Option<(String, u64)>) {
        let (core, pre) = v.split_once('-').map_or((v, None), |(c, p)| (c, Some(p)));
        let core = core.split('.').map(|n| n.parse().unwrap()).collect();
        let pre = pre.map(|p| {
            let (channel, n) = p.split_once('.').unwrap();
            (channel.to_owned(), n.parse().unwrap())
        });
        (core, pre)
    }
    let (a_core, a_pre) = key(a);
    let (b_core, b_pre) = key(b);
    if a_core != b_core {
        return a_core < b_core;
    }
    match (a_pre, b_pre) {
        (None, None) | (Some(_), None) => true,
        (None, Some(_)) => false,
        (Some(a), Some(b)) => a <= b,
    }
}

/// A request as a local app sends it: `Host` names the loopback address.
async fn get(app: axum::Router, path: &str) -> (StatusCode, Vec<u8>) {
    let request = Request::get(path).header("host", "127.0.0.1:8795");
    let response = app
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap();
    (status, body.to_vec())
}

#[tokio::test]
async fn hello_describes_the_server() {
    let app = router(state("[server]\nname = \"Heimserver\"\n"));
    let before = now_ms();
    let (status, body) = get(app, "/api/v1/hello").await;
    let after = now_ms();
    assert_eq!(status, StatusCode::OK);
    let hello: ServerHello = serde_json::from_slice(&body).unwrap();
    assert_eq!(hello.server, "paigares");
    assert_eq!(hello.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(hello.protocol, 1);
    assert_eq!(hello.min_client, paigares_server::MIN_CLIENT);
    assert_eq!(hello.instance, INSTANCE);
    assert_eq!(hello.name, "Heimserver");
    assert_eq!(hello.kernel, 6);
    assert_eq!(hello.auth, [AuthMethod::Token, AuthMethod::Pairing]);
    assert!(
        (before..=after).contains(&hello.time),
        "{} not in {before}..={after}",
        hello.time
    );

    // The fields of architecture §7 plus `kernel`, nothing else.
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "auth",
            "instance",
            "kernel",
            "min_client",
            "name",
            "protocol",
            "server",
            "time",
            "version"
        ]
    );
}

/// Regression: `min_client` was 1.0.0-alpha.0, above every 0.x app, so a semver check would have
/// locked out the releases 0.4 to 0.9.
#[test]
fn min_client_is_not_above_the_server() {
    let own = env!("CARGO_PKG_VERSION");
    assert!(version_le(paigares_server::MIN_CLIENT, own), "{own}");
    assert!(version_le("0.4.0-alpha.0", "0.4.0"));
    assert!(version_le("0.4.0", "0.4.1-alpha.1"));
    assert!(!version_le("1.0.0-alpha.0", "0.9.0"));
    assert!(!version_le("0.4.0", "0.4.0-rc.1"));
    assert!(version_le("0.4.0-alpha.2", "0.4.0-beta.1"));
}

#[tokio::test]
async fn the_instance_id_lives_in_the_data_directory() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let toml = format!("[server]\ndata_dir = {:?}\n", data.to_str().unwrap());
    let first = AppState::open(&config(&toml)).unwrap();
    let (_, body) = get(router(first), "/api/v1/hello").await;
    let first: ServerHello = serde_json::from_slice(&body).unwrap();
    assert_eq!(first.instance.version(), 7);

    // A restart on the same data keeps the identity.
    let again = AppState::open(&config(&toml)).unwrap();
    let (_, body) = get(router(again), "/api/v1/hello").await;
    let again: ServerHello = serde_json::from_slice(&body).unwrap();
    assert_eq!(again.instance, first.instance);
}

#[tokio::test]
async fn hello_lists_tailscale_only_with_header_trust() {
    let app = router(state("[server]\ntrust_tailscale_headers = true\n"));
    let (_, body) = get(app, "/api/v1/hello").await;
    let hello: ServerHello = serde_json::from_slice(&body).unwrap();
    assert!(hello.auth.contains(&AuthMethod::Tailscale));
}

#[tokio::test]
async fn livez_and_unknown_paths() {
    let app = router(state(""));
    let (status, body) = get(app.clone(), "/livez").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, b"ok\n");

    let (status, body) = get(app, "/api/v1/nothing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let envelope: ErrorEnvelope = serde_json::from_slice(&body).unwrap();
    assert_eq!(envelope.error.msg_key, "error.not_found");
    assert!(!envelope.error.retryable);
}

/// Sends a minimal HTTP/1.1 request over a raw stream and returns status line and body.
async fn raw_get<S: AsyncRead + AsyncWrite + Unpin>(mut stream: S, path: &str) -> (String, String) {
    let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_owned(), body.to_owned())
}

#[tokio::test]
async fn serves_on_loopback_tcp() {
    let bound = bind(&Listen::Tcp("127.0.0.1:0".parse().unwrap()))
        .await
        .unwrap();
    let addr: std::net::SocketAddr = bound.describe().parse().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = router(state(""));
    let server = tokio::spawn(serve(bound, app, async {
        let _ = stopped.await;
    }));

    let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let (status, body) = raw_get(stream, "/api/v1/hello").await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(body.contains("\"server\":\"paigares\""), "{body}");

    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn serves_on_a_unix_socket_with_mode_0660() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("run").join("paigares.sock");
    let listen = Listen::Unix(path.clone());
    let bound = bind(&listen).await.unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o660);

    // A second server on the same live socket is refused.
    assert!(bind(&listen).await.is_err());

    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = router(state(""));
    let server = tokio::spawn(serve(bound, app, async {
        let _ = stopped.await;
    }));

    let stream = tokio::net::UnixStream::connect(&path).await.unwrap();
    let (status, body) = raw_get(stream, "/livez").await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert_eq!(body, "ok\n");

    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
    assert!(!path.exists(), "the socket file is removed on shutdown");
}

#[cfg(unix)]
#[tokio::test]
async fn replaces_a_stale_socket_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paigares.sock");
    // A socket file nobody listens on, as after a crash.
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    assert!(path.exists());
    let bound = bind(&Listen::Unix(path.clone())).await.unwrap();
    assert_eq!(bound.describe(), format!("unix:{}", path.display()));
}

/// Regression: a typo such as `unix:/data/paigares.sqlite` deleted the database and served on its
/// path, because any path that refused a connection counted as a stale socket.
#[cfg(unix)]
#[tokio::test]
async fn never_replaces_a_regular_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paigares.sqlite");
    std::fs::write(&path, b"notes").unwrap();

    let Err(error) = bind(&Listen::Unix(path.clone())).await else {
        panic!("bind replaced a regular file");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
    assert!(error.to_string().contains("not a socket"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap(), b"notes");
}

#[cfg(unix)]
#[tokio::test]
async fn never_replaces_a_symlink_or_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("paigares.sqlite");
    std::fs::write(&target, b"notes").unwrap();

    // A link to a regular file, a dangling link and a link to a stale socket are all refused.
    let link = dir.path().join("link.sock");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let dangling = dir.path().join("dangling.sock");
    std::os::unix::fs::symlink(dir.path().join("missing"), &dangling).unwrap();
    let stale = dir.path().join("stale.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());
    let to_socket = dir.path().join("to-socket.sock");
    std::os::unix::fs::symlink(&stale, &to_socket).unwrap();
    let directory = dir.path().join("dir.sock");
    std::fs::create_dir(&directory).unwrap();

    for path in [&link, &dangling, &to_socket, &directory] {
        let Err(error) = bind(&Listen::Unix(path.clone())).await else {
            panic!("bind replaced {}", path.display());
        };
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{error}");
        assert!(
            std::fs::symlink_metadata(path).is_ok(),
            "{} is gone",
            path.display()
        );
    }
    assert_eq!(std::fs::read(&target).unwrap(), b"notes");
    assert!(stale.exists());
}
