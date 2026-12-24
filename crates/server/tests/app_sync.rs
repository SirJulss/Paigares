//! Test 2 end to end, as the apps run it: a home server on a loopback port with an account
//! from the command line's socket, and two devices that are whole cores on their own data
//! directories, with the sync connection the app uses (`server.*` of the UI contract, the
//! transport of `paigares-sync`). They pair, write, lose the network, write on both sides,
//! reconnect and converge; a device is restarted, removed and paired again. No stroke is lost.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use paigares_core::{Core, SyncTiming, TOKEN_FILE};
use paigares_model::hub::{
    AccountCreate, AccountInfo, DeviceInfo, DeviceList, HubCall, PairCode, PairCodeCreate,
};
use paigares_model::ops::{
    CourseCreate, CourseCreated, Event, InkAdd, InkPage, LibraryList, SessionOpen, Topic,
};
use paigares_model::server::{
    PairCodeShown, PairedDevices, ServerCheck, ServerConnect, ServerDeviceRevoke, ServerDevices,
    ServerIdentity, ServerPairCode, ServerRetry, ServerState, ServerStatus, ServerStatusGet,
};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{ApiError, CoreRole, DocId, IdGenerator, SectionId, SessionId, StrokeId};
use paigares_server::{AppState, Config, Listen, admin, bind, run};
use paigares_testkit::{Rng, synth};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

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

/// The home server on its data directory; `paigares serve` without the command line around it.
struct Server {
    addr: SocketAddr,
    state: Arc<AppState>,
    data: PathBuf,
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl Server {
    async fn start(data: &Path, addr: &str) -> Server {
        let mut config = Config::default();
        config.server.data_dir = data.to_owned();
        config.server.name = "Heimserver Test".into();
        let deadline = Instant::now() + Duration::from_secs(10);
        let state = loop {
            match AppState::open(&config) {
                Ok(state) => break state,
                Err(_) if Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => panic!("the server does not open: {e}"),
            }
        };
        let bound = loop {
            match bind(&Listen::Tcp(addr.parse().unwrap())).await {
                Ok(bound) => break bound,
                Err(_) if Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => panic!("the server does not bind {addr}: {e}"),
            }
        };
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
        let socket = admin::socket_path(data);
        // The file is there a moment before anyone listens on it.
        while std::os::unix::net::UnixStream::connect(&socket).is_err() {
            assert!(Instant::now() < deadline, "no administration socket");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        server
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    async fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        tokio::time::timeout(PATIENCE, &mut self.task)
            .await
            .expect("the server stops")
            .unwrap()
            .unwrap();
    }

    /// An operation of the command line (`paigares user add`, `paigares pair`).
    async fn admin<T: serde::de::DeserializeOwned + Send + 'static>(&self, call: HubCall) -> T {
        let data = self.data.clone();
        tokio::task::spawn_blocking(move || {
            serde_json::from_value(admin::call(&data, &call).unwrap()).unwrap()
        })
        .await
        .unwrap()
    }

    async fn cli_code(&self) -> String {
        let code: PairCode = self.admin(HubCall::PairCodeCreate(PairCodeCreate {})).await;
        code.code
    }
}

/// The network between one device and the server: a relay on its own loopback port that can
/// be cut and restored, so one device is offline while the other is not.
struct Wire {
    addr: SocketAddr,
    up: Arc<AtomicBool>,
    cut: Arc<tokio::sync::Notify>,
    /// Bytes the server answered on the connections that are over.
    answered: Arc<std::sync::atomic::AtomicU64>,
}

impl Wire {
    async fn to(server: SocketAddr) -> Wire {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let up = Arc::new(AtomicBool::new(true));
        let cut = Arc::new(tokio::sync::Notify::new());
        let (up2, cut2) = (up.clone(), cut.clone());
        let answered = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let answered2 = answered.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut near, _)) = listener.accept().await else {
                    return;
                };
                if !up2.load(Ordering::SeqCst) {
                    continue;
                }
                let (cut, answered) = (cut2.clone(), answered2.clone());
                tokio::spawn(async move {
                    let Ok(mut far) = TcpStream::connect(server).await else {
                        return;
                    };
                    tokio::select! {
                        copied = tokio::io::copy_bidirectional(&mut near, &mut far) => {
                            if let Ok((_, down)) = copied {
                                answered.fetch_add(down, Ordering::SeqCst);
                            }
                        }
                        () = cut.notified() => {}
                    }
                });
            }
        });
        Wire {
            addr,
            up,
            cut,
            answered,
        }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    fn cut(&self) {
        self.up.store(false, Ordering::SeqCst);
        self.cut.notify_waiters();
    }

    fn restore(&self) {
        self.up.store(true, Ordering::SeqCst);
    }
}

/// A device: the core of an app on its own data directory (`PAIGARES_DATA_DIR`).
struct App {
    core: Arc<Core>,
    session: SessionId,
    ids: Mutex<(IdGenerator, Rng)>,
    events: Arc<Mutex<Vec<ServerState>>>,
}

impl App {
    fn open(dir: &Path, seed: u64) -> App {
        let core = Arc::new(Core::open(CoreRole::Device, dir).unwrap());
        core.set_sync_timing(SyncTiming {
            backoff_min: Duration::from_millis(50),
            backoff_max: Duration::from_millis(400),
            ..SyncTiming::default()
        });
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        core.subscribe(
            vec![Topic::Server],
            None,
            Box::new(move |event| {
                if let Event::ServerChanged { status } = event {
                    seen.lock().unwrap().push(status.state);
                }
            }),
        )
        .unwrap();
        // What `Core::spawn` does in the app.
        core.server_start();
        let session = core.run(&SessionOpen {}, None).unwrap().session;
        App {
            core,
            session,
            ids: Mutex::new((IdGenerator::new(), Rng::new(seed))),
            events,
        }
    }

    fn id(&self) -> paigares_model::Id {
        let mut g = self.ids.lock().unwrap();
        let random = g.1.id_bytes();
        g.0.next(now_ms(), random)
    }

    fn course(&self, title: &str) -> CourseCreated {
        self.core
            .run(
                &CourseCreate {
                    session: self.session,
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
                    session: self.session,
                    page,
                    new_page: None,
                },
                Some(&batch),
            )
            .unwrap();
        ids
    }

