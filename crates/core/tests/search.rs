//! `search.find`, `search.set_pdf_text` and `search.rebuild` through the core on SQLite: titles
//! and PDF text are found, the trash is left out, pages of hits, and the index follows every
//! change, a rebuild and a database from before the index.

use std::path::Path;
use std::sync::Arc;

use paigares_core::{
    Backing, BackingError, Core, DATABASE_FILE, ManualEnv, MemoryBacking, Options, Request,
    SLICE_LINES, SqliteBacking,
};
use paigares_import_v03::synth;
use paigares_model::import::ImportV03;
use paigares_model::ops::*;
use paigares_model::search::*;
use paigares_model::{CoreRole, DocId, ErrorCode, Hash, IdGenerator, SectionId, SessionId};

const START_MS: u64 = 1_797_400_000_000;

struct Lib {
    core: Core,
    env: Arc<ManualEnv>,
    session: SessionId,
    ids: IdGenerator,
}

fn open(dir: &Path, env: &Arc<ManualEnv>) -> Core {
    let backing = SqliteBacking::open(&dir.join(DATABASE_FILE)).unwrap();
    Core::with(
        CoreRole::Device,
        Box::new(backing),
        env.clone(),
        Options::default(),
    )
    .unwrap()
}

impl Lib {
    fn new(dir: &Path) -> Lib {
        let env = Arc::new(ManualEnv::new(7, START_MS));
        let core = open(dir, &env);
        let session = core.run(&SessionOpen {}, None).unwrap().session;
        Lib {
            core,
            env,
            session,
            ids: IdGenerator::new(),
        }
    }

    fn reopen(&mut self, dir: &Path) {
        self.core = Core::new(CoreRole::Device);
        self.core = open(dir, &self.env);
        self.session = self.core.run(&SessionOpen {}, None).unwrap().session;
    }

    fn id(&mut self) -> paigares_model::Id {
        self.env.advance(1);
        self.ids.next(START_MS, [9; 10])
    }

    fn course(&mut self, title: &str) -> CourseCreated {
        let (id, section) = (DocId(self.id()), SectionId(self.id()));
        self.env.advance(1000);
        self.core
            .run(
                &CourseCreate {
                    session: self.session,
                    id,
                    section,
                    title: title.into(),
                },
                None,
            )
            .unwrap()
    }

    fn find_in(&self, text: &str, course: Option<DocId>, cursor: Option<u32>) -> SearchResults {
        self.core
            .run(
                &SearchFind {
                    text: text.into(),
                    course,
                    cursor,
                },
                None,
            )
            .unwrap()
    }

    fn snippets(&self, text: &str) -> Vec<String> {
        self.find_in(text, None, None)
            .hits
            .into_iter()
            .map(|h| h.snippet)
            .collect()
    }

    fn pdf_text(&self, pdf: Hash, pages: &[&str]) {
        self.core
            .run(
                &SearchSetPdfText {
                    session: self.session,
                    pdf,
                    pages: pages
                        .iter()
                        .map(|p| {
                            vec![PdfLine {
                                text: p.to_string(),
                                rect: [10, 20, 500, 32],
                            }]
                        })
                        .collect(),
                },
                None,
            )
            .unwrap();
    }

    fn import(&self, v03: &Path) {
        let report = self
            .core
            .run(
                &ImportV03 {
                    session: self.session,
                    root: v03.to_string_lossy().into_owned(),
                },
                None,
            )
            .unwrap();
        assert!(report.ok, "{}", report.text());
    }

    /// Hands over `lines` lines on each of the PDF's pages.
    fn many_lines(&self, pdf: Hash, pages: usize, lines: usize) {
        self.core
            .run(
                &SearchSetPdfText {
                    session: self.session,
                    pdf,
                    pages: (0..pages)
                        .map(|p| {
                            (0..lines)
                                .map(|n| PdfLine {
                                    text: format!("Seite{p} Zeile{n} Folientext"),
                                    rect: [10, 20, 500, 32],
                                })
                                .collect()
                        })
                        .collect(),
                },
                None,
            )
            .unwrap();
    }

    /// Lets the background indexing catch up, as quiet moments would.
    fn settle(&self) {
        while self.core.index_step(1000) > 0 {}
    }
}

