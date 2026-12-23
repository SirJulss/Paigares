//! Measures what the pen pays while the device reconnects to its home server with a library of
//! a few hundred pages (issue 55; plan, "Performance-Budgets", rows 7 and 9).
//!
//! A course is written through the core into SQLite and synced once to a hub in the same
//! process (the real client and hub state machines, frames handed over directly, no socket).
//! Then, several times over, the app starts again and a connection opens: the client joins
//! every document it holds while a second thread opens the latest page and writes on it, one
//! stroke per call, as a pen does.
//!
//! - row 9, saving: `ink.add` until durable, for the strokes that fall into the reconnect and
//!   for the first stroke after it, p95 at most 50 ms;
//! - row 7, opening: from the first call to the page being writable (library, course, page
//!   list, the page's ink, one stroke saved) while the reconnect runs, at most 300 ms.
//!
//! The same strokes on a device without a connection are measured first, for comparison.
//!
//! ```sh
//! cargo run --release -p paigares-testkit --example reconnect_budget -- --check
//! ```
//!
//! `--check` exits with 1 when a budget is missed. `PAIGARES_RECONNECT_PAGES` sets the number
//! of pages (default 500), `PAIGARES_RECONNECT_ROUNDS` the number of reconnects (default 5),
//! `PAIGARES_BUDGET_DIR` the data directory. The numbers are the core's part only.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paigares_core::{Core, HubCore, HubOptions, MemoryBacking, SystemEnv};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DeviceId, DocId, Id, IdGenerator, ReadingRoute, SectionId};
use paigares_sync::{Author, Client, ClientConfig, Cursor, Frame, Hub, HubConfig, Out, Replicas};
use paigares_testkit::{Rng, synth};

const SAVE_P95_MS: f64 = 50.0;
const OPEN_MS: f64 = 300.0;
const APP: &str = "0.4.0-alpha.0";
const PAGES_PER_LECTURE: usize = 10;
const LINES: usize = 6;
const WORDS: usize = 9;
/// The pause between two strokes of the writing thread: 50 strokes a second, the rate the
/// server takes from one connection without asking it to wait.
const PEN_PAUSE: Duration = Duration::from_millis(20);
const T0: u64 = 1_797_400_000_000;

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

/// Prints the distribution and answers its p95.
fn summary(name: &str, samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    println!(
        "{name}: n = {}, p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
        samples.len(),
        percentile(samples, 0.5),
        percentile(samples, 0.95),
        percentile(samples, 0.99),
        samples.last().copied().unwrap_or(0.0),
    );
    percentile(samples, 0.95)
}

fn add(
    core: &Core,
    session: paigares_model::SessionId,
    page: DocId,
    np: Option<NewPage>,
    r: InkRecord,
) {
    let batch = InkBatch {
        page,
        rev: 0,
        records: vec![r],
    };
    let call = InkAdd {
        session,
        page,
        new_page: np,
    };
    if let Err(e) = core.run(&call, Some(&batch)) {
        eprintln!("ink.add failed: {e}");
        std::process::exit(2);
    }
}

/// The hub and the device's connection to it.
struct Link {
    hub: Hub,
    store: HubCore,
    client: Client,
    who: Author,
    conn: u64,
    /// The protocol's clock: it jumps a second whenever nothing is on its way, so waits the
    /// server asks for cost no time here.
    now: u64,
}

impl Link {
    fn new(core: &Core) -> Link {
        let store = HubCore::open(
            Box::new(MemoryBacking::new()),
            Arc::new(SystemEnv),
            HubOptions::default(),
        )
        .expect("the hub opens");
        Link {
            hub: Hub::new(HubConfig::new(APP, APP)),
            store,
            client: Client::new(
                ClientConfig::new(APP, "linux", 55, ReadingRoute::Auto),
                Cursor::default(),
            ),
            who: Author {
                user: core.account().user,
                device: DeviceId(Id::from_u128(1)),
            },
            conn: 0,
            now: T0,
        }
    }