    /// Writes `n` strokes of random points, each about 300 KiB encoded, and answers their
    /// size together.
    fn write_large(&self, page: DocId, n: usize) -> usize {
        let mut bytes = 0;
        for _ in 0..n {
            let id = StrokeId(self.id());
            let record = {
                let mut g = self.ids.lock().unwrap();
                let mut s = synth::stroke(&mut g.1, 100.0, 200.0, 12.0, now_ms());
                let mut next = 0;
                s.points = (0..40_000)
                    .map(|_| {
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
                InkRecord::new(id, paigares_ink::encode(&s).unwrap())
            };
            bytes += record.stroke.len();
            let batch = InkBatch {
                page,
                rev: 0,
                records: vec![record],
            };
            self.core
                .run(
                    &InkAdd {
                        session: self.session,
                        page,
                        new_page: None,
                    },
                    Some(&batch),
                )
                .unwrap();
        }
        bytes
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

    fn courses(&self) -> Vec<String> {
        let mut list: Vec<String> = self
            .core
            .run(&LibraryList {}, None)
            .unwrap()
            .courses
            .into_iter()
            .map(|c| c.title)
            .collect();
        list.sort_unstable();
        list
    }

    fn status(&self) -> ServerStatus {
        self.core.run(&ServerStatusGet {}, None).unwrap()
    }

    fn state(&self) -> ServerState {
        self.status().state
    }

    fn check(&self, address: &str) -> Result<ServerIdentity, ApiError> {
        self.core.run(
            &ServerCheck {
                address: address.to_owned(),
                fingerprint: None,
            },
            None,
        )
    }

    fn connect(&self, address: &str, code: &str) -> Result<ServerStatus, ApiError> {
        self.core.run(
            &ServerConnect {
                address: address.to_owned(),
                code: code.to_owned(),
                fingerprint: None,
            },
            None,
        )
    }

    fn pair_code(&self) -> Result<PairCodeShown, ApiError> {
        self.core.run(&ServerPairCode {}, None)
    }

    fn devices(&self) -> Result<PairedDevices, ApiError> {
        self.core.run(&ServerDevices {}, None)
    }

    fn events(&self) -> Vec<ServerState> {
        self.events.lock().unwrap().clone()
    }
}

/// Waits until `check` holds. The cores block, so they are asked off the runtime's workers.
async fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !tokio::task::block_in_place(&mut check) {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Runs a blocking call of a core (it waits for the network) off the runtime's workers.
fn blocking<T>(f: impl FnOnce() -> T) -> T {
    tokio::task::block_in_place(f)
}

async fn setup() -> (tempfile::TempDir, Server, AccountInfo) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(&dir.path().join("server"), "127.0.0.1:0").await;
    // `paigares user add Owner`
    let account: AccountInfo = server
        .admin(HubCall::AccountCreate(AccountCreate {
            name: "Owner".into(),
        }))
        .await;
    (dir, server, account)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_apps_pair_write_through_an_outage_and_converge() {
    let (dir, server, _account) = setup().await;
    let laptop_wire = Wire::to(server.addr).await;
    let (laptop_dir, tablet_dir) = (dir.path().join("laptop"), dir.path().join("tablet"));

    // The laptop wrote before it paired; the tablet starts empty.
    let laptop = App::open(&laptop_dir, 1);
    let tablet = App::open(&tablet_dir, 2);
    assert_eq!(laptop.status(), ServerStatus::none());
    let analysis = laptop.course("Analysis");
    let mut expected = laptop.write(analysis.page, 3);

    // The laptop pairs with the code of `paigares pair`: check, then connect.
    let code = server.cli_code().await;
    let identity = blocking(|| laptop.check(&laptop_wire.url())).unwrap();
    assert_eq!(identity.name, "Heimserver Test");
    assert_eq!(identity.address, laptop_wire.url());
    assert_eq!((identity.courses, identity.code.clone()), (1, None));
    assert_eq!(
        laptop.status(),
        ServerStatus::none(),
        "a check changes nothing"
    );
    let status = blocking(|| laptop.connect(&identity.address, &code)).unwrap();
    assert_eq!(status.name.as_deref(), Some("Heimserver Test"));
    assert!(status.device.is_some());
    eventually("the laptop is connected", || {
        laptop.state() == ServerState::Connected
    })
    .await;
    assert_eq!(
        laptop.courses(),
        vec!["Analysis"],
        "pairing keeps the library"
    );
    assert_eq!(laptop.strokes(analysis.page).len(), 3);

    // The laptop shows a code and a link; the tablet pastes the link.
    let shown = blocking(|| laptop.pair_code()).unwrap();
    assert_eq!(shown.address, laptop_wire.url());
    assert!(shown.expires > now_ms());
    let pasted = blocking(|| tablet.check(&shown.link)).unwrap();
    assert_eq!(pasted.code.as_deref(), Some(shown.code.as_str()));
    assert_eq!(pasted.courses, 0);
    // The tablet has its own way to the server.
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet has the laptop's course and ink", || {
        tablet.courses() == vec!["Analysis"] && tablet.strokes(analysis.page).len() == 3
    })
    .await;
    eventually("both are in sync", || {
        tablet.state() == ServerState::Connected && tablet.status().last_synced.is_some()
    })
    .await;

    // Writing on one shows on the other, both ways.
    expected.extend(tablet.write(analysis.page, 2));
    expected.extend(laptop.write(analysis.page, 2));
    expected.sort_unstable();
    eventually("both pages hold all 7 strokes", || {
        laptop.strokes(analysis.page) == expected && tablet.strokes(analysis.page) == expected
    })
    .await;

    // The laptop loses its network. Both keep writing, and the tablet starts a course.
    laptop_wire.cut();
    eventually("the laptop notices it is offline", || {
        laptop.state() == ServerState::Offline
    })
    .await;
    expected.extend(laptop.write(analysis.page, 4));
    expected.extend(tablet.write(analysis.page, 3));
    let algebra = tablet.course("Algebra");
    let algebra_ink = tablet.write(algebra.page, 2);
    expected.sort_unstable();
    assert_eq!(laptop.strokes(analysis.page).len(), 7 + 4);
    assert_eq!(tablet.strokes(analysis.page).len(), 7 + 3);
    assert!(
        blocking(|| laptop.pair_code()).is_err(),
        "no code without the server"
    );

    // The network returns; nothing was lost on either side.
    laptop_wire.restore();
    assert_eq!(
        blocking(|| laptop.core.run(&ServerRetry {}, None))
            .unwrap()
            .name,
        Some("Heimserver Test".into())
    );
    eventually("both pages hold all 14 strokes", || {
        laptop.strokes(analysis.page) == expected && tablet.strokes(analysis.page) == expected
    })
    .await;
    eventually("the laptop has the tablet's course", || {
        laptop.courses() == vec!["Algebra", "Analysis"]
            && laptop.strokes(algebra.page).len() == algebra_ink.len()
    })
    .await;
    assert_eq!(expected.len(), 14);
    eventually("the laptop is connected again", || {
        laptop.state() == ServerState::Connected
    })
    .await;
    // The standing changed four times; exchanging documents told the UI nothing.
    assert_eq!(
        laptop.events(),
        vec![
            ServerState::Connecting,
            ServerState::Connected,
            ServerState::Offline,
            ServerState::Connected
        ]
    );

    // Both devices are listed, each knows which one it is.
    let listed = blocking(|| laptop.devices()).unwrap().devices;
    assert_eq!(listed.len(), 2);
    assert_eq!(listed.iter().filter(|d| d.this).count(), 1);
    let me = listed.iter().find(|d| d.this).unwrap();
    assert_eq!(Some(me.id), laptop.status().device);
    assert!(!me.name.is_empty() && me.paired > 0);

    // The tablet's app is closed and opened again: it syncs without pairing again.
    let tablet_device = tablet.status().device;
    drop(tablet);
    expected.extend(laptop.write(analysis.page, 1));
    expected.sort_unstable();
    let tablet = App::open(&tablet_dir, 3);
    assert_eq!(tablet.status().device, tablet_device);
    // What it remembers comes from the disk: also when it was last in sync.
    assert!(tablet.status().last_synced.is_some());
    eventually("the restarted tablet catches up", || {
        tablet.strokes(analysis.page) == expected
    })
    .await;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(tablet_dir.join(TOKEN_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "the token is its owner's alone");
    }

    // The server restarts on the same address: both devices find it again by themselves.
    let (addr, data) = (server.addr, server.data.clone());
    server.stop().await;
    eventually("both notice the server is gone", || {
        laptop.state() == ServerState::Offline && tablet.state() == ServerState::Offline
    })
    .await;
    expected.extend(tablet.write(analysis.page, 2));
    expected.sort_unstable();
    let server = Server::start(&data, &addr.to_string()).await;
    eventually("both converge after the server's restart", || {
        laptop.strokes(analysis.page) == expected && tablet.strokes(analysis.page) == expected
    })
    .await;

    // Security review of pull request #53: a token is only ever presented to the server
    // installation it was written for. A pairing with another server that was cut short
    // after the token file was replaced leaves a file that names the other server; the next
    // start does not use it for this one.
    drop(tablet);
    let token = std::fs::read_to_string(tablet_dir.join(TOKEN_FILE)).unwrap();
    let (secret, instance) = token.trim().split_once('\n').unwrap();
    assert!(secret.starts_with("pgd_"));
    let other = paigares_model::Id::from_u128(0x0bad);
    assert_ne!(instance, other.to_string());
    std::fs::write(tablet_dir.join(TOKEN_FILE), format!("{secret}\n{other}\n")).unwrap();
    let tablet = App::open(&tablet_dir, 4);
    assert_eq!(tablet.state(), ServerState::Revoked, "it has to pair again");
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        connections(&server).await,
        1,
        "only the laptop is connected"
    );

    drop((laptop, tablet));
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_removed_device_keeps_its_notes_and_pairs_again() {
    let (dir, server, _account) = setup().await;
    let (laptop_dir, tablet_dir) = (dir.path().join("laptop"), dir.path().join("tablet"));
    let laptop = App::open(&laptop_dir, 1);
    let tablet = App::open(&tablet_dir, 2);
    let course = laptop.course("Logik");
    let mut expected = laptop.write(course.page, 2);

    let code = server.cli_code().await;
    blocking(|| laptop.connect(&server.url(), &code)).unwrap();
    // The tablet pairs with a code from the command line, so it does not hang on the laptop.
    let code = server.cli_code().await;
    blocking(|| tablet.connect(&server.url(), &code)).unwrap();
    eventually("the tablet has the page", || {
        tablet.strokes(course.page).len() == 2
    })
    .await;
    let tablet_id = tablet.status().device.unwrap();

    // "Trennen" on the laptop's list removes the tablet.
    let left = blocking(|| {
        laptop
            .core
            .run(&ServerDeviceRevoke { device: tablet_id }, None)
    })
    .unwrap();
    assert_eq!(left.devices.len(), 1);
    assert!(left.devices[0].this);
    eventually("the tablet learns it was removed and says so", || {
        tablet.state() == ServerState::Revoked
            && tablet.events().last() == Some(&ServerState::Revoked)
            && !tablet_dir.join(TOKEN_FILE).exists()
    })
    .await;
    // Its notes stay, and it keeps writing; none of that reaches the laptop.
    let alone = tablet.write(course.page, 3);
    expected.extend(laptop.write(course.page, 1));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(tablet.strokes(course.page).len(), 2 + 3);
    assert_eq!(laptop.strokes(course.page).len(), 2 + 1);
    let offline = blocking(|| tablet.pair_code()).unwrap_err();
    assert_eq!(offline.msg_key, "error.server_none");

    // Closed and opened again, it still knows it has to pair.
    drop(tablet);
    let tablet = App::open(&tablet_dir, 3);
    assert_eq!(tablet.state(), ServerState::Revoked);
    assert_eq!(tablet.status().name.as_deref(), Some("Heimserver Test"));

    // Paired again with a code the laptop shows: what it wrote alone arrives.
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&shown.address, &shown.code)).unwrap();
    expected.extend(alone);
    expected.sort_unstable();
    eventually("both pages hold all 6 strokes", || {
        laptop.strokes(course.page) == expected && tablet.strokes(course.page) == expected
    })
    .await;