#[test]
fn titles_are_found_and_follow_renames_and_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    let ti = lib.course("Theoretische Informatik");
    let la = lib.course("Lineare Algebra");
    lib.course("Übungen zur Analysis");

    let got = lib.find_in("informatik", None, None);
    assert_eq!(got.total, 1);
    assert_eq!(got.next, None);
    let hit = &got.hits[0];
    assert_eq!(hit.kind, HitKind::Course);
    assert_eq!(hit.course, ti.course);
    assert_eq!(hit.course_title, "Theoretische Informatik");
    assert_eq!((hit.section, hit.page, hit.page_number), (None, None, None));
    assert_eq!(hit.snippet, "Theoretische Informatik");
    assert_eq!(hit.matches, [TextRange { start: 13, end: 23 }]);

    assert_eq!(lib.snippets("ubungen"), ["Übungen zur Analysis"]);
    assert_eq!(lib.snippets("uebungen ana"), ["Übungen zur Analysis"]);
    assert_eq!(
        lib.snippets("Algbera"),
        ["Lineare Algebra"],
        "a swap is one typo"
    );

    // A rename, its undo and redo.
    lib.core
        .run(
            &CourseRename {
                session: lib.session,
                course: la.course,
                title: "Analytische Geometrie".into(),
            },
            None,
        )
        .unwrap();
    assert!(lib.snippets("algebra").is_empty());
    assert_eq!(lib.snippets("geometrie"), ["Analytische Geometrie"]);
    lib.core
        .run(
            &Undo {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    assert_eq!(lib.snippets("algebra"), ["Lineare Algebra"]);
    lib.core
        .run(
            &Redo {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    assert!(lib.snippets("algebra").is_empty());

    // The trash is left out, a restore brings the course back.
    lib.core
        .run(
            &CourseTrash {
                session: lib.session,
                course: ti.course,
            },
            None,
        )
        .unwrap();
    assert!(lib.snippets("informatik").is_empty());
    lib.core
        .run(
            &TrashRestore {
                session: lib.session,
                target: TrashRef::Course { course: ti.course },
            },
            None,
        )
        .unwrap();
    assert_eq!(lib.snippets("informatik"), ["Theoretische Informatik"]);
    lib.core.check_search_index().unwrap();

    // After a restart the index is still there.
    lib.reopen(dir.path());
    assert_eq!(lib.snippets("informatik"), ["Theoretische Informatik"]);
    lib.core.check_search_index().unwrap();
}

fn request<O: Operation>(op: &O) -> Request {
    Request::json(O::NAME, serde_json::to_value(op).unwrap())
}

/// `CoreHandle` puts calls that wait into one group, so a search can follow a new course and its
/// rename before either is saved. It sees both, in its place in the order (#46).
#[test]
fn a_search_sees_the_changes_before_it_in_its_group() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    let session = lib.session;
    let (course, section) = (DocId(lib.id()), SectionId(lib.id()));
    let find = |text: &str| {
        request(&SearchFind {
            text: text.into(),
            course: None,
            cursor: None,
        })
    };
    let replies = lib.core.group(&[
        request(&CourseCreate {
            session,
            id: course,
            section,
            title: "Lineare Algebra".into(),
        }),
        find("algebra"),
        request(&CourseRename {
            session,
            course,
            title: "Analytische Geometrie".into(),
        }),
        find("geometrie"),
        find("algebra"),
    ]);
    let replies: Vec<serde_json::Value> = replies
        .into_iter()
        .map(|r| r.unwrap().into_json())
        .collect();
    let titles = |at: usize| -> Vec<(DocId, String, String)> {
        serde_json::from_value::<SearchResults>(replies[at].clone())
            .unwrap()
            .hits
            .into_iter()
            .map(|h| (h.course, h.course_title, h.snippet))
            .collect()
    };
    let hit = |title: &str| vec![(course, title.to_owned(), title.to_owned())];
    assert_eq!(titles(1), hit("Lineare Algebra"), "the new course");
    assert_eq!(titles(3), hit("Analytische Geometrie"), "its new title");
    assert_eq!(titles(4), [], "not its old one");
    lib.core.check_search_index().unwrap();
}

/// A search saves what comes before it in its group on its own: a save that fails there fails
/// those calls, not the ones after the search.
#[test]
fn a_failed_save_before_a_search_fails_only_the_calls_before_it() {
    let backing = MemoryBacking::new();
    let env = Arc::new(ManualEnv::new(7, START_MS));
    let core = Core::with(
        CoreRole::Device,
        Box::new(backing.clone()),
        env,
        Options::default(),
    )
    .unwrap();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let create = |n: u128, title: &str| {
        request(&CourseCreate {
            session,
            id: DocId(paigares_model::Id::from_u128(n)),
            section: SectionId(paigares_model::Id::from_u128(n + 1)),
            title: title.into(),
        })
    };
    backing.fail_apply(1, BackingError::Full("disk".into()));
    let replies = core.group(&[
        create(10, "Analysis"),
        request(&LibraryList {}),
        request(&SearchFind {
            text: "analysis".into(),
            course: None,
            cursor: None,
        }),
        create(20, "Algebra"),
    ]);
    let codes: Vec<Option<ErrorCode>> = replies
        .iter()
        .map(|r| r.as_ref().err().map(|e| e.code))
        .collect();
    assert_eq!(
        codes,
        [
            Some(ErrorCode::StorageFull),
            Some(ErrorCode::StorageFull),
            // Memory storage has no search; the call itself ran.
            Some(ErrorCode::NotImplemented),
            None,
        ]
    );
    let library = core.run(&LibraryList {}, None).unwrap();
    let titles: Vec<&str> = library.courses.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Algebra"]);
}

#[test]
fn one_character_finds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    lib.course("Analysis");
    lib.course("A");
    for q in ["a", "A", " a ", "\u{e4}", "  ", "a.", "a b", ". .", "-a-"] {
        let got = lib.find_in(q, None, None);
        assert_eq!((got.total, got.hits.len()), (0, 0), "{q:?}");
    }
    // Two characters search.
    assert_eq!(lib.find_in("an", None, None).total, 1);
}

#[test]
fn hits_come_in_pages_of_fifty() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    for n in 0..120 {
        lib.course(&format!("Seminar {n}"));
    }
    let first = lib.find_in("seminar", None, None);
    assert_eq!(
        (first.total, first.hits.len(), first.next),
        (120, 50, Some(50))
    );
    // The most recently changed course first.
    assert_eq!(first.hits[0].course_title, "Seminar 119");
    let second = lib.find_in("seminar", None, first.next);
    assert_eq!((second.hits.len(), second.next), (50, Some(100)));
    let third = lib.find_in("seminar", None, second.next);
    assert_eq!((third.hits.len(), third.next), (20, None));
    let mut all: Vec<String> = [first, second, third]
        .into_iter()
        .flat_map(|p| p.hits)
        .map(|h| h.course_title)
        .collect();
    assert_eq!(all.len(), 120);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 120, "no hit twice");
    // One course only.
    let one = lib.find_in(
        "seminar",
        Some(lib.find_in("seminar 7", None, None).hits[0].course),
        None,
    );
    assert_eq!(one.total, 1);
    assert_eq!(one.hits[0].course_title, "Seminar 7");
    // A query of many words searches with the first twelve, a very long one with its start.
    let long = format!("seminar {}", "x".repeat(5000));
    assert_eq!(lib.find_in(&long, None, None).total, 0);
    assert_eq!(lib.find_in("", None, None).total, 0);
}

