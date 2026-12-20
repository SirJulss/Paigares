//! The device's transport against small servers of the test's own: HTTP requests, the sync
//! connection with its token, reconnects, and TLS that accepts only the pinned certificate.
//! The whole protocol against the real home server runs in `crates/server/tests/app_sync.rs`.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use paigares_model::{DocId, ReadingRoute};
use paigares_sync::transport::{
    Connect, Device, Fingerprint, Link, LinkStatus, Resolve, Target, Timing, TransportError,
    request, spawn,
};
use paigares_sync::{ClientConfig, Cursor, Frame, Imported, Replicas, Source, VersionVector};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};

const CERT: &[u8] = include_bytes!("fixtures/server.cert.der");
const KEY: &[u8] = include_bytes!("fixtures/server.key.der");
const OTHER_CERT: &[u8] = include_bytes!("fixtures/other.cert.der");
const PATIENCE: Duration = Duration::from_secs(20);

struct NoNames;
impl Resolve for NoNames {
    fn resolve(&self, host: &str) -> std::io::Result<Vec<IpAddr>> {
        panic!("{host} must not be looked up")
    }
}

/// The test's servers run on a runtime of their own thread; the transport brings its own.
fn runtime() -> tokio::runtime::Handle {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let handle = rt.handle().clone();
    std::thread::spawn(move || rt.block_on(std::future::pending::<()>()));
    handle
}

fn timing() -> Timing {
    Timing {
        backoff_min: Duration::from_millis(20),
        backoff_max: Duration::from_millis(80),
        ..Timing::default()
    }
}

/// A device without documents that records what the connection tells it.
struct Probe {
    status: std_mpsc::Sender<LinkStatus>,
}

impl Source for Probe {
    fn version(&mut self, _: DocId) -> Option<VersionVector> {
        None
    }
    fn export(&mut self, _: DocId, _: &VersionVector) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}
impl Replicas for Probe {
    fn held(&mut self) -> Vec<DocId> {
        Vec::new()
    }
    fn import(&mut self, _: DocId, _: &[u8]) -> Imported {
        Imported::Applied { changed: false }
    }
}
impl Device for Probe {
    fn now_ms(&mut self) -> u64 {
        1_800_000_000_000
    }
    fn take_changed(&mut self) -> Vec<DocId> {
        Vec::new()
    }
    fn cursor_moved(&mut self, _: Cursor) {}
    fn status(&mut self, status: LinkStatus) {
        let _ = self.status.send(status);
    }
}

fn probe() -> (Probe, std_mpsc::Receiver<LinkStatus>) {
    let (tx, rx) = std_mpsc::channel();
    (Probe { status: tx }, rx)
}

/// Starts a connection to a fixed target.
fn start(target: Target, token: &str, instance: Option<paigares_model::Id>, device: Probe) -> Link {
    spawn(
        Connect {
            target: Box::new(move || Ok(target.clone())),
            token: token.to_owned(),
            instance,
        },
        config(),
        Cursor::default(),
        timing(),
        device,
    )
    .unwrap()
}

fn config() -> ClientConfig {
    ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto)
}

fn wait_for(rx: &std_mpsc::Receiver<LinkStatus>, want: LinkStatus) -> Vec<LinkStatus> {
    let mut seen = Vec::new();
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let status = rx
            .recv_timeout(left)
            .unwrap_or_else(|_| panic!("no {want:?}; saw {seen:?}"));
        seen.push(status);
        if status == want {
            return seen;
        }
    }
}

/// Answers every connection with one canned HTTP response and records the request heads.
async fn canned(listener: TcpListener, response: &'static str, seen: Arc<Mutex<Vec<String>>>) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        let seen = seen.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 8192];
            let mut n = 0;
            while !buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf[n..]).await {
                    Ok(0) | Err(_) => return,
                    Ok(m) => n += m,
                }
            }
            seen.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&buf[..n]).into_owned());
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        });
    }
}

