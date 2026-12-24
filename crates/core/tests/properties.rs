//! Property tests of the core: random command sequences from two windows.
//!
//! - restarts change nothing: a sequence with restarts ends in the same state, with the same
//!   answers on the way, as the same sequence where the windows only reopen their sessions;
//! - I4, no ink lost: the answers and the events alone tell a window exactly which strokes each
//!   page holds, through restarts and failed saves;
//! - I5, no duplicate stroke ids: a page never lists an id twice and a stroke's bytes never
//!   change, also when two windows use the same id;
//! - I10, undo never touches another window's change;
//! - I12, no half stroke: after a restart every stroke decodes and has its author, and every
//!   page's summary matches its ink.
//!
//! One case takes tens of milliseconds (two cores, dozens of commands), so the properties run a
//! fixed number of cases through `TestRunner` (CLAUDE.md, "Property tests"), not scaled by
//! `PROPTEST_CASES`: the nightly 100,000 would take hours here. Longer runs set `CORE_CASES`,
//! which is taken as it is, with no upper limit.

mod support;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use paigares_core::{BackingError, Options};
use paigares_ink::InkId;
use paigares_model::ops::*;
use paigares_model::wire::InkRecord;
use paigares_model::{
    ApiError, DocId, ErrorCode, PaperFormat, PaperPattern, SectionId, SessionId, StrokeId,
};
use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use support::World;

/// Cases per run: what a pull request ran before, when `PROPTEST_CASES=256` set the count.
const CASES: u32 = 256;

fn cases() -> u32 {
    paigares_testkit::fixed_cases("CORE_CASES", CASES)
}

/// Issue 43: the count was clamped to 4096, so no long run ever ran longer than that.
#[test]
fn a_long_run_gets_the_cases_it_asks_for() {
    use paigares_testkit::cases_from;
    assert_eq!(cases_from(None, CASES), CASES);
    assert_eq!(cases_from(Some("100000"), CASES), 100_000);
    assert_eq!(cases_from(Some("1000000"), CASES), 1_000_000);
    assert_eq!(cases_from(Some("8"), CASES), 8);
    assert_eq!(cases_from(Some(""), CASES), CASES);
    assert_eq!(cases_from(Some("0"), CASES), CASES);
    assert_eq!(cases_from(Some("many"), CASES), CASES);
}

fn runner() -> TestRunner {
    TestRunner::new(Config {
        cases: cases(),
        failure_persistence: None,
        ..Config::default()
    })
}

/// One step of a sequence. Small numbers pick among the things that exist (modulo).
#[derive(Clone, Debug)]
enum Op {
    Course(u8),
    Section(u8, u8),
    Add {
        s: u8,
        page: u8,
        n: u8,
        xf: bool,
    },
    AddPage {
        s: u8,
        section: u8,
    },
    Retry(u8),
    Collide {
        s: u8,
        page: u8,
    },
    Erase {
        s: u8,
        page: u8,
        pick: u8,
        pieces: bool,
    },
    Transform {
        s: u8,
        page: u8,
        pick: u8,
        m: u8,
    },
    Restyle {
        s: u8,
        page: u8,
        pick: u8,
        colour: u8,
    },
    Move {
        s: u8,
        from: u8,
        to: u8,
        pick: u8,
    },
    Rename {
        s: u8,
        course: u8,
        title: u8,
    },
    Paper {
        s: u8,
        course: u8,
        paper: u8,
    },
    TrashCourse {
        s: u8,
        course: u8,
    },
    TrashSection {
        s: u8,
        section: u8,
    },
    TrashPage {
        s: u8,
        page: u8,
    },
    Restore {
        s: u8,
        item: u8,
    },
    Purge {
        s: u8,
        item: u8,
    },
    Undo(u8),
    Redo(u8),
    Prefs(u8),
    Position {
        s: u8,
        page: u8,
    },
    Wait(u8),
    Restart,
    FailNext(bool),
}

#[derive(Clone, Copy, PartialEq)]
enum Flavour {
    /// Everything except failed saves.
    Restarts,
    /// Everything except restarts, purging and failed saves: journals stay alive.
    Undo,
    /// Everything.
    Crashes,
}