#[test]
fn pdf_text_is_found_on_the_pages_that_show_it() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let lib = Lib::new(dir.path());
    let report = lib
        .core
        .run(
            &ImportV03 {
                session: lib.session,
                root: v03.path().to_string_lossy().into_owned(),
            },
            None,
        )
        .unwrap();
    assert!(report.ok, "{}", report.text());
    // The imported pages show this PDF; 0.3's text of its first page came with them.
    let pdf = Hash::of(&synth::tiny_pdf(&[(595, 842), (842, 595)]));
    let pumping = lib.find_in("pumping lemma", None, None);
    assert_eq!(pumping.total, 1);
    assert_eq!(pumping.hits[0].rect, Some([40, 60, 555, 84]));
    assert_eq!(pumping.pending, 0);
    assert_eq!(lib.find_in("Kellerautomat", None, None).total, 0);

    lib.pdf_text(
        pdf,
        &[
            "Satz 3.1: Jede reguläre Sprache ist kontextfrei.",
            "Kellerautomaten erkennen kontextfreie Sprachen",
        ],
    );
    // Stored at once, indexed at the next quiet moments.
    let waiting = lib.find_in("kellerautomat", None, None);
    assert!(waiting.pending > 0);
    lib.settle();
    let got = lib.find_in("kellerautomat", None, None);
    assert_eq!((got.total, got.pending), (1, 0));
    assert!(
        lib.find_in("pumping", None, None).hits.is_empty(),
        "replaced"
    );
    let hit = &got.hits[0];
    assert_eq!(hit.kind, HitKind::Pdf);
    assert_eq!(
        hit.snippet,
        "Kellerautomaten erkennen kontextfreie Sprachen"
    );
    assert_eq!(hit.matches, [TextRange { start: 0, end: 15 }]);
    let section = hit.section.expect("the lecture");
    assert_eq!(section.number, 1);
    let page = hit.page.expect("the page");
    let pages = lib
        .core
        .run(
            &PageList {
                course: hit.course,
                section: section.id,
            },
            None,
        )
        .unwrap();
    let number = pages.pages.iter().position(|p| p.id == page).unwrap() as u32 + 1;
    assert_eq!(hit.page_number, Some(number));

    // The whole word first, then the start of a word.
    let both: Vec<(HitKind, String)> = lib
        .find_in("kontextfrei", None, None)
        .hits
        .into_iter()
        .map(|h| (h.kind, h.snippet))
        .collect();
    assert_eq!(
        both,
        [
            (
                HitKind::Pdf,
                "Satz 3.1: Jede reguläre Sprache ist kontextfrei.".to_owned()
            ),
            (
                HitKind::Pdf,
                "Kellerautomaten erkennen kontextfreie Sprachen".to_owned()
            ),
        ]
    );
    // A page in the trash is left out.
    lib.core
        .run(
            &PageTrash {
                session: lib.session,
                page,
            },
            None,
        )
        .unwrap();
    assert_eq!(lib.find_in("kellerautomat", None, None).total, 0);
    lib.core
        .run(
            &Undo {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    assert_eq!(lib.find_in("kellerautomat", None, None).total, 1);
    lib.core.check_search_index().unwrap();
}

/// A fixed set of queries and what they find, to compare an index with another.
fn picture(lib: &Lib) -> Vec<(String, Vec<String>)> {
    [
        "informatik",
        "kontextfrei",
        "al",
        "rithmen",
        "Algbera",
        "sprache",
        "theoretische inf",
    ]
    .iter()
    .map(|q| (q.to_string(), lib.snippets(q)))
    .collect()
}

/// What a person sees of the library: every course with its title and the strokes of each of
/// its pages, in order.
fn content(lib: &Lib) -> Vec<(String, Vec<u32>)> {
    let core = &lib.core;
    let mut out = Vec::new();
    for course in core.run(&LibraryList {}, None).unwrap().courses {
        let got = core.run(&CourseGet { course: course.id }, None).unwrap();
        let mut strokes = Vec::new();
        for section in got.sections {
            let list = core
                .run(
                    &PageList {
                        course: course.id,
                        section: section.id,
                    },
                    None,
                )
                .unwrap();
            strokes.extend(list.pages.iter().map(|p| p.strokes));
        }
        out.push((course.title, strokes));
    }
    out
}

fn library(lib: &mut Lib, v03: &Path) {
    lib.course("Theoretische Informatik");
    lib.course("Lineare Algebra");
    lib.core
        .run(
            &ImportV03 {
                session: lib.session,
                root: v03.to_string_lossy().into_owned(),
            },
            None,
        )
        .unwrap();
    lib.pdf_text(
        Hash::of(&synth::tiny_pdf(&[(595, 842), (842, 595)])),
        &[
            "Jede reguläre Sprache ist kontextfrei.",
            "Kontextfreie Sprachen",
        ],
    );
    lib.settle();
}

#[test]
fn a_rebuild_gives_the_same_results() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut lib = Lib::new(dir.path());
    library(&mut lib, v03.path());
    let before = picture(&lib);
    assert!(
        before.iter().all(|(_, hits)| !hits.is_empty()),
        "{before:?}"
    );
    let rebuilt = lib
        .core
        .run(
            &SearchRebuild {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    assert!(rebuilt.documents >= 9, "{rebuilt:?}");
    assert_eq!(lib.core.index_pending(), rebuilt.documents as usize);
    lib.core.check_search_index().unwrap();
    lib.settle();
    assert_eq!(picture(&lib), before);
    lib.core.check_search_index().unwrap();
}

#[test]
fn a_database_from_test_1_opens_at_once_and_is_indexed_in_the_background() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut lib = Lib::new(dir.path());
    library(&mut lib, v03.path());
    let before = content(&lib);
    assert!(
        before
            .iter()
            .any(|(_, strokes)| strokes.iter().sum::<u32>() > 0)
    );
    let titles = ["informatik", "rithmen", "Algbera", "theoretische inf"];
    let found: Vec<Vec<String>> = titles.iter().map(|q| lib.snippets(q)).collect();
    drop(std::mem::replace(
        &mut lib.core,
        Core::new(CoreRole::Device),
    ));
    // A real schema-2 file (Test 1's migrations), holding the same documents.
    let old = tempfile::tempdir().unwrap();
    let file = old.path().join(DATABASE_FILE);
    paigares_store::create_at_schema(&file, 2).unwrap();
    {
        let conn = rusqlite::Connection::open(&file).unwrap();
        conn.execute(
            "ATTACH DATABASE ?1 AS new",
            [dir.path().join(DATABASE_FILE).to_string_lossy()],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO meta SELECT * FROM new.meta WHERE k <> 'search.version';
             INSERT INTO device_kv SELECT * FROM new.device_kv;
             INSERT INTO docs SELECT * FROM new.docs;
             INSERT INTO updates SELECT * FROM new.updates;",
        )
        .unwrap();
    }
    lib.reopen(old.path());
    // Opening read no page: everything waits, nothing is found yet.
    assert!(lib.core.index_pending() > 9);
    assert_eq!(lib.find_in("informatik", None, None).total, 0);
    lib.core.check_search_index().unwrap();
    lib.settle();
    // Every course, title and stroke is there, the titles are found as before; PDF text was
    // never in a Test 1 database.
    assert_eq!(content(&lib), before);
    let again: Vec<Vec<String>> = titles.iter().map(|q| lib.snippets(q)).collect();
    assert_eq!(again, found);
    assert_eq!(lib.find_in("kontextfrei", None, None).total, 0);
    lib.core.check_search_index().unwrap();
}

#[test]
fn a_slice_saves_a_bounded_number_of_lines() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut lib = Lib::new(dir.path());
    lib.import(v03.path());
    lib.settle();
    let lines = 4 * SLICE_LINES as usize;
    lib.many_lines(
        Hash::of(&synth::tiny_pdf(&[(595, 842), (842, 595)])),
        2,
        lines,
    );
    let waiting = lib.core.index_pending();
    assert!(waiting >= 2, "{waiting}");
    // The clock stands still, so a slice of budget 0 is one save: one part of a page.
    lib.core.index_step(0);
    assert_eq!(
        lib.core.index_pending(),
        waiting,
        "one part, the page still waits"
    );
    // A restart in the middle of a page starts the page over.
    lib.reopen(dir.path());
    lib.core.check_search_index().unwrap();
    let mut slices = 0;
    while lib.core.index_step(0) > 0 {
        slices += 1;
    }
    assert!(
        slices >= waiting * 4 - 1,
        "{slices} slices for {waiting} pages"
    );
    let got = lib.find_in("Seite1 Zeile127", None, None);
    assert_eq!(got.pending, 0);
    assert!(
        got.hits
            .iter()
            .any(|h| h.snippet == "Seite1 Zeile127 Folientext"),
        "{:?}",
        got.hits
    );
    lib.core.check_search_index().unwrap();
}

