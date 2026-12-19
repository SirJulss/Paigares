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

/// One line of PDF text at a made-up place.
fn line(text: &str, n: i32) -> PdfLine {
    PdfLine {
        text: text.to_owned(),
        rect: [10, 20 * n, 500, 20 * n + 12],
    }
}

/// A library for tests: courses with titles, pages showing pages of PDFs. It writes what the
/// core writes: the index entries of a document, and new PDF text followed by the documents
/// that show it.
struct Lib {
    db: Db,
    /// Course → its rank (most recently changed first).
    courses: HashMap<DocId, u32>,
    /// Page → its position.
    pages: HashMap<DocId, u32>,
    docs: HashMap<DocId, IndexDoc>,
}

impl Lib {
    fn new() -> Lib {
        Lib::on(Db::open_in_memory().unwrap())
    }

    fn on(db: Db) -> Lib {
        Lib {
            db,
            courses: HashMap::new(),
            pages: HashMap::new(),
            docs: HashMap::new(),
        }
    }

    fn put(&mut self, d: IndexDoc) {
        self.db.apply(&[Op::Index(d.clone())]).unwrap();
        self.docs.insert(d.owner, d);
    }

    fn course(&mut self, id: u128, title: &str) {
        let n = self.courses.len() as u32;
        self.courses.entry(doc(id)).or_insert(n);
        self.put(IndexDoc {
            owner: doc(id),
            course: doc(id),
            page: None,
            source: IndexSource::Title(title.into()),
        });
    }

    /// Page `id` of course `course` shows PDF page `n` of PDF `p`.
    fn page(&mut self, course: u128, id: u128, p: u8, n: u32) {
        let at = self.pages.len() as u32;
        self.pages.entry(doc(id)).or_insert(at);
        self.put(IndexDoc {
            owner: doc(id),
            course: doc(course),
            page: Some(doc(id)),
            source: IndexSource::Pdf {
                blob: pdf(p),
                page: n,
            },
        });
    }

    /// The text of every page of PDF `p`, one line per page.
    fn text(&self, p: u8, pages: &[&str]) {
        let pages = (1u32..)
            .zip(pages)
            .map(|(n, t)| (n, vec![line(t, 1)]))
            .collect();
        self.lines(p, pages, true);
    }

    fn lines(&self, p: u8, pages: Vec<(u32, Vec<PdfLine>)>, whole: bool) {
        let mut ops = vec![Op::PdfText {
            pdf: pdf(p),
            pages,
            whole,
        }];
        let mut showing: Vec<&IndexDoc> = self
            .docs
            .values()
            .filter(|d| matches!(d.source, IndexSource::Pdf { blob, .. } if blob == pdf(p)))
            .collect();
        showing.sort_by_key(|d| d.owner);
        ops.extend(showing.into_iter().map(|d| Op::Index(d.clone())));
        self.db.apply(&ops).unwrap();
    }

    fn find_in(&self, q: &str, course: Option<DocId>, offset: usize, limit: usize) -> SearchPage {
        self.find_with(q, course, offset, limit, &[])
    }