    // The laptop removes itself: it forgets the server, and the tablet, paired with the
    // laptop's code, goes with it (the server's rule for devices paired through another).
    let me = laptop.status().device.unwrap();
    let left = blocking(|| laptop.core.run(&ServerDeviceRevoke { device: me }, None)).unwrap();
    assert!(left.devices.is_empty());
    assert_eq!(laptop.status(), ServerStatus::none());
    assert_eq!(laptop.events().last(), Some(&ServerState::None));
    assert!(!laptop_dir.join(TOKEN_FILE).exists());
    assert_eq!(laptop.strokes(course.page), expected, "the notes stay");
    eventually("the tablet goes with the laptop", || {
        tablet.state() == ServerState::Revoked
    })
    .await;
    let devices: Vec<DeviceInfo> = server.admin(HubCall::DeviceList(DeviceList {})).await;
    assert!(devices.iter().all(|d| d.revoked.is_some()), "{devices:?}");

    drop((laptop, tablet));
    server.stop().await;
}

/// Open sync connections, as the hub counts them.
async fn connections(server: &Server) -> usize {
    server.state.sync().with(|s| s.connections()).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_does_not_pair_changes_nothing() {
    let (dir, server, _account) = setup().await;
    let app_dir = dir.path().join("app");
    let app = App::open(&app_dir, 1);
    let course = app.course("Analysis");
    app.write(course.page, 2);
    let nothing_changed = |why: &str| {
        assert_eq!(app.status(), ServerStatus::none(), "{why}");
        assert!(!app_dir.join(TOKEN_FILE).exists(), "{why}");
        assert_eq!(app.strokes(course.page).len(), 2, "{why}");
        assert!(app.events().is_empty(), "{why}");
    };
    let key = |r: Result<ServerStatus, ApiError>| r.unwrap_err().msg_key;

    // A wrong code: the server says so, and how many tries are left only when few are.
    let wrong = blocking(|| app.connect(&server.url(), "AAAA-AAAA")).unwrap_err();
    assert_eq!(wrong.msg_key, "error.pair_code_invalid");
    assert!(!wrong.params.contains_key("tries_left"));
    nothing_changed("a wrong code");
    // A text that cannot be a code never reaches the server: it would answer the same key,
    // but a server that is not there proves no request was made.
    let gone = "http://127.0.0.1:9";
    assert_eq!(
        key(blocking(|| app.connect(gone, "not a code"))),
        "error.pair_code_malformed"
    );
    // A used code.
    let code = server.cli_code().await;
    let other = App::open(&dir.path().join("other"), 2);
    blocking(|| other.connect(&server.url(), &code)).unwrap();
    assert_eq!(
        key(blocking(|| app.connect(&server.url(), &code))),
        "error.pair_code_used"
    );
    nothing_changed("a used code");

    // Addresses: nothing there, not an address, and plain HTTP beyond this device, which is
    // refused before any request (a documentation address that answers nothing).
    let unreachable = blocking(|| app.check(gone)).unwrap_err();
    assert_eq!(unreachable.msg_key, "error.pair_unreachable");
    assert_eq!(
        blocking(|| app.check("not an address"))
            .unwrap_err()
            .msg_key,
        "error.pair_address"
    );
    let started = Instant::now();
    for plain in [
        "http://192.0.2.7:8795",
        "ws://198.51.100.1",
        "http://[2001:db8::1]:80",
    ] {
        assert_eq!(
            blocking(|| app.check(plain)).unwrap_err().msg_key,
            "error.pair_https",
            "{plain}"
        );
        assert_eq!(
            key(blocking(|| app.connect(plain, "K7QM-4XPA"))),
            "error.pair_https",
            "{plain}"
        );
    }
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "no connection was tried"
    );
    // By name: `localhost` is `::1` before `127.0.0.1` on most systems, and the server
    // listens on one of them.
    let by_name = blocking(|| app.check(&format!("localhost:{}", server.addr.port()))).unwrap();
    // What comes back, and is saved at pairing, is the address that answered: later
    // connections go there, not to whatever the name leads to then.
    assert_eq!(by_name.address, server.url());
    assert_eq!(by_name.name, "Heimserver Test");
    // TLS without a fingerprint to pin.
    assert_eq!(
        blocking(|| app.check("https://192.0.2.7"))
            .unwrap_err()
            .msg_key,
        "error.pair_certificate"
    );
    // Something else answers at the address: not a home server.
    let stranger = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stranger_addr = stranger.local_addr().unwrap();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        while let Ok((mut s, _)) = stranger.accept().await {
            let mut buf = [0u8; 1024];
            let _ = s.read(&mut buf).await;
            let body = r#"{"server":"other","version":"1.0.0"}"#;
            let _ = s
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    assert_eq!(
        blocking(|| app.check(&format!("http://{stranger_addr}")))
            .unwrap_err()
            .msg_key,
        "error.pair_unreachable"
    );
    nothing_changed("addresses that do not work");

    // Not paired: no code to show, no devices, and a retry is nothing.
    assert_eq!(
        blocking(|| app.pair_code()).unwrap_err().msg_key,
        "error.server_none"
    );
    assert_eq!(
        blocking(|| app.devices()).unwrap_err().msg_key,
        "error.server_none"
    );
    assert_eq!(
        blocking(|| app.core.run(&ServerRetry {}, None)).unwrap(),
        ServerStatus::none()
    );

    drop((app, other));
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_device_routes_need_a_token_that_still_works() {
    use paigares_model::ErrorEnvelope;
    use paigares_model::hub::{Devices, PairExchange, Paired};
    use paigares_sync::transport::{Target, request};

    struct NoNames;
    impl paigares_sync::transport::Resolve for NoNames {
        fn resolve(&self, _: &str) -> std::io::Result<Vec<std::net::IpAddr>> {
            unreachable!("an address is not looked up")
        }
    }

    let (_dir, server, _account) = setup().await;
    let target = Target::resolve(&server.url(), None, &NoNames).unwrap();
    let call =
        |method: &'static str, path: &'static str, token: Option<String>, body: Option<String>| {
            let target = target.clone();
            blocking(move || {
                let answer = request(
                    &target,
                    method,
                    path,
                    token.as_deref(),
                    body.map(String::into_bytes),
                )
                .unwrap();
                (answer.status, answer.body)
            })
        };
    let key = |body: &[u8]| {
        serde_json::from_slice::<ErrorEnvelope>(body)
            .unwrap()
            .error
            .msg_key
    };
    let mut tokens = Vec::new();
    for name in ["Laptop", "Tablet"] {
        let pair = serde_json::to_string(&PairExchange {
            code: server.cli_code().await,
            name: name.into(),
            platform: "linux".into(),
        })
        .unwrap();
        let (status, body) = call("POST", "/api/v1/pair", None, Some(pair));
        assert_eq!(status, 200);
        let paired: Paired = serde_json::from_slice(&body).unwrap();
        tokens.push((paired.device, paired.token));
    }
    let (laptop, tablet) = (tokens[0].clone(), tokens[1].clone());
    let revoke = |device| Some(format!(r#"{{"device":"{device}"}}"#));

    // Without a token, with junk and with a token nobody was given: nothing is listed or removed.
    for token in [
        None,
        Some("pgd_".to_owned() + &"A".repeat(43)),
        Some("junk".to_owned()),
    ] {
        let (status, body) = call("GET", "/api/v1/devices", token.clone(), None);
        assert_eq!(status, 401, "{token:?}");
        assert!(!String::from_utf8_lossy(&body).contains("Laptop"));
        let (status, _) = call("POST", "/api/v1/devices/revoke", token, revoke(tablet.0));
        assert_eq!(status, 401);
    }
    // A device sees the account's devices and which one it is.
    let (status, body) = call("GET", "/api/v1/devices", Some(laptop.1.clone()), None);
    assert_eq!(status, 200);
    let listed: Devices = serde_json::from_slice(&body).unwrap();
    assert_eq!(listed.this, laptop.0);
    assert_eq!(listed.devices.len(), 2);
    assert!(
        !String::from_utf8_lossy(&body).contains("pgd_"),
        "no token is ever listed"
    );

    // A device that does not exist, and a body that is not the request.
    let nobody = paigares_model::DeviceId(paigares_model::Id::from_u128(7));
    let (status, body) = call(
        "POST",
        "/api/v1/devices/revoke",
        Some(laptop.1.clone()),
        revoke(nobody),
    );
    assert_eq!((status, key(&body).as_str()), (404, "error.device_unknown"));
    let (status, _) = call(
        "POST",
        "/api/v1/devices/revoke",
        Some(laptop.1.clone()),
        Some("{}".into()),
    );
    assert!((400..500).contains(&status));

    // The laptop removes the tablet; the tablet's token is dead for every route at once.
    let (status, body) = call(
        "POST",
        "/api/v1/devices/revoke",
        Some(laptop.1.clone()),
        revoke(tablet.0),
    );
    assert_eq!(status, 200);
    let removed: Vec<DeviceInfo> = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        removed.iter().map(|d| d.id).collect::<Vec<_>>(),
        vec![tablet.0]
    );
    let (status, body) = call("GET", "/api/v1/devices", Some(tablet.1.clone()), None);
    assert_eq!((status, key(&body).as_str()), (401, "error.device_revoked"));
    let (status, _) = call(
        "POST",
        "/api/v1/devices/revoke",
        Some(tablet.1.clone()),
        revoke(laptop.0),
    );
    assert_eq!(status, 401, "a removed device removes nobody");
    let (status, _) = call("POST", "/api/v1/pair/code", Some(tablet.1), None);
    assert_eq!(status, 401);
    let (status, _) = call("GET", "/api/v1/devices", Some(laptop.1), None);
    assert_eq!(status, 200);

    server.stop().await;
}

/// Review of pull request #53: `server.check` counted the courses outside a group. Listing
/// the library can clear what is due in a course (a lecture 30 days in the trash); that
/// change stayed in memory, the next edit was saved on top of it, and after a restart the
/// course missed updates and did not open.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_check_saves_what_listing_the_library_clears() {
    use paigares_core::{ManualEnv, MemoryBacking, Options};
    use paigares_model::ops::{CourseGet, CourseRename, SectionCreate, SectionTrash};

    let (_dir, server, _account) = setup().await;
    let backing = MemoryBacking::new();
    let env = Arc::new(ManualEnv::new(7, now_ms()));
    let open = || {
        Core::with(
            CoreRole::Device,
            Box::new(backing.clone()),
            env.clone(),
            Options::default(),
        )
        .unwrap()
    };
    let ids = Mutex::new((IdGenerator::new(), Rng::new(9)));
    let id = || {
        let mut g = ids.lock().unwrap();
        let random = g.1.id_bytes();
        g.0.next(now_ms(), random)
    };

    // A course with a second lecture that goes to the trash.
    let core = open();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let course = DocId(id());
    core.run(
        &CourseCreate {
            session,
            id: course,
            section: SectionId(id()),
            title: "Analysis".into(),
        },
        None,
    )
    .unwrap();
    let second = SectionId(id());
    core.run(
        &SectionCreate {
            session,
            id: second,
            course,
        },
        None,
    )
    .unwrap();
    core.run(
        &SectionTrash {
            session,
            course,
            section: second,
        },
        None,
    )
    .unwrap();
    drop(core);

    // 31 days later the app starts, and the first thing it does is check a home server.
    env.advance(31 * 24 * 3600 * 1000);
    let core = open();
    let identity = blocking(|| {
        core.run(
            &ServerCheck {
                address: server.url(),
                fingerprint: None,
            },
            None,
        )
    })
    .unwrap();
    assert_eq!(identity.courses, 1);
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    core.run(
        &CourseRename {
            session,
            course,
            title: "Analysis I".into(),
        },
        None,
    )
    .unwrap();
    drop(core);

    // After the next start the course opens, with the edit.
    let core = open();
    let read = core.run(&CourseGet { course }, None).unwrap();
    assert_eq!(read.title, "Analysis I");
    server.stop().await;
}

/// Review of pull request #53: both sides wrote a whole reply before reading again, so two
/// devices that each had megabytes for the other could wait on each other until both gave
/// up. Now a device keeps reading while its frames wait for the socket.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_devices_with_megabytes_for_each_other_converge() {
    let (dir, server, _account) = setup().await;
    let laptop = App::open(&dir.path().join("laptop"), 1);
    let tablet = App::open(&dir.path().join("tablet"), 2);
    let course = laptop.course("Analysis");
    let code = server.cli_code().await;
    blocking(|| laptop.connect(&server.url(), &code)).unwrap();
    let code = server.cli_code().await;
    blocking(|| tablet.connect(&server.url(), &code)).unwrap();
    eventually("the tablet has the course", || {
        tablet.courses() == vec!["Analysis"] && tablet.state() == ServerState::Connected
    })
    .await;

    // The server stops; each device fills pages of its own with ink that does not compress.
    let (addr, data) = (server.addr, server.data.clone());
    server.stop().await;
    eventually("both are offline", || {
        laptop.state() == ServerState::Offline && tablet.state() == ServerState::Offline
    })
    .await;
    let theirs = tablet.course("Algebra");
    let mine = blocking(|| laptop.write_large(course.page, 12));
    let other = blocking(|| tablet.write_large(theirs.page, 12));
    assert!(
        mine > 3 * 1024 * 1024 && other > 3 * 1024 * 1024,
        "{mine} {other}"
    );

    let started = Instant::now();
    let server = Server::start(&data, &addr.to_string()).await;
    eventually("each has the other's page", || {
        laptop.strokes(theirs.page).len() == 12 && tablet.strokes(course.page).len() == 12
    })
    .await;
    assert_eq!(laptop.strokes(theirs.page), tablet.strokes(theirs.page));
    assert_eq!(laptop.strokes(course.page), tablet.strokes(course.page));
    // Far below the 30 s after which a socket that takes nothing is given up.
    assert!(
        started.elapsed() < Duration::from_secs(25),
        "{:?}",
        started.elapsed()
    );

    drop((laptop, tablet));
    server.stop().await;
}

// ----- PDF files beside the documents (`paigares_sync::blob`, ADR-0051) -----

use paigares_model::Hash;
use paigares_model::backup::{BackupCreate, BackupVerify};

use paigares_model::pdf::{BlobRead, PdfImport, PdfPageSize};
use paigares_sync::blob::{
    BLOB_MAX_BYTES, BLOB_PARTS_MAX, BLOB_PIECE_BYTES, BlobUpload, blob_path, parse_content_range,
};
use paigares_sync::transport::{self, SystemResolver, Target};

const WINDOW: &str = "main";

/// A PDF of `len` bytes: a small real one, padded behind its end.
fn pdf_of(len: usize, salt: u8) -> Vec<u8> {
    let mut pdf = paigares_import_v03::synth::tiny_pdf(&[(960, 540)]);
    assert!(pdf.len() <= len);
    let pad = len - pdf.len();
    pdf.extend((0..pad).map(|i| (i % 251) as u8 ^ salt));
    pdf
}

impl App {
    /// Imports `pdf` as the slides of the course's first lecture; answers its blob.
    fn import(&self, dir: &Path, c: &CourseCreated, pdf: &[u8]) -> Hash {
        let path = dir.join("Folien.pdf");
        std::fs::write(&path, pdf).unwrap();
        let token = self.core.grant_file(path, WINDOW);
        let done = self
            .core
            .run_as(
                WINDOW,
                &PdfImport {
                    session: self.session,
                    course: c.course,
                    section: c.section,
                    new_lecture: false,
                    token,
                    pages: vec![PdfPageSize { w: 960.0, h: 540.0 }],
                },
                None,
            )
            .unwrap();
        assert_eq!(done.blob, Hash::of(pdf));
        done.blob
    }

    /// The first bytes of a blob as the editor reads them, or the key of the error.
    fn slide(&self, blob: Hash) -> Result<Vec<u8>, String> {
        let read = BlobRead {
            blob,
            offset: 0,
            len: 64,
        };
        let request = paigares_core::Request {
            owner: None,
            name: "blob.read".to_owned(),
            args: serde_json::to_value(read).unwrap(),
            payload: Vec::new(),
        };
        match self.core.request(&request) {
            Ok(reply) => Ok(reply.into_bytes()),
            Err(e) => Err(e.msg_key),
        }
    }

    fn token(dir: &Path) -> String {
        let file = std::fs::read_to_string(dir.join(TOKEN_FILE)).unwrap();
        file.lines().next().unwrap().to_owned()
    }
}

/// Where the server keeps a blob.
fn on_server(server: &Path, hash: &Hash) -> PathBuf {
    let hex = hash.to_string();
    server.join("blobs").join(&hex[..2]).join(hex)
}

fn target(server: &Server) -> Target {
    Target::resolve(&server.url(), None, &SystemResolver).unwrap()
}

/// A paired laptop with a course, and the server.
async fn paired(dir: &Path, server: &Server) -> (App, CourseCreated) {
    let laptop = App::open(&dir.join("laptop"), 1);
    let course = laptop.course("Analysis");
    let code = server.cli_code().await;
    blocking(|| laptop.connect(&server.url(), &code)).unwrap();
    eventually("the laptop is connected", || {
        laptop.state() == ServerState::Connected
    })
    .await;
    (laptop, course)
}

/// What a person gets: a PDF imported on one device is on the server and on the other device,
/// whose page shows it without a restart; the server's backup holds it and passes `verify`.
/// The file is larger than two pieces, so it travels in three each way.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pdf_travels_over_the_server_to_the_other_device() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet has the course", || {
        tablet.courses() == vec!["Analysis"]
    })
    .await;
    let changed = Arc::new(Mutex::new(0usize));
    let seen = changed.clone();
    tablet
        .core
        .subscribe(
            vec![Topic::Course {
                course: course.course,
            }],
            None,
            Box::new(move |event| {
                if matches!(event, Event::CourseChanged { .. }) {
                    *seen.lock().unwrap() += 1;
                }
            }),
        )
        .unwrap();

    let pdf = pdf_of(2 * BLOB_PIECE_BYTES + 12_345, 1);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    // Writing goes on while the file travels: every stroke is saved as fast as ever.
    let mut strokes = Vec::new();
    let mut took = Vec::new();
    for _ in 0..40 {
        let at = Instant::now();
        strokes.extend(laptop.write(course.page, 1));
        took.push(at.elapsed());
    }
    took.sort_unstable();
    let p95 = took[took.len() * 95 / 100];
    eprintln!(
        "saves during the transfer: p95 {p95:?}, slowest {:?}",
        took[took.len() - 1]
    );
    // 5 ms on the build machine; the bound leaves room for a slow disk in CI, and is far
    // below the seconds a piece of the file takes on a real network.
    assert!(
        p95 < Duration::from_millis(250),
        "a stroke waited for the file: p95 {p95:?}"
    );
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    assert_eq!(std::fs::read(on_server(&server.data, &blob)).unwrap(), pdf);
    eventually("the tablet shows the slide", || {
        tablet.slide(blob) == Ok(pdf[..64].to_vec())
    })
    .await;
    eventually("the tablet has the strokes", || {
        tablet.strokes(course.page) == {
            let mut s = strokes.clone();
            s.sort_unstable();
            s
        }
    })
    .await;
    eventually("the tablet's windows were told", || {
        *changed.lock().unwrap() > 0
    })
    .await;
    assert_eq!(
        std::fs::read(on_server(&tablet_dir, &blob)).unwrap(),
        pdf,
        "the tablet stores the file like one it imported"
    );

    // The server's backup holds the file and is whole.
    let data = server.data.clone();
    server.stop().await;
    let backup = dir.path().join("backup");
    let text = |p: &Path| p.to_str().unwrap().to_owned();
    paigares_core::backup::backup(&BackupCreate {
        data: text(&data),
        target: text(&backup),
    })
    .unwrap();
    let report = paigares_core::backup::verify(&BackupVerify {
        backup: text(&backup),
    })
    .unwrap();
    assert!(report.ok, "{:?}", report.defects);
    assert_eq!(report.blobs, 1);
}