#[test]
fn a_stroke_on_a_waiting_page_leaves_its_indexing_to_the_slices() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let lib = Lib::new(dir.path());
    lib.import(v03.path());
    lib.settle();
    lib.many_lines(
        Hash::of(&synth::tiny_pdf(&[(595, 842), (842, 595)])),
        2,
        1000,
    );
    let waiting = lib.core.index_pending();
    assert!(waiting >= 2, "{waiting}");
    // A stroke on every page: none of the waiting pages is indexed inside a stroke's save.
    let mut ids = IdGenerator::new();
    let mut rng = paigares_testkit::Rng::new(5);
    for course in lib.core.run(&LibraryList {}, None).unwrap().courses {
        let got = lib
            .core
            .run(&CourseGet { course: course.id }, None)
            .unwrap();
        for section in got.sections {
            let list = lib
                .core
                .run(
                    &PageList {
                        course: course.id,
                        section: section.id,
                    },
                    None,
                )
                .unwrap();
            for p in list.pages {
                let stroke =
                    paigares_testkit::synth::stroke(&mut rng, 100.0, 100.0, 12.0, START_MS);
                let batch = paigares_model::wire::InkBatch {
                    page: p.id,
                    rev: 0,
                    records: vec![paigares_model::wire::InkRecord::new(
                        paigares_model::StrokeId(ids.next(START_MS, [3; 10])),
                        paigares_ink::encode(&stroke).unwrap(),
                    )],
                };
                lib.core
                    .run(
                        &InkAdd {
                            session: lib.session,
                            page: p.id,
                            new_page: None,
                        },
                        Some(&batch),
                    )
                    .unwrap();
            }
        }
    }
    assert!(
        lib.core.index_pending() >= waiting,
        "the strokes indexed waiting pages"
    );
    assert_eq!(lib.find_in("Seite0 Zeile999", None, None).total, 0);
    lib.core.check_search_index().unwrap();
    lib.settle();
    assert!(
        lib.find_in("Seite0 Zeile999", None, None)
            .hits
            .iter()
            .any(|h| h.snippet == "Seite0 Zeile999 Folientext")
    );
    lib.core.check_search_index().unwrap();
}