#[test]
fn a_request_carries_host_and_token_and_reads_the_answer() {
    let rt = runtime();
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    rt.spawn(canned(
        listener,
        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\nContent-Length: 2\r\n\r\n{}",
        seen.clone(),
    ));
    let target = Target::resolve(&format!("http://{addr}"), None, &NoNames).unwrap();
    let answer = request(
        &target,
        "POST",
        "/api/v1/pair/code",
        Some("pgd_secret"),
        Some(b"{\"a\":1}".to_vec()),
    )
    .unwrap();
    assert_eq!(
        (answer.status, answer.body.as_slice(), answer.retry_after),
        (429, b"{}".as_slice(), Some(7))
    );
    let head = seen.lock().unwrap()[0].to_ascii_lowercase();
    assert!(
        head.starts_with("post /api/v1/pair/code http/1.1\r\n"),
        "{head}"
    );
    assert!(head.contains(&format!("\r\nhost: {addr}\r\n")), "{head}");
    assert!(
        head.contains("\r\nauthorization: bearer pgd_secret\r\n"),
        "{head}"
    );
    assert!(
        head.contains("\r\ncontent-type: application/json\r\n"),
        "{head}"
    );
    // Nothing of the device beyond the product and its version.
    assert!(head.contains("\r\nuser-agent: paigares/"), "{head}");
}

#[test]
fn a_server_that_is_not_there_is_unreachable_and_garbage_is_not_the_protocol() {
    let rt = runtime();
    // A port nobody listens on: bound, read, and closed again.
    let gone = {
        let l = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        l.local_addr().unwrap()
    };
    let target = Target::resolve(&format!("http://{gone}"), None, &NoNames).unwrap();
    assert!(matches!(
        request(&target, "GET", "/api/v1/hello", None, None),
        Err(TransportError::Unreachable(_))
    ));

    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(canned(
        listener,
        "SSH-2.0-OpenSSH_9.9\r\n\r\n",
        Arc::default(),
    ));
    let target = Target::resolve(&format!("http://{addr}"), None, &NoNames).unwrap();
    assert!(matches!(
        request(&target, "GET", "/api/v1/hello", None, None),
        Err(TransportError::Protocol(_))
    ));
}

#[cfg(unix)]
#[test]
fn a_request_reaches_a_unix_socket() {
    let rt = runtime();
    let dir = std::env::temp_dir().join(format!("pg-transport-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("s.sock");
    let _ = std::fs::remove_file(&path);
    let listener = rt
        .block_on(async { tokio::net::UnixListener::bind(&path) })
        .unwrap();
    rt.spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf).await;
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await;
        }
    });
    let answer = request(&Target::unix(&path), "GET", "/livez", None, None).unwrap();
    assert_eq!(
        (answer.status, answer.body.as_slice()),
        (200, b"ok".as_slice())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a WebSocket server of the test does with each connection, by its number from 0.
#[derive(Clone, Copy)]
enum Act {
    /// Refuses the upgrade with this status.
    Refuse(u16),
    /// Reads `Hello`, answers `Revoked` and closes.
    Revoke,
    /// Reads `Hello` and drops the connection.
    Drop,
}

/// The `Authorization` header and first frame of a connection.
type Seen = (String, Option<Frame>);

struct WsServer {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    count: Arc<AtomicUsize>,
}

fn ws_server(rt: &tokio::runtime::Handle, script: Vec<Act>) -> WsServer {
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let count = Arc::new(AtomicUsize::new(0));
    let (seen2, count2) = (seen.clone(), count.clone());
    rt.spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let n = count2.fetch_add(1, Ordering::SeqCst);
            let act = script[n.min(script.len() - 1)];
            let seen = seen2.clone();
            tokio::spawn(async move {
                let auth = Arc::new(Mutex::new(String::new()));
                let auth2 = auth.clone();
                let callback = move |req: &Request, resp: Response| {
                    *auth2.lock().unwrap() = req
                        .headers()
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    assert_eq!(req.uri().path(), "/api/v1/sync");
                    match act {
                        Act::Refuse(status) => {
                            let mut refusal = ErrorResponse::new(None);
                            *refusal.status_mut() = status.try_into().unwrap();
                            Err(refusal)
                        }
                        _ => Ok(resp),
                    }
                };
                let socket = tokio_tungstenite::accept_hdr_async(stream, callback).await;
                let auth = auth.lock().unwrap().clone();
                let Ok(mut socket) = socket else {
                    seen.lock().unwrap().push((auth, None));
                    return;
                };
                let first = match socket.next().await {
                    Some(Ok(Message::Binary(bytes))) => Frame::decode(&bytes).ok(),
                    _ => None,
                };
                seen.lock().unwrap().push((auth, first));
                if matches!(act, Act::Revoke) {
                    let _ = socket
                        .send(Message::Binary(Frame::Revoked.encode().into()))
                        .await;
                    let _ = socket.close(None).await;
                }
            });
        }
    });
    WsServer { addr, seen, count }
}

