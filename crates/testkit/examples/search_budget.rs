//! Measures budget row 13 (plan, "Performance-Budgets"): search over 2,000 pages, p95 at most
//! 100 ms on a desktop, on a synthetic semester written through the core into SQLite.
//!
//! The semester: 12 courses of 168 slides each (2,016 pages), as the 0.3 import brings them: a
//! PDF per course, one page per PDF page with that page as its background, and the slide's text
//! line by line (0.3's `bgIndex`). Everything goes through the core: `import.legacy` writes the
//! courses, pages, backgrounds and text, the background indexing catches up as at quiet moments.
//! The text is ten lines of about twelve words per slide, from a vocabulary like lecture slides
//! have: a few hundred common words, every course a few thousand words of its own (made of
//! syllables, Zipf-distributed), technical stems shared by all, compounds and numbers. Then
//! `search.find` runs a mix of queries as a person types them: word starts, whole words, typos,
//! umlauts spelled out, two words, two letters (the shortest query the UI sends; one letter finds
//! nothing) and words found nowhere.
//!
//! The row's measure is p95 per query: every query of the mix must meet it, so the result is
//! the worst query's p95 over its runs.
//!
//! ```sh
//! cargo run --release -p paigares-testkit --example search_budget -- --check
//! ```
//!
//! `--check` exits with 1 when the budget is missed. The numbers are the core's part only.

use std::path::Path;
use std::time::{Duration, Instant};

use paigares_core::Core;
use paigares_model::import::ImportV03;
use paigares_model::ops::*;
use paigares_model::search::SearchFind;
use paigares_model::{CoreRole, Hash};
use paigares_testkit::Rng;
use serde_json::{Value, json};

const P95_MS: f64 = 100.0;
const COURSES: usize = 12;
const LECTURES: usize = 14;
const PAGES: usize = 12;
const RUNS: usize = 40;

const STEMS: &[&str] = &[
    "Automat",
    "Zustand",
    "Übergang",
    "Sprache",
    "Grammatik",
    "Keller",
    "Turingmaschine",
    "Entscheidbarkeit",
    "Komplexität",
    "Reduktion",
    "Matrix",
    "Vektor",
    "Eigenwert",
    "Determinante",
    "Basis",
    "Abbildung",
    "Integral",
    "Ableitung",
    "Folge",
    "Reihe",
    "Grenzwert",
    "Stetigkeit",
    "Graph",
    "Knoten",
    "Kante",
    "Baum",
    "Sortierung",
    "Laufzeit",
    "Rekursion",
    "Induktion",
    "Beweis",
    "Satz",
    "Lemma",
    "Definition",
    "Beispiel",
    "Algorithmus",
    "Datenstruktur",
    "Hashtabelle",
    "Prozess",
    "Speicher",
    "Netzwerk",
    "Protokoll",
    "Schicht",
    "Paket",
    "Größe",
    "Maß",
    "Wahrscheinlichkeit",
    "Zufall",
    "Erwartung",
    "Funktion",
    "Menge",
    "Relation",
    "Gruppe",
    "Körper",
    "Ring",
    "Raum",
    "Norm",
    "Fläche",
    "Volumen",
    "Straße",
    "automaton",
    "state",
    "transition",
    "language",
    "grammar",
    "complexity",
    "reduction",
    "vector",
    "eigenvalue",
    "integral",
    "sequence",
    "series",
    "limit",
    "graph",
    "vertex",
    "edge",
    "tree",
    "sorting",
    "runtime",
    "recursion",
    "induction",
    "proof",
    "theorem",
    "example",
    "algorithm",
    "process",
    "memory",
    "network",
    "protocol",
    "layer",
    "probability",
    "function",
];
const GLUE: &[&str] = &[
    "der", "die", "das", "und", "ist", "ein", "eine", "mit", "für", "von", "auf", "nicht", "jede",
    "the", "and", "is", "of", "for", "every", "with", "a", "to",
];
const TITLES: &[&str] = &[
    "Theoretische Informatik",
    "Lineare Algebra",
    "Analysis I",
    "Algorithmen und Datenstrukturen",
    "Betriebssysteme",
    "Rechnernetze",
    "Stochastik",
    "Diskrete Mathematik",
    "Datenbanken",
    "Software Engineering",
    "Compilerbau",
    "Übungen zur Logik",
];