#[test]
fn a_slice_returns_soon_after_its_budget() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    // The system clock: the budget is real time.
    let core = Core::open(CoreRole::Device, dir.path()).unwrap();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let report = core
        .run(
            &ImportV03 {
                session,
                root: v03.path().to_string_lossy().into_owned(),
            },
            None,
        )
        .unwrap();
    assert!(report.ok);
    while core.index_step(1000) > 0 {}
    core.run(
        &SearchSetPdfText {
            session,
            pdf: Hash::of(&synth::tiny_pdf(&[(595, 842), (842, 595)])),
            pages: (0..2)
                .map(|p| {
                    (0..2000)
                        .map(|n| PdfLine {
                            text: format!("Seite{p} Zeile{n} Folientext mit etwas mehr Inhalt"),
                            rect: [10, 20, 500, 32],
                        })
                        .collect()
                })
                .collect(),
        },
        None,
    )
    .unwrap();
    // 8 ms and one part of 32 lines, with a wide margin for a loaded machine; the whole
    // 4,000 lines at once take far longer. The fastest of three slices counts, so a moment
    // in which a busy CI runner does not schedule the test does not fail it.
    let took = (0..3)
        .map(|_| {
            let started = std::time::Instant::now();
            core.index_step(8);
            started.elapsed()
        })
        .min()
        .unwrap();
    assert!(
        took < std::time::Duration::from_millis(250),
        "the fastest of three slices took {took:?}"
    );
    assert!(core.index_pending() > 0);
}

