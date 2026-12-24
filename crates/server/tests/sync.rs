//! The home server end to end on a random loopback port: the account from the command line's
//! socket, two devices built on the core pair over HTTP, sync over `/api/v1/sync` and
//! converge; wrong, reused and revoked credentials are refused, also after a restart.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use paigares_core::{Account, Core, MemoryBacking, Options, SystemEnv};
use paigares_model::hub::{
    AccountCreate, AccountInfo, DeviceInfo, DeviceList, DeviceRevoke, HubCall, PairCode,
    PairCodeCreate, Paired, PairedBy,
};
use paigares_model::ops::{CourseCreate, CourseCreated, InkAdd, InkPage, LibraryList, SessionOpen};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{
    CoreRole, DocId, ErrorEnvelope, IdGenerator, ReadingRoute, SectionId, SessionId, StrokeId,
};
use paigares_server::{AppState, Config, Listen, admin, bind, run};
use paigares_sync::{Client, ClientConfig, Cursor, Frame};
use paigares_testkit::{Rng, synth};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const APP: &str = "0.4.0-alpha.0";
const PATIENCE: Duration = Duration::from_secs(30);

fn now_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

/// A server on its data directory, serving on a random port of 127.0.0.1.
struct Server {
    addr: SocketAddr,
    state: Arc<AppState>,
    data: PathBuf,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl Server {
    async fn start(data: &Path) -> Server {
        let mut config = Config::default();
        config.server.data_dir = data.to_owned();
        // A restart may find the last run still letting go of the database; give it a moment.
        let deadline = Instant::now() + Duration::from_secs(10);
        let state = loop {
            match AppState::open(&config) {
                Ok(state) => break state,
                Err(e) if Instant::now() < deadline => {
                    let _ = e;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => panic!("the server does not open: {e}"),
            }
        };
        let bound = bind(&Listen::Tcp("127.0.0.1:0".parse().unwrap()))
            .await
            .unwrap();
        let addr: SocketAddr = bound.describe().parse().unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(run(state.clone(), bound, async move {
            let _ = stopped.await;
        }));
        let server = Server {
            addr,
            state,
            data: data.to_owned(),
            stop: Some(stop),
            task,
        };
        // The administration socket is bound inside `run`.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !admin::socket_path(data).exists() {
            assert!(Instant::now() < deadline, "no administration socket");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        server
    }

    /// Open sync connections, as the hub counts them.
    async fn connections(&self) -> usize {
        self.state.sync().with(|s| s.connections()).await.unwrap()
    }

    /// Waits until the hub counts `n` open connections.
    async fn connections_reach(&self, n: usize) {
        let deadline = Instant::now() + PATIENCE;
        while self.connections().await != n {
            assert!(Instant::now() < deadline, "the hub keeps connections open");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        tokio::time::timeout(PATIENCE, &mut self.task)
            .await
            .expect("the server stops with open connections")
            .unwrap()
            .unwrap();
    }

    /// Runs an operation through the command line's socket.
    async fn admin<T: serde::de::DeserializeOwned + Send + 'static>(
        &self,
        call: HubCall,
    ) -> Result<T, admin::AdminError> {
        let data = self.data.clone();
        tokio::task::spawn_blocking(move || {
            admin::call(&data, &call).map(|v| serde_json::from_value(v).unwrap())
        })
        .await
        .unwrap()
    }

    async fn code(&self) -> String {
        let code: PairCode = self
            .admin(HubCall::PairCodeCreate(PairCodeCreate {}))
            .await
            .unwrap();
        code.code
    }

    /// `POST /api/v1/pair`: the status, the JSON body and the head of the answer.
    async fn pair_raw(&self, body: &serde_json::Value) -> (u16, serde_json::Value, String) {
        self.post("/api/v1/pair", None, body).await
    }

    /// A paired device asks for a code to show: `POST /api/v1/pair/code`.
    async fn code_for(&self, token: Option<&str>) -> (u16, serde_json::Value) {
        let (status, body, _) = self
            .post("/api/v1/pair/code", token, &serde_json::json!({}))
            .await;
        (status, body)
    }

    async fn post(
        &self,
        path: &str,
        token: Option<&str>,
        body: &serde_json::Value,
    ) -> (u16, serde_json::Value, String) {
        let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        let headers = format!("Host: {}\r\n{auth}", self.addr);
        self.request("POST", path, &headers, body).await
    }

    /// A raw request with the given header lines (each ending in CRLF; `Host` included).
    async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &str,
        body: &serde_json::Value,
    ) -> (u16, serde_json::Value, String) {
        let body = serde_json::to_vec(body).unwrap();
        let mut stream = tokio::net::TcpStream::connect(self.addr).await.unwrap();
        let head = format!(
            "{method} {path} HTTP/1.1\r\n{headers}Content-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.write_all(&body).await.unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).await.unwrap();
        let text = String::from_utf8(answer).unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (
            status,
            serde_json::from_str(body).unwrap(),
            head.to_ascii_lowercase(),
        )
    }

    async fn pair(&self, code: &str, name: &str) -> Result<Paired, (u16, ErrorEnvelope)> {
        let (status, body, _) = self
            .pair_raw(&serde_json::json!({"code": code, "name": name, "platform": "linux"}))
            .await;
        if status == 200 {
            Ok(serde_json::from_value(body).unwrap())
        } else {
            Err((status, serde_json::from_value(body).unwrap()))
        }
    }

    /// Opens `/api/v1/sync` with a token; the HTTP status when it is refused.
    async fn connect(&self, token: Option<&str>) -> Result<Socket, (u16, ErrorEnvelope)> {
        let mut request = format!("ws://{}/api/v1/sync", self.addr)
            .into_client_request()
            .unwrap();
        if let Some(token) = token {
            request
                .headers_mut()
                .insert("Authorization", format!("Bearer {token}").parse().unwrap());
        }
        match tokio_tungstenite::connect_async(request).await {
            Ok((socket, _)) => Ok(socket),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
                let status = response.status().as_u16();
                let body = response.into_body().unwrap_or_default();
                Err((status, serde_json::from_slice(&body).unwrap()))
            }
            Err(e) => panic!("the upgrade failed: {e}"),
        }
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// A device: a core in memory and the sync client the app would run.
struct Device {
    core: Arc<Core>,
    session: Mutex<SessionId>,
    ids: Mutex<(IdGenerator, Rng)>,
}

impl Device {
    fn new(seed: u64) -> Device {
        let core = Core::with(
            CoreRole::Device,
            Box::new(MemoryBacking::new()),
            Arc::new(SystemEnv),
            Options::default(),
        )
        .unwrap();
        let session = core.run(&SessionOpen {}, None).unwrap().session;
        Device {
            core: Arc::new(core),
            session: Mutex::new(session),
            ids: Mutex::new((IdGenerator::new(), Rng::new(seed))),
        }
    }

    fn id(&self) -> paigares_model::Id {
        let mut g = self.ids.lock().unwrap();
        let random = g.1.id_bytes();
        g.0.next(now_ms(), random)
    }

    fn session(&self) -> SessionId {
        *self.session.lock().unwrap()
    }

    /// Pairing: the device adopts the account with what it wrote before.
    fn adopt(&self, account: &AccountInfo) {
        self.core
            .adopt_account(Account {
                user: account.user,
                library: account.library,
                private: account.private,
            })
            .unwrap();
        *self.session.lock().unwrap() = self.core.run(&SessionOpen {}, None).unwrap().session;
    }

    fn course(&self, title: &str) -> CourseCreated {
        self.core
            .run(
                &CourseCreate {
                    session: self.session(),
                    id: DocId(self.id()),
                    section: SectionId(self.id()),
                    title: title.to_owned(),
                },
                None,
            )
            .unwrap()
    }

    fn write(&self, page: DocId, n: usize) -> Vec<StrokeId> {
        let records: Vec<InkRecord> = (0..n)
            .map(|i| {
                let id = StrokeId(self.id());
                let mut g = self.ids.lock().unwrap();
                let s = synth::stroke(&mut g.1, 100.0 + 40.0 * i as f64, 200.0, 12.0, now_ms());
                InkRecord::new(id, paigares_ink::encode(&s).unwrap())
            })
            .collect();
        let ids = records.iter().map(|r| r.id).collect();
        let batch = InkBatch {
            page,
            rev: 0,
            records,
        };
        self.core
            .run(
                &InkAdd {
                    session: self.session(),
                    page,
                    new_page: None,
                },
                Some(&batch),
            )
            .unwrap();
        ids
    }

    /// Writes `n` strokes of random points, each about 300 KiB encoded: ink that does not
    /// compress, to make a page of many MiB.
    fn write_large(&self, page: DocId, n: usize) {
        for chunk in 0..n.div_ceil(5) {
            let records: Vec<InkRecord> = (0..5.min(n - 5 * chunk))
                .map(|_| {
                    let id = StrokeId(self.id());
                    let mut g = self.ids.lock().unwrap();
                    let mut s = synth::stroke(&mut g.1, 100.0, 200.0, 12.0, now_ms());
                    let mut next = 0;
                    s.points = (0..40_000)
                        .map(|_| {
                            // The first point is at 0; times never decrease.
                            let t = next;
                            next += 1 + g.1.range(0.0, 1000.0) as u32;
                            paigares_ink::Point {
                                x: g.1.range(0.0, 20_000.0) as i32,
                                y: g.1.range(0.0, 28_000.0) as i32,
                                pressure: g.1.range(0.0, 1023.0) as u16,
                                t,
                                ..paigares_ink::Point::default()
                            }
                        })
                        .collect();
                    s.dur = s.points.last().map_or(0, |p| p.t).div_ceil(2);
                    let bytes = paigares_ink::encode(&s).unwrap();
                    InkRecord::new(id, bytes)
                })
                .collect();
            let batch = InkBatch {
                page,
                rev: 0,
                records,
            };
            self.core
                .run(
                    &InkAdd {
                        session: self.session(),
                        page,
                        new_page: None,
                    },
                    Some(&batch),
                )
                .unwrap();
        }
    }

    fn strokes(&self, page: DocId) -> Vec<StrokeId> {
        let mut ids: Vec<StrokeId> = self
            .core
            .ink(&InkPage { page })
            .map(|b| b.records.into_iter().map(|r| r.id).collect())
            .unwrap_or_default();
        ids.sort_unstable();
        ids
    }

    fn courses(&self) -> Vec<(DocId, String)> {
        let mut list: Vec<(DocId, String)> = self
            .core
            .run(&LibraryList {}, None)
            .unwrap()
            .courses
            .into_iter()
            .map(|c| (c.id, c.title))
            .collect();
        list.sort_unstable();
        list
    }
}

/// How a device's sync loop ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Stopped,
    Closed,
    Revoked,
}

/// The device's side of the connection, as the app would run it: frames in, frames out, local
/// changes forwarded and the client's timers every 50 ms.
async fn drive(
    core: Arc<Core>,
    mut socket: Socket,
    peer: u64,
    mut stop: oneshot::Receiver<()>,
) -> End {
    let mut client = Client::new(
        ClientConfig::new(APP, "linux", peer, ReadingRoute::Auto),
        Cursor::default(),
    );
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let mut out = client.connect(now_ms());
    loop {
        for frame in out.drain(..) {
            if socket
                .send(Message::Binary(frame.encode().into()))
                .await
                .is_err()
            {
                return End::Closed;
            }
        }
        tokio::select! {
            message = socket.next() => match message {
                Some(Ok(Message::Binary(bytes))) => {
                    let frame = Frame::decode(&bytes).expect("the server's frames decode");
                    if frame == Frame::Revoked {
                        return End::Revoked;
                    }
                    out = client.receive(frame, &mut core.replicas(), now_ms());
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return End::Closed,
                Some(Ok(_)) => {}
            },
            _ = every.tick() => {
                let now = now_ms();
                for doc in core.sync_changed() {
                    out.extend(client.changed(doc, &mut core.replicas(), now));
                }
                out.extend(client.tick(&mut core.replicas(), now));
            }
            _ = &mut stop => return End::Stopped,
        }
    }
}

/// Starts a device's sync loop; the sender stops it.
fn online(
    device: &Device,
    socket: Socket,
    peer: u64,
) -> (oneshot::Sender<()>, tokio::task::JoinHandle<End>) {
    let (stop, stopped) = oneshot::channel();
    let task = tokio::spawn(drive(device.core.clone(), socket, peer, stopped));
    (stop, task)
}

/// Waits until `check` holds.
async fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !check() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn setup() -> (tempfile::TempDir, Server, AccountInfo) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(&dir.path().join("data")).await;
    let account: AccountInfo = server
        .admin(HubCall::AccountCreate(AccountCreate {
            name: "Owner".into(),
        }))
        .await
        .unwrap();
    (dir, server, account)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_paired_devices_converge() {
    let (_dir, server, account) = setup().await;

    // The laptop wrote before it paired; the tablet starts empty.
    let laptop = Device::new(1);
    let tablet = Device::new(2);
    let analysis = laptop.course("Analysis");
    laptop.write(analysis.page, 3);

    let code = server.code().await;
    let laptop_paired = server.pair(&code, "Laptop").await.unwrap();
    assert_eq!(laptop_paired.account, account);
    // The laptop shows the tablet its code (Einstellungen › Heimserver › Gerät koppeln).
    let (status, code) = server.code_for(Some(&laptop_paired.token)).await;
    assert_eq!(status, 200);
    let code: PairCode = serde_json::from_value(code).unwrap();
    let tablet_paired = server.pair(&code.code, "Tablet").await.unwrap();
    laptop.adopt(&laptop_paired.account);
    tablet.adopt(&tablet_paired.account);
    let algebra = tablet.course("Algebra");

    let socket = server.connect(Some(&laptop_paired.token)).await.unwrap();
    let (laptop_stop, laptop_task) = online(&laptop, socket, 0x1a);
    let socket = server.connect(Some(&tablet_paired.token)).await.unwrap();
    let (tablet_stop, tablet_task) = online(&tablet, socket, 0x7b);

    // Each sees the other's course, then both write on the laptop's page.
    eventually("both libraries list both courses", || {
        laptop.courses().len() == 2 && laptop.courses() == tablet.courses()
    })
    .await;
    eventually("the tablet has the laptop's strokes", || {
        tablet.strokes(analysis.page).len() == 3
    })
    .await;
    // The library names the tablet's course before its first page has arrived (CI on pull
    // request #53: the write below met `error.page_not_found` on a busy runner).
    eventually("the laptop has the tablet's page", || {
        laptop.core.ink(&InkPage { page: algebra.page }).is_ok()
    })
    .await;
    tablet.write(analysis.page, 2);
    laptop.write(analysis.page, 2);
    laptop.write(algebra.page, 1);
    eventually("both pages agree", || {
        let a = laptop.strokes(analysis.page);
        a.len() == 7
            && a == tablet.strokes(analysis.page)
            && laptop.strokes(algebra.page).len() == 1
            && laptop.strokes(algebra.page) == tablet.strokes(algebra.page)
    })
    .await;
    let titles: Vec<String> = laptop.courses().into_iter().map(|(_, t)| t).collect();
    assert!(titles.contains(&"Analysis".to_owned()) && titles.contains(&"Algebra".to_owned()));

    // Offline for a while: the laptop writes alone, then comes back and catches the tablet up.
    let _ = laptop_stop.send(());
    assert_eq!(laptop_task.await.unwrap(), End::Stopped);
    laptop.write(analysis.page, 4);
    let socket = server.connect(Some(&laptop_paired.token)).await.unwrap();
    let (laptop_stop, laptop_task) = online(&laptop, socket, 0x1b);
    eventually("the tablet has the offline strokes", || {
        tablet.strokes(analysis.page).len() == 11
            && tablet.strokes(analysis.page) == laptop.strokes(analysis.page)
    })
    .await;

    let _ = laptop_stop.send(());
    let _ = tablet_stop.send(());
    assert_eq!(laptop_task.await.unwrap(), End::Stopped);
    assert_eq!(tablet_task.await.unwrap(), End::Stopped);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wrong_and_reused_codes_are_refused() {
    let (_dir, server, _account) = setup().await;
    let code = server.code().await;
    let mut wrong = code.clone();
    wrong.replace_range(8..9, if code.ends_with('A') { "B" } else { "A" });

    let (status, envelope) = server.pair(&wrong, "Laptop").await.unwrap_err();
    assert_eq!(status, 401);
    assert_eq!(envelope.error.msg_key, "error.pair_code_invalid");

    let paired = server.pair(&code, "Laptop").await.unwrap();
    assert!(paired.token.starts_with("pgd_"));

    let (status, envelope) = server.pair(&code, "Phone").await.unwrap_err();
    assert_eq!(status, 401, "a code works once");
    assert_eq!(envelope.error.msg_key, "error.pair_code_used");

    // A body that is not a pairing request.
    let (status, envelope, _) = server.pair_raw(&serde_json::json!({"code": 5})).await;
    assert_eq!(status, 400);
    assert_eq!(envelope["error"]["code"], "bad_request");

    // Only a paired device gets a code over HTTP.
    let (status, body) = server.code_for(None).await;
    assert_eq!(
        (status, &body["error"]["msg_key"]),
        (401, &serde_json::json!("error.token_missing"))
    );
    let (status, _) = server
        .code_for(Some(&format!("pgd_{}", "B".repeat(43))))
        .await;
    assert_eq!(status, 401);

    // Without a token, or with a made-up one, the sync socket does not open.
    let (status, envelope) = server.connect(None).await.err().unwrap();
    assert_eq!(status, 401);
    assert_eq!(envelope.error.msg_key, "error.token_missing");
    let made_up = format!("pgd_{}", "A".repeat(43));
    let (status, envelope) = server.connect(Some(&made_up)).await.err().unwrap();
    assert_eq!(status, 401);
    assert_eq!(envelope.error.msg_key, "error.token_invalid");
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_revoked_token_is_refused_and_its_connection_ends() {
    let (dir, server, account) = setup().await;
    let code = server.code().await;
    let phone = server.pair(&code, "Phone").await.unwrap();
    let code = server.code().await;
    let laptop = server.pair(&code, "Laptop").await.unwrap();

    // Whoever holds the phone's token pairs a watch with it.
    let (status, code) = server.code_for(Some(&phone.token)).await;
    assert_eq!(status, 200);
    let watch = server
        .pair(code["code"].as_str().unwrap(), "Watch")
        .await
        .unwrap();

    let device = Device::new(3);
    device.adopt(&phone.account);
    let socket = server.connect(Some(&phone.token)).await.unwrap();
    let (_stop, task) = online(&device, socket, 0x33);
    let watch_device = Device::new(4);
    watch_device.adopt(&watch.account);
    let socket = server.connect(Some(&watch.token)).await.unwrap();
    let (_watch_stop, watch_task) = online(&watch_device, socket, 0x34);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let listed: Vec<DeviceInfo> = server
        .admin(HubCall::DeviceList(DeviceList {}))
        .await
        .unwrap();
    let by = listed
        .iter()
        .find(|d| d.id == watch.device)
        .unwrap()
        .paired_by;
    assert_eq!(by, PairedBy::Device(phone.device));

    // Revoking the phone revokes the watch it paired, and both connections end.
    let revoked: Vec<DeviceInfo> = server
        .admin(HubCall::DeviceRevoke(DeviceRevoke {
            device: phone.device,
        }))
        .await
        .unwrap();
    let ids: Vec<_> = revoked.iter().map(|d| d.id).collect();
    assert_eq!(ids, vec![phone.device, watch.device]);
    assert!(revoked.iter().all(|d| d.revoked.is_some()));
    for task in [task, watch_task] {
        let end = tokio::time::timeout(PATIENCE, task).await.unwrap().unwrap();
        assert_eq!(
            end,
            End::Revoked,
            "the open connection hears it was revoked"
        );
    }
    let (status, envelope) = server.connect(Some(&watch.token)).await.err().unwrap();
    assert_eq!(status, 401);
    assert_eq!(envelope.error.msg_key, "error.device_revoked");

    let (status, envelope) = server.connect(Some(&phone.token)).await.err().unwrap();
    assert_eq!(status, 401);
    assert_eq!(envelope.error.msg_key, "error.device_revoked");

    // One device holds a few connections at most.
    let mut open = Vec::new();
    for _ in 0..paigares_server::sync::CONNS_PER_DEVICE {
        open.push(server.connect(Some(&laptop.token)).await.unwrap());
    }
    let (status, envelope) = server.connect(Some(&laptop.token)).await.err().unwrap();
    assert_eq!(status, 429);
    assert_eq!(envelope.error.msg_key, "error.too_many_connections");
    drop(open);

    // A restart keeps the account, the devices and the revocation.
    server.stop().await;
    let server = Server::start(&dir.path().join("data")).await;
    let after: Option<AccountInfo> = server
        .admin(HubCall::AccountGet(Default::default()))
        .await
        .unwrap();
    assert_eq!(after, Some(account));
    let (status, _) = server.connect(Some(&phone.token)).await.err().unwrap();
    assert_eq!(status, 401);
    assert!(server.connect(Some(&laptop.token)).await.is_ok());
    let devices: Vec<DeviceInfo> = server
        .admin(HubCall::DeviceList(Default::default()))
        .await
        .unwrap();
    assert_eq!(devices.len(), 3);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_command_line_needs_the_running_server() {
    let dir = tempfile::tempdir().unwrap();
    let err = admin::call(dir.path(), &HubCall::PairCodeCreate(PairCodeCreate {})).unwrap_err();
    assert!(matches!(err, admin::AdminError::NotRunning { .. }), "{err}");

    // Pairing needs the account.
    let server = Server::start(&dir.path().join("data")).await;
    let err = server
        .admin::<PairCode>(HubCall::PairCodeCreate(PairCodeCreate {}))
        .await
        .unwrap_err();
    match err {
        admin::AdminError::Refused(e) => assert_eq!(e.msg_key, "error.no_account"),
        other => panic!("expected a refusal, got {other}"),
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let socket = admin::socket_path(&dir.path().join("data"));
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&socket), 0o600);
        assert_eq!(mode(socket.parent().unwrap()), 0o700);
    }
    server.stop().await;
}

/// The running server holds its data directory like the app does (`.paigares-lock`, shared):
/// `paigares backup` of it works, administration socket and all, a restore over it is refused
/// until it stops, and it starts again on the restored data.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_running_server_holds_its_data_directory() {
    let (dir, server, account) = setup().await;
    let data = server.data.clone();
    let backup = dir.path().join("backup");
    let paigares = |args: Vec<std::ffi::OsString>| {
        tokio::task::spawn_blocking(move || {
            std::process::Command::new(env!("CARGO_BIN_EXE_paigares"))
                .args(args)
                .output()
                .unwrap()
        })
    };
    let say = |out: &std::process::Output| {
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };

    let out = paigares(vec![
        "backup".into(),
        data.clone().into(),
        backup.clone().into(),
    ])
    .await
    .unwrap();
    assert!(out.status.success(), "{}", say(&out));

    let restore = || {
        paigares(vec![
            "restore".into(),
            backup.clone().into(),
            data.clone().into(),
            "--replace".into(),
        ])
    };
    let out = restore().await.unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", say(&out));
    assert!(say(&out).contains("in use"), "{}", say(&out));
    // Still serving.
    let again: Option<AccountInfo> = server
        .admin(HubCall::AccountGet(paigares_model::hub::AccountGet {}))
        .await
        .unwrap();
    assert_eq!(again.map(|a| a.user), Some(account.user));

    server.stop().await;
    // The stopped server's last tasks may still let go of the data (see `Server::start`). In the
    // real program they end with the process.
    let deadline = Instant::now() + Duration::from_secs(10);
    let out = loop {
        let out = restore().await.unwrap();
        if out.status.code() != Some(2) || Instant::now() > deadline {
            break out;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert!(out.status.success(), "{}", say(&out));
    let server = Server::start(&data).await;
    let restored: Option<AccountInfo> = server
        .admin(HubCall::AccountGet(paigares_model::hub::AccountGet {}))
        .await
        .unwrap();
    assert_eq!(restored.map(|a| a.user), Some(account.user));
    server.stop().await;
}

#[tokio::test]
async fn only_loopback_or_a_unix_socket() {
    for addr in [
        "0.0.0.0:0",
        "[::]:0",
        "192.168.1.5:0",
        "[::ffff:10.0.0.1]:0",
    ] {
        let err = bind(&Listen::Tcp(addr.parse().unwrap()))
            .await
            .err()
            .unwrap();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput, "{addr}");
    }
    // 127.0.0.0/8 binds; ::1 too where the machine has IPv6.
    assert!(
        bind(&Listen::Tcp("127.0.0.2:0".parse().unwrap()))
            .await
            .is_ok()
    );
    for ip in ["127.0.0.1", "127.255.255.254", "::1", "::ffff:127.0.0.1"] {
        assert!(paigares_server::loopback_only(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["10.0.0.1", "::", "::ffff:10.0.0.1", "fe80::1", "100.64.0.1"] {
        assert!(!paigares_server::loopback_only(ip.parse().unwrap()), "{ip}");
    }
    // A host name is never an address to listen on.
    assert!(Listen::parse("localhost:8795").is_err());
}

/// What a rebinding page or another local program sends: a foreign `Host` and `Origin`.
const FOREIGN: &str = "Host: rebind.attacker.example\r\nOrigin: http://rebind.attacker.example\r\n";

fn pairing(code: &str) -> serde_json::Value {
    serde_json::json!({"code": code, "name": "Laptop", "platform": "linux"})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_revoke_during_the_upgrade_leaves_no_live_connection() {
    let (_dir, server, _account) = setup().await;
    for round in 0..10 {
        let code = server.code().await;
        let paired = server.pair(&code, "Phone").await.unwrap();
        let (socket, _) = tokio::join!(
            server.connect(Some(&paired.token)),
            server.admin::<Vec<DeviceInfo>>(HubCall::DeviceRevoke(DeviceRevoke {
                device: paired.device,
            })),
        );
        let device = Device::new(round);
        if let Ok(socket) = socket {
            let (_stop, task) = online(&device, socket, 0x40 + round);
            let end = tokio::time::timeout(Duration::from_secs(5), task)
                .await
                .expect("a revoked device's connection ends")
                .unwrap();
            assert_eq!(end, End::Revoked, "round {round}");
        }
        server.connections_reach(0).await;
    }
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_connection_cap_holds_under_concurrent_upgrades() {
    let (_dir, server, _account) = setup().await;
    let code = server.code().await;
    let paired = server.pair(&code, "Laptop").await.unwrap();
    let attempts = (0..32).map(|_| server.connect(Some(&paired.token)));
    let mut sockets = Vec::new();
    for attempt in futures_util::future::join_all(attempts).await {
        match attempt {
            Ok(socket) => sockets.push(socket),
            // Refused before the upgrade, so the app can tell it from a network error.
            Err((status, envelope)) => {
                assert_eq!(status, 429);
                assert_eq!(envelope.error.msg_key, "error.too_many_connections");
            }
        }
    }
    assert!(
        sockets.len() <= paigares_server::sync::CONNS_PER_DEVICE,
        "{} upgrades for one device",
        sockets.len()
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    let open = server.connections().await;
    assert!(
        open <= paigares_server::sync::CONNS_PER_DEVICE,
        "{open} connections for one device"
    );
    drop(sockets);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_pages_and_junk_cannot_lock_out_pairing() {
    let (_dir, server, _account) = setup().await;
    let code = server.code().await;
    let wrong = format!(
        "{}{}",
        &code[..8],
        if code.ends_with('A') { "B" } else { "A" }
    );

    // A rebinding page: foreign Host and Origin are refused before anything counts.
    for _ in 0..10 {
        let (status, _, _) = server
            .request("POST", "/api/v1/pair", FOREIGN, &pairing(&wrong))
            .await;
        assert_eq!(status, 403);
    }
    let (status, _, _) = server
        .request(
            "GET",
            "/api/v1/hello",
            "Host: rebind.attacker.example\r\n",
            &serde_json::json!({}),
        )
        .await;
    assert_eq!(status, 403, "a rebinding page cannot read hello either");
    // The right Host with a foreign Origin is refused too.
    let headers = format!(
        "Host: {}\r\nOrigin: http://rebind.attacker.example\r\n",
        server.addr
    );
    let (status, _, _) = server
        .request("POST", "/api/v1/pair", &headers, &pairing(&wrong))
        .await;
    assert_eq!(status, 403);

    // Junk is a bad request and never counts as a failure.
    for junk in ["x", "", "ABCD-EFG0", "ABCDEFGHJK"] {
        let (status, _, _) = server.pair_raw(&pairing(junk)).await;
        assert_eq!(status, 400, "{junk:?}");
    }
    assert!(server.pair(&code, "Laptop").await.is_ok());
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn while_guessing_is_limited_a_new_code_still_pairs() {
    let (_dir, server, _account) = setup().await;
    let code = server.code().await;
    let wrong = format!(
        "{}{}",
        &code[..8],
        if code.ends_with('A') { "B" } else { "A" }
    );
    let mut limited = false;
    for _ in 0..1000 {
        if server.pair(&wrong, "Laptop").await.unwrap_err().0 == 429 {
            limited = true;
            break;
        }
    }
    assert!(limited, "guessing is limited");
    // Even the right short code waits, with Retry-After.
    let (status, envelope, head) = server.pair_raw(&pairing(&code)).await;
    assert_eq!(status, 429);
    assert_eq!(envelope["error"]["msg_key"], "error.pair_rate_limited");
    assert!(head.contains("\r\nretry-after: "), "{head}");
    // A code made now is long enough that guessing it is hopeless, so no limit applies.
    let long = server.code().await;
    assert_eq!(long.len(), 19, "16 characters in four groups: {long}");
    assert_eq!(server.pair(&wrong, "Laptop").await.unwrap_err().0, 429);
    assert!(server.pair(&long, "Laptop").await.is_ok());
    // A paired device's code is long too.
    let paired = server.pair(&server.code().await, "Phone").await.unwrap();
    let (status, body) = server.code_for(Some(&paired.token)).await;
    assert_eq!(status, 200);
    assert_eq!(body["code"].as_str().unwrap().len(), 19);
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_silent_connection_is_closed() {
    let (_dir, server, _account) = setup().await;
    let code = server.code().await;
    let paired = server.pair(&code, "Laptop").await.unwrap();
    server
        .state
        .sync()
        .set_idle_timeout(Duration::from_millis(800));
    let mut socket = server.connect(Some(&paired.token)).await.unwrap();
    let mut client = Client::new(
        ClientConfig::new(APP, "linux", 9, ReadingRoute::Auto),
        Cursor::default(),
    );
    for frame in client.connect(now_ms()) {
        socket
            .send(Message::Binary(frame.encode().into()))
            .await
            .unwrap();
    }
    // Read whatever comes and never answer: the server closes the connection.
    let closed = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match socket.next().await {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => {}
            }
        }
    })
    .await;
    assert!(closed.is_ok(), "the silent connection stays open");
    server.connections_reach(0).await;
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fresh_device_catches_up_on_four_large_pages() {
    let (_dir, server, account) = setup().await;
    let writer = Device::new(31);
    writer.adopt(&account);
    let pages: Vec<DocId> = (0..4)
        .map(|i| {
            let page = writer.course(&format!("Kurs {i}")).page;
            // About 14 MiB each, just under one batch.
            writer.write_large(page, 46);
            page
        })
        .collect();
    let expected: Vec<Vec<StrokeId>> = pages.iter().map(|p| writer.strokes(*p)).collect();

    let code = server.code().await;
    let paired = server.pair(&code, "Writer").await.unwrap();
    let socket = server.connect(Some(&paired.token)).await.unwrap();
    let (_writer_stop, writer_task) = online(&writer, socket, 0x51);

    let code = server.code().await;
    let paired = server.pair(&code, "Reader").await.unwrap();
    let reader = Device::new(32);
    reader.adopt(&paired.account);
    let socket = server.connect(Some(&paired.token)).await.unwrap();
    let (_reader_stop, reader_task) = online(&reader, socket, 0x52);

    // Reading 15 MiB pages back is slow in a debug build: look only at pages still missing,
    // and only every two seconds, so the test does not slow the device it watches.
    let deadline = Instant::now() + Duration::from_secs(240);
    let mut missing: Vec<usize> = (0..pages.len()).collect();
    loop {
        missing.retain(|&i| reader.strokes(pages[i]) != expected[i]);
        if missing.is_empty() {
            break;
        }
        assert!(!writer_task.is_finished(), "the writer's connection ended");
        assert!(
            !reader_task.is_finished(),
            "the reader's connection ended: {:?}",
            reader_task.await
        );
        assert!(
            Instant::now() < deadline,
            "pages {missing:?} of four did not arrive"
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    server.stop().await;
}
