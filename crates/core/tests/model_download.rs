//! `reader.download` end to end with a network of the test's own (`docs/api/test3.md` §3 and
//! §7; ADR-0047): the model arrives only because somebody asked, the progress goes out at most
//! twice a second, a broken connection and a closed app go on where they stopped, a wrong file
//! is never used, the disk keeps room for the ink, and saving ink never waits for any of it.

mod support;

use std::io::{self, Read};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use paigares_core::ModelSource;
use paigares_model::ops::*;
use paigares_model::reading::{ReaderDownload, ReaderStatus, ReaderStatusGet};
use paigares_model::{ApiError, ErrorCode, ErrorParam, ReadingRoute, RegionKind};
use paigares_recognize::ReplayRecognizer;
use paigares_recognize::download::{Source, Stopper};
use paigares_recognize::manifest::{ModelEntry, ModelSpec, manifest};
use paigares_recognize::sha256::sha256_hex;
use support::{World, key};

const MODEL: &str = "tiny";
const ROOM: u64 = 1 << 40;

/// The network: what it has, how much it lets through and what was asked of it.
struct Net {
    files: Mutex<Vec<(String, Vec<u8>)>>,
    line: Mutex<Line>,
    changed: Condvar,
}

#[derive(Default)]
struct Line {
    /// Bytes let through so far, and how many may be; a read waits for the rest.
    sent: u64,
    open_until: u64,
    /// The connection breaks after this many bytes, once.
    breaks_at: Option<u64>,
    /// Every connection fails.
    down: bool,
    /// How long every kilobyte takes.
    slow: Duration,
    /// Address and offset of every request.
    asked: Vec<(String, u64)>,
    /// Sources that were told to stop while a read waited.
    stopped: usize,
}

impl Net {
    fn line(&self) -> std::sync::MutexGuard<'_, Line> {
        self.line.lock().unwrap()
    }

    fn let_through(&self, until: u64) {
        self.line().open_until = until;
        self.changed.notify_all();
    }

    fn asked(&self) -> Vec<(String, u64)> {
        self.line().asked.clone()
    }
}

/// One download's source, as curl is one: a read that waits ends when it is stopped.
struct Wire {
    net: Arc<Net>,
    stopped: Arc<Mutex<bool>>,
}

struct Body {
    net: Arc<Net>,
    stopped: Arc<Mutex<bool>>,
    rest: io::Cursor<Vec<u8>>,
}

impl Source for Wire {
    fn open(&mut self, url: &str, offset: u64) -> io::Result<Box<dyn Read + '_>> {
        let mut line = self.net.line();
        line.asked.push((url.to_owned(), offset));
        if line.down {
            return Err(io::Error::other("no route to host"));
        }
        let files = self.net.files.lock().unwrap();
        let (_, bytes) = files.iter().find(|(u, _)| u == url).expect("a known file");
        Ok(Box::new(Body {
            net: self.net.clone(),
            stopped: self.stopped.clone(),
            rest: io::Cursor::new(bytes[offset as usize..].to_vec()),
        }))
    }

    fn stopper(&self) -> Stopper {
        let (net, stopped) = (self.net.clone(), self.stopped.clone());
        Arc::new(move || {
            *stopped.lock().unwrap() = true;
            net.line().stopped += 1;
            net.changed.notify_all();
        })
    }
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut line = self.net.line();
        loop {
            let left = self.rest.get_ref().len() - self.rest.position() as usize;
            if *self.stopped.lock().unwrap() || left == 0 {
                return Ok(0);
            }
            if line.breaks_at.is_some_and(|at| line.sent >= at) {
                line.breaks_at = None;
                return Err(io::Error::other("connection reset"));
            }
            let until = line.breaks_at.unwrap_or(u64::MAX).min(line.open_until);
            let most = if line.slow.is_zero() { buf.len() } else { 1024 };
            let n = (most.min(left) as u64).min(until.saturating_sub(line.sent));
            if n > 0 {
                line.sent += n;
                let (slow, n) = (line.slow, n as usize);
                drop(line);
                std::thread::sleep(slow);
                return self.rest.read(&mut buf[..n]);
            }
            line = self
                .net
                .changed
                .wait_timeout(line, Duration::from_millis(20))
                .unwrap()
                .0;
        }
    }
}