#[test]
fn text_set_before_its_pages_is_found_when_they_come() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let bytes = synth::tiny_pdf(&[(595, 842), (842, 595)]);
    // The PDF is stored, no page shows it yet.
    SqliteBacking::open(&dir.path().join(DATABASE_FILE))
        .unwrap()
        .blob_put(&bytes)
        .unwrap();
    let mut lib = Lib::new(dir.path());
    lib.course("Vorher");
    lib.pdf_text(Hash::of(&bytes), &["", "Kontextfreie Grammatik"]);
    // Text of a PDF whose blob is not stored goes at the next sweep.
    lib.pdf_text(Hash::of(b"no such pdf"), &["Nirgends"]);
    lib.core
        .run(
            &SearchRebuild {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    lib.settle();
    lib.reopen(dir.path());
    lib.import(v03.path());
    lib.settle();
    let got = lib.find_in("grammatik", None, None);
    assert_eq!(got.total, 1, "{:?}", got.hits);
    assert_eq!(got.hits[0].snippet, "Kontextfreie Grammatik");
    lib.core.check_search_index().unwrap();
    drop(std::mem::replace(
        &mut lib.core,
        Core::new(CoreRole::Device),
    ));
    let backing = SqliteBacking::open(&dir.path().join(DATABASE_FILE)).unwrap();
    assert_eq!(backing.db().pdfs_with_text().unwrap(), [Hash::of(&bytes)]);
    lib.core.check_search_index().unwrap();
}

#[test]
fn pairing_keeps_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut lib = Lib::new(dir.path());
    library(&mut lib, v03.path());
    // The library's order may change with the new library document; the hits stay.
    let sorted = |lib: &Lib| {
        let mut p = picture(lib);
        for (_, hits) in &mut p {
            hits.sort();
        }
        p
    };
    let before = sorted(&lib);
    let account = paigares_core::Account {
        user: paigares_model::UserId(paigares_model::Id::from_u128(77)),
        library: DocId(paigares_model::Id::from_u128(78)),
        private: DocId(paigares_model::Id::from_u128(79)),
    };
    assert!(lib.core.adopt_account(account).unwrap());
    lib.session = lib.core.run(&SessionOpen {}, None).unwrap().session;
    assert_eq!(lib.core.index_pending(), 0);
    assert_eq!(sorted(&lib), before);
    lib.core.check_search_index().unwrap();
    lib.reopen(dir.path());
    assert_eq!(sorted(&lib), before);
    lib.core.check_search_index().unwrap();
}