fn op(flavour: Flavour) -> impl Strategy<Value = Op> {
    let s = || 0u8..2;
    let byte = || any::<u8>();
    let mut ops = vec![
        (2, s().prop_map(Op::Course).boxed()),
        (
            3,
            (s(), byte()).prop_map(|(s, c)| Op::Section(s, c)).boxed(),
        ),
        (
            14,
            (s(), byte(), 1u8..4, any::<bool>())
                .prop_map(|(s, page, n, xf)| Op::Add { s, page, n, xf })
                .boxed(),
        ),
        (
            4,
            (s(), byte())
                .prop_map(|(s, section)| Op::AddPage { s, section })
                .boxed(),
        ),
        (2, s().prop_map(Op::Retry).boxed()),
        (
            2,
            (s(), byte())
                .prop_map(|(s, page)| Op::Collide { s, page })
                .boxed(),
        ),
        (
            6,
            (s(), byte(), byte(), any::<bool>())
                .prop_map(|(s, page, pick, pieces)| Op::Erase {
                    s,
                    page,
                    pick,
                    pieces,
                })
                .boxed(),
        ),
        (
            6,
            (s(), byte(), byte(), 0u8..3)
                .prop_map(|(s, page, pick, m)| Op::Transform { s, page, pick, m })
                .boxed(),
        ),
        (
            4,
            (s(), byte(), byte(), 0u8..3)
                .prop_map(|(s, page, pick, colour)| Op::Restyle {
                    s,
                    page,
                    pick,
                    colour,
                })
                .boxed(),
        ),
        (
            5,
            (s(), byte(), byte(), byte())
                .prop_map(|(s, from, to, pick)| Op::Move { s, from, to, pick })
                .boxed(),
        ),
        (
            2,
            (s(), byte(), 0u8..3)
                .prop_map(|(s, course, title)| Op::Rename { s, course, title })
                .boxed(),
        ),
        (
            2,
            (s(), byte(), 0u8..3)
                .prop_map(|(s, course, paper)| Op::Paper { s, course, paper })
                .boxed(),
        ),
        (
            1,
            (s(), byte())
                .prop_map(|(s, course)| Op::TrashCourse { s, course })
                .boxed(),
        ),
        (
            2,
            (s(), byte())
                .prop_map(|(s, section)| Op::TrashSection { s, section })
                .boxed(),
        ),
        (
            3,
            (s(), byte())
                .prop_map(|(s, page)| Op::TrashPage { s, page })
                .boxed(),
        ),
        (
            4,
            (s(), byte())
                .prop_map(|(s, item)| Op::Restore { s, item })
                .boxed(),
        ),
        (14, s().prop_map(Op::Undo).boxed()),
        (7, s().prop_map(Op::Redo).boxed()),
        (1, (0u8..4).prop_map(Op::Prefs).boxed()),
        (
            1,
            (s(), byte())
                .prop_map(|(s, page)| Op::Position { s, page })
                .boxed(),
        ),
        (1, (1u8..12).prop_map(Op::Wait).boxed()),
    ];
    if flavour != Flavour::Undo {
        ops.push((
            2,
            (s(), byte())
                .prop_map(|(s, item)| Op::Purge { s, item })
                .boxed(),
        ));
        ops.push((4, Just(Op::Restart).boxed()));
    }
    if flavour == Flavour::Crashes {
        ops.push((4, any::<bool>().prop_map(Op::FailNext).boxed()));
    }
    proptest::strategy::Union::new_weighted(ops)
}

fn ops(flavour: Flavour) -> impl Strategy<Value = Vec<Op>> {
    proptest::collection::vec(op(flavour), 1..48)
}

const MATRICES: [Matrix; 3] = [
    Matrix([1.0, 0.0, 0.0, 1.0, 40.0, -15.0]),
    Matrix([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]),
    Matrix([0.0, 1.0, -1.0, 0.0, 300.0, 20.0]),
];
const COLOURS: [InkId; 3] = [InkId::Red, InkId::Blue, InkId::Green];
const TITLES: [&str; 3] = ["Analysis", "Lineare Algebra", "Theoretische Informatik"];

type Events = Arc<Mutex<Vec<Event>>>;
/// An `ink.add` as it was sent: the page, `new_page` and the strokes.
type AddCall = (DocId, Option<NewPage>, Vec<InkRecord>);

/// Runs a sequence against a core and keeps two pictures of the ink beside it: what the
/// answers said (`model`) and what the events said (`seen`).
struct Driver {
    w: World,
    /// A restart is a real restart (new core on the same storage), or only new sessions.
    real_restarts: bool,
    sessions: Vec<SessionId>,
    courses: Vec<DocId>,
    sections: Vec<(DocId, SectionId)>,
    pages: Vec<(DocId, SectionId, DocId)>,
    model: BTreeMap<DocId, BTreeSet<StrokeId>>,
    seen: BTreeMap<DocId, BTreeSet<StrokeId>>,
    purged: HashSet<DocId>,
    bytes: HashMap<StrokeId, Vec<u8>>,
    last_add: Vec<Option<AddCall>>,
    events: Events,
    trace: Vec<String>,
}

fn short<T: std::fmt::Debug>(r: &Result<T, ApiError>) -> String {
    match r {
        Ok(v) => format!("{v:?}"),
        Err(e) => format!("Err({:?} {})", e.code, e.msg_key),
    }
}