#[test]
fn the_connection_says_hello_with_its_token_and_stops_when_revoked() {
    let rt = runtime();
    let server = ws_server(&rt, vec![Act::Revoke]);
    let target = Target::resolve(&format!("http://{}", server.addr), None, &NoNames).unwrap();
    let (device, status) = probe();
    let link = start(target, "pgd_token", None, device);
    let seen = wait_for(&status, LinkStatus::Revoked);
    assert_eq!(seen, vec![LinkStatus::Connecting, LinkStatus::Revoked]);
    let (auth, first) = server.seen.lock().unwrap()[0].clone();
    assert_eq!(auth, "Bearer pgd_token");
    assert!(matches!(first, Some(Frame::Hello(_))), "{first:?}");
    // Revoked is final: no second connection.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(server.count.load(Ordering::SeqCst), 1);
    assert!(link.ended());
}

#[test]
fn a_refused_token_is_a_revoked_device() {
    let rt = runtime();
    let server = ws_server(&rt, vec![Act::Refuse(401)]);
    let target = Target::resolve(&format!("http://{}", server.addr), None, &NoNames).unwrap();
    let (device, status) = probe();
    let link = start(target, "pgd_old", None, device);
    wait_for(&status, LinkStatus::Revoked);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(server.count.load(Ordering::SeqCst), 1);
    link.stop();
}

#[test]
fn a_lost_connection_is_opened_again_until_the_handle_goes() {
    let rt = runtime();
    // A full server, two dropped connections, then one that revokes: every one before is
    // tried again, with the status offline in between.
    let server = ws_server(
        &rt,
        vec![Act::Refuse(429), Act::Drop, Act::Drop, Act::Revoke],
    );
    let target = Target::resolve(&format!("http://{}", server.addr), None, &NoNames).unwrap();
    let (device, status) = probe();
    let _link = start(target, "pgd_token", None, device);
    let seen = wait_for(&status, LinkStatus::Revoked);
    assert_eq!(
        seen,
        vec![
            LinkStatus::Connecting,
            LinkStatus::Offline,
            LinkStatus::Offline,
            LinkStatus::Offline,
            LinkStatus::Revoked
        ]
    );
    assert_eq!(server.count.load(Ordering::SeqCst), 4);

    // A handle that is dropped ends the tries.
    let server = ws_server(&rt, vec![Act::Drop]);
    let target = Target::resolve(&format!("http://{}", server.addr), None, &NoNames).unwrap();
    let (device, status) = probe();
    let link = start(target, "pgd_token", None, device);
    wait_for(&status, LinkStatus::Offline);
    link.stop();
    let after = server.count.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(server.count.load(Ordering::SeqCst), after);
}