/// Offline first: the laptop imports without a server in reach, the server is away when the
/// tablet would fetch, and the file is where it belongs once everything is back. A slide
/// that is not here yet says why.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_goes_on_after_the_server_and_the_apps_were_away() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let laptop_dir = dir.path().join("laptop");
    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet has the course", || {
        tablet.courses() == vec!["Analysis"]
    })
    .await;

    // The laptop is closed; it imports with no server in reach at its next start.
    drop(laptop);
    let (addr, data) = (server.addr.to_string(), server.data.clone());
    server.stop().await;
    let laptop = App::open(&laptop_dir, 1);
    let pdf = pdf_of(BLOB_PIECE_BYTES + 999, 2);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    assert_eq!(laptop.slide(blob), Ok(pdf[..64].to_vec()));
    drop(laptop);

    // The server is back; the tablet learns of the slide before anybody brought the file,
    // and its page must not promise it.
    let server = Server::start(&data, &addr).await;
    let laptop = App::open(&laptop_dir, 1);
    eventually("the file reaches the server after both restarts", || {
        on_server(&data, &blob).is_file()
    })
    .await;
    eventually("and the tablet", || tablet.slide(blob).is_ok()).await;
    assert_eq!(std::fs::read(on_server(&tablet_dir, &blob)).unwrap(), pdf);
    drop(laptop);
    server.stop().await;
}