impl Driver {
    fn new(options: Options, real_restarts: bool) -> Driver {
        let w = World::with(options);
        let sessions = vec![w.session(), w.session()];
        Driver {
            w,
            real_restarts,
            sessions,
            courses: Vec::new(),
            sections: Vec::new(),
            pages: Vec::new(),
            model: BTreeMap::new(),
            seen: BTreeMap::new(),
            purged: HashSet::new(),
            bytes: HashMap::new(),
            last_add: vec![None, None],
            events: Events::default(),
            trace: Vec::new(),
        }
    }

    fn watch(&self, page: DocId) {
        let events = self.events.clone();
        self.w
            .core
            .subscribe(
                vec![Topic::Page { page }],
                None,
                Box::new(move |e| events.lock().unwrap().push(e.clone())),
            )
            .unwrap();
    }

    fn new_page(&mut self, course: DocId, section: SectionId, page: DocId) {
        self.pages.push((course, section, page));
        self.model.entry(page).or_default();
        self.seen.entry(page).or_default();
        self.watch(page);
    }

    fn pick<T: Copy>(list: &[T], n: u8) -> Option<T> {
        (!list.is_empty()).then(|| list[usize::from(n) % list.len()])
    }

    /// Up to two strokes the model says are on the page, starting at `pick`.
    fn strokes(&self, page: DocId, pick: u8) -> Vec<StrokeId> {
        let on: Vec<StrokeId> = self
            .model
            .get(&page)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        if on.is_empty() {
            return Vec::new();
        }
        let at = usize::from(pick) % on.len();
        on.iter()
            .cycle()
            .skip(at)
            .take(2.min(on.len()))
            .copied()
            .collect()
    }

    fn note<T: std::fmt::Debug>(&mut self, r: &Result<T, ApiError>) {
        self.trace.push(short(r));
    }

    fn added(&mut self, page: DocId, records: &[InkRecord]) {
        for r in records {
            self.model.entry(page).or_default().insert(r.id);
            self.bytes.entry(r.id).or_insert_with(|| r.stroke.clone());
        }
    }

