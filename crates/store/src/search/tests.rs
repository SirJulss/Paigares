//! The search cases of 0.3 (`search.rs`), on titles and PDF pages instead of 0.3's handwriting
//! index, plus what SQLite adds: the index in step with writes, rebuilds and upgrades.

use std::collections::HashMap;

use super::*;
use crate::Op;

fn doc(n: u128) -> DocId {
    DocId(Id::from_u128(n))
}

fn pdf(n: u8) -> Hash {
    Hash::from_bytes([n; 32])
}

/// A library for tests: courses with titles, pages showing pages of PDFs.
struct Lib {
    db: Db,
    /// Course → its rank (most recently changed first).
    courses: HashMap<DocId, u32>,
    /// Page → its position.
    pages: HashMap<DocId, u32>,
}

impl Lib {
    fn new() -> Lib {
        Lib::on(Db::open_in_memory().unwrap())
    }

    fn on(db: Db) -> Lib {
        // A fresh database counts as built: nothing to index yet.
        db.rebuild_search(&[]).unwrap();
        Lib {
            db,
            courses: HashMap::new(),
            pages: HashMap::new(),
        }
    }

    fn course(&mut self, id: u128, title: &str) {
        self.courses.insert(doc(id), self.courses.len() as u32);
        self.db
            .apply(&[Op::Index(IndexDoc {
                owner: doc(id),
                course: doc(id),
                page: None,
                source: IndexSource::Title(title.into()),
            })])
            .unwrap();
    }

    /// Page `id` of course `course` shows PDF page `n` of PDF `p`.
    fn page(&mut self, course: u128, id: u128, p: u8, n: u32) {
        self.pages.insert(doc(id), self.pages.len() as u32);
        self.db
            .apply(&[Op::Index(IndexDoc {
                owner: doc(id),
                course: doc(course),
                page: Some(doc(id)),
                source: IndexSource::Pdf {
                    blob: pdf(p),
                    page: n,
                },
            })])
            .unwrap();
    }

    fn text(&self, p: u8, pages: &[&str]) {
        self.db
            .apply(&[Op::PdfText {
                pdf: pdf(p),
                pages: pages.iter().map(|s| s.to_string()).collect(),
            }])
            .unwrap();
    }

    fn find_in(&self, q: &str, course: Option<DocId>, offset: usize, limit: usize) -> SearchPage {
        let mut rank = |p: &Place| {
            let c = *self.courses.get(&p.course)?;
            let at = p
                .page
                .map_or(0, |pg| self.pages.get(&pg).map_or(0, |n| n + 1));
            Some([c, at, 0])
        };
        let query = SearchQuery {
            text: q,
            course,
            offset,
            limit,
        };
        self.db.search(&query, &mut rank).unwrap()
    }

    fn find(&self, q: &str) -> Vec<(String, i64)> {
        self.find_in(q, None, 0, 200)
            .hits
            .into_iter()
            .map(|h| (h.snippet, h.score))
            .collect()
    }

    fn texts(&self, q: &str) -> Vec<String> {
        self.find(q).into_iter().map(|(t, _)| t).collect()
    }
}

/// 0.3's "Theoretische Informatik", with the page title as a course of its own and every piece
/// of handwriting as the text of a PDF page.
fn theory() -> Lib {
    let mut lib = Lib::new();
    lib.course(1, "Theoretische Informatik");
    lib.course(2, "Endliche Automaten");
    lib.text(
        1,
        &[
            "Ein endlicher Automat hat Zustände",
            "Übergänge zwischen Zuständen",
            "Kellerautomaten erkennen kontextfreie Sprachen",
            "Die Straße",
            "Satz 3.1: Jede reguläre Sprache ist kontextfrei.",
            "Atonaten mit Ausgabe",
        ],
    );
    for n in 1..=6 {
        lib.page(1, 10 + u128::from(n), 1, n);
    }
    lib
}

