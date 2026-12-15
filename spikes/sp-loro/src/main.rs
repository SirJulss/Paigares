//! SP-LORO: Loro 1.20 inside the Paigares core, measured on R1 (docs/spikes.md, ADR-0006).
//!
//! ```sh
//! CARGO_TARGET_DIR=../../target cargo run --release -- all <data dir on the real disk>
//! ```
//!
//! - `course <dir>`: writes a 100-page course through the core into SQLite, one stroke per
//!   call (saves, so fsync, included), and reports bytes per point;
//! - `open <dir>`: opening the course until the first page is writable (15 runs);
//! - `memory <dir>`: resident memory of a process that opened the course and loaded all
//!   100 pages (run in its own process, so nothing from writing the course is counted);
//! - `merge`: two devices write 500 strokes each on one page offline; the time one of them
//!   takes to import the other's 500 (check on a fork, import, save) and plain Loro's import;
//! - `all <dir>`: everything, each part in a child process.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use paigares_core::{Backing, Core, DATABASE_FILE, ManualEnv, MemoryBacking, Options, SqliteBacking};
use paigares_doc::loro::{ExportMode, LoroDoc, VersionVector};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, IdGenerator, SectionId, SessionId};
use paigares_sync::{Imported, Replicas, Source};
use paigares_testkit::{Rng, synth};

const PAGES: usize = 100;
const PAGES_PER_LECTURE: usize = 10;
const LINES: usize = 22;
const WORDS: usize = 9;

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

fn report(name: &str, s: &mut [f64]) -> f64 {
    s.sort_by(f64::total_cmp);
    let p95 = pct(s, 0.95);
    println!(
        "{name}: n = {}, p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
        s.len(),
        pct(s, 0.5),
        p95,
        s[s.len() - 1]
    );
    p95
}

fn status_kb(field: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(field))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

fn add(core: &Core, session: SessionId, page: DocId, new_page: Option<NewPage>, r: InkRecord) {
    let batch = InkBatch {
        page,
        rev: 0,
        records: vec![r],
    };
    core.run(
        &InkAdd {
            session,
            page,
            new_page,
        },
        Some(&batch),
    )
    .expect("ink.add");
}