/// A TLS server with the fixture certificate that answers one canned HTTP response per
/// connection and counts the requests that got through the handshake.
fn tls_server(rt: &tokio::runtime::Handle) -> (SocketAddr, Arc<AtomicUsize>) {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(CERT.to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY.to_vec())),
        )
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = requests.clone();
    rt.spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let (acceptor, counted) = (acceptor.clone(), counted.clone());
            tokio::spawn(async move {
                let Ok(mut stream) = acceptor.accept(stream).await else {
                    return;
                };
                let mut buf = [0u8; 2048];
                if matches!(stream.read(&mut buf).await, Ok(n) if n > 0) {
                    counted.fetch_add(1, Ordering::SeqCst);
                    let _ = stream
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\npinned")
                        .await;
                    let _ = stream.shutdown().await;
                }
            });
        }
    });
    (addr, requests)
}

#[test]
fn tls_accepts_the_pinned_certificate_and_no_other() {
    let rt = runtime();
    let (addr, requests) = tls_server(&rt);
    let url = format!("https://{addr}");

    // Without a fingerprint nothing connects.
    assert_eq!(
        Target::resolve(&url, None, &NoNames),
        Err(TransportError::Certificate)
    );
    // The pinned certificate: the request goes through, whatever name or dates it carries.
    let target = Target::resolve(&url, Some(Fingerprint::of(CERT)), &NoNames).unwrap();
    let answer = request(&target, "GET", "/api/v1/hello", None, None).unwrap();
    assert_eq!(answer.body, b"pinned");
    assert_eq!(requests.load(Ordering::SeqCst), 1);

    // Another certificate's fingerprint: refused in the handshake, and not one byte of the
    // request (it would carry the token) reaches the server.
    let wrong = Target::resolve(&url, Some(Fingerprint::of(OTHER_CERT)), &NoNames).unwrap();
    assert_eq!(
        request(&wrong, "GET", "/api/v1/hello", Some("pgd_secret"), None),
        Err(TransportError::Fingerprint)
    );
    assert_eq!(requests.load(Ordering::SeqCst), 1);

    // The sync connection obeys the same pin: it never gets as far as the upgrade, and a
    // wrong certificate is an outage to wait out, not a reason to drop the device's token.
    let (device, status) = probe();
    let link = start(wrong, "pgd_secret", None, device);
    wait_for(&status, LinkStatus::Offline);
    link.stop();
    assert_eq!(requests.load(Ordering::SeqCst), 1);
}

#[test]
fn a_plain_server_behind_https_is_not_reachable() {
    let rt = runtime();
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(canned(
        listener,
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
        Arc::default(),
    ));
    let target = Target::resolve(
        &format!("https://{addr}"),
        Some(Fingerprint::of(CERT)),
        &NoNames,
    )
    .unwrap();
    assert!(matches!(
        request(&target, "GET", "/api/v1/hello", None, None),
        Err(TransportError::Unreachable(_))
    ));
}

/// Answers `hello` as the installation `instance` and refuses every upgrade with `401`.
async fn hello_and_401(
    listener: TcpListener,
    instance: paigares_model::Id,
    hits: Arc<AtomicUsize>,
) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            return;
        };
        let hits = hits.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 8192];
            let mut n = 0;
            while !buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                match stream.read(&mut buf[n..]).await {
                    Ok(0) | Err(_) => return,
                    Ok(m) => n += m,
                }
            }
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            let response = if head.starts_with("GET /api/v1/hello ") {
                let body = serde_json::json!({
                    "server": "paigares", "version": "0.4.0-alpha.0", "protocol": 1,
                    "min_client": "0.4.0-alpha.0", "instance": instance, "name": "Heim",
                    "kernel": 1, "auth": ["token"], "time": 0,
                })
                .to_string();
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
            } else {
                hits.fetch_add(1, Ordering::SeqCst);
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n".to_owned()
            };
            let _ = stream.write_all(response.as_bytes()).await;
            let _ = stream.shutdown().await;
        });
    }
}