    fn find_with(
        &self,
        q: &str,
        course: Option<DocId>,
        offset: usize,
        limit: usize,
        labels: &[Label],
    ) -> SearchPage {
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
            labels,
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
fn indexing_again_gives_the_same_results() {
    let ti = theory();
    let before = all_hits(&ti);
    let state = ti.db.search_state().unwrap();
    assert_eq!(state.docs.len(), 8);
    assert!(state.dirty.is_empty());
    let ops: Vec<Op> = state.docs.iter().cloned().map(Op::Index).collect();
    ti.db.apply(&ops).unwrap();
    assert_eq!(all_hits(&ti), before);
    assert_eq!(ti.db.search_state().unwrap(), state);
    assert!(ti.db.search_integrity_ok().unwrap());
    // From nothing: the same documents into an empty index.
    let fresh = Lib::new();
    fresh.lines(
        1,
        (1u32..)
            .zip(
                ti.db
                    .with_conn(|c| {
                        (1..=6)
                            .map(|n| page_lines(c, pdf(1), n, 0, u32::MAX))
                            .collect::<rusqlite::Result<Vec<_>>>()
                    })
                    .unwrap(),
            )
            .collect(),
        true,
    );
    let fresh = Lib {
        courses: ti.courses.clone(),
        pages: ti.pages.clone(),
        ..fresh
    };
    fresh.db.apply(&ops).unwrap();
    assert_eq!(all_hits(&fresh), before);
}

#[test]
fn new_rules_index_every_document_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    let mut ti = theory();
    let docs: Vec<IndexDoc> = ti.db.search_state().unwrap().docs;
    ti.db = Db::open(&path).unwrap();
    ti.docs = docs.iter().map(|d| (d.owner, d.clone())).collect();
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
    ti.db
        .apply(&docs.iter().cloned().map(Op::Index).collect::<Vec<_>>())
        .unwrap();
    let before = all_hits(&ti);
    // An older build wrote the entries with other rules.
    ti.db
        .with_conn(|c| c.execute("UPDATE meta SET v = 0 WHERE k = 'search.version'", []))
        .unwrap();
    let Lib {
        db, courses, pages, ..
    } = ti;
    drop(db);
    let ti = Lib {
        db: Db::open(&path).unwrap(),
        courses,
        pages,
        docs: HashMap::new(),
    };
    // Opening only marks them; the old entries answer meanwhile.
    let state = ti.db.search_state().unwrap();
    assert_eq!(state.docs, docs);
    let mut waiting: Vec<(DocId, bool)> = docs.iter().map(|d| (d.owner, false)).collect();
    waiting.sort();
    assert_eq!(state.dirty, waiting);
    assert_eq!(all_hits(&ti), before);
    ti.db
        .apply(&docs.iter().cloned().map(Op::Index).collect::<Vec<_>>())
        .unwrap();
    assert!(ti.db.search_state().unwrap().dirty.is_empty());
    assert_eq!(all_hits(&ti), before);
    assert!(ti.db.search_integrity_ok().unwrap());
}

#[test]
fn a_database_from_before_the_index_waits_for_every_document() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    crate::create_at_schema(&path, 2).unwrap();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        for n in 1..=3u128 {
            conn.execute(
                "INSERT INTO docs(id, kind) VALUES (?1, 2)",
                [doc(n).0.as_bytes().as_slice()],
            )
            .unwrap();
        }
    }
    let db = Db::open(&path).unwrap();
    let state = db.search_state().unwrap();
    assert!(state.docs.is_empty());
    assert_eq!(
        state.dirty,
        (1..=3).map(|n| (doc(n), true)).collect::<Vec<_>>()
    );
}