    /// Opens a connection and runs it until nothing is left to send, and answers how long
    /// that took. With `pen` (`joined`, `stop`) the pen writes meanwhile, so the connection
    /// may never be quiet: the time is that until every document held was joined, `joined`
    /// is set then, and the connection is served until `stop` is set.
    fn run(&mut self, core: &Core, pen: Option<(&AtomicBool, &AtomicBool)>) -> Duration {
        let started = Instant::now();
        self.client.disconnected();
        self.hub.close(self.conn);
        self.conn += 1;
        self.hub.open(self.conn, self.who, self.now);
        let mut up: VecDeque<Frame> = self.client.connect(self.now).into();
        let mut down: VecDeque<Frame> = VecDeque::new();
        let mut quiet_after = None;
        let held = core.replicas().held().len();
        let mut seen: std::collections::BTreeMap<&'static str, usize> = Default::default();
        loop {
            if quiet_after.is_none() && started.elapsed() > Duration::from_secs(60) {
                eprintln!("the connection did not join the library in a minute; frames {seen:?}");
                std::process::exit(2);
            }
            for doc in core.sync_changed() {
                up.extend(self.client.changed(doc, &mut core.replicas(), self.now));
            }
            if let Some(frame) = up.pop_front() {
                // Through the codec, as on the wire.
                let frame = Frame::decode(&frame.encode()).expect("a frame decodes");
                *seen.entry(frame.name()).or_default() += 1;
                for out in self
                    .hub
                    .receive(self.conn, frame, &mut self.store, self.now)
                {
                    match out {
                        Out::Send(_, f) => down.push_back(f),
                        Out::Close(_) => panic!("the hub closed the connection"),
                    }
                }
            } else if let Some(frame) = down.pop_front() {
                let frame = Frame::decode(&frame.encode()).expect("a frame decodes");
                *seen.entry(frame.name()).or_default() += 1;
                up.extend(self.client.receive(frame, &mut core.replicas(), self.now));
                if let Some((joined, _)) = pen
                    && quiet_after.is_none()
                    && seen.get("joined").copied().unwrap_or(0) >= held
                {
                    quiet_after = Some(started.elapsed());
                    joined.store(true, Ordering::Relaxed);
                }
            } else if self.client.quiet() {
                quiet_after.get_or_insert_with(|| started.elapsed());
                match pen {
                    Some((_, stop)) if !stop.load(Ordering::Relaxed) => {
                        std::thread::sleep(Duration::from_micros(200));
                    }
                    _ => break,
                }
            } else {
                self.now += 1_000;
                for out in self.hub.tick(&mut self.store, self.now) {
                    if let Out::Send(_, f) = out {
                        down.push_back(f);
                    }
                }
                up.extend(self.client.tick(&mut core.replicas(), self.now));
            }
        }
        quiet_after.unwrap_or_else(|| started.elapsed())
    }
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let env_n = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let pages = env_n("PAIGARES_RECONNECT_PAGES", 500);
    let rounds = env_n("PAIGARES_RECONNECT_ROUNDS", 5);
    let temp = tempfile::tempdir().expect("a temporary directory");
    let dir: PathBuf = std::env::var_os("PAIGARES_BUDGET_DIR")
        .map_or_else(|| temp.path().to_owned(), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("the data directory");
    println!("data directory: {}", dir.display());
    if let Ok(load) = std::fs::read_to_string("/proc/loadavg") {
        println!(
            "load average before: {} ({} CPUs)",
            load.trim(),
            std::thread::available_parallelism().map_or(0, usize::from)
        );
    }

    // ---- The library, written stroke by stroke, and its first sync ---------------------------
    let mut rng = Rng::new(2055);
    let mut ids = IdGenerator::new();
    let mut stroke_ids = IdGenerator::new();
    let t_build = Instant::now();
    let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let mut next_id = |rng: &mut Rng| ids.next(T0, rng.id_bytes());
    let created = core
        .run(
            &CourseCreate {
                session,
                id: DocId(next_id(&mut rng)),
                section: SectionId(next_id(&mut rng)),
                title: "Theoretische Informatik".into(),
            },
            None,
        )
        .expect("a course");
    let course = created.course;
    let (mut section, mut page) = (created.section, created.page);
    let mut strokes = 0usize;
    for n in 0..pages {
        let mut new_page = None;
        if n > 0 && n % PAGES_PER_LECTURE == 0 {
            let lecture = core
                .run(
                    &SectionCreate {
                        session,
                        id: SectionId(next_id(&mut rng)),
                        course,
                    },
                    None,
                )
                .expect("a lecture");
            (section, page) = (lecture.section.id, lecture.page);
        } else if n > 0 {
            page = DocId(next_id(&mut rng));
            new_page = Some(NewPage { course, section });
        }
        for r in synth::page(
            &mut rng,
            &mut stroke_ids,
            LINES,
            WORDS,
            T0 + n as u64 * 600_000,
        ) {
            add(&core, session, page, new_page.take(), r);
            strokes += 1;
        }
    }
    println!(
        "library: {pages} pages, {strokes} strokes, written in {:.1} s",
        t_build.elapsed().as_secs_f64()
    );
    let mut link = Link::new(&core);
    let first = link.run(&core, None);
    println!("first sync of the library: {:.1} s", first.as_secs_f64());
    drop(core);

    let mut stroke = |rng: &mut Rng| {
        synth::page(rng, &mut stroke_ids, 1, 1, T0 + 900_000_000)
            .pop()
            .expect("a stroke")
    };
    // Opens the latest page as the app does and saves one stroke on it; answers the session.
    let open_page = |core: &Core, r: InkRecord| {
        let session = core.run(&SessionOpen {}, None).expect("a session").session;
        core.run(&LibraryList {}, None).expect("the library");
        core.run(&CourseGet { course }, None).expect("the course");
        core.run(&PageList { course, section }, None)
            .expect("the pages");
        core.ink(&InkPage { page }).expect("the ink");
        core.run(
            &PositionSet {
                session,
                course,
                page,
                y: 0.0,
            },
            None,
        )
        .expect("the position");
        add(core, session, page, None, r);
        session
    };

    // ---- Without a connection ---------------------------------------------------------------
    let mut quiet_saves = Vec::new();
    let mut quiet_opens = Vec::new();
    for _ in 0..rounds {
        let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
        let t = Instant::now();
        let session = open_page(&core, stroke(&mut rng));
        quiet_opens.push(ms(t.elapsed()));
        for _ in 0..200 {
            std::thread::sleep(PEN_PAUSE);
            let r = stroke(&mut rng);
            let t = Instant::now();
            add(&core, session, page, None, r);
            quiet_saves.push(ms(t.elapsed()));
        }
        // What was written goes to the hub, so the next rounds start in sync.
        link.run(&core, None);
    }
    println!("without a connection:");
    summary("  row 7, open until writable", &mut quiet_opens);
    summary("  row 9, save (ink.add until durable)", &mut quiet_saves);

    // ---- While the device reconnects --------------------------------------------------------
    let mut opens = Vec::new();
    let mut during = Vec::new();
    let mut after = Vec::new();
    let mut reconnects = Vec::new();
    for _ in 0..rounds {
        let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
        let joined = AtomicBool::new(false);
        let stop = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let sync = scope.spawn(|| link.run(&core, Some((&joined, &stop))));
            // The connection opens first; the page is opened while it joins the library.
            std::thread::sleep(Duration::from_millis(2));
            let t = Instant::now();
            let session = open_page(&core, stroke(&mut rng));
            opens.push(ms(t.elapsed()));
            let mut left_after = 20;
            while left_after > 0 {
                std::thread::sleep(PEN_PAUSE);
                // Once nothing of the library is left to join, a stroke counts as "after".
                let done = joined.load(Ordering::Relaxed);
                let r = stroke(&mut rng);
                let t = Instant::now();
                add(&core, session, page, None, r);
                let took = ms(t.elapsed());
                if done {
                    after.push(took);
                    left_after -= 1;
                } else {
                    during.push(took);
                }
            }
            stop.store(true, Ordering::Relaxed);
            reconnects.push(ms(sync.join().expect("the connection ran")));
        });
    }
    println!("while the device reconnects ({rounds} reconnects after a start of the app):");
    summary(
        "  the reconnect itself, until every document is joined",
        &mut reconnects,
    );
    let open_p95 = summary("  row 7, open until writable", &mut opens);
    let during_p95 = summary("  row 9, save during the reconnect", &mut during);
    let after_p95 = summary("  row 9, save, the 20 strokes after it", &mut after);
    if let Ok(load) = std::fs::read_to_string("/proc/loadavg") {
        println!("load average after: {}", load.trim());
    }

    let save_worst = during_p95.max(after_p95);
    let save_ok = save_worst <= SAVE_P95_MS;
    let open_ok = open_p95 <= OPEN_MS;
    println!(
        "row 9: p95 {save_worst:.2} ms of {SAVE_P95_MS} ms: {}",
        if save_ok { "within budget" } else { "MISSED" }
    );
    println!(
        "row 7: p95 {open_p95:.2} ms of {OPEN_MS} ms (core only): {}",
        if open_ok { "within budget" } else { "MISSED" }
    );
    if check && !(save_ok && open_ok) {
        std::process::exit(1);
    }
}
