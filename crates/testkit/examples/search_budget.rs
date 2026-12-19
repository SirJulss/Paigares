//! Measures budget row 13 (plan, "Performance-Budgets"): search over 2,000 pages, p95 at most
//! 100 ms on a desktop, on a synthetic semester written through the core into SQLite.
//!
//! The semester: 12 courses with 14 lectures of 12 pages each (2,016 pages), every page backed
//! by a page of its course's slides with about 120 words of German and English lecture text.
//! The core writes courses, lectures and pages; the pages' PDF backgrounds are written into the
//! index directly, because only the 0.3 import sets a background before the PDF slides arrive.
//! Then `search.find` runs a mix of queries as a person types them: word starts, whole words,
//! typos, umlauts spelled out, two words, one letter and words found nowhere.
//!
//! ```sh
//! cargo run --release -p paigares-testkit --example search_budget -- --check
//! ```
//!
//! `--check` exits with 1 when the budget is missed. The numbers are the core's part only.

use std::path::Path;
use std::time::{Duration, Instant};

use paigares_core::{Core, DATABASE_FILE};
use paigares_model::ops::*;
use paigares_model::search::{PdfLine, SearchFind, SearchSetPdfText};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, Hash, IdGenerator, SectionId};
use paigares_store::{Db, IndexDoc, IndexSource, Op};
use paigares_testkit::{Rng, synth};

const P95_MS: f64 = 100.0;
const COURSES: usize = 12;
const LECTURES: usize = 14;
const PAGES: usize = 12;
const WORDS_PER_PAGE: usize = 120;
const RUNS: usize = 15;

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

fn word(rng: &mut Rng) -> String {
    let pick = |rng: &mut Rng, list: &[&str]| {
        list[(rng.next_u64() % list.len() as u64) as usize].to_owned()
    };
    match rng.next_u64() % 10 {
        0..=3 => pick(rng, GLUE),
        // German compounds: two stems as one word.
        4 => format!("{}{}", pick(rng, STEMS), pick(rng, STEMS).to_lowercase()),
        5 => format!("{}{}", pick(rng, STEMS), rng.next_u64() % 40),
        _ => pick(rng, STEMS),
    }
}

fn page_text(rng: &mut Rng) -> String {
    let mut out = String::new();
    for i in 0..WORDS_PER_PAGE {
        out.push_str(&word(rng));
        out.push(if i % 12 == 11 { '\n' } else { ' ' });
    }
    out
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Writes the semester: courses, lectures and pages through the core, the backgrounds into the
/// index. Answers the PDF of each course.
fn build(dir: &Path, rng: &mut Rng) -> Vec<(Hash, Vec<String>)> {
    let mut ids = IdGenerator::new();
    let mut next = |rng: &mut Rng| ids.next(1_797_400_000_000, rng.id_bytes());
    let core = Core::open(CoreRole::Device, dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let mut index = Vec::new();
    let mut pdfs = Vec::new();
    for (c, title) in TITLES.iter().enumerate().take(COURSES) {
        let created = core
            .run(
                &CourseCreate {
                    session,
                    id: DocId(next(rng)),
                    section: SectionId(next(rng)),
                    title: (*title).to_owned(),
                },
                None,
            )
            .expect("a course");
        let pdf = Hash::of(format!("slides of course {c}").as_bytes());
        let texts: Vec<String> = (0..LECTURES * PAGES).map(|_| page_text(rng)).collect();
        let mut n = 0u32;
        for l in 0..LECTURES {
            let (section, first) = if l == 0 {
                (created.section, created.page)
            } else {
                let s = core
                    .run(
                        &SectionCreate {
                            session,
                            id: SectionId(next(rng)),
                            course: created.course,
                        },
                        None,
                    )
                    .expect("a lecture");
                (s.section.id, s.page)
            };
            for p in 0..PAGES {
                let page = if p == 0 { first } else { DocId(next(rng)) };
                let stroke = synth::stroke(rng, 100.0, 100.0, 10.0, 1_797_400_000_000);
                let batch = InkBatch {
                    page,
                    rev: 0,
                    records: vec![InkRecord::new(
                        paigares_model::StrokeId(next(rng)),
                        paigares_ink::encode(&stroke).expect("a stroke"),
                    )],
                };
                core.run(
                    &InkAdd {
                        session,
                        page,
                        new_page: Some(NewPage {
                            course: created.course,
                            section,
                        }),
                    },
                    Some(&batch),
                )
                .expect("a page");
                n += 1;
                index.push(Op::Index(IndexDoc {
                    owner: page,
                    course: created.course,
                    page: Some(page),
                    source: IndexSource::Pdf { blob: pdf, page: n },
                }));
            }
        }
        pdfs.push((pdf, texts));
    }
    drop(core);
    let db = Db::open(&dir.join(DATABASE_FILE)).expect("the database");
    db.apply(&index).expect("the backgrounds");
    pdfs
}

fn main() {
    let check = std::env::args().any(|a| a == "--check");
    let temp = tempfile::tempdir().expect("a temporary directory");
    let dir = temp.path();
    let mut rng = Rng::new(13);
    let t = Instant::now();
    let pdfs = build(dir, &mut rng);
    println!(
        "semester: {} courses, {} pages, built in {:.1} s",
        COURSES,
        COURSES * LECTURES * PAGES,
        t.elapsed().as_secs_f64()
    );

    let core = Core::open(CoreRole::Device, dir).expect("the core opens");
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let t = Instant::now();
    for (pdf, pages) in pdfs {
        core.run(
            &SearchSetPdfText {
                session,
                pdf,
                // Lines of ten words, as pdf.js gives a slide's lines.
                pages: pages
                    .iter()
                    .map(|page| {
                        let words: Vec<&str> = page.split(' ').collect();
                        (0i32..)
                            .zip(words.chunks(10))
                            .map(|(n, line)| PdfLine {
                                text: line.join(" "),
                                rect: [40, 60 + 24 * n, 800, 80 + 24 * n],
                            })
                            .collect()
                    })
                    .collect(),
            },
            None,
        )
        .expect("the slides' text");
    }
    while core.index_step(1000) > 0 {}
    println!("PDF text indexed in {:.1} s", t.elapsed().as_secs_f64());
    core.check_search_index()
        .map_err(|e| println!("note: {e} (backgrounds written around the core)"))
        .ok();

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
        "a",
        "au",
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
    let mut all = Vec::new();
    for q in queries {
        let mut samples: Vec<f64> = (0..RUNS).map(|_| find(q).0).collect();
        samples.sort_by(f64::total_cmp);
        let total = find(q).1;
        println!(
            "{q:>28}: {total:>5} hits, p50 {:.1} ms, p95 {:.1} ms",
            percentile(&samples, 0.5),
            percentile(&samples, 0.95)
        );
        all.extend(samples);
    }
    all.sort_by(f64::total_cmp);
    let p95 = percentile(&all, 0.95);
    println!(
        "row 13, search over {} pages: n = {}, p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms (budget p95 <= {P95_MS} ms)",
        COURSES * LECTURES * PAGES,
        all.len(),
        percentile(&all, 0.5),
        p95,
        all.last().copied().unwrap_or(0.0)
    );
    if check && p95 > P95_MS {
        println!("row 13 missed");
        std::process::exit(1);
    }
}