#[test]
fn pdf_text_goes_with_the_last_page_that_shows_it() {
    let mut lib = Lib::new();
    lib.course(1, "K");
    lib.page(1, 11, 1, 1);
    lib.page(1, 12, 1, 2);
    lib.text(1, &["Grenzwert", "Folge"]);
    assert_eq!(lib.db.pdfs_with_text().unwrap(), [pdf(1)]);
    lib.db.apply(&[Op::Delete { doc: doc(11) }]).unwrap();
    assert_eq!(
        lib.db.pdfs_with_text().unwrap(),
        [pdf(1)],
        "page 12 shows it"
    );
    // A page deleted and written again in one group keeps it.
    lib.db
        .apply(&[
            Op::Delete { doc: doc(12) },
            Op::Index(lib.docs[&doc(12)].clone()),
        ])
        .unwrap();
    assert_eq!(lib.db.pdfs_with_text().unwrap(), [pdf(1)]);
    // While a changed document waits, nothing goes: it may show the PDF.
    lib.db
        .apply(&[
            Op::IndexDirty {
                doc: doc(13),
                reload: true,
            },
            Op::Delete { doc: doc(12) },
        ])
        .unwrap();
    assert_eq!(lib.db.pdfs_with_text().unwrap(), [pdf(1)]);
    // The next full sweep takes it, though its blob is still stored: a page showed it and went.
    lib.db
        .apply(&[
            Op::Unindex { doc: doc(13) },
            Op::PdfGc { keep: vec![pdf(1)] },
        ])
        .unwrap();
    assert!(lib.db.pdfs_with_text().unwrap().is_empty());
    let left: i64 = lib
        .db
        .with_conn(|c| c.query_row("SELECT count(*) FROM pdf_text", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn text_that_comes_before_its_pages_stays_while_its_blob_does() {
    let mut lib = Lib::new();
    lib.course(1, "K");
    lib.text(1, &["Grenzwert"]);
    lib.text(2, &["Ableitung"]);
    // No page shows either yet; the blob of PDF 1 is stored, that of PDF 2 is not.
    assert_eq!(lib.db.pdf_orphans().unwrap(), [pdf(1), pdf(2)]);
    lib.db.apply(&[Op::PdfGc { keep: vec![pdf(1)] }]).unwrap();
    assert_eq!(lib.db.pdfs_with_text().unwrap(), [pdf(1)]);
    // A page added later finds it.
    lib.page(1, 11, 1, 1);
    assert_eq!(lib.texts("grenzwert"), ["Grenzwert"]);
    assert!(lib.db.pdf_orphans().unwrap().is_empty());
}

#[test]
fn a_page_is_indexed_in_parts() {
    let mut lib = Lib::new();
    lib.course(1, "K");
    let lines: Vec<PdfLine> = (0..10)
        .map(|n| line(&format!("Zeile{n} Folie"), n))
        .collect();
    lib.db
        .apply(&[Op::PdfText {
            pdf: pdf(1),
            pages: vec![(1, lines)],
            whole: true,
        }])
        .unwrap();
    assert_eq!(lib.db.pdf_line_count(pdf(1), 1).unwrap(), 10);
    let page = IndexDoc {
        owner: doc(11),
        course: doc(1),
        page: Some(doc(11)),
        source: IndexSource::Pdf {
            blob: pdf(1),
            page: 1,
        },
    };
    lib.docs.insert(doc(11), page.clone());
    lib.pages.insert(doc(11), 0);
    lib.db
        .apply(&[Op::IndexDirty {
            doc: doc(11),
            reload: false,
        }])
        .unwrap();
    let part = |from, count, last| Op::IndexLines {
        doc: page.clone(),
        from,
        count,
        last,
    };
    lib.db.apply(&[part(0, 4, false)]).unwrap();
    assert_eq!(lib.find("folie").len(), 1, "one hit per page");
    assert_ne!(lib.texts("zeile7"), ["Zeile7 Folie"], "not written yet");
    assert_eq!(lib.db.search_state().unwrap().dirty, [(doc(11), false)]);
    lib.db.apply(&[part(4, 4, false)]).unwrap();
    lib.db.apply(&[part(8, 4, true)]).unwrap();
    assert_eq!(lib.texts("zeile9"), ["Zeile9 Folie"]);
    assert!(lib.db.search_state().unwrap().dirty.is_empty());
    assert!(lib.db.search_integrity_ok().unwrap());
    // Starting over drops what the parts wrote.
    lib.db.apply(&[part(0, 2, true)]).unwrap();
    assert_ne!(lib.texts("zeile7"), ["Zeile7 Folie"]);
    assert!(lib.db.search_integrity_ok().unwrap());
}

#[test]
fn pdf_lines_are_entries_with_their_place() {
    let mut lib = Lib::new();
    lib.course(1, "K");
    lib.page(1, 11, 1, 1);
    lib.lines(
        1,
        vec![(
            1,
            vec![
                line("Definition: endlicher Automat", 1),
                line("Ein Zustand ist akzeptierend", 2),
            ],
        )],
        true,
    );
    // Every word must be on one line, as in 0.3.
    assert!(lib.find("endlicher Zustand").is_empty());
    let page = lib.find_in("endlicher Automat", None, 0, 10);
    assert_eq!(page.total, 1);
    assert_eq!(page.hits[0].score, 100);
    assert_eq!(page.hits[0].rect, Some([10, 20, 500, 32]));
    let page = lib.find_in("zustand", None, 0, 10);
    assert_eq!(page.hits[0].rect, Some([10, 40, 500, 52]));
    assert_eq!(page.hits[0].snippet, "Ein Zustand ist akzeptierend");
    // A page's text alone, without the rest of the PDF.
    lib.lines(1, vec![(1, vec![line("Kellerautomat", 1)])], false);
    assert!(lib.find("zustand").is_empty());
    assert_eq!(lib.texts("keller"), ["Kellerautomat"]);
}

#[test]
fn labels_are_searched_like_titles() {
    let mut lib = Lib::new();
    lib.course(1, "Theoretische Informatik");
    lib.course(2, "Analysis");
    let labels: Vec<Label> = [
        (1, 1, "Vorlesung 3"),
        (1, 1, "VL 3"),
        (1, 1, "Lecture 3"),
        (2, 1, "Vorlesung 4"),
        (3, 2, "Vorlesung 3"),
    ]
    .iter()
    .map(|&(key, course, text)| Label {
        key,
        course: doc(course),
        text: text.to_owned(),
    })
    .collect();
    let page = lib.find_with("vorlesung 3", None, 0, 10, &labels);
    let got: Vec<(PlaceKind, String, i64)> = page
        .hits
        .iter()
        .map(|h| (h.place.kind, h.snippet.clone(), h.score))
        .collect();
    assert_eq!(
        got,
        [
            (PlaceKind::Label(1), "Vorlesung 3".to_owned(), 105),
            (PlaceKind::Label(3), "Vorlesung 3".to_owned(), 105),
        ]
    );
    assert_eq!(page.hits[0].marks, [(0, 9), (10, 11)]);
    let vl = lib.find_with("VL 3", None, 0, 10, &labels);
    assert_eq!(vl.total, 1);
    assert_eq!(vl.hits[0].snippet, "VL 3");
    // Only the course asked for; a label's words alone are enough to search.
    assert_eq!(
        lib.find_with("vorlesung", Some(doc(2)), 0, 10, &labels)
            .total,
        1
    );
    assert!(lib.find("vorlesung").is_empty());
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
// ---------------------------------------------------------------- found in review

#[test]
fn hostile_queries_neither_fail_nor_change_hits() {
    let ti = theory();
    let clean = ti.find("automat");
    assert!(!clean.is_empty());
    for q in [
        "\"automat",
        "automat\"",
        "\"automat\"",
        "automat*",
        "*automat",
        "^automat",
        "automat)",
        "(automat",
        "-automat",
        "+automat",
        "automat'",
        "automat\0",
        "automat:",
        "\"\"\"automat",
    ] {
        let got = ti.find_in(q, None, 0, 200);
        assert_eq!(
            got.hits
                .iter()
                .map(|h| (h.snippet.clone(), h.score))
                .collect::<Vec<_>>(),
            clean,
            "{q:?}"
        );
    }
    for q in [
        "\"",
        "\"\"",
        "*",
        "^",
        ":",
        "(",
        ")",
        "NEAR",
        "NEAR(a b, 2)",
        "AND",
        "OR",
        "NOT",
        "automat OR zustand",
        "automat AND NOT zustand",
        "a\" OR \"b",
        "norm : x",
        "\u{0}",
        "😀",
        "😀automat",
        "-- ; DROP TABLE search_src",
        &"\"".repeat(500),
        &"automat ".repeat(100),
        &"x".repeat(5000),
    ] {
        let r = ti.db.search(
            &SearchQuery {
                text: q,
                course: None,
                offset: 0,
                limit: 50,
                labels: &[],
            },
            &mut |_| Some([0, 0, 0]),
        );
        assert!(r.is_ok(), "{q:?}: {:?}", r.err());
    }
}

#[test]
fn marks_cover_whole_words_in_utf16() {
    let mut lib = Lib::new();
    lib.course(1, "S");
    let filler = "😀👨\u{200D}👩\u{200D}👧 ".repeat(30);
    let texts = [
        format!("{filler} Übergänge x\u{20D7}vektor e\u{301}cole {filler}"),
        format!("{filler}Zustände\u{20D7} ẞtraße 𝔸𝔹 Zustände"),
        "U\u{308}bergänge".to_owned(),
    ];
    lib.text(1, &texts.iter().map(String::as_str).collect::<Vec<_>>());
    for n in 1..=3 {
        lib.page(1, 10 + u128::from(n), 1, n);
    }
    for q in ["ubergange", "vektor", "ecole", "zustande", "strasse"] {
        for h in lib.find_in(q, None, 0, 10).hits {
            let u: Vec<u16> = h.snippet.encode_utf16().collect();
            assert!(!h.marks.is_empty(), "{q}");
            for (s, e) in &h.marks {
                let part = String::from_utf16(&u[*s as usize..*e as usize]).unwrap();
                let w: Vec<_> = text::words(&part).collect();
                assert_eq!(w.len(), 1, "{q}: mark {part:?} in {:?}", h.snippet);
                assert_eq!(w[0].1, part, "{q}: mark is exactly one word");
            }
        }
    }
}

#[test]
fn snippets_cut_between_graphemes() {
    let mut lib = Lib::new();
    lib.course(1, "S");
    // No spaces before the match: the start is cut by count.
    let text = format!("{}Zielwort", "👨\u{200D}👩\u{200D}👧".repeat(40));
    lib.text(1, &[&text]);
    lib.page(1, 11, 1, 1);
    let h = &lib.find_in("zielwort", None, 0, 10).hits[0];
    let after = h.snippet.trim_start_matches('…');
    assert!(
        after.starts_with('👨'),
        "snippet starts mid-grapheme: {:?}",
        after.chars().take(3).collect::<String>()
    );
}

/// The FTS filter must never drop an entry that 0.3's rules score.
#[test]
fn the_filter_keeps_every_entry_the_rules_score() {
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut rnd = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % n
    };
    let alpha: Vec<char> = "aeinrstuäöüß".chars().collect();
    let word = |rnd: &mut dyn FnMut(u64) -> u64| {
        let len = 1 + rnd(11) as usize;
        (0..len)
            .map(|_| alpha[rnd(alpha.len() as u64) as usize])
            .collect::<String>()
    };
    let mut lib = Lib::new();
    lib.course(1, "S");
    let mut pages = Vec::new();
    for _ in 0..150 {
        let n = 1 + rnd(8);
        pages.push((0..n).map(|_| word(&mut rnd)).collect::<Vec<_>>().join(" "));
    }
    lib.text(1, &pages.iter().map(String::as_str).collect::<Vec<_>>());
    for n in 1..=150 {
        lib.page(1, 1000 + u128::from(n), 1, n);
    }
    let conn = lib.db.conn();
    let all: Vec<(String, String)> = conn
        .prepare("SELECT norm, text FROM search_src")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    drop(conn);
    let mut bad = Vec::new();
    for _ in 0..400 {
        let nq = 1 + rnd(3);
        let q = (0..nq)
            .map(|_| {
                // mostly mutate a page word
                let p = &pages[rnd(pages.len() as u64) as usize];
                let ws: Vec<&str> = p.split(' ').collect();
                let mut w: Vec<char> = ws[rnd(ws.len() as u64) as usize].chars().collect();
                match rnd(4) {
                    0 if w.len() > 2 => {
                        w.remove(rnd(w.len() as u64) as usize);
                    }
                    1 => {
                        let i = rnd(w.len() as u64 + 1) as usize;
                        w.insert(i, alpha[rnd(alpha.len() as u64) as usize]);
                    }
                    2 if w.len() > 3 => {
                        w.truncate(w.len() - 1 - rnd(2) as usize);
                    }
                    _ => {}
                }
                w.into_iter().collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ");
        let query = Query::new(&q);
        let conn = lib.db.conn();
        let vocab = lib.db.vocab(&conn).unwrap();
        drop(conn);
        let found = query.match_words(&vocab);
        let brute = if found.iter().any(HashMap::is_empty) {
            0
        } else {
            all.iter()
                .filter(|(n, t)| query.score(n, t, false, &found).is_some())
                .count()
        };
        let got = lib.find_in(&q, None, 0, 10_000).total;
        if got != brute {
            bad.push((q, got, brute));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of 400 differ, e.g. {:?}",
        bad.len(),
        &bad[..bad.len().min(5)]
    );
}