#[test]
fn a_purge_deletes_the_slide_text() {
    let dir = tempfile::tempdir().unwrap();
    let v03 = tempfile::tempdir().unwrap();
    synth::write(v03.path(), true).unwrap();
    let mut lib = Lib::new(dir.path());
    library(&mut lib, v03.path());
    let hit = lib.find_in("kontextfreie", None, None).hits[0].clone();
    lib.core
        .run(
            &CourseTrash {
                session: lib.session,
                course: hit.course,
            },
            None,
        )
        .unwrap();
    lib.core
        .run(
            &TrashEmpty {
                session: lib.session,
            },
            None,
        )
        .unwrap();
    lib.settle();
    lib.core.check_search_index().unwrap();
    drop(std::mem::replace(
        &mut lib.core,
        Core::new(CoreRole::Device),
    ));
    let db = paigares_store::Db::open(&dir.path().join(DATABASE_FILE)).unwrap();
    assert!(db.pdfs_with_text().unwrap().is_empty());
    let left: i64 = db
        .with_conn(|c| {
            c.query_row(
                "SELECT count(*) FROM search_src WHERE text LIKE '%Sprache%'",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn lectures_are_found_by_kind_and_number() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = Lib::new(dir.path());
    let ti = lib.course("Theoretische Informatik");
    let second = SectionId(lib.id());
    let created = lib
        .core
        .run(
            &SectionCreate {
                session: lib.session,
                id: second,
                course: ti.course,
            },
            None,
        )
        .unwrap();
    let got = lib.find_in("vorlesung 2", None, None);
    assert_eq!(got.total, 1);
    let hit = &got.hits[0];
    assert_eq!(hit.kind, HitKind::Section);
    assert_eq!(hit.section.map(|s| (s.id, s.number)), Some((second, 2)));
    assert_eq!(hit.page, Some(created.page));
    assert_eq!(lib.find_in("VL 2", None, None).total, 1);
    assert_eq!(lib.find_in("lecture", None, None).total, 2);
    // A lecture in the trash is left out.
    lib.core
        .run(
            &SectionTrash {
                session: lib.session,
                course: ti.course,
                section: second,
            },
            None,
        )
        .unwrap();
    assert_eq!(lib.find_in("vorlesung 2", None, None).total, 0);
    assert_eq!(lib.find_in("lecture", None, None).total, 1);
}

#[test]
fn the_pdf_hook_checks_its_input() {
    let dir = tempfile::tempdir().unwrap();
    let lib = Lib::new(dir.path());
    let too_many = vec![Vec::new(); PDF_PAGES_MAX + 1];
    let err = lib
        .core
        .run(
            &SearchSetPdfText {
                session: lib.session,
                pdf: Hash::of(b"x"),
                pages: too_many,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::PayloadTooLarge);
    let err = lib
        .core
        .run(
            &SearchSetPdfText {
                session: SessionId(paigares_model::Id::from_u128(1)),
                pdf: Hash::of(b"x"),
                pages: Vec::new(),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[test]
fn memory_storage_keeps_the_index_but_cannot_search() {
    let backing = MemoryBacking::new();
    let env = Arc::new(ManualEnv::new(7, START_MS));
    let core = Core::with(CoreRole::Device, Box::new(backing), env, Options::default()).unwrap();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    core.run(
        &CourseCreate {
            session,
            id: DocId(paigares_model::Id::from_u128(5)),
            section: SectionId(paigares_model::Id::from_u128(6)),
            title: "Analysis".into(),
        },
        None,
    )
    .unwrap();
    core.check_search_index().unwrap();
    let err = core
        .run(
            &SearchFind {
                text: "analysis".into(),
                course: None,
                cursor: None,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotImplemented);
}
