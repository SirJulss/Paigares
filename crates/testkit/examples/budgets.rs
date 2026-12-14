//! Measures the core's share of two performance budgets (plan, "Performance-Budgets") on a
//! synthetic course written through the core, stroke by stroke, into SQLite:
//!
//! - row 9, saving: the time from `ink.add` to its answer (the answer comes only after the
//!   commit), p95 at most 50 ms;
//! - row 7, opening a 100-page course: from opening the database to the first page being
//!   writable (library, course, page list, the page's ink, a session, and one stroke saved),
//!   at most 300 ms on a desktop.
//!
//! ```sh
//! cargo run --release -p paigares-testkit --example budgets -- --check
//! ```
//!
//! `--check` exits with 1 when a budget is missed. `PAIGARES_BUDGET_PAGES` sets the number of
//! pages (default 100, ten per lecture); `PAIGARES_BUDGET_DIR` keeps the data in a directory of
//! your choice (a real disk instead of the temporary directory). The numbers are the core's
//! part only: the UI's own work for row 7 (layout, the first tiles) comes on top.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use paigares_core::{Core, DATABASE_FILE};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, IdGenerator, SectionId, SessionId};
use paigares_testkit::{Rng, synth};

const SAVE_P95_MS: f64 = 50.0;
const OPEN_MS: f64 = 300.0;
const PAGES_PER_LECTURE: usize = 10;
const LINES: usize = 22;
const WORDS: usize = 9;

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

fn summary(name: &str, samples: &mut [f64]) -> (f64, f64) {
    samples.sort_by(f64::total_cmp);
    let (p50, p95) = (percentile(samples, 0.5), percentile(samples, 0.95));
    println!(
        "{name}: n = {}, p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
        samples.len(),
        p50,
        p95,
        percentile(samples, 0.99),
        samples.last().copied().unwrap_or(0.0),
    );
    (p50, p95)
}

/// What one fsync of a small write costs here; without it the save numbers say little.
fn fsync_cost(dir: &Path) -> std::io::Result<()> {
    let path = dir.join("fsync-probe");
    let mut file = std::fs::File::create(&path)?;
    let mut samples = Vec::new();
    for _ in 0..200 {
        let t = Instant::now();
        file.write_all(&[7u8; 4096])?;
        file.sync_data()?;
        samples.push(ms(t.elapsed()));
    }
    std::fs::remove_file(&path)?;
    summary("fsync of 4 KiB on this disk", &mut samples);
    Ok(())
}

fn add(core: &Core, session: SessionId, page: DocId, new_page: Option<NewPage>, r: InkRecord) {
    let batch = InkBatch {
        page,
        rev: 0,
        records: vec![r],
    };
    let call = InkAdd {
        session,
        page,
        new_page,
    };
    if let Err(e) = core.run(&call, Some(&batch)) {
        eprintln!("ink.add failed: {e}");
        std::process::exit(2);
    }
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let pages: usize = std::env::var("PAIGARES_BUDGET_PAGES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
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
    if let Err(e) = fsync_cost(&dir) {
        println!("fsync probe failed: {e}");
    }

    // ---- Row 9: write the course, one stroke per call, as a pen does ------------------------
    let mut rng = Rng::new(2026);
    let mut ids = IdGenerator::new();
    let mut saves: Vec<f64> = Vec::new();
    let t_build = Instant::now();
    let (course, first, last) = {
        let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
        let session = core.run(&SessionOpen {}, None).expect("a session").session;
        let mut next_id = |rng: &mut Rng| ids.next(1_797_400_000_000, rng.id_bytes());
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
        let (mut section, mut page) = (created.section, created.page);
        let mut stroke_ids = IdGenerator::new();
        for n in 0..pages {
            let mut new_page = None;
            if n > 0 && n % PAGES_PER_LECTURE == 0 {
                let lecture = core
                    .run(
                        &SectionCreate {
                            session,
                            id: SectionId(next_id(&mut rng)),
                            course: created.course,
                        },
                        None,
                    )
                    .expect("a lecture");
                (section, page) = (lecture.section.id, lecture.page);
            } else if n > 0 {
                page = DocId(next_id(&mut rng));
                new_page = Some(NewPage {
                    course: created.course,
                    section,
                });
            }
            let t0 = 1_797_400_000_000 + n as u64 * 600_000;
            for r in synth::page(&mut rng, &mut stroke_ids, LINES, WORDS, t0) {
                let t = Instant::now();
                add(&core, session, page, new_page.take(), r);
                saves.push(ms(t.elapsed()));
            }
        }
        (
            created.course,
            (created.section, created.page),
            (section, page),
        )
    };
    let strokes = saves.len();
    let size = std::fs::metadata(dir.join(DATABASE_FILE)).map_or(0, |m| m.len());
    println!(
        "course: {pages} pages, {strokes} strokes, written in {:.1} s, database {:.1} MiB",
        t_build.elapsed().as_secs_f64(),
        size as f64 / (1024.0 * 1024.0)
    );
    let (_, save_p95) = summary("row 9, save (ink.add until durable)", &mut saves);

    // ---- Row 7: open the course until the first page is writable ----------------------------
    let mut worst = 0f64;
    for (name, (section, page)) in [("first lecture", first), ("latest lecture", last)] {
        let mut total: Vec<f64> = Vec::new();
        let mut open_only: Vec<f64> = Vec::new();
        for _ in 0..15 {
            let t = Instant::now();
            let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
            open_only.push(ms(t.elapsed()));
            let session = core.run(&SessionOpen {}, None).expect("a session").session;
            let library = core.run(&LibraryList {}, None).expect("the library");
            assert_eq!(library.courses.len(), 1);
            let got = core.run(&CourseGet { course }, None).expect("the course");
            assert!(got.sections.len() >= pages.div_ceil(PAGES_PER_LECTURE).min(1));
            let list = core
                .run(&PageList { course, section }, None)
                .expect("the pages");
            assert!(!list.pages.is_empty());
            let ink = core.ink(&InkPage { page }).expect("the ink");
            assert!(ink.records.len() >= LINES * WORDS);
            let r = synth::page(&mut rng, &mut ids, 1, 1, 1_797_500_000_000)
                .pop()
                .expect("a stroke");
            add(&core, session, page, None, r);
            total.push(ms(t.elapsed()));
        }
        summary(&format!("  opening the database ({name})"), &mut open_only);
        let (_, p95) = summary(&format!("row 7, open until writable ({name})"), &mut total);
        worst = worst.max(p95);
    }
    if let Ok(load) = std::fs::read_to_string("/proc/loadavg") {
        println!("load average after: {}", load.trim());
    }

    let save_ok = save_p95 <= SAVE_P95_MS;
    let open_ok = worst <= OPEN_MS;
    println!(
        "row 9: p95 {save_p95:.2} ms of {SAVE_P95_MS} ms: {}",
        if save_ok { "within budget" } else { "MISSED" }
    );
    println!(
        "row 7: p95 {worst:.2} ms of {OPEN_MS} ms (core only): {}",
        if open_ok { "within budget" } else { "MISSED" }
    );
    if check && !(save_ok && open_ok) {
        std::process::exit(1);
    }
}