/// Syllables for the words of a course.
const SYLLABLES: &[&str] = &[
    "ab", "an", "ar", "be", "bi", "da", "de", "di", "en", "er", "ex", "fa", "ge", "gi", "ha", "in",
    "ka", "ko", "la", "le", "li", "ma", "me", "mi", "na", "ne", "no", "or", "pa", "pe", "po", "ra",
    "re", "ri", "ro", "sa", "se", "si", "ta", "te", "ti", "to", "tu", "um", "un", "ver", "zu",
    "ung", "keit", "heit", "lich", "isch", "tion", "ität", "ös", "äu", "ür", "ß",
];
/// Lines per slide and words per line.
const LINES: usize = 10;
const LINE_WORDS: usize = 12;
/// Words of each course's own vocabulary.
const COURSE_WORDS: usize = 3000;

fn pick<'a, T>(rng: &mut Rng, list: &'a [T]) -> &'a T {
    &list[(rng.next_u64() % list.len() as u64) as usize]
}

/// Index `0..n` with Zipf's law (s = 1): a few words often, most rarely.
fn zipf(rng: &mut Rng, n: usize) -> usize {
    let u = (rng.next_u64() % 1_000_000) as f64 / 1_000_000.0;
    let h = (n as f64).ln() + 0.5772;
    ((u * h).exp() as usize).saturating_sub(1).min(n - 1)
}

fn course_words(rng: &mut Rng) -> Vec<String> {
    (0..COURSE_WORDS)
        .map(|_| {
            let n = 2 + (rng.next_u64() % 3) as usize;
            let w: String = (0..n).map(|_| *pick(rng, SYLLABLES)).collect();
            let mut c = w.chars();
            match (rng.next_u64() % 3, c.next()) {
                (0, Some(f)) => f.to_uppercase().chain(c).collect(),
                _ => w,
            }
        })
        .collect()
}

fn word(rng: &mut Rng, own: &[String]) -> String {
    match rng.next_u64() % 20 {
        0..=6 => (*pick(rng, GLUE)).to_owned(),
        7..=11 => own[zipf(rng, own.len())].clone(),
        // German compounds: two stems as one word.
        12 => format!("{}{}", pick(rng, STEMS), pick(rng, STEMS).to_lowercase()),
        13 => format!("{}", rng.next_u64() % 200),
        _ => (*pick(rng, STEMS)).to_owned(),
    }
}

fn slide(rng: &mut Rng, own: &[String]) -> Vec<Value> {
    (0..LINES)
        .map(|l| {
            let text: Vec<String> = (0..LINE_WORDS).map(|_| word(rng, own)).collect();
            let y = 60 + 40 * l as i64;
            json!({"t": text.join(" "), "bb": [40, y, 800, y + 28]})
        })
        .collect()
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn put(path: &Path, value: &Value) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(path, serde_json::to_vec(value).expect("json")).expect("the file");
}