/// While a device lacks a file, reading it says where it stands: on its way, or not on the
/// server either. Without a server in reach it only says that it is not here.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slide_that_is_not_here_says_whether_the_server_has_it() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(50_000, 3);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    // The server loses the file (a disk that was restored without it), and the laptop is
    // closed, so nobody can bring it.
    drop(laptop);
    std::fs::remove_file(on_server(&server.data, &blob)).unwrap();

    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    assert_eq!(tablet.slide(blob), Err("error.blob_not_found".into()));
    let code = server.cli_code().await;
    blocking(|| tablet.connect(&server.url(), &code)).unwrap();
    eventually("the tablet knows the server lacks the file", || {
        tablet.slide(blob) == Err("error.blob_not_on_server".into())
    })
    .await;
    // The laptop comes back and brings it again; the tablet gets it without being asked.
    let laptop = App::open(&dir.path().join("laptop"), 1);
    eventually("the tablet shows the slide", || tablet.slide(blob).is_ok()).await;
    drop(laptop);
    server.stop().await;
}

/// The routes themselves, with the real transport: who may read what, what becomes a blob,
/// where an upload goes on after the server restarted, and what a device may leave behind.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_blob_routes_keep_their_rules() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let token = App::token(&dir.path().join("laptop"));
    let t = target(&server);
    let status = |hash: &Hash, token: &str| {
        let path = format!("{}/upload", blob_path(hash));
        let token = token.to_owned();
        let t = t.clone();
        blocking(move || transport::request(&t, "GET", &path, Some(&token), None).unwrap())
    };
    let stands =
        |hash: &Hash| -> BlobUpload { serde_json::from_slice(&status(hash, &token).body).unwrap() };
    let put = |hash: &Hash, from: u64, size: u64, piece: &[u8]| {
        let (t, token, path, piece) = (t.clone(), token.clone(), blob_path(hash), piece.to_vec());
        blocking(move || transport::bring_piece(&t, &path, &token, from, size, piece).unwrap())
    };
    let get = |hash: &Hash, from: u64, token: &str| {
        let (t, token, path) = (t.clone(), token.to_owned(), blob_path(hash));
        blocking(move || transport::fetch_piece(&t, &path, &token, from).unwrap())
    };

    // No token, or a wrong one: nothing, for reading and for writing.
    let stray = Hash::of(b"a file no course shows");
    assert_eq!(get(&stray, 0, "pgd_wrong").status, 401);
    assert_eq!(status(&stray, "pgd_wrong").status, 401);
    let no_token = {
        let (t, path) = (t.clone(), blob_path(&stray));
        blocking(move || transport::request(&t, "GET", &path, None, None).unwrap())
    };
    assert_eq!(no_token.status, 401);

    // A file no course shows can be brought, but not read back, and the server does not say
    // that it has it.
    let bytes = b"a file no course shows".to_vec();
    let took: BlobUpload =
        serde_json::from_slice(&put(&stray, 0, bytes.len() as u64, &bytes).body).unwrap();
    assert!(took.stored);
    assert!(on_server(&server.data, &stray).is_file());
    assert_eq!(get(&stray, 0, &token).status, 404);
    assert_eq!(
        get(&Hash::of(b"never seen"), 0, &token).body,
        get(&stray, 0, &token).body,
        "a stored file no course shows answers like one that is not there"
    );
    assert_eq!(stands(&stray), BlobUpload::default());

    // Bytes that do not hash to the name never become a blob.
    let wrong = Hash::of(b"the name");
    let answer = put(&wrong, 0, 5, b"other");
    assert_eq!(answer.status, 422);
    assert!(!on_server(&server.data, &wrong).exists());
    assert_eq!(stands(&wrong), BlobUpload::default(), "nothing is kept");

    // Over the limit: refused before a byte is stored.
    assert_eq!(put(&wrong, 0, BLOB_MAX_BYTES + 1, b"start").status, 413);
    assert_eq!(stands(&wrong), BlobUpload::default());

    // A course shows a large file: the laptop is closed, so the test brings it by hand, in
    // pieces, across a restart of the server.
    let pdf = pdf_of(BLOB_PIECE_BYTES + 70_000, 4);
    let size = pdf.len() as u64;
    drop(laptop);
    let (addr, data) = (server.addr.to_string(), server.data.clone());
    server.stop().await;
    let laptop = App::open(&dir.path().join("laptop"), 1);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    // Told apart from the laptop's own upload by another device: here the laptop stays
    // offline, since its server is away, and the documents are fed in after the pieces.
    drop(laptop);
    let server = Server::start(&data, &addr).await;
    let first = put(&blob, 0, size, &pdf[..BLOB_PIECE_BYTES]);
    assert_eq!(first.status, 200);
    assert_eq!(
        stands(&blob),
        BlobUpload {
            stored: false,
            offset: BLOB_PIECE_BYTES as u64
        }
    );
    assert_eq!(get(&blob, 0, &token).status, 404, "half a file is no blob");
    // A piece at the wrong place is refused with the place to go on from.
    let again = put(&blob, 0, size, &pdf[..BLOB_PIECE_BYTES]);
    assert_eq!(again.status, 409);
    let server = {
        server.stop().await;
        Server::start(&data, &addr).await
    };
    assert_eq!(
        stands(&blob).offset,
        BLOB_PIECE_BYTES as u64,
        "the restart kept the piece"
    );
    let last: BlobUpload = serde_json::from_slice(
        &put(
            &blob,
            BLOB_PIECE_BYTES as u64,
            size,
            &pdf[BLOB_PIECE_BYTES..],
        )
        .body,
    )
    .unwrap();
    assert!(last.stored);
    assert_eq!(std::fs::read(on_server(&data, &blob)).unwrap(), pdf);
    // Stored, but no document on the server shows it yet: still not to be read.
    assert_eq!(get(&blob, 0, &token).status, 404);

    // The laptop connects: its course arrives, the file is there already and is not sent
    // again, and now it can be read, a piece at a time.
    let laptop = App::open(&dir.path().join("laptop"), 1);
    let stored = |hash: &Hash| stands(hash).stored;
    eventually("the course that shows the file is on the server", || {
        stored(&blob)
    })
    .await;
    let piece = get(&blob, 0, &token);
    assert_eq!(piece.status, 206);
    assert_eq!(
        parse_content_range(piece.content_range.as_deref().unwrap()),
        Some((Some((0, BLOB_PIECE_BYTES as u64 - 1)), size))
    );
    assert_eq!(piece.body, pdf[..BLOB_PIECE_BYTES]);
    let rest = get(&blob, BLOB_PIECE_BYTES as u64, &token);
    assert_eq!(rest.body, pdf[BLOB_PIECE_BYTES..]);
    assert_eq!(get(&blob, size + 1, &token).status, 400);

    // What a device may leave unfinished is bounded.
    for i in 0..BLOB_PARTS_MAX {
        let hash = Hash::of(format!("unfinished {i}").as_bytes());
        assert_eq!(put(&hash, 0, 100, b"begun").status, 200);
    }
    let one_more = Hash::of(b"unfinished, one too many");
    assert_eq!(put(&one_more, 0, 100, b"begun").status, 429);
    drop(laptop);
    server.stop().await;
}