fn bytes(seed: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i.wrapping_mul(31) ^ (i >> 7)) as u8 ^ seed)
        .collect()
}

fn entry(id: &str, like: &ModelEntry, data: &[u8]) -> &'static ModelEntry {
    Box::leak(Box::new(ModelEntry {
        id: id.to_owned(),
        file: format!("{id}.gguf"),
        url: format!("https://models.example/{id}.gguf"),
        sha256: sha256_hex(data),
        size: data.len() as u64,
        ..like.clone()
    }))
}

/// A core whose model is `weights` and `projector`, loaded over a network of its own.
struct Desk {
    w: World,
    net: Arc<Net>,
    free: Arc<Mutex<u64>>,
    spec: ModelSpec<'static>,
    seen: Arc<Mutex<Vec<(Instant, ReaderStatus)>>>,
}

impl Desk {
    fn new(dir: &Path, weights: usize, projector: usize) -> Desk {
        let real = manifest().default_reader();
        let (a, b) = (bytes(3, weights), bytes(90, projector));
        let spec = ModelSpec {
            model: entry(MODEL, real.model, &a),
            projector: entry("tiny-mmproj", real.projector, &b),
            ..real
        };
        let net = Arc::new(Net {
            files: Mutex::new(vec![
                (spec.model.url.clone(), a),
                (spec.projector.url.clone(), b),
            ]),
            line: Mutex::new(Line {
                open_until: u64::MAX,
                ..Line::default()
            }),
            changed: Condvar::new(),
        });
        Desk::on(dir, spec, net)
    }

    /// The app started on `dir`.
    fn on(dir: &Path, spec: ModelSpec<'static>, net: Arc<Net>) -> Desk {
        let w = World::on_disk(dir, 5);
        let seen: Arc<Mutex<Vec<(Instant, ReaderStatus)>>> = Arc::default();
        let sink = seen.clone();
        w.core
            .subscribe(
                vec![Topic::Reader],
                None,
                Box::new(move |e| {
                    if let Event::ReaderChanged { status } = e {
                        sink.lock().unwrap().push((Instant::now(), status.clone()));
                    }
                }),
            )
            .unwrap();
        let free = Arc::new(Mutex::new(ROOM));
        let (wires, room) = (net.clone(), free.clone());
        let reader = ReplayRecognizer::new(MODEL).with_default(RegionKind::Line, "Ein Satz");
        w.core.set_reader(Arc::new(reader), MODEL, 1);
        w.core.set_model_source(
            dir,
            ModelSource {
                spec,
                open: Box::new(move || {
                    Some(Box::new(Wire {
                        net: wires.clone(),
                        stopped: Arc::default(),
                    }))
                }),
                free: Box::new(move |_| Some(*room.lock().unwrap())),
            },
        );
        w.core.reader_start();
        let desk = Desk {
            w,
            net,
            free,
            spec,
            seen,
        };
        desk.wait("the reader misses its model", |s| {
            matches!(s, ReaderStatus::NoModel { .. })
        });
        desk
    }

    fn size(&self) -> u64 {
        self.spec.model.size + self.spec.projector.size
    }

    fn status(&self) -> ReaderStatus {
        self.w.core.run(&ReaderStatusGet {}, None).unwrap()
    }

    fn download(&self) {
        self.w.core.run(&ReaderDownload {}, None).unwrap();
    }