#[test]
fn finds_umlauts_typos_and_compounds() {
    let ti = theory();
    let hits = ti.find("Zustände");
    assert_eq!(
        hits,
        [
            ("Ein endlicher Automat hat Zustände".to_owned(), 100),
            ("Übergänge zwischen Zuständen".to_owned(), 90),
        ],
        "Zuständen: Zustände is its start"
    );
    assert_eq!(
        ti.texts("Kellerauto"),
        ["Kellerautomaten erkennen kontextfreie Sprachen"]
    );
    for q in ["ubergange", "uebergaenge", "ÜBERGÄNGE", "Ubergänge"] {
        assert_eq!(ti.texts(q), ["Übergänge zwischen Zuständen"], "{q}");
    }
    assert_eq!(ti.texts("strasse"), ["Die Straße"]);
    assert_eq!(ti.texts("Straße"), ["Die Straße"]);

    let hits = ti.find("Atomaten");
    assert_eq!(
        hits,
        [
            ("Endliche Automaten".to_owned(), 50),
            ("Atonaten mit Ausgabe".to_owned(), 45),
        ],
        "a typo in the query"
    );
    assert_eq!(
        ti.texts("Atonaten"),
        ["Atonaten mit Ausgabe", "Endliche Automaten"],
        "the exact one first, then the right one"
    );
    assert!(
        ti.texts("Automaten")
            .contains(&"Atonaten mit Ausgabe".to_owned()),
        "and the misread text is found"
    );

    let hits = ti.find("endlicher Automat");
    assert_eq!(
        hits[0],
        ("Ein endlicher Automat hat Zustände".to_owned(), 100)
    );
    let rev = ti.find("Automat endlicher");
    assert_eq!(
        rev[0],
        ("Ein endlicher Automat hat Zustände".to_owned(), 80),
        "words in another order score lower"
    );
    assert!(
        ti.find("endlicher Fahrrad").is_empty(),
        "every word must match"
    );

    assert_eq!(
        ti.find("Theoretische"),
        [("Theoretische Informatik".to_owned(), 105)]
    );
    assert_eq!(
        ti.find("kontextfrei"),
        [
            (
                "Satz 3.1: Jede reguläre Sprache ist kontextfrei.".to_owned(),
                100
            ),
            (
                "Kellerautomaten erkennen kontextfreie Sprachen".to_owned(),
                90
            ),
        ],
        "the whole word before the start of a word"
    );
    let scores: Vec<i64> = ti.find("Automaten").iter().map(|h| h.1).collect();
    assert_eq!(scores, [105, 47, 40, 40]);
    assert_eq!(
        ti.texts("Automaten")[0],
        "Endliche Automaten",
        "an exact title first"
    );
    assert!(ti.find("").is_empty());
    assert!(ti.find("  ,;  ").is_empty());
}

#[test]
fn umlauts_typos_and_prefixes_score_as_in_0_3() {
    let mut z = Lib::new();
    z.course(1, "Z");
    z.text(1, &["Zustände und Übergänge"]);
    z.page(1, 11, 1, 1);
    let queries = [
        ("Ubergang", 90),
        ("Uebergang", 45),
        ("ubergange", 100),
        ("zustande", 100),
        ("Zustände und", 100),
        ("und Zust", 70),
        ("zu", 90),
    ];
    for (q, score) in queries {
        assert_eq!(
            z.find(q),
            [("Zustände und Übergänge".to_owned(), score)],
            "{q}"
        );
    }
    let mut a = Lib::new();
    a.course(1, "A");
    a.text(1, &["automata"]);
    a.page(1, 11, 1, 1);
    for q in ["atomata", "automta"] {
        assert_eq!(a.find(q), [("automata".to_owned(), 45)], "{q}");
    }
    assert_eq!(
        a.find("a"),
        [("A".to_owned(), 105), ("automata".to_owned(), 90)]
    );
}

#[test]
fn order_is_score_then_rank() {
    let mut lib = Lib::new();
    lib.course(1, "Frisch A");
    lib.course(2, "Frisch B");
    lib.text(1, &["Quarkteilchen eins", "Quarkteilchen zwei"]);
    lib.text(2, &["Quarkteilchen drei"]);
    lib.page(2, 21, 2, 1);
    lib.page(1, 11, 1, 1);
    lib.page(1, 12, 1, 2);
    assert_eq!(
        lib.texts("Quarkteilchen"),
        [
            "Quarkteilchen eins",
            "Quarkteilchen zwei",
            "Quarkteilchen drei"
        ],
        "same score: the caller's rank (course, then page)"
    );
    // The caller drops what it does not want, the trash for example.
    lib.courses.remove(&doc(1));
    assert_eq!(lib.texts("Quarkteilchen"), ["Quarkteilchen drei"]);
    lib.courses.insert(doc(1), 0);
    let only = lib.find_in("Quarkteilchen", Some(doc(1)), 0, 50);
    assert_eq!(only.total, 2);
    assert!(only.hits.iter().all(|h| h.place.course == doc(1)));
}