/// A download that broke off goes on from the bytes already here, and bytes that turn out
/// not to be the file are dropped and fetched afresh, never shown.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_download_goes_on_from_the_bytes_already_here() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let whole = pdf_of(BLOB_PIECE_BYTES + 300_000, 5);
    let spoiled = pdf_of(200_000, 6);
    let good = blocking(|| laptop.import(dir.path(), &course, &whole));
    let second = laptop.course("Algebra");
    let bad = blocking(|| laptop.import(dir.path(), &second, &spoiled));
    eventually("the server holds both files", || {
        on_server(&server.data, &good).is_file() && on_server(&server.data, &bad).is_file()
    })
    .await;

    // What an earlier run of the tablet left: the start of one file, and for the other
    // bytes that are not its start.
    let tablet_dir = dir.path().join("tablet");
    let parts = tablet_dir.join("blobs").join(".part").join("download");
    std::fs::create_dir_all(&parts).unwrap();
    std::fs::write(parts.join(good.to_string()), &whole[..123_456]).unwrap();
    std::fs::write(parts.join(bad.to_string()), vec![7u8; 1000]).unwrap();
    let tablet = App::open(&tablet_dir, 2);
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet shows both slides", || {
        tablet.slide(good).is_ok() && tablet.slide(bad).is_ok()
    })
    .await;
    assert_eq!(std::fs::read(on_server(&tablet_dir, &good)).unwrap(), whole);
    assert_eq!(
        std::fs::read(on_server(&tablet_dir, &bad)).unwrap(),
        spoiled
    );
    assert_eq!(std::fs::read_dir(&parts).unwrap().count(), 0);
    drop((laptop, tablet));
    server.stop().await;
}