    fn wait(&self, what: &str, is: impl Fn(&ReaderStatus) -> bool) -> ReaderStatus {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let status = self.status();
            if is(&status) {
                return status;
            }
            assert!(Instant::now() < until, "timed out: {what}: {status:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait_ready(&self) {
        let ready = self.wait("the reader is there", |s| {
            matches!(s, ReaderStatus::Ready { .. })
        });
        assert_eq!(
            ready,
            ReaderStatus::Ready {
                model: MODEL.into(),
                server: false
            }
        );
    }

    /// Waits for the end of a download that brings no model.
    fn failure(&self) -> ApiError {
        let status = self.wait("the download fails", |s| {
            matches!(s, ReaderStatus::NoModel { error: Some(_), .. })
        });
        match status {
            ReaderStatus::NoModel {
                error: Some(e),
                size,
                ..
            } => {
                assert_eq!(size, self.size());
                e
            }
            _ => unreachable!(),
        }
    }

    fn nothing_there(&self) -> ReaderStatus {
        ReaderStatus::NoModel {
            model: MODEL.into(),
            size: self.size(),
            error: None,
        }
    }

    fn part_len(&self, dir: &Path) -> u64 {
        std::fs::metadata(dir.join("models/tiny/tiny.gguf.part")).map_or(0, |m| m.len())
    }

    /// The `downloading` steps that went out.
    fn steps(&self) -> Vec<(Instant, u64)> {
        let seen = self.seen.lock().unwrap();
        seen.iter()
            .filter_map(|(at, s)| match s {
                ReaderStatus::Downloading { model, done, size } => {
                    assert_eq!((model.as_str(), *size), (MODEL, self.size()));
                    Some((*at, *done))
                }
                _ => None,
            })
            .collect()
    }
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The whole way: no request without the person, one download however often they ask, the sum
/// of both files as progress, and a reader that reads without a restart.
#[test]
fn the_model_is_loaded_when_asked_and_the_reader_starts() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 300 * 1024, 100 * 1024);
    let s = d.w.session();
    let c = d.w.course(s, "Analysis");
    d.w.write(s, c.page);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(d.status(), d.nothing_there());
    assert_eq!(d.net.asked(), [], "nothing is loaded by itself");

    // The first file and a part of the second come, then the line waits.
    let until = d.spec.model.size + 40 * 1024;
    d.net.let_through(until);
    d.download();
    d.download();
    let loading = d.wait(
        "the weights are there",
        |s| matches!(s, ReaderStatus::Downloading { done, .. } if *done >= d.spec.model.size),
    );
    assert!(matches!(loading, ReaderStatus::Downloading { size, .. } if size == d.size()));
    d.download();
    assert!(
        !dir.path()
            .join("models/tiny-mmproj/tiny-mmproj.gguf")
            .exists()
    );
    d.net.let_through(u64::MAX);
    d.wait_ready();
    assert_eq!(
        d.net.asked(),
        [
            (d.spec.model.url.clone(), 0),
            (d.spec.projector.url.clone(), 0)
        ],
        "one download, whatever was asked while it ran"
    );
    // Asked once more with the model in place: nothing.
    d.download();
    std::thread::sleep(Duration::from_millis(100));
    d.wait_ready();
    assert_eq!(d.net.asked().len(), 2);
    for (url, bytes) in d.net.files.lock().unwrap().iter() {
        let id = url.rsplit('/').next().unwrap();
        let id = id.strip_suffix(".gguf").unwrap();
        let path = dir.path().join(format!("models/{id}/{id}.gguf"));
        assert!(std::fs::read(path).unwrap() == *bytes, "{id}");
    }
    // What waited as ink is read now.
    wait_for("the line is read", || {
        let doc =
            d.w.core
                .run(
                    &paigares_model::ast::TypesetGet {
                        course: c.course,
                        section: c.section,
                    },
                    None,
                )
                .unwrap();
        doc.blocks[0].content.source() == "Ein Satz"
    });
    let steps = d.steps();
    assert!(steps.is_sorted_by_key(|(_, done)| *done), "{steps:?}");
}

/// The progress moves, and never more often than twice a second, however fast the bytes come
/// and however often a window asks.
#[test]
fn progress_goes_out_at_most_twice_a_second() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 1800 * 1024, 200 * 1024);
    // 2,000 reads of one to two milliseconds: a bit more than two seconds.
    d.net.line().slow = Duration::from_millis(1);
    d.download();
    d.wait_ready();
    let steps = d.steps();
    assert!(steps.len() >= 3, "{steps:?}");
    assert!(steps[1..].iter().all(|(_, done)| *done > 0), "{steps:?}");
    for pair in steps.windows(2) {
        assert!(pair[0].1 < pair[1].1, "{steps:?}");
        let gap = pair[1].0 - pair[0].0;
        assert!(gap >= Duration::from_millis(490), "{gap:?} in {steps:?}");
    }
}