fn course(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    let mut rng = Rng::new(2026);
    let mut ids = IdGenerator::new();
    let mut stroke_ids = IdGenerator::new();
    let core = Core::open(CoreRole::Device, dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let mut next = |rng: &mut Rng| ids.next(1_797_400_000_000, rng.id_bytes());
    let created = core
        .run(
            &CourseCreate {
                session,
                id: DocId(next(&mut rng)),
                section: SectionId(next(&mut rng)),
                title: "Theoretische Informatik".into(),
            },
            None,
        )
        .expect("a course");
    let (mut section, mut page) = (created.section, created.page);
    let mut pages = vec![page];
    let (mut points, mut stroke_bytes, mut strokes) = (0usize, 0usize, 0usize);
    let mut saves = Vec::new();
    let mut switches = Vec::new();
    for n in 0..PAGES {
        let mut new_page = None;
        if n > 0 && n % PAGES_PER_LECTURE == 0 {
            let l = core
                .run(
                    &SectionCreate {
                        session,
                        id: SectionId(next(&mut rng)),
                        course: created.course,
                    },
                    None,
                )
                .expect("a lecture");
            (section, page) = (l.section.id, l.page);
            pages.push(page);
        } else if n > 0 {
            page = DocId(next(&mut rng));
            pages.push(page);
            new_page = Some(NewPage {
                course: created.course,
                section,
            });
        }
        let t0 = 1_797_400_000_000 + n as u64 * 600_000;
        for (i, r) in synth::page(&mut rng, &mut stroke_ids, LINES, WORDS, t0)
            .into_iter()
            .enumerate()
        {
            points += paigares_ink::decode(&r.stroke).expect("decodes").points.len();
            stroke_bytes += r.stroke.len();
            strokes += 1;
            let t = Instant::now();
            add(&core, session, page, new_page.take(), r);
            saves.push(ms(t.elapsed()));
            if i == 0 {
                // The editor tells the core where the person reads once scrolling stops with
                // the pen up (`position.set`); the page left behind is folded then.
                let t = Instant::now();
                core.run(
                    &PositionSet {
                        session,
                        course: created.course,
                        page,
                        y: 0.0,
                    },
                    None,
                )
                .expect("position.set");
                switches.push(ms(t.elapsed()));
            }
        }
    }
    let p95 = report("save (ink.add until the WAL commit is synced)", &mut saves);
    let switch_p95 = report(
        "page switch (position.set: saves the place, folds the page left, frees pages)",
        &mut switches,
    );
    // What a page costs in Loro: its whole history as updates and as a snapshot.
    let (mut updates, mut snapshots) = (0usize, 0usize);
    let mut replicas = core.replicas();
    for p in &pages {
        let all = replicas
            .export(*p, &VersionVector::default())
            .expect("an export");
        updates += all.len();
        let d = LoroDoc::new();
        d.import(&all).expect("imports");
        snapshots += d.export(ExportMode::Snapshot).expect("a snapshot").len();
    }
    drop(replicas);
    drop(core);
    let db: u64 = ["", "-wal"]
        .iter()
        .filter_map(|s| std::fs::metadata(dir.join(format!("{DATABASE_FILE}{s}"))).ok())
        .map(|m| m.len())
        .sum();
    let per = |b: usize| b as f64 / points as f64;
    println!(
        "course: {} pages, {strokes} strokes, {points} points ({:.1} per stroke)",
        pages.len(),
        points as f64 / strokes as f64
    );
    println!("bytes per point: stroke format v1 {:.2}", per(stroke_bytes));
    println!(
        "bytes per point: Loro snapshot of every page {:.2} ({:.1} KiB per page)",
        per(snapshots),
        snapshots as f64 / 1024.0 / pages.len() as f64
    );
    println!(
        "bytes per point: Loro updates of every page {:.2}",
        per(updates)
    );
    println!(
        "bytes per point: the product's own state after the course (SQLite file after the app closed, no tool run) {:.2} ({:.1} MiB)",
        per(db as usize),
        db as f64 / 1024.0 / 1024.0
    );
    println!("RESULT product_bytes_per_point {:.2}", per(db as usize));
    println!("RESULT switch_p95_ms {switch_p95:.2}");
    println!("RESULT save_p95_ms {p95:.2}");
    println!("RESULT snapshot_bytes_per_point {:.2}", per(snapshots));
    // At rest after compaction, in two forms: every document as one Loro snapshot (state and
    // history, what the core writes today) and as one blob of its whole history (updates
    // only). Each is a copy of the database, compacted and vacuumed.
    for (form, snapshot) in [("history", false), ("snapshot", true)] {
        let copy = dir.with_file_name(format!(
            "{}-{form}",
            dir.file_name().expect("a name").to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&copy);
        std::fs::create_dir_all(&copy).expect("a copy");
        std::fs::copy(dir.join(DATABASE_FILE), copy.join(DATABASE_FILE)).expect("copied");
        let mut backing = SqliteBacking::open(&copy.join(DATABASE_FILE)).expect("opens");
        for meta in backing.catalogue().expect("the catalogue") {
            let stored = backing.load(meta.id).expect("loads").expect("there");
            let d = LoroDoc::new();
            if let Some(s) = &stored.snapshot {
                d.import(s).expect("imports");
            }
            for u in &stored.updates {
                d.import(u).expect("imports");
            }
            let blob = if snapshot {
                d.export(ExportMode::Snapshot)
            } else {
                d.export(ExportMode::all_updates())
            }
            .expect("exports");
            backing.compact(meta.id, &blob).expect("compacts");
        }
        drop(backing);
        let ok = std::process::Command::new("sqlite3")
            .arg(copy.join(DATABASE_FILE))
            .arg("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")
            .status()
            .expect("sqlite3")
            .success();
        assert!(ok, "vacuum");
        let size = std::fs::metadata(copy.join(DATABASE_FILE)).expect("there").len();
        println!(
            "bytes per point: SQLite file compacted to one {form} blob per document, vacuumed {:.2} ({:.1} MiB)",
            per(size as usize),
            size as f64 / 1024.0 / 1024.0
        );
        println!("RESULT at_rest_{form}_bytes_per_point {:.2}", per(size as usize));
    }
}

fn open(dir: &Path) {
    let mut rng = Rng::new(9);
    let mut ids = IdGenerator::new();
    let mut total = Vec::new();
    for _ in 0..15 {
        let t = Instant::now();
        let core = Core::open(CoreRole::Device, dir).expect("the core opens");
        let session = core.run(&SessionOpen {}, None).expect("a session").session;
        let lib = core.run(&LibraryList {}, None).expect("the library");
        let course = lib.courses[0].id;
        let got = core.run(&CourseGet { course }, None).expect("the course");
        let section = got.sections.last().expect("a lecture").id;
        let list = core
            .run(&PageList { course, section }, None)
            .expect("the pages");
        let page = list.pages[0].id;
        let ink = core.ink(&InkPage { page }).expect("the ink");
        assert!(!ink.records.is_empty());
        let r = synth::page(&mut rng, &mut ids, 1, 1, 1_797_500_000_000)
            .pop()
            .expect("a stroke");
        add(&core, session, page, None, r);
        total.push(ms(t.elapsed()));
    }
    let p95 = report("first page writable (open, library, course, pages, ink, one stroke saved)", &mut total);
    println!("RESULT open_p95_ms {p95:.2}");
}

/// The worst case of folding in `position.set`: all 64 pages in memory are full lecture pages
/// with an unfolded tail, and the reader moves on to another page. Changes the data; run it on
/// a copy.
fn fold(dir: &Path) {
    let mut rng = Rng::new(11);
    let mut ids = IdGenerator::new();
    let core = Core::open(CoreRole::Device, dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let lib = core.run(&LibraryList {}, None).expect("the library");
    let course = lib.courses[0].id;
    let got = core.run(&CourseGet { course }, None).expect("the course");
    let mut pages = Vec::new();
    for s in &got.sections {
        let list = core
            .run(&PageList { course, section: s.id }, None)
            .expect("the pages");
        pages.extend(list.pages.iter().map(|p| p.id));
    }
    let loaded = Options::default().max_loaded_pages;
    assert!(pages.len() > loaded, "a course larger than the cache");
    let (written, next) = (&pages[..loaded], pages[loaded]);
    let mut times = Vec::new();
    let mut strokes = 0;
    for _ in 0..10 {
        for &page in written {
            for _ in 0..2 {
                let r = synth::page(&mut rng, &mut ids, 1, 1, 1_797_500_000_000)
                    .pop()
                    .expect("a stroke");
                add(&core, session, page, None, r);
            }
        }
        let t = Instant::now();
        core.run(
            &PositionSet {
                session,
                course,
                page: next,
                y: 0.0,
            },
            None,
        )
        .expect("position.set");
        times.push(ms(t.elapsed()));
        strokes = core.ink(&InkPage { page: written[0] }).expect("ink").records.len();
    }
    let p95 = report(
        &format!(
            "position.set with all {loaded} pages in memory unfolded ({strokes} strokes each; it folds the {} longest tails)",
            paigares_core::FOLDS_PER_SWITCH
        ),
        &mut times,
    );
    println!("RESULT fold_all_p95_ms {p95:.2}");
}

fn memory(dir: &Path) {
    let before = status_kb("VmRSS:");
    let options = Options {
        max_loaded_pages: 1_000,
        ..Options::default()
    };
    let core = Core::with(
        CoreRole::Device,
        Box::new(SqliteBacking::open(&dir.join(DATABASE_FILE)).expect("opens")),
        std::sync::Arc::new(paigares_core::SystemEnv),
        options,
    )
    .expect("the core opens");
    let mut loaded = 0;
    let mut strokes = 0;
    let mut replicas = core.replicas();
    let docs = replicas.held();
    drop(replicas);
    for doc in docs {
        if let Ok(ink) = core.ink(&InkPage { page: doc }) {
            loaded += 1;
            strokes += ink.records.len();
        }
    }
    let after = status_kb("VmRSS:");
    println!(
        "memory: {loaded} pages with {strokes} strokes loaded; RSS {} MiB before opening, {} MiB after, peak {} MiB",
        before / 1024,
        after / 1024,
        status_kb("VmHWM:") / 1024
    );
    println!("RESULT core_mib {:.1}", (after - before) as f64 / 1024.0);
    println!("RESULT rss_mib {:.1}", status_kb("VmHWM:") as f64 / 1024.0);
    drop(core);
}

fn device(seed: u64) -> Core {
    let env = std::sync::Arc::new(ManualEnv::new(seed, 1_797_400_000_000));
    Core::with(
        CoreRole::Device,
        Box::new(MemoryBacking::new()),
        env,
        Options::default(),
    )
    .expect("a core")
}

fn merge() {
    let mut core_ms = Vec::new();
    let mut loro_ms = Vec::new();
    for round in 0..10u64 {
        let a = device(round * 2 + 1);
        let b = device(round * 2 + 2);
        b.adopt_account(a.account()).expect("pairing");
        let sa = a.run(&SessionOpen {}, None).expect("session").session;
        let sb = b.run(&SessionOpen {}, None).expect("session").session;
        let mut rng = Rng::new(round);
        let mut ids = IdGenerator::new();
        let mut next = |rng: &mut Rng| ids.next(1_797_400_000_000, rng.id_bytes());
        let c = a
            .run(
                &CourseCreate {
                    session: sa,
                    id: DocId(next(&mut rng)),
                    section: SectionId(next(&mut rng)),
                    title: "Analysis".into(),
                },
                None,
            )
            .expect("a course");
        // B gets the course.
        let mut ra = a.replicas();
        let mut rb = b.replicas();
        for doc in ra.held() {
            let all = ra.export(doc, &VersionVector::default()).expect("export");
            assert!(matches!(rb.import(doc, &all), Imported::Applied { .. }));
        }
        let base = rb.version(c.page).expect("the page");
        drop((ra, rb));
        // Offline: 500 strokes each, one call per stroke.
        let mut sids = IdGenerator::new();
        let strokes_a = synth::page(&mut rng, &mut sids, 25, 20, 1_797_400_000_000);
        let strokes_b = synth::page(&mut rng, &mut sids, 25, 20, 1_797_400_000_000);
        for r in strokes_a {
            add(&a, sa, c.page, None, r);
        }
        for r in strokes_b {
            add(&b, sb, c.page, None, r);
        }
        let update = b
            .replicas()
            .export(c.page, &base)
            .expect("B's 500 strokes");
        // Plain Loro: the page of A imports B's strokes.
        let doc_a = LoroDoc::new();
        doc_a
            .import(&a.replicas().export(c.page, &VersionVector::default()).expect("A"))
            .expect("import");
        let t = Instant::now();
        doc_a.import(&update).expect("merge");
        loro_ms.push(ms(t.elapsed()));
        // The core: check on a fork, import, save, events.
        let t = Instant::now();
        let r = a.sync_import(c.page, &update);
        core_ms.push(ms(t.elapsed()));
        assert_eq!(r, Imported::Applied { changed: true });
        let ink = a.ink(&InkPage { page: c.page }).expect("ink");
        assert_eq!(ink.records.len(), 1000, "500 + 500 strokes");
    }
    report("merge 2 x 500 strokes, plain Loro import", &mut loro_ms);
    let p95 = report("merge 2 x 500 strokes, core (check on a fork, import, save)", &mut core_ms);
    println!("RESULT merge_p95_ms {p95:.2}");
}

fn fsync(dir: &Path) {
    use std::io::Write;
    std::fs::create_dir_all(dir).expect("dir");
    let path = dir.join("fsync-probe");
    let mut f = std::fs::File::create(&path).expect("file");
    let mut s = Vec::new();
    for _ in 0..500 {
        let t = Instant::now();
        f.write_all(&[7u8; 4096]).expect("write");
        f.sync_data().expect("fsync");
        s.push(ms(t.elapsed()));
    }
    let _ = std::fs::remove_file(&path);
    let p95 = report("fsync of 4 KiB on this disk", &mut s);
    println!("RESULT fsync_p95_ms {p95:.2}");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let what = args.get(1).map_or("all", String::as_str);
    let dir = args
        .get(2)
        .map_or_else(|| PathBuf::from("sp-loro-data"), PathBuf::from);
    match what {
        "course" => course(&dir),
        "open" => open(&dir),
        "memory" => memory(&dir),
        "merge" => merge(),
        "fold" => fold(&dir),
        "fsync" => fsync(&dir),
        "all" => {
            let me = std::env::current_exe().expect("own path");
            let d = dir.to_string_lossy().into_owned();
            let runs = [
                ("fsync", d.clone()),
                ("course", d.clone()),
                ("open", d.clone()),
                ("open", format!("{d}-history")),
                ("open", format!("{d}-snapshot")),
                ("memory", d.clone()),
                ("memory", format!("{d}-history")),
                ("merge", d.clone()),
            ];
            for (part, at) in runs {
                println!("== {part} {}", Path::new(&at).file_name().expect("a name").to_string_lossy());
                let ok = std::process::Command::new(&me)
                    .args([part, at.as_str()])
                    .status()
                    .expect("a child")
                    .success();
                assert!(ok, "{part} failed");
            }
        }
        other => panic!("unknown part {other}"),
    }
}