/// Writes the semester as a 0.3 folder: a notebook per course with its PDF and its slides.
fn write_v03(root: &Path, rng: &mut Rng) {
    let slides = LECTURES * PAGES;
    let pdf = paigares_import_v03::synth::tiny_pdf(&vec![(842, 595); slides]);
    for (c, title) in TITLES.iter().enumerate().take(COURSES) {
        let nb = root.join(format!("kurs{c:02}"));
        // Every course its own PDF (0.3 names it by 20 hex digits of its hash).
        let mut bytes = pdf.clone();
        bytes.extend_from_slice(format!("% course {c}\n").as_bytes());
        let name = format!("{}.pdf", &Hash::of(&bytes).to_string()[..20]);
        std::fs::create_dir_all(nb.join("files")).expect("files");
        std::fs::write(nb.join("files").join(&name), &bytes).expect("the PDF");
        let order: Vec<String> = (0..slides).map(|p| format!("p{p}")).collect();
        put(
            &nb.join("notebook.json"),
            &json!({"version": 1, "title": title, "created": "2026-10-05T09:00:00+0200",
                    "modified": "2026-12-12T19:15:38+0100", "rev": 3, "nextId": 500,
                    "settings": {"paper": "blank", "format": "a4"}, "order": order}),
        );
        let own = course_words(rng);
        for (p, id) in order.iter().enumerate() {
            put(
                &nb.join("pages").join(format!("{id}.json")),
                &json!({"id": id, "format": "a4", "paper": "blank",
                        "bg": {"file": name, "page": p + 1, "w": 842, "h": 595},
                        "bgIndex": slide(rng, &own),
                        "strokes": [{"id": 1, "t": 1_791_000_000_000u64,
                                     "pts": [[100.0, 100.0, 0.5], [140.0, 120.0, 0.5], [180.0, 110.0, 0.5]]}]}),
            );
        }
    }
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let temp = tempfile::tempdir().expect("a temporary directory");
    let dir = temp.path().join("data");
    let v03 = temp.path().join("v03");
    let mut rng = Rng::new(13);
    write_v03(&v03, &mut rng);
    let t = Instant::now();
    let core = Core::open(CoreRole::Device, &dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let report = core
        .run(
            &ImportV03 {
                session,
                root: v03.to_string_lossy().into_owned(),
            },
            None,
        )
        .expect("the import");
    assert!(report.ok, "{}", report.text());
    println!(
        "semester: {COURSES} courses, {} pages, imported in {:.1} s",
        report.counts.created_pages,
        t.elapsed().as_secs_f64()
    );
    let t = Instant::now();
    while core.index_step(1000) > 0 {}
    println!(
        "background indexing caught up in {:.1} s",
        t.elapsed().as_secs_f64()
    );
    core.check_search_index()
        .expect("the index matches the documents");
    drop(core);
    // Measured on a fresh start, as after the app opens.
    let core = Core::open(CoreRole::Device, &dir).expect("the core opens");

    let find = |text: &str| {
        let t = Instant::now();
        let r = core
            .run(
                &SearchFind {
                    text: text.to_owned(),
                    course: None,
                    cursor: None,
                },
                None,
            )
            .expect("search");
        (ms(t.elapsed()), r.total)
    };
    let (cold, _) = find("automat");
    println!("first query after open (loads the words): {cold:.1} ms");

    let queries = [
        "au",
        "ab",
        "ei",
        "aut",
        "auto",
        "autom",
        "automa",
        "automat",
        "Kellerautomat",
        "kellerauto",
        "Atomaten",
        "ubergang",
        "uebergaenge",
        "Größe",
        "groesse",
        "strasse",
        "endlicher automat",
        "Eigenwert Matrix",
        "proof theorem",
        "Wahrscheinlichkeit",
        "Wahrscheinlichkiet",
        "Informatik",
        "xylophon",
        "zzz",
        "Rekursion Induktion Beweis",
    ];
    let mut worst = (0.0f64, "");
    let mut all = Vec::new();
    for q in queries {
        let mut samples: Vec<f64> = (0..RUNS).map(|_| find(q).0).collect();
        samples.sort_by(f64::total_cmp);
        let total = find(q).1;
        let p95 = percentile(&samples, 0.95);
        println!(
            "{q:>28}: {total:>5} hits, p50 {:.1} ms, p95 {p95:.1} ms",
            percentile(&samples, 0.5),
        );
        if p95 > worst.0 {
            worst = (p95, q);
        }
        all.extend(samples);
    }
    all.sort_by(f64::total_cmp);
    println!(
        "all {} runs: p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms",
        all.len(),
        percentile(&all, 0.5),
        percentile(&all, 0.95),
        all.last().copied().unwrap_or(0.0)
    );
    println!(
        "row 13, search over {} pages: worst p95 per query {:.1} ms (\"{}\"), budget {P95_MS} ms",
        COURSES * LECTURES * PAGES,
        worst.0,
        worst.1
    );
    if check && worst.0 > P95_MS {
        println!("row 13 missed by {:.1} ms", worst.0 - P95_MS);
        std::process::exit(1);
    }
}