#[test]
fn a_broken_connection_goes_on_where_it_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 200 * 1024, 50 * 1024);
    d.net.line().breaks_at = Some(120 * 1024);
    d.download();
    d.wait_ready();
    let offsets: Vec<u64> = d.net.asked().iter().map(|(_, at)| *at).collect();
    assert_eq!(offsets, [0, 120 * 1024, 0]);
    let no_errors = |s: &ReaderStatus| !matches!(s, ReaderStatus::NoModel { error: Some(_), .. });
    assert!(d.seen.lock().unwrap().iter().all(|(_, s)| no_errors(s)));
}

/// A network that stays away ends the download with a reason; what is there stays, and the next
/// request asks for the rest only.
#[test]
fn without_a_network_the_reason_shows_and_the_part_stays() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 200 * 1024, 50 * 1024);
    d.net.let_through(70 * 1024);
    d.download();
    wait_for("some of it is there", || {
        d.part_len(dir.path()) == 70 * 1024
    });
    {
        let mut line = d.net.line();
        line.down = true;
        line.breaks_at = Some(70 * 1024);
    }
    let e = d.failure();
    assert_eq!(
        (e.code, key(&e), e.retryable),
        (ErrorCode::Unavailable, "error.model_network", true)
    );
    assert_eq!(d.part_len(dir.path()), 70 * 1024);
    let before = d.net.asked().len();
    assert_eq!(before, 5, "it gives up after a few tries");

    d.net.line().down = false;
    d.net.let_through(u64::MAX);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(d.net.asked().len(), before, "and waits to be asked again");
    d.download();
    d.wait_ready();
    assert_eq!(d.net.asked()[before].1, 70 * 1024);
}

/// A file that is not the one the manifest pins is never used and never kept.
#[test]
fn a_wrong_hash_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 90 * 1024, 50 * 1024);
    let right = d.net.files.lock().unwrap()[0].1.clone();
    d.net.files.lock().unwrap()[0].1[5000] ^= 1;
    d.download();
    let e = d.failure();
    assert_eq!((e.code, key(&e)), (ErrorCode::Internal, "error.model_hash"));
    let left: Vec<_> = std::fs::read_dir(dir.path().join("models/tiny"))
        .unwrap()
        .collect();
    assert_eq!(left.len(), 0, "nothing of it is left: {left:?}");
    d.net.files.lock().unwrap()[0].1 = right;
    d.download();
    assert!(
        !matches!(d.status(), ReaderStatus::Ready { .. }),
        "the reason goes with the next download"
    );
    d.wait_ready();
}

fn param(e: &ApiError, name: &str) -> u64 {
    match e.params.get(name) {
        Some(ErrorParam::Int(n)) => *n as u64,
        other => panic!("{name}: {other:?}"),
    }
}

/// The disk keeps room for the ink: a download that would take it does not start, and one that
/// runs while something else fills the disk ends.
#[test]
fn the_download_leaves_room_on_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 200 * 1024, 50 * 1024);
    *d.free.lock().unwrap() = d.size() + 1024;
    d.download();
    let e = d.failure();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::StorageFull, "error.model_space")
    );
    assert_eq!(param(&e, "free"), d.size() + 1024);
    let reserve = param(&e, "needed") - d.size();
    assert!(reserve >= 100 << 20, "{reserve}");
    assert_eq!(d.net.asked(), [], "nothing was loaded");

    // Room again, and then something else takes it.
    *d.free.lock().unwrap() = d.size() + reserve;
    d.net.line().slow = Duration::from_millis(10);
    d.download();
    wait_for("some of it is there", || d.part_len(dir.path()) > 0);
    *d.free.lock().unwrap() = 1024;
    let e = d.failure();
    assert_eq!(key(&e), "error.model_space");
    let kept = d.part_len(dir.path());
    assert!(kept > 0 && kept < d.spec.model.size, "{kept}");
    assert_eq!(param(&e, "free"), 1024);

    // What is there counts: only the rest and the reserve have to fit.
    *d.free.lock().unwrap() = d.size() + reserve - kept;
    d.net.line().slow = Duration::ZERO;
    d.download();
    d.wait_ready();
}