/// A file no course shows any more is nobody's to fetch: after the import was taken back, a
/// new device gets the course without the file and waits for nothing, and the server, which
/// keeps its copy on disk as before, no longer hands it out.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_no_course_shows_any_more_is_not_fetched() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(60_000, 7);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    laptop
        .core
        .run(
            &paigares_model::ops::Undo {
                session: laptop.session,
            },
            None,
        )
        .unwrap();
    let marker = laptop.write(course.page, 1);

    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually(
        "the tablet has everything written after the import was undone",
        || tablet.strokes(course.page) == marker && tablet.status().last_synced.is_some(),
    )
    .await;
    // Time for a fetch, if one were to come.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!tablet_dir.join("blobs").exists(), "nothing was fetched");
    assert_eq!(tablet.slide(blob), Err("error.blob_not_found".into()));
    assert!(
        on_server(&server.data, &blob).is_file(),
        "the server keeps its copy"
    );
    let token = App::token(&tablet_dir);
    let (t, path) = (target(&server), blob_path(&blob));
    let answer = blocking(move || transport::fetch_piece(&t, &path, &token, 0).unwrap());
    assert_eq!(answer.status, 404, "and no longer hands it out");
    drop((laptop, tablet));
    server.stop().await;
}

// ----- Review of PR 151 -----

/// The one unfinished upload of a device on the server: its partial file.
fn part_on_server(server: &Path, hash: &Hash) -> PathBuf {
    let parts = server.join("blobs").join(".part");
    let device = std::fs::read_dir(&parts).unwrap().next().unwrap().unwrap();
    device.path().join(hash.to_string())
}

/// Finding 1. The server stopped after the last piece was appended and before the bytes were
/// checked. Its state then says "not stored, every byte here", the device sends an empty
/// piece, and the server used to refuse that form for all but an empty blob, for ever.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_upload_whose_bytes_are_all_there_is_finished_by_an_empty_piece() {
    let (dir, server, _account) = setup().await;
    let (laptop, _course) = paired(dir.path(), &server).await;
    let token = App::token(&dir.path().join("laptop"));
    let t = target(&server);
    // A file no course names, so the laptop's own worker leaves it alone.
    let bytes = pdf_of(BLOB_PIECE_BYTES + 5_000, 8);
    let (hash, size) = (Hash::of(&bytes), bytes.len() as u64);
    let put = |from: u64, piece: &[u8]| {
        let (t, token, path, piece) = (t.clone(), token.clone(), blob_path(&hash), piece.to_vec());
        blocking(move || transport::bring_piece(&t, &path, &token, from, size, piece).unwrap())
    };
    assert_eq!(put(0, &bytes[..BLOB_PIECE_BYTES]).status, 200);
    // The last piece reached the disk; the server went down before it looked at the whole.
    let part = part_on_server(&server.data, &hash);
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&part)
        .unwrap();
    std::io::Write::write_all(&mut file, &bytes[BLOB_PIECE_BYTES..]).unwrap();
    drop(file);
    let (addr, data) = (server.addr.to_string(), server.data.clone());
    server.stop().await;
    let server = Server::start(&data, &addr).await;

    let finished = put(size, &[]);
    assert_eq!(
        finished.status,
        200,
        "{:?}",
        String::from_utf8_lossy(&finished.body)
    );
    let stands: BlobUpload = serde_json::from_slice(&finished.body).unwrap();
    assert!(stands.stored);
    assert_eq!(std::fs::read(on_server(&data, &hash)).unwrap(), bytes);
    assert!(!part.exists());
    drop(laptop);
    server.stop().await;
}

/// Finding 1, on the device: a partial download that holds every byte (the app stopped
/// before it checked them) is finished, not fetched again. Here fetching again could not
/// work at all, because the server's copy went bad meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_download_whose_bytes_are_all_here_is_finished_without_fetching() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(300_000, 9);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let shown = blocking(|| laptop.pair_code()).unwrap();
    drop(laptop);
    std::fs::write(on_server(&server.data, &blob), vec![0u8; pdf.len()]).unwrap();

    let tablet_dir = dir.path().join("tablet");
    let parts = tablet_dir.join("blobs").join(".part").join("download");
    std::fs::create_dir_all(&parts).unwrap();
    std::fs::write(parts.join(blob.to_string()), &pdf).unwrap();
    let tablet = App::open(&tablet_dir, 2);
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet shows the slide from the bytes it had", || {
        tablet.slide(blob) == Ok(pdf[..64].to_vec())
    })
    .await;
    assert_eq!(std::fs::read(on_server(&tablet_dir, &blob)).unwrap(), pdf);
    drop(tablet);
    server.stop().await;
}

/// Finding 2. A transfer leaves room on the disk for the ink that is written next: the
/// server refuses a piece that would not (507, nothing written), a device pauses its
/// download and keeps saving strokes, and both go on when there is room again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_transfer_never_fills_the_disk() {
    use paigares_core::{DISK_RESERVE, pretend_free_space};
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let token = App::token(&dir.path().join("laptop"));
    let t = target(&server);

    // The server's disk is down to its reserve.
    pretend_free_space(&server.data, Some(DISK_RESERVE + 1_000));
    let bytes = pdf_of(40_000, 10);
    let hash = Hash::of(&bytes);
    let put = || {
        let (t, token, path, piece) = (t.clone(), token.clone(), blob_path(&hash), bytes.clone());
        let size = bytes.len() as u64;
        blocking(move || transport::bring_piece(&t, &path, &token, 0, size, piece).unwrap())
    };
    assert_eq!(put().status, 507);
    assert!(
        !server.data.join("blobs").join(".part").exists() || {
            std::fs::read_dir(server.data.join("blobs").join(".part"))
                .unwrap()
                .flatten()
                .all(|d| std::fs::read_dir(d.path()).unwrap().count() == 0)
        }
    );
    pretend_free_space(&server.data, None);
    assert_eq!(put().status, 200);

    // The tablet's disk is down to its reserve when a file is to come.
    let pdf = pdf_of(500_000, 11);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    pretend_free_space(&tablet_dir, Some(DISK_RESERVE + 1_000));
    let shown = blocking(|| laptop.pair_code()).unwrap();
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet has the course and waits for the file", || {
        tablet.courses() == vec!["Analysis"]
            && tablet.slide(blob) == Err("error.blob_on_its_way".into())
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !on_server(&tablet_dir, &blob).exists(),
        "no byte of the file while the disk is that full"
    );
    let parts = tablet_dir.join("blobs").join(".part").join("download");
    assert!(!parts.join(blob.to_string()).exists());
    // Writing goes on.
    assert_eq!(tablet.write(course.page, 2).len(), 2);
    pretend_free_space(&tablet_dir, None);
    eventually("the file arrives once there is room", || {
        tablet.slide(blob).is_ok()
    })
    .await;
    drop((laptop, tablet));
    server.stop().await;
}