#[test]
fn pages_of_hits() {
    let mut lib = Lib::new();
    lib.course(1, "Kurs");
    let texts: Vec<String> = (0..120)
        .map(|i| format!("Folie {i} Pumpinglemma"))
        .collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    lib.text(1, &refs);
    for n in 0..120u32 {
        lib.page(1, 100 + u128::from(n), 1, n + 1);
    }
    let first = lib.find_in("pumping", None, 0, 50);
    assert_eq!((first.total, first.hits.len()), (120, 50));
    let last = lib.find_in("pumping", None, 100, 50);
    assert_eq!(last.hits.len(), 20);
    assert_eq!(last.hits[0].snippet, "Folie 100 Pumpinglemma");
    let all: Vec<String> = (0..3)
        .flat_map(|i| lib.find_in("pumping", None, i * 50, 50).hits)
        .map(|h| h.snippet)
        .collect();
    assert_eq!(all, texts, "no hit twice, none lost");
}

#[test]
fn snippets_cut_between_words_and_mark_matches() {
    let words = |p: &str| {
        (0..40)
            .map(|i| format!("{p}{i}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let long = format!("{} Zielwort {}", words("wort"), words("rest"));
    let mut lib = Lib::new();
    lib.course(1, "S");
    lib.text(1, &[&long, &"Größenänderung ".repeat(20)]);
    lib.page(1, 11, 1, 1);
    lib.page(1, 12, 1, 2);
    let hit = &lib.find_in("zielwort", None, 0, 10).hits[0];
    let want = "…wort35 wort36 wort37 wort38 wort39 Zielwort rest0 rest1 rest2 rest3 rest4 rest5 rest6 rest7 rest8 rest9 rest10…";
    assert_eq!(hit.snippet, want);
    let at = want.find("Zielwort").unwrap();
    // "…" is one UTF-16 unit but three bytes.
    let start = (at - 2) as u32;
    assert_eq!(hit.marks, [(start, start + 8)]);
    let hit = &lib.find_in("groessen", None, 0, 10).hits[0];
    assert_eq!(hit.snippet, format!("{}…", ["Größenänderung"; 8].join(" ")));
    assert_eq!(hit.marks.len(), 8);
    assert_eq!(hit.marks[1], (15, 29));
}

#[test]
fn the_index_follows_writes() {
    let mut lib = Lib::new();
    lib.course(1, "Analysis");
    // The page shows a PDF whose text is not there yet.
    lib.page(1, 11, 7, 2);
    assert!(lib.find("Grenzwert").is_empty());
    lib.text(7, &["Deckblatt", "Grenzwert einer Folge"]);
    assert_eq!(lib.texts("Grenzwert"), ["Grenzwert einer Folge"]);
    // New text for the PDF replaces the old.
    lib.text(7, &["Deckblatt", "Stetigkeit"]);
    assert!(lib.find("Grenzwert").is_empty());
    assert_eq!(lib.texts("stetig"), ["Stetigkeit"]);
    // A rename.
    lib.course(1, "Analysis I");
    assert_eq!(lib.texts("analysis"), ["Analysis I"]);
    // The page leaves the index, the course is deleted.
    lib.db.apply(&[Op::Unindex { doc: doc(11) }]).unwrap();
    assert!(lib.find("stetig").is_empty());
    lib.db
        .apply(&[
            Op::Create {
                doc: doc(1),
                kind: 2,
                parent: None,
                at: 1,
            },
            Op::Delete { doc: doc(1) },
        ])
        .unwrap();
    assert!(lib.find("analysis").is_empty());
    assert!(lib.db.search_integrity_ok().unwrap());
    let left: i64 = lib
        .db
        .with_conn(|c| c.query_row("SELECT count(*) FROM search_vocab", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(left, 0, "no word stays behind");
}

#[test]
fn a_failing_group_leaves_the_index_alone() {
    let mut lib = Lib::new();
    lib.course(1, "Analysis");
    let err = lib.db.apply(&[
        Op::Index(IndexDoc {
            owner: doc(1),
            course: doc(1),
            page: None,
            source: IndexSource::Title("Algebra".into()),
        }),
        Op::Append {
            doc: doc(99),
            data: vec![1],
            meta: crate::UpdateMeta { peer: 1, at_ms: 1 },
        },
    ]);
    assert!(err.is_err());
    assert_eq!(lib.texts("analysis"), ["Analysis"]);
    assert!(lib.find("algebra").is_empty());
    assert!(lib.db.search_integrity_ok().unwrap());
}

fn all_hits(lib: &Lib) -> Vec<Vec<(String, i64)>> {
    [
        "Automaten",
        "zustande",
        "kontextfrei",
        "strasse",
        "Atomaten",
        "a",
        "endlicher Automat",
    ]
    .iter()
    .map(|q| lib.find(q))
    .collect()
}

#[test]
fn a_rebuild_gives_the_same_results() {
    let ti = theory();
    let before = all_hits(&ti);
    let docs = ti.db.search_index().unwrap().unwrap();
    assert_eq!(docs.len(), 8);
    ti.db.rebuild_search(&docs).unwrap();
    assert_eq!(all_hits(&ti), before);
    assert_eq!(ti.db.search_index().unwrap().unwrap(), docs);
    assert!(ti.db.search_integrity_ok().unwrap());
}

#[test]
fn new_rules_derive_the_entries_again_on_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    let mut ti = theory();
    ti.db = Db::open(&path).unwrap();
    ti.db.rebuild_search(&[]).unwrap();
    // The same library, in a file this time.
    let docs = theory().db.search_index().unwrap().unwrap();
    ti.text(
        1,
        &[
            "Ein endlicher Automat hat Zustände",
            "Übergänge zwischen Zuständen",
            "Kellerautomaten erkennen kontextfreie Sprachen",
            "Die Straße",
            "Satz 3.1: Jede reguläre Sprache ist kontextfrei.",
            "Atonaten mit Ausgabe",
        ],
    );
    ti.db.rebuild_search(&docs).unwrap();
    let before = all_hits(&ti);
    // An older build wrote the entries with other rules, and wrote them wrong.
    ti.db
        .with_conn(|c| {
            c.execute_batch(
                "UPDATE meta SET v = 0 WHERE k = 'search.version';
                 DELETE FROM search_src WHERE id IN (SELECT id FROM search_src LIMIT 3);",
            )
        })
        .unwrap();
    let Lib { db, courses, pages } = ti;
    drop(db);
    let ti = Lib {
        db: Db::open(&path).unwrap(),
        courses,
        pages,
    };
    assert_eq!(all_hits(&ti), before);
    assert!(ti.db.search_integrity_ok().unwrap());
}

#[test]
fn an_old_database_is_not_built() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(
        db.search_index().unwrap(),
        None,
        "the core builds it from the documents"
    );
    db.rebuild_search(&[]).unwrap();
    assert_eq!(db.search_index().unwrap(), Some(Vec::new()));
}

#[test]
fn very_long_pdf_pages_are_cut() {
    let mut lib = Lib::new();
    lib.course(1, "K");
    let long = format!("{} Ende", "Wort ".repeat(PDF_PAGE_CHARS / 5));
    lib.text(1, &[&long]);
    lib.page(1, 11, 1, 1);
    assert_eq!(lib.find("wort").len(), 1);
    assert!(lib.find("ende").is_empty(), "past the limit");
}

#[test]
fn typo_terms_share_the_start_they_matched() {
    let mut lib = Lib::new();
    lib.course(1, "Stochastik");
    let texts: Vec<String> = (0..60)
        .map(|n| format!("Wahrscheinlichkeitsraum{n} und Wahrscheinlichkeit"))
        .collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    lib.text(1, &refs);
    for n in 0..60u32 {
        lib.page(1, 100 + u128::from(n), 1, n + 1);
    }
    // Every compound is a typo match; the filter asks for the start they share, not for
    // sixty whole words (which made a query take most of a second on a semester).
    let q = Query::new("Wahrscheinlichkiet");
    let conn = lib.db.conn();
    let vocab = lib.db.vocab(&conn).unwrap();
    drop(conn);
    let found = q.match_words(&vocab);
    assert!(found[0].len() > 60);
    let filter = fts_filter(&q, &found).unwrap();
    assert!(filter.matches(" OR ").count() < 6, "{filter}");
    assert_eq!(lib.find_in("Wahrscheinlichkiet", None, 0, 100).total, 60);
    assert_eq!(
        lib.find_in("Wahrscheinlichkietsraum", None, 0, 100).total,
        60
    );
}