    fn run(&mut self, op: &Op) {
        self.w.env.advance(1);
        match *op {
            Op::Course(s) => {
                let s = self.sessions[usize::from(s)];
                let req = CourseCreate {
                    session: s,
                    id: DocId(self.w.id()),
                    section: SectionId(self.w.id()),
                    title: TITLES[self.courses.len() % 3].to_owned(),
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
                if let Ok(c) = r {
                    self.courses.push(c.course);
                    self.sections.push((c.course, c.section));
                    self.new_page(c.course, c.section, c.page);
                }
            }
            Op::Section(s, c) => {
                let Some(course) = Self::pick(&self.courses, c) else {
                    return;
                };
                let req = SectionCreate {
                    session: self.sessions[usize::from(s)],
                    id: SectionId(self.w.id()),
                    course,
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
                if let Ok(c) = r {
                    self.sections.push((course, c.section.id));
                    self.new_page(course, c.section.id, c.page);
                }
            }
            Op::Add { s, page, n, xf } => {
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let records: Vec<InkRecord> = (0..n)
                    .map(|i| {
                        let mut r = self
                            .w
                            .stroke(60.0 + 40.0 * f64::from(i), 90.0 * f64::from(n));
                        r.xf = xf.then_some(MATRICES[0]);
                        r
                    })
                    .collect();
                let r = self
                    .w
                    .add(self.sessions[usize::from(s)], page, records.clone());
                self.note(&r);
                if r.is_ok() {
                    self.added(page, &records);
                    self.last_add[usize::from(s)] = Some((page, None, records));
                }
            }
            Op::AddPage { s, section } => {
                let Some((course, section)) = Self::pick(&self.sections, section) else {
                    return;
                };
                let page = DocId(self.w.id());
                let new_page = Some(NewPage { course, section });
                let records = vec![self.w.stroke(120.0, 150.0)];
                // A window knows the id of the page it is about to create and listens first.
                self.watch(page);
                let r = self.w.add_to(
                    self.sessions[usize::from(s)],
                    page,
                    new_page,
                    records.clone(),
                );
                self.note(&r);
                if r.is_ok() {
                    self.pages.push((course, section, page));
                    self.seen.entry(page).or_default();
                    self.added(page, &records);
                    self.last_add[usize::from(s)] = Some((page, new_page, records));
                }
            }
            Op::Retry(s) => {
                // The same call again, as after a lost answer. Only while its page is there:
                // a page whose creation was undone is another story (its id is not reused).
                let Some((page, new_page, records)) = self.last_add[usize::from(s)].clone() else {
                    return;
                };
                if self.w.core.ink(&InkPage { page }).is_err() {
                    return;
                }
                // Nor after one of its strokes went to another page: a retry follows its call
                // closely, and sending the stroke again then would be a second copy.
                let moved = records.iter().any(|r| {
                    self.model
                        .iter()
                        .any(|(p, ids)| *p != page && ids.contains(&r.id))
                });
                if moved {
                    return;
                }
                let r = self.w.add_to(
                    self.sessions[usize::from(s)],
                    page,
                    new_page,
                    records.clone(),
                );
                self.note(&r);
                if r.is_ok() {
                    self.added(page, &records);
                }
            }
            Op::Collide { s, page } => {
                // Another stroke under an id that is already taken on this page (I5).
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let Some(taken) = self.strokes(page, 0).first().copied() else {
                    return;
                };
                if self.purged.contains(&page) {
                    return;
                }
                let mut r = self.w.stroke(500.0, 500.0);
                r.id = taken;
                let result = self.w.add(self.sessions[usize::from(s)], page, vec![r]);
                self.note(&result);
                assert!(
                    result.is_err_and(|e| e.msg_key == "error.stroke_exists"),
                    "a taken id must never be overwritten"
                );
            }
            Op::Erase {
                s,
                page,
                pick,
                pieces,
            } => {
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let remove = self.strokes(page, pick);
                let cut: Vec<(StrokeId, InkRecord)> = remove
                    .iter()
                    .filter(|_| pieces)
                    .map(|parent| (*parent, self.w.stroke(80.0, 80.0)))
                    .collect();
                let r = self.w.erase(
                    self.sessions[usize::from(s)],
                    page,
                    remove.clone(),
                    cut.clone(),
                );
                self.note(&r);
                if r.is_ok() {
                    let on = self.model.entry(page).or_default();
                    for id in &remove {
                        on.remove(id);
                    }
                    let records: Vec<InkRecord> = cut.into_iter().map(|(_, r)| r).collect();
                    self.added(page, &records);
                }
            }
            Op::Transform { s, page, pick, m } => {
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let req = InkTransform {
                    session: self.sessions[usize::from(s)],
                    page,
                    ids: self.strokes(page, pick),
                    matrix: MATRICES[usize::from(m)],
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::Restyle {
                s,
                page,
                pick,
                colour,
            } => {
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let req = InkRestyle {
                    session: self.sessions[usize::from(s)],
                    page,
                    ids: self.strokes(page, pick),
                    colour: PenColour::Ink(COLOURS[usize::from(colour)]),
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::Move { s, from, to, pick } => {
                let (Some((_, _, from)), Some((_, _, to))) =
                    (Self::pick(&self.pages, from), Self::pick(&self.pages, to))
                else {
                    return;
                };
                let ids = self.strokes(from, pick);
                let req = InkMoveToPage {
                    session: self.sessions[usize::from(s)],
                    from,
                    to,
                    ids: ids.clone(),
                    matrix: MATRICES[0],
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
                if r.is_ok() {
                    for id in ids {
                        if self.model.entry(from).or_default().remove(&id) {
                            self.model.entry(to).or_default().insert(id);
                        }
                    }
                }
            }
            Op::Rename { s, course, title } => {
                let Some(course) = Self::pick(&self.courses, course) else {
                    return;
                };
                let req = CourseRename {
                    session: self.sessions[usize::from(s)],
                    course,
                    title: TITLES[usize::from(title)].to_owned(),
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::Paper { s, course, paper } => {
                let Some(course) = Self::pick(&self.courses, course) else {
                    return;
                };
                let paper = [
                    Paper {
                        pattern: PaperPattern::Lined,
                        format: PaperFormat::A4,
                    },
                    Paper {
                        pattern: PaperPattern::Grid,
                        format: PaperFormat::Endless,
                    },
                    Paper {
                        pattern: PaperPattern::Blank,
                        format: PaperFormat::A4,
                    },
                ][usize::from(paper)];
                let req = CourseSetPaper {
                    session: self.sessions[usize::from(s)],
                    course,
                    paper,
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::TrashCourse { s, course } => {
                let Some(course) = Self::pick(&self.courses, course) else {
                    return;
                };
                let r = self.w.core.run(
                    &CourseTrash {
                        session: self.sessions[usize::from(s)],
                        course,
                    },
                    None,
                );
                self.note(&r);
            }
            Op::TrashSection { s, section } => {
                let Some((course, section)) = Self::pick(&self.sections, section) else {
                    return;
                };
                let req = SectionTrash {
                    session: self.sessions[usize::from(s)],
                    course,
                    section,
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::TrashPage { s, page } => {
                let Some((_, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let r = self.w.core.run(
                    &PageTrash {
                        session: self.sessions[usize::from(s)],
                        page,
                    },
                    None,
                );
                self.note(&r);
            }
            Op::Restore { s, item } => {
                let items: Vec<TrashRef> =
                    self.w.trash().items.into_iter().map(|i| i.target).collect();
                let Some(target) = Self::pick(&items, item) else {
                    return;
                };
                let req = TrashRestore {
                    session: self.sessions[usize::from(s)],
                    target,
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::Purge { s, item } => {
                let items: Vec<TrashRef> =
                    self.w.trash().items.into_iter().map(|i| i.target).collect();
                let Some(target) = Self::pick(&items, item) else {
                    return;
                };
                let req = TrashPurge {
                    session: self.sessions[usize::from(s)],
                    targets: vec![target],
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
                if r.is_ok() {
                    for (course, section, page) in &self.pages {
                        let hit = match target {
                            TrashRef::Course { course: c } => c == *course,
                            TrashRef::Section { section: s, .. } => s == *section,
                            TrashRef::Page { page: p } => p == *page,
                        };
                        if hit {
                            self.purged.insert(*page);
                        }
                    }
                }
            }
            Op::Undo(s) | Op::Redo(s) => {
                let session = self.sessions[usize::from(s)];
                let r = if matches!(op, Op::Undo(_)) {
                    self.w.core.run(&Undo { session }, None)
                } else {
                    self.w.core.run(&Redo { session }, None)
                };
                self.note(&r);
                if let Ok(result) = r {
                    assert_eq!(result.applied, result.location.is_some());
                    for delta in result.ink {
                        let on = self.model.entry(delta.page).or_default();
                        on.extend(delta.upserted);
                        for id in delta.removed {
                            on.remove(&id);
                        }
                    }
                }
            }
            Op::Prefs(n) => {
                let patch = PrefsSet {
                    handedness: Some([Handedness::Left, Handedness::Right][usize::from(n % 2)]),
                    pen_seen: Some(n >= 2),
                    ..PrefsSet::default()
                };
                let r = self.w.core.run(&patch, None);
                self.note(&r);
            }
            Op::Position { s, page } => {
                let Some((course, _, page)) = Self::pick(&self.pages, page) else {
                    return;
                };
                let req = PositionSet {
                    session: self.sessions[usize::from(s)],
                    course,
                    page,
                    y: 120.5,
                };
                let r = self.w.core.run(&req, None);
                self.note(&r);
            }
            Op::Wait(hours) => self.w.env.advance(u64::from(hours) * 3_600_000),
            Op::Restart => {
                if self.real_restarts {
                    self.w.restart();
                    for (_, _, page) in &self.pages {
                        self.watch(*page);
                    }
                } else {
                    for s in &self.sessions {
                        self.w
                            .core
                            .run(&SessionClose { session: *s }, None)
                            .unwrap();
                    }
                }
                self.sessions = vec![self.w.session(), self.w.session()];
            }
            Op::FailNext(full) => {
                let error = if full {
                    BackingError::Full("disk".into())
                } else {
                    BackingError::Other("i/o".into())
                };
                self.w.backing.fail_apply(1, error);
            }
        }
        self.absorb_events();
    }

    /// Applies the ink events since the last call to the picture a watching window has.
    fn absorb_events(&mut self) {
        for event in std::mem::take(&mut *self.events.lock().unwrap()) {
            if let Event::InkChanged { delta, .. } = event {
                let on = self.seen.entry(delta.page).or_default();
                on.extend(delta.upserted);
                for id in delta.removed {
                    on.remove(&id);
                }
            }
        }
    }

    /// I4, I5 and I12 at this moment: every page holds exactly the strokes the answers and the
    /// events said, each whole, unchanged and listed once, and its summary matches.
    fn check_ink(&self) -> Result<(), TestCaseError> {
        let mut summaries: HashMap<DocId, PageSummary> = HashMap::new();
        for (course, section) in &self.sections {
            if let Ok(list) = self.w.core.run(
                &PageList {
                    course: *course,
                    section: *section,
                },
                None,
            ) {
                summaries.extend(list.pages.into_iter().map(|p| (p.id, p)));
            }
        }
        // Where each stroke is: a stroke is on one page at most, whatever was moved, undone or
        // purged.
        let mut home: HashMap<StrokeId, DocId> = HashMap::new();
        for (_, _, page) in &self.pages {
            let expected = &self.model[page];
            let batch = match self.w.core.ink(&InkPage { page: *page }) {
                Ok(batch) => batch,
                Err(e) => {
                    prop_assert_eq!(e.code, ErrorCode::NotFound);
                    // Gone for good, or its creation was undone while it was empty.
                    prop_assert!(
                        self.purged.contains(page) || expected.is_empty(),
                        "page {} is gone with {} strokes",
                        page,
                        expected.len()
                    );
                    continue;
                }
            };
            prop_assert!(
                !self.purged.contains(page),
                "page {} came back after a purge",
                page
            );
            let ids: BTreeSet<StrokeId> = batch.records.iter().map(|r| r.id).collect();
            prop_assert_eq!(
                ids.len(),
                batch.records.len(),
                "an id twice on page {}",
                page
            );
            for id in &ids {
                let other = home.insert(*id, *page);
                prop_assert!(
                    other.is_none(),
                    "stroke {} is on page {} and on page {}",
                    id,
                    page,
                    other.unwrap_or(*page)
                );
            }
            prop_assert_eq!(&ids, expected, "answers and ink differ on page {}", page);
            prop_assert_eq!(
                &ids,
                &self.seen[page],
                "events and ink differ on page {}",
                page
            );
            let mut bottom = 0f32;
            for r in &batch.records {
                prop_assert!(r.author.is_some(), "stroke {} has no author", r.id);
                prop_assert_eq!(
                    Some(&r.stroke),
                    self.bytes.get(&r.id),
                    "bytes of {} changed",
                    r.id
                );
                let stroke = paigares_ink::decode(&r.stroke);
                prop_assert!(stroke.is_ok(), "stroke {} does not decode", r.id);
                let m = r.xf.unwrap_or(Matrix::IDENTITY).0;
                let (xs, ys): (Vec<f32>, Vec<f32>) = stroke
                    .unwrap()
                    .points
                    .iter()
                    .map(|p| (p.x as f32 * 0.05, p.y as f32 * 0.05))
                    .unzip();
                let (x0, x1) = (
                    xs.iter().copied().fold(f32::MAX, f32::min),
                    xs.iter().copied().fold(f32::MIN, f32::max),
                );
                let (y0, y1) = (
                    ys.iter().copied().fold(f32::MAX, f32::min),
                    ys.iter().copied().fold(f32::MIN, f32::max),
                );
                for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                    bottom = bottom.max(m[1] * x + m[3] * y + m[5]);
                }
            }
            if let Some(summary) = summaries.get(page) {
                prop_assert_eq!(summary.strokes as usize, batch.records.len());
                prop_assert_eq!(summary.rev, batch.rev);
                prop_assert!(
                    (summary.ink_bottom - bottom).abs() <= 0.01 * bottom.abs().max(1.0),
                    "ink_bottom {} but the ink ends at {}",
                    summary.ink_bottom,
                    bottom
                );
            }
        }
        Ok(())
    }

    /// Everything a UI could ask for, as text.
    fn picture(&self) -> String {
        let core = &self.w.core;
        let mut out = vec![
            short(&core.run(&TrashList {}, None)),
            short(&core.run(&LibraryList {}, None)),
            short(&core.run(&PrefsGet {}, None)),
            short(&core.run(&PositionLast {}, None)),
        ];
        for course in &self.courses {
            out.push(short(&core.run(&CourseGet { course: *course }, None)));
        }
        for (course, section) in &self.sections {
            out.push(short(&core.run(
                &PageList {
                    course: *course,
                    section: *section,
                },
                None,
            )));
        }
        for (_, _, page) in &self.pages {
            out.push(short(&core.ink(&InkPage { page: *page })));
        }
        out.join("\n")
    }

    /// Brings everything back from the trash, so what was hidden there shows in the picture.
    fn restore_all(&mut self) {
        let session = self.sessions[0];
        for _ in 0..64 {
            let Some(item) = self.w.trash().items.into_iter().next() else {
                break;
            };
            self.w
                .core
                .run(
                    &TrashRestore {
                        session,
                        target: item.target,
                    },
                    None,
                )
                .unwrap();
        }
    }
}

fn small() -> Options {
    Options {
        snapshot_updates: 4,
        snapshot_bytes: 2048,
        max_loaded_pages: 2,
    }
}

#[test]
fn restarts_change_nothing() {
    runner()
        .run(&ops(Flavour::Restarts), |sequence| {
            // One world restarts for real, with early snapshots and few pages in memory; the
            // other only reopens its sessions and keeps the plan's settings.
            let mut restarting = Driver::new(small(), true);
            let mut steady = Driver::new(Options::default(), false);
            for op in &sequence {
                restarting.run(op);
                steady.run(op);
            }
            prop_assert_eq!(&restarting.trace, &steady.trace);
            prop_assert_eq!(restarting.picture(), steady.picture());
            // One more restart at the end, then compare again with the trash brought back.
            restarting.run(&Op::Restart);
            steady.run(&Op::Restart);
            restarting.restore_all();
            steady.restore_all();
            prop_assert_eq!(restarting.picture(), steady.picture());
            Ok(())
        })
        .unwrap();
}

#[test]
fn i4_i5_no_ink_is_lost_and_no_id_is_used_twice() {
    runner()
        .run(&ops(Flavour::Restarts), |sequence| {
            let mut d = Driver::new(small(), true);
            for op in &sequence {
                d.run(op);
                d.check_ink()?;
            }
            Ok(())
        })
        .unwrap();
}

#[test]
fn i12_no_half_stroke_after_failed_saves_and_restarts() {
    runner()
        .run(&ops(Flavour::Crashes), |sequence| {
            let mut d = Driver::new(small(), true);
            for op in &sequence {
                d.run(op);
                // A failed save must leave no trace: the pictures from answers and events
                // still match the ink, before and after the next restart. The search index
                // follows the documents, failed saves and all.
                d.check_ink()?;
                prop_assert_eq!(d.w.core.check_search_index(), Ok(()));
            }
            // Drop an armed failure, then "crash": start again and look at what is on disk.
            d.w.backing
                .fail_apply(u64::MAX / 2, BackingError::Other("unused".into()));
            d.run(&Op::Restart);
            d.check_ink()?;
            prop_assert_eq!(d.w.core.check_search_index(), Ok(()));
            Ok(())
        })
        .unwrap();
}

/// What one window's change can be about, for I10.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Facet {
    CourseExists(DocId),
    CourseTrashed(DocId),
    Title(DocId),
    Paper(DocId),
    SectionExists(DocId, SectionId),
    SectionTrashed(DocId, SectionId),
    PageExists(DocId),
    PageTrashed(DocId),
    Stroke(DocId, StrokeId),
    Xf(DocId, StrokeId),
    Style(DocId, StrokeId),
}

impl Facet {
    /// Facets that are only visible while something else is; their appearing or vanishing
    /// with it is not a change of their own.
    fn dependent(&self) -> bool {
        !matches!(
            self,
            Facet::CourseExists(_)
                | Facet::SectionExists(..)
                | Facet::PageExists(_)
                | Facet::Stroke(..)
        )
    }
}

impl Driver {
    /// Every facet a UI can see right now, with its value as text.
    fn facets(&self) -> BTreeMap<Facet, String> {
        let core = &self.w.core;
        let mut out = BTreeMap::new();
        let trash = self.w.trash().items;
        let trashed = |t: TrashRef| trash.iter().any(|i| i.target == t);
        let library = self.w.library().courses;
        for course in &self.courses {
            let live = library.iter().find(|c| c.id == *course);
            let in_trash = trashed(TrashRef::Course { course: *course });
            if live.is_none() && !in_trash {
                continue;
            }
            out.insert(Facet::CourseExists(*course), String::new());
            out.insert(Facet::CourseTrashed(*course), in_trash.to_string());
            if let Some(c) = live {
                out.insert(Facet::Title(*course), c.title.clone());
                out.insert(Facet::Paper(*course), format!("{:?}", c.paper));
            }
            // Sections show only while their course is not in the trash.
            let Ok(got) = core.run(&CourseGet { course: *course }, None) else {
                continue;
            };
            for (_, section) in self.sections.iter().filter(|(c, _)| c == course) {
                let live = got.sections.iter().any(|s| s.id == *section);
                let in_trash = trashed(TrashRef::Section {
                    course: *course,
                    section: *section,
                });
                if live || in_trash {
                    out.insert(Facet::SectionExists(*course, *section), String::new());
                    out.insert(
                        Facet::SectionTrashed(*course, *section),
                        in_trash.to_string(),
                    );
                }
            }
        }
        for (_, _, page) in &self.pages {
            let Ok(batch) = core.ink(&InkPage { page: *page }) else {
                continue;
            };
            out.insert(Facet::PageExists(*page), String::new());
            let in_trash = trashed(TrashRef::Page { page: *page });
            out.insert(Facet::PageTrashed(*page), in_trash.to_string());
            for r in batch.records {
                out.insert(Facet::Stroke(*page, r.id), format!("{:?}", r.stroke.len()));
                out.insert(Facet::Xf(*page, r.id), format!("{:?}", r.xf));
                out.insert(Facet::Style(*page, r.id), format!("{:?}", r.style));
            }
        }
        out
    }
}

/// Runs a sequence with two windows and fails when an undo or redo changes a facet another
/// window wrote last (invariant I10).
fn undo_stays_in_its_window(sequence: &[Op]) -> Result<(), TestCaseError> {
    let mut d = Driver::new(Options::default(), true);
    // Which window last changed each facet.
    let mut writer: HashMap<Facet, u8> = HashMap::new();
    // Every value each window has given each facet.
    let mut gave: HashSet<(Facet, u8, String)> = HashSet::new();
    let mut before = d.facets();
    for op in sequence {
        d.run(op);
        let after = d.facets();
        let window = match *op {
            Op::Course(s) | Op::Section(s, _) | Op::Retry(s) | Op::Undo(s) | Op::Redo(s) => s,
            Op::Add { s, .. }
            | Op::AddPage { s, .. }
            | Op::Collide { s, .. }
            | Op::Erase { s, .. }
            | Op::Transform { s, .. }
            | Op::Restyle { s, .. }
            | Op::Move { s, .. }
            | Op::Rename { s, .. }
            | Op::Paper { s, .. }
            | Op::TrashCourse { s, .. }
            | Op::TrashSection { s, .. }
            | Op::TrashPage { s, .. }
            | Op::Restore { s, .. }
            | Op::Purge { s, .. }
            | Op::Position { s, .. } => s,
            Op::Prefs(_) | Op::Wait(_) | Op::Restart | Op::FailNext(_) => {
                prop_assert_eq!(&before, &after, "{:?} changed what the windows see", op);
                continue;
            }
        };
        let undoing = matches!(op, Op::Undo(_) | Op::Redo(_));
        let keys: BTreeSet<&Facet> = before.keys().chain(after.keys()).collect();
        for facet in keys {
            let (old, new) = (before.get(facet), after.get(facet));
            // A stroke a window brings back with an undo of its own comes back written by that
            // window, with its place and its style. Where that is a value the window itself had
            // given the stroke, the value is its own again, and it may take it back: another
            // window had changed it in between and taken that change back.
            if undoing
                && matches!(facet, Facet::Xf(..) | Facet::Style(..))
                && old.is_none()
                && new.is_some_and(|v| gave.contains(&(facet.clone(), window, v.clone())))
            {
                writer.insert(facet.clone(), window);
            }
            if old == new || (facet.dependent() && (old.is_none() || new.is_none())) {
                continue;
            }
            // A course in the trash hides its sections: no telling what happened there.
            if let Facet::SectionExists(course, _) | Facet::SectionTrashed(course, _) = facet {
                let hidden = |m: &BTreeMap<Facet, String>| {
                    m.get(&Facet::CourseTrashed(*course))
                        .is_some_and(|t| t == "true")
                };
                if hidden(&before) || hidden(&after) {
                    continue;
                }
            }
            if undoing {
                prop_assert_eq!(
                    writer.get(facet),
                    Some(&window),
                    "{:?} by window {} changed {:?} from {:?} to {:?}",
                    op,
                    window,
                    facet,
                    old,
                    new
                );
            }
            writer.insert(facet.clone(), window);
            if let Some(v) = new {
                gave.insert((facet.clone(), window, v.clone()));
            }
        }
        before = after;
    }
    Ok(())
}

#[test]
fn i10_undo_never_touches_another_windows_change() {
    runner()
        .run(&ops(Flavour::Undo), |sequence| {
            undo_stays_in_its_window(&sequence)
        })
        .unwrap();
}

/// Found by the property on the CI's Windows machine (24 December 2026). The second window moves
/// a stroke, the first moves it on and takes that back, so the stroke lies where the second
/// window put it. The second window erases it, takes that back and takes back its own move. That
/// is what its person asked for; the property took the first window for the last writer.
#[test]
fn i10_a_window_takes_back_its_move_after_it_brought_the_stroke_back() {
    let sequence = [
        Op::Course(0),
        Op::Add {
            s: 0,
            page: 0,
            n: 3,
            xf: false,
        },
        Op::Transform {
            s: 1,
            page: 0,
            pick: 45,
            m: 0,
        },
        Op::Transform {
            s: 0,
            page: 0,
            pick: 0,
            m: 0,
        },
        Op::Undo(0),
        Op::Erase {
            s: 1,
            page: 0,
            pick: 0,
            pieces: false,
        },
        Op::Undo(1),
        Op::Retry(0),
        Op::Undo(1),
    ];
    undo_stays_in_its_window(&sequence).unwrap();
}

/// Found on CI: window 1 erases a stroke window 0 had moved, window 0 sends its add again (a
/// retry) and the stroke is back without the move. Window 1's undo then must not put the old
/// transform onto window 0's stroke.
#[test]
fn i10_undoing_an_erase_leaves_a_stroke_another_window_wrote_again_alone() {
    let sequence = [
        Op::Course(0),
        Op::Course(0),
        Op::Add {
            s: 0,
            page: 2,
            n: 1,
            xf: false,
        },
        Op::Transform {
            s: 0,
            page: 152,
            pick: 0,
            m: 0,
        },
        Op::Course(0),
        Op::Course(0),
        Op::Retry(0),
        Op::Transform {
            s: 0,
            page: 0,
            pick: 0,
            m: 0,
        },
        Op::Erase {
            s: 1,
            page: 84,
            pick: 0,
            pieces: false,
        },
        Op::Retry(0),
        Op::Undo(1),
    ];
    undo_stays_in_its_window(&sequence).unwrap();
}