/// Finding 4. The token is checked before the body of an upload is read: a stranger who
/// announces 4 MiB and sends nothing is answered at once, not when the bytes have come.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_upload_without_a_token_is_refused_before_its_body_is_read() {
    let (_dir, server, _account) = setup().await;
    let hash = Hash::of(b"anything");
    let mut stream = TcpStream::connect(server.addr).await.unwrap();
    let head = format!(
        "PUT {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer pgd_wrong\r\n\
         Content-Type: application/octet-stream\r\nContent-Length: {BLOB_PIECE_BYTES}\r\n\r\n",
        blob_path(&hash),
        server.addr
    );
    tokio::io::AsyncWriteExt::write_all(&mut stream, head.as_bytes())
        .await
        .unwrap();
    let mut answer = [0u8; 12];
    let read = tokio::io::AsyncReadExt::read_exact(&mut stream, &mut answer);
    tokio::time::timeout(Duration::from_secs(5), read)
        .await
        .expect("the answer does not wait for the body")
        .unwrap();
    assert_eq!(&answer, b"HTTP/1.1 401");
    server.stop().await;
}

/// Issue 153. The server's copy of a file is spoiled: it stayed so for good, although another
/// device had a good one, because the server said that it had the file. Now the device that
/// gets the wrong bytes has the server look: the copy counts as missing, and the next connection
/// of the device with the good file replaces it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_spoiled_file_on_the_server_is_replaced_by_a_good_one() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(5_000_000, 14);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let shown = blocking(|| laptop.pair_code()).unwrap();
    drop(laptop);
    let mut spoiled = pdf.clone();
    spoiled[4_500_000] ^= 1;
    std::fs::write(on_server(&server.data, &blob), &spoiled).unwrap();

    let tablet = App::open(&dir.path().join("tablet"), 2);
    blocking(|| tablet.connect(&server.url(), &shown.code)).unwrap();
    eventually("the tablet says that the server lacks the file", || {
        tablet.slide(blob) == Err("error.blob_not_on_server".into())
    })
    .await;
    assert_eq!(
        std::fs::read(on_server(&server.data, &blob)).unwrap(),
        spoiled,
        "kept, as it may be the only copy"
    );

    let laptop = App::open(&dir.path().join("laptop"), 1);
    eventually("the laptop brought the good file", || {
        std::fs::read(on_server(&server.data, &blob)).is_ok_and(|bytes| bytes == pdf)
    })
    .await;
    eventually("the tablet shows the slide", || tablet.slide(blob).is_ok()).await;
    drop((laptop, tablet));
    server.stop().await;
}

/// A device can have the server look at any file its courses show, but not take a good one from
/// the others, and it learns nothing of a file no course shows. The server looks at one file at
/// a time, however many ask.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_good_file_stays_whatever_a_device_says() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf_of(20_000_000, 15)));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let token = App::token(&dir.path().join("laptop"));
    let addr = server.addr;
    let check = |hash: Hash, token: &str| {
        let head = format!(
            "POST {}/check HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\n\
             Content-Length: 0\r\nConnection: close\r\n\r\n",
            blob_path(&hash)
        );
        async move {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            tokio::io::AsyncWriteExt::write_all(&mut stream, head.as_bytes())
                .await
                .unwrap();
            let mut answer = String::new();
            tokio::io::AsyncReadExt::read_to_string(&mut stream, &mut answer)
                .await
                .unwrap();
            answer
        }
    };
    let good = check(blob, &token).await;
    assert!(good.starts_with("HTTP/1.1 200"), "{good}");
    assert!(good.contains(r#""stored":true"#), "{good}");
    assert!(on_server(&server.data, &blob).is_file());
    let mut many = tokio::task::JoinSet::new();
    for _ in 0..40 {
        many.spawn(check(blob, &token));
    }
    let mut looked = 0;
    while let Some(answer) = many.join_next().await {
        let answer = answer.unwrap();
        if answer.starts_with("HTTP/1.1 200") {
            looked += 1;
        } else {
            assert!(answer.starts_with("HTTP/1.1 429"), "{answer}");
            assert!(answer.to_lowercase().contains("retry-after: 5"), "{answer}");
        }
    }
    assert!(looked > 0);
    let other = check(Hash::of(b"no course shows this"), &token).await;
    assert!(other.starts_with("HTTP/1.1 404"), "{other}");
    let stranger = check(blob, "pgd_wrong").await;
    assert!(stranger.starts_with("HTTP/1.1 401"), "{stranger}");
    drop(laptop);
    server.stop().await;
}

/// Finding 5 of the review of pull request 151. The server's copy of a file is spoiled. The
/// device fetches it once, finds that the bytes are not what the name says, keeps nothing, and
/// does not fetch them again; it used to fetch the whole file again after every pause.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_spoiled_file_on_the_server_is_fetched_once() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(200_000, 12);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let shown = blocking(|| laptop.pair_code()).unwrap();
    drop(laptop);
    std::fs::write(on_server(&server.data, &blob), vec![0u8; pdf.len()]).unwrap();

    let wire = Wire::to(server.addr).await;
    let tablet_dir = dir.path().join("tablet");
    let tablet = App::open(&tablet_dir, 2);
    blocking(|| tablet.connect(&wire.url(), &shown.code)).unwrap();
    eventually("the tablet found the file spoiled", || {
        tablet.slide(blob) == Err("error.blob_not_on_server".into())
    })
    .await;
    eventually("the tablet is in sync", || {
        tablet.status().last_synced.is_some()
    })
    .await;
    let before = wire.answered.load(Ordering::SeqCst);
    assert!(before >= pdf.len() as u64, "the file came through the wire");
    // Longer than the first two pauses (2 s and 4 s) of a round that is tried again.
    tokio::time::sleep(Duration::from_secs(7)).await;
    let after = wire.answered.load(Ordering::SeqCst);
    assert!(
        after - before < 10_000,
        "the file was not fetched again: {before} bytes, then {after}"
    );
    assert!(!on_server(&tablet_dir, &blob).exists());
    assert!(
        !tablet_dir
            .join("blobs/.part/download")
            .join(blob.to_string())
            .exists()
    );
    drop(tablet);
    server.stop().await;
}

/// A `Range` that ends at the largest number there is must not overflow the arithmetic.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_range_to_the_end_of_all_numbers_is_just_a_range() {
    let (dir, server, _account) = setup().await;
    let (laptop, course) = paired(dir.path(), &server).await;
    let pdf = pdf_of(10_000, 13);
    let blob = blocking(|| laptop.import(dir.path(), &course, &pdf));
    eventually("the server holds the file", || {
        on_server(&server.data, &blob).is_file()
    })
    .await;
    let token = App::token(&dir.path().join("laptop"));
    let mut stream = TcpStream::connect(server.addr).await.unwrap();
    let head = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {token}\r\n\
         Range: bytes=0-18446744073709551615\r\nConnection: close\r\n\r\n",
        blob_path(&blob),
        server.addr
    );
    tokio::io::AsyncWriteExt::write_all(&mut stream, head.as_bytes())
        .await
        .unwrap();
    let mut answer = Vec::new();
    tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut answer)
        .await
        .unwrap();
    assert!(
        answer.starts_with(b"HTTP/1.1 206"),
        "{:?}",
        String::from_utf8_lossy(&answer[..40])
    );
    assert!(answer.ends_with(&pdf[pdf.len() - 100..]));
    drop(laptop);
    server.stop().await;
}