/// The app closes while the connection hangs: `curl` is told to stop, nobody waits for bytes
/// that do not come, and the next start loads nothing until it is asked, then the rest.
#[test]
fn closing_the_app_stops_the_download_and_the_next_one_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Desk::new(dir.path(), 200 * 1024, 50 * 1024);
    d.net.let_through(90 * 1024);
    d.download();
    wait_for("some of it is there", || {
        d.part_len(dir.path()) == 90 * 1024
    });
    let t0 = Instant::now();
    d.w.core.reader_stop();
    assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
    assert_eq!(d.net.line().stopped, 1, "curl was told to stop");
    assert_eq!(d.part_len(dir.path()), 90 * 1024);
    let (spec, net) = (d.spec, d.net.clone());
    drop(d);

    d = Desk::on(dir.path(), spec, net);
    d.net.let_through(u64::MAX);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(d.status(), d.nothing_there());
    assert_eq!(d.net.asked().len(), 1);
    d.download();
    d.wait_ready();
    let offsets: Vec<u64> = d.net.asked().iter().map(|(_, at)| *at).collect();
    assert_eq!(offsets, [0, 90 * 1024, 0]);
}

/// "Aus" and "Heimserver": nobody here needs the model, so its download ends too.
#[test]
fn turning_reading_off_stops_the_download() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 200 * 1024, 50 * 1024);
    let set = |route| {
        let args = PrefsSet {
            reader: Some(route),
            ..PrefsSet::default()
        };
        d.w.core.run(&args, None).unwrap();
    };
    d.net.let_through(30 * 1024);
    d.download();
    wait_for("some of it is there", || {
        d.part_len(dir.path()) == 30 * 1024
    });
    set(ReadingRoute::Off);
    wait_for("curl is told to stop", || d.net.line().stopped == 1);
    assert_eq!(d.status(), ReaderStatus::Off);
    // Asking changes nothing while nobody reads here.
    d.download();
    d.net.let_through(u64::MAX);
    set(ReadingRoute::Auto);
    let nothing = d.nothing_there();
    d.wait("the model is missing again", |s| *s == nothing);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(d.net.asked().len(), 1);
    d.download();
    d.wait_ready();
    assert_eq!(d.net.asked()[1].1, 30 * 1024);
}

/// Ink is saved as fast as without a download, while its bytes pour in and while it hangs.
#[test]
fn saving_ink_does_not_wait_for_the_download() {
    let dir = tempfile::tempdir().unwrap();
    let d = Desk::new(dir.path(), 96 << 20, 1024);
    let s = d.w.session();
    let c = d.w.course(s, "Analysis");
    // The median of at least 40 strokes, each on the disk before the call answers.
    let median = |enough: &dyn Fn() -> bool| {
        let mut took = Vec::new();
        while took.len() < 40 || !enough() {
            let t0 = Instant::now();
            d.w.write(s, c.page);
            took.push(t0.elapsed());
        }
        took.sort_unstable();
        took[took.len() / 2]
    };
    let alone = median(&|| true);
    d.download();
    wait_for("the bytes pour in", || d.part_len(dir.path()) > 0);
    // The plan's budget: a stroke is saved within 50 ms.
    let budget = Duration::from_millis(50);
    // Long enough for the part to be written through to the disk more than once. The best of
    // three looks: other tests share the disk, a save that waits for the download is late in all.
    let mut pouring = Duration::MAX;
    for look in 1..=3 {
        pouring = pouring.min(median(&|| d.net.line().sent > (20 * look) << 20));
        if pouring < budget {
            break;
        }
    }
    let until = d.net.line().sent + (1 << 20);
    d.net.let_through(until);
    wait_for("the line hangs", || d.net.line().sent == until);
    let hanging = median(&|| true);
    assert!(
        pouring < budget && hanging < budget,
        "alone {alone:?}, pouring {pouring:?}, hanging {hanging:?}"
    );
    d.w.core.reader_stop();
}

/// Where nothing can download, the answer names the command that works elsewhere.
#[test]
fn without_curl_the_command_says_what_to_type() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::on_disk(dir.path(), 5);
    let refused = |w: &World| {
        let e = w.core.run(&ReaderDownload {}, None).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotImplemented);
        assert_eq!(
            e.params.get("instead"),
            Some(&ErrorParam::Text("paigares models fetch".into()))
        );
    };
    // No reader runs here (the web, a server).
    refused(&w);
    w.core.set_model_source(
        dir.path(),
        ModelSource {
            spec: manifest().default_reader(),
            open: Box::new(|| None),
            free: Box::new(|_| None),
        },
    );
    w.core.reader_start();
    refused(&w);
    assert!(!dir.path().join("models").exists());
}