#[test]
fn only_the_paired_server_can_tell_a_device_it_was_removed() {
    let rt = runtime();
    let paired = paigares_model::Id::from_u128(0x1111);
    let other = paigares_model::Id::from_u128(0x2222);

    // Another installation answers at the address (a fresh data directory, a restored copy
    // of another server): its `401` leaves the device offline, token and all.
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    rt.spawn(hello_and_401(listener, other, hits.clone()));
    let target = Target::resolve(&format!("http://{addr}"), None, &NoNames).unwrap();
    let (device, status) = probe();
    let link = start(target, "pgd_token", Some(paired), device);
    wait_for(&status, LinkStatus::Offline);
    while hits.load(Ordering::SeqCst) < 3 {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!link.ended(), "it keeps trying");
    assert!(status.try_iter().all(|s| s == LinkStatus::Offline));
    link.stop();

    // The paired installation says the same: the device is removed.
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(hello_and_401(listener, paired, Arc::default()));
    let target = Target::resolve(&format!("http://{addr}"), None, &NoNames).unwrap();
    let (device, status) = probe();
    let _link = start(target, "pgd_token", Some(paired), device);
    wait_for(&status, LinkStatus::Revoked);

    // A `403` is the server refusing the request, never a removal.
    let server = ws_server(&rt, vec![Act::Refuse(403), Act::Refuse(403), Act::Revoke]);
    let target = Target::resolve(&format!("http://{}", server.addr), None, &NoNames).unwrap();
    let (device, status) = probe();
    let _link = start(target, "pgd_token", None, device);
    let seen = wait_for(&status, LinkStatus::Revoked);
    assert_eq!(
        seen.iter().filter(|s| **s == LinkStatus::Offline).count(),
        2
    );
}

#[test]
fn an_address_that_does_not_resolve_yet_is_resolved_again_for_every_try() {
    let rt = runtime();
    let server = ws_server(&rt, vec![Act::Revoke]);
    let addr = server.addr;
    let tries = Arc::new(AtomicUsize::new(0));
    let counted = tries.clone();
    let (device, status) = probe();
    // No network when the app starts: the name resolves from the third try on.
    let _link = spawn(
        Connect {
            target: Box::new(move || {
                if counted.fetch_add(1, Ordering::SeqCst) < 2 {
                    Err(TransportError::Unreachable("no such host".into()))
                } else {
                    Target::resolve(&format!("http://{addr}"), None, &NoNames)
                }
            }),
            token: "pgd_token".into(),
            instance: None,
        },
        config(),
        Cursor::default(),
        timing(),
        device,
    )
    .unwrap();
    let seen = wait_for(&status, LinkStatus::Revoked);
    assert_eq!(
        seen,
        vec![
            LinkStatus::Connecting,
            LinkStatus::Offline,
            LinkStatus::Offline,
            LinkStatus::Revoked
        ]
    );
    assert_eq!(tries.load(Ordering::SeqCst), 3);
    assert_eq!(server.count.load(Ordering::SeqCst), 1);
}

#[test]
fn a_name_with_two_loopback_addresses_reaches_the_one_that_listens() {
    struct Both;
    impl Resolve for Both {
        fn resolve(&self, _: &str) -> std::io::Result<Vec<IpAddr>> {
            Ok(vec!["::1".parse().unwrap(), "127.0.0.1".parse().unwrap()])
        }
    }
    let rt = runtime();
    // The server listens on 127.0.0.1 only, as `paigares serve` does by default.
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    rt.spawn(canned(
        listener,
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok",
        seen.clone(),
    ));
    let target = Target::resolve(&format!("localhost:{port}"), None, &Both).unwrap();
    let answer = request(&target, "GET", "/api/v1/hello", None, None).unwrap();
    assert_eq!(answer.body, b"ok");
    let head = seen.lock().unwrap()[0].to_ascii_lowercase();
    assert!(
        head.contains(&format!("\r\nhost: localhost:{port}\r\n")),
        "{head}"
    );
}
