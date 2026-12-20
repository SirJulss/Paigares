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
        while !socket.exists() {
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
}

impl Wire {
    async fn to(server: SocketAddr) -> Wire {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let up = Arc::new(AtomicBool::new(true));
        let cut = Arc::new(tokio::sync::Notify::new());
        let (up2, cut2) = (up.clone(), cut.clone());
        tokio::spawn(async move {
            loop {
                let Ok((mut near, _)) = listener.accept().await else {
                    return;
                };
                if !up2.load(Ordering::SeqCst) {
                    continue;
                }
                let cut = cut2.clone();
                tokio::spawn(async move {
                    let Ok(mut far) = TcpStream::connect(server).await else {
                        return;
                    };
                    tokio::select! {
                        _ = tokio::io::copy_bidirectional(&mut near, &mut far) => {}
                        () = cut.notified() => {}
                    }
                });
            }
        });
        Wire { addr, up, cut }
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
