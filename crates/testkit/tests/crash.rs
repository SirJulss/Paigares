//! The kill harness: `kill -9` at random moments while a child process writes through the core.
//!
//! Plan, budget row 9 and the Test 1 gate: 100 kills lose at most the last stroke and corrupt
//! nothing. The contract is stricter (`docs/api/test1.md`, "Durability"): a call that resolved
//! survives; only the call in flight at the kill may be lost, and then completely.
//!
//! This binary is both sides. As the parent it starts itself as a child on one data directory,
//! kills it after a random time, opens the directory and checks it, 100 times over, each child
//! continuing where the last one died. The child writes, erases, cuts, moves, undoes and trashes
//! in a loop and reports on stdout: `B <n> <effect>` before a call, `E <n>` when it resolved.
//! An effect lists strokes that appear (`+page:id`) and go (`-page:id`).
//!
//! After every kill the parent checks:
//! - SQLite's `integrity_check` passes and the core opens (every document it loads is checked
//!   by the validators of `paigares-doc`);
//! - every page lists exactly the strokes of all resolved calls, with or without the effect of
//!   the call in flight, never a part of it (a move is on one page or the other; a cut stroke
//!   is whole or in its pieces);
//! - every stroke decodes and has its author; every page summary matches its ink.
//!
//! `PAIGARES_KILL_RUNS` sets the number of kills (default 100).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use paigares_core::{Backing, Core, DATABASE_FILE, Env, Options, SqliteBacking, SystemEnv};
use paigares_doc::loro::LoroDoc;
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, ErrorCode, Id, IdGenerator, SectionId, StrokeId};
use paigares_sync::link::decode_vv;
use paigares_testkit::{Rng, synth};

const CHILD_DIR: &str = "PAIGARES_CRASH_CHILD";
const CHILD_SEED: &str = "PAIGARES_CRASH_SEED";

/// Early snapshots and few pages in memory, so kills also land in compaction and reloads.
const OPTIONS: Options = Options {
    snapshot_updates: 24,
    snapshot_bytes: 48 * 1024,
    max_loaded_pages: 3,
};

type Ink = BTreeMap<DocId, BTreeSet<StrokeId>>;

/// Strokes that appear and strokes that go.
#[derive(Clone, Debug, Default, PartialEq)]
struct Effect {
    add: Vec<(DocId, StrokeId)>,
    del: Vec<(DocId, StrokeId)>,
}

impl Effect {
    fn inverse(&self) -> Effect {
        Effect {
            add: self.del.clone(),
            del: self.add.clone(),
        }
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for (sign, list) in [('-', &self.del), ('+', &self.add)] {
            for (page, id) in list {
                out.push_str(&format!(" {sign}{page}:{id}"));
            }
        }
        out
    }

    fn parse(tokens: &str) -> Option<Effect> {
        let mut effect = Effect::default();
        for token in tokens.split_whitespace() {
            let (page, id) = token[1..].split_once(':')?;
            let entry = (DocId(Id::parse(page).ok()?), StrokeId(Id::parse(id).ok()?));
            match token.as_bytes()[0] {
                b'+' => effect.add.push(entry),
                b'-' => effect.del.push(entry),
                _ => return None,
            }
        }
        Some(effect)
    }

    fn apply(&self, ink: &mut Ink) {
        for (page, id) in &self.del {
            ink.entry(*page).or_default().remove(id);
        }
        for (page, id) in &self.add {
            ink.entry(*page).or_default().insert(*id);
        }
    }
}

fn open(dir: &Path) -> Core {
    let backing = SqliteBacking::open(&dir.join(DATABASE_FILE)).expect("the database opens");
    Core::with(
        CoreRole::Device,
        Box::new(backing),
        Arc::new(SystemEnv),
        OPTIONS,
    )
    .expect("the core opens")
}

// -------------------------------------------------------------------------------------------------
// The child
// -------------------------------------------------------------------------------------------------

struct Child {
    core: Core,
    session: paigares_model::SessionId,
    rng: Rng,
    ids: IdGenerator,
    course: DocId,
    sections: Vec<SectionId>,
    /// Pages that are not in the trash, with their section.
    pages: Vec<(SectionId, DocId)>,
    trashed: Vec<DocId>,
    undo: Vec<Effect>,
    redo: Vec<Effect>,
    seq: u64,
}

impl Child {
    fn id(&mut self) -> Id {
        let env = SystemEnv;
        self.ids.next(env.now_ms(), self.rng.id_bytes())
    }

    fn stroke(&mut self) -> InkRecord {
        let id = StrokeId(self.id());
        let (x, y) = (self.rng.range(60.0, 700.0), self.rng.range(80.0, 1300.0));
        let len = self.rng.range(4.0, 30.0);
        let s = synth::stroke(&mut self.rng, x, y, len, SystemEnv.now_ms());
        InkRecord::new(id, paigares_ink::encode(&s).expect("a valid stroke"))
    }

    fn pick(&mut self, n: usize) -> usize {
        (self.rng.next_u64() % n as u64) as usize
    }

    fn ids_on(&self, page: DocId) -> Vec<StrokeId> {
        self.core
            .ink(&InkPage { page })
            .map(|b| b.records.iter().map(|r| r.id).collect())
            .unwrap_or_default()
    }

    /// Reports a call, makes it, and reports that it resolved. `Ok(true)`: it changed the
    /// journal; a failed call changed nothing.
    fn call<T>(
        &mut self,
        effect: &Effect,
        run: impl FnOnce(&Core) -> Result<T, paigares_model::ApiError>,
    ) -> Option<T> {
        self.seq += 1;
        println!("B {}{}", self.seq, effect.text());
        match run(&self.core) {
            Ok(answer) => {
                println!("E {}", self.seq);
                Some(answer)
            }
            Err(e) => {
                // The core refused: nothing changed.
                println!("F {} {}", self.seq, e.msg_key);
                assert_ne!(e.code, ErrorCode::Internal, "{e:?}");
                None
            }
        }
    }

    /// A journalled call: on success its effect joins the child's own undo list.
    fn step<T>(
        &mut self,
        effect: Effect,
        run: impl FnOnce(&Core) -> Result<T, paigares_model::ApiError>,
    ) -> bool {
        let done = self.call(&effect, run).is_some();
        if done {
            self.undo.push(effect);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        done
    }

    fn add(&mut self, page: DocId, new_page: Option<NewPage>, n: usize) -> bool {
        let records: Vec<InkRecord> = (0..n).map(|_| self.stroke()).collect();
        let effect = Effect {
            add: records.iter().map(|r| (page, r.id)).collect(),
            del: Vec::new(),
        };
        let batch = InkBatch {
            page,
            rev: 0,
            records,
        };
        let session = self.session;
        self.step(effect, |core| {
            core.run(
                &InkAdd {
                    session,
                    page,
                    new_page,
                },
                Some(&batch),
            )
        })
    }

    fn one(&mut self) {
        let session = self.session;
        let dice = self.pick(100);
        if self.pages.is_empty() || dice < 6 {
            // A new page, born with its first stroke.
            let count = self.sections.len();
            let at = self.pick(count);
            let section = self.sections[at];
            let page = DocId(self.id());
            let new_page = Some(NewPage {
                course: self.course,
                section,
            });
            if self.add(page, new_page, 1) {
                self.pages.push((section, page));
            }
            return;
        }
        let count = self.pages.len();
        let at = self.pick(count);
        let (_, page) = self.pages[at];
        match dice {
            6..=59 => {
                let n = 1 + self.pick(2);
                self.add(page, None, n);
            }
            60..=67 => {
                // Whole strokes.
                let on = self.ids_on(page);
                if on.is_empty() {
                    return;
                }
                let first = self.pick(on.len());
                let remove: Vec<StrokeId> = on.iter().skip(first).take(2).copied().collect();
                let effect = Effect {
                    add: Vec::new(),
                    del: remove.iter().map(|id| (page, *id)).collect(),
                };
                let batch = InkBatch {
                    page,
                    rev: 0,
                    records: Vec::new(),
                };
                self.step(effect, |core| {
                    let req = InkErase {
                        session,
                        page,
                        remove,
                        parents: Vec::new(),
                    };
                    core.run(&req, Some(&batch))
                });
            }
            68..=73 => {
                // A precise erase: one stroke becomes two pieces.
                let on = self.ids_on(page);
                if on.is_empty() {
                    return;
                }
                let which = self.pick(on.len());
                let parent = on[which];
                let pieces = vec![self.stroke(), self.stroke()];
                let effect = Effect {
                    add: pieces.iter().map(|r| (page, r.id)).collect(),
                    del: vec![(page, parent)],
                };
                let batch = InkBatch {
                    page,
                    rev: 0,
                    records: pieces,
                };
                self.step(effect, |core| {
                    let req = InkErase {
                        session,
                        page,
                        remove: vec![parent],
                        parents: vec![parent, parent],
                    };
                    core.run(&req, Some(&batch))
                });
            }
            74..=80 => {
                // To another page: one step over two documents.
                let other = self.pick(count);
                let (_, to) = self.pages[other];
                let on = self.ids_on(page);
                if to == page || on.is_empty() {
                    return;
                }
                let first = self.pick(on.len());
                let ids: Vec<StrokeId> = on.iter().skip(first).take(3).copied().collect();
                let effect = Effect {
                    add: ids.iter().map(|id| (to, *id)).collect(),
                    del: ids.iter().map(|id| (page, *id)).collect(),
                };
                self.step(effect, |core| {
                    let req = InkMoveToPage {
                        session,
                        from: page,
                        to,
                        ids,
                        matrix: Matrix([1.0, 0.0, 0.0, 1.0, 12.0, 7.0]),
                    };
                    core.run::<InkMoveToPage>(&req, None)
                });
            }
            81..=84 => {
                let on = self.ids_on(page);
                if on.is_empty() {
                    return;
                }
                let which = self.pick(on.len());
                let ids = vec![on[which]];
                self.step(Effect::default(), |core| {
                    let req = InkTransform {
                        session,
                        page,
                        ids,
                        matrix: Matrix([1.0, 0.0, 0.0, 1.0, 3.0, -2.0]),
                    };
                    core.run::<InkTransform>(&req, None)
                });
            }
            85..=92 => {
                let Some(effect) = self.undo.last().map(Effect::inverse) else {
                    return;
                };
                if let Some(result) = self.call(&effect, |core| core.run(&Undo { session }, None)) {
                    self.undo.pop();
                    self.redo.push(effect.clone());
                    self.confirm(&effect, &result);
                }
            }
            93..=95 => {
                let Some(effect) = self.redo.last().map(Effect::inverse) else {
                    return;
                };
                if let Some(result) = self.call(&effect, |core| core.run(&Redo { session }, None)) {
                    self.redo.pop();
                    self.undo.push(effect.clone());
                    self.confirm(&effect, &result);
                }
            }
            96 if self.pick(3) == 0 => {
                // A new name and PDF text: the search index changes with the documents.
                // The name comes from an id: step numbers start again with every child, and a rename to
                // the name the course already has is no step an undo could take back.
                let course = self.course;
                let title = format!("Kurs {}", DocId(self.id()));
                self.step(Effect::default(), |core| {
                    core.run(
                        &CourseRename {
                            session,
                            course,
                            title,
                        },
                        None,
                    )
                });
                // The PDF the imported slides show (none in a fresh directory: then no page
                // shows it, and the text waits for nothing).
                let pdf = paigares_model::Hash::of(&paigares_import_v03::synth::tiny_pdf(&[
                    (595, 842),
                    (842, 595),
                ]));
                let pages = vec![
                    vec![paigares_model::search::PdfLine {
                        text: format!("Folie {} Pumpinglemma", self.seq),
                        rect: [0, 0, 100, 10],
                    }];
                    2
                ];
                self.call(&Effect::default(), |core| {
                    core.run(
                        &paigares_model::search::SearchSetPdfText {
                            session,
                            pdf,
                            pages,
                        },
                        None,
                    )
                });
                // Background indexing, as at a quiet moment: a kill may land inside it.
                self.core.index_step(2);
            }
            96 if self.pick(4) == 0 && self.sections.len() > 1 => {
                // A lecture to the trash: its pages leave the search, their ink stays.
                let course = self.course;
                let at = self.pick(self.sections.len());
                let section = self.sections[at];
                if self.step(Effect::default(), |core| {
                    core.run(
                        &SectionTrash {
                            session,
                            course,
                            section,
                        },
                        None,
                    )
                }) {
                    self.sections.retain(|s| *s != section);
                    self.pages.retain(|(s, _)| *s != section);
                }
            }
            96 => {
                let section = SectionId(self.id());
                let course = self.course;
                let created = self.step(Effect::default(), |core| {
                    core.run(
                        &SectionCreate {
                            session,
                            id: section,
                            course,
                        },
                        None,
                    )
                });
                if created {
                    self.sections.push(section);
                    self.pages.push((section, first_page_id(section)));
                }
            }
            97..=98 => {
                // To the trash; the ink stays readable.
                if self.pages.len() < 3 {
                    return;
                }
                if self.step(Effect::default(), |core| {
                    core.run::<PageTrash>(&PageTrash { session, page }, None)
                }) {
                    self.pages.remove(at);
                    self.trashed.push(page);
                }
            }
            _ => {
                let Some(page) = self.trashed.pop() else {
                    return;
                };
                let target = TrashRef::Page { page };
                self.step(Effect::default(), |core| {
                    core.run(&TrashRestore { session, target }, None)
                });
            }
        }
    }

    /// The child is the only writer, so an undo does exactly the opposite of its step. If the
    /// core says otherwise, the parent must hear about it.
    fn confirm(&self, expected: &Effect, result: &UndoResult) {
        let mut actual = Effect::default();
        for delta in &result.ink {
            actual
                .add
                .extend(delta.upserted.iter().map(|id| (delta.page, *id)));
            actual
                .del
                .extend(delta.removed.iter().map(|id| (delta.page, *id)));
        }
        let set = |list: &[(DocId, StrokeId)]| list.iter().copied().collect::<BTreeSet<_>>();
        // Strokes whose transform changed are answered as "upserted" too, so the answer may
        // name more strokes than appeared; it must never name fewer, or other ones that went.
        let ok = result.applied
            && set(&actual.del) == set(&expected.del)
            && set(&expected.add).is_subset(&set(&actual.add));
        if !ok {
            println!(
                "X {} undo answered{} instead of{}",
                self.seq,
                actual.text(),
                expected.text()
            );
        }
    }
}

fn child(dir: &Path, seed: u64) {
    let core = open(dir);
    let session = core.run(&SessionOpen {}, None).expect("a session").session;
    let mut me = Child {
        core,
        session,
        rng: Rng::new(seed ^ SystemEnv.now_ms()),
        ids: IdGenerator::new(),
        course: DocId::default(),
        sections: Vec::new(),
        pages: Vec::new(),
        trashed: Vec::new(),
        undo: Vec::new(),
        redo: Vec::new(),
        seq: 0,
    };
    let library = me.core.run(&LibraryList {}, None).expect("the library");
    me.course = match library.courses.first() {
        Some(course) => course.id,
        None => {
            let req = CourseCreate {
                session,
                id: DocId(me.id()),
                section: SectionId(me.id()),
                title: "Absturztest".into(),
            };
            me.core.run(&req, None).expect("a course").course
        }
    };
    let course = me
        .core
        .run(&CourseGet { course: me.course }, None)
        .expect("the course");
    for section in course.sections {
        me.sections.push(section.id);
        let list = me
            .core
            .run(
                &PageList {
                    course: me.course,
                    section: section.id,
                },
                None,
            )
            .expect("the pages");
        me.pages
            .extend(list.pages.iter().map(|p| (section.id, p.id)));
    }
    for item in me.core.run(&TrashList {}, None).expect("the trash").items {
        if let TrashRef::Page { page } = item.target {
            me.trashed.push(page);
        }
    }
    println!("READY");
    loop {
        me.one();
    }
}

// -------------------------------------------------------------------------------------------------
// The parent
// -------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Totals {
    resolved: u64,
    in_flight_kept: u32,
    in_flight_lost: u32,
    killed_while_starting: u32,
    strokes: usize,
    pages: usize,
}

/// What the child reported before it died: the effects of resolved calls, and the effect of
/// the call in flight, if any.
fn read_report(lines: &[String]) -> (Vec<Effect>, Option<Effect>, bool) {
    let mut resolved = Vec::new();
    let mut open: Option<(u64, Effect)> = None;
    let mut ready = false;
    for line in lines {
        let mut parts = line.splitn(3, ' ');
        let (kind, seq, rest) = (
            parts.next().unwrap_or(""),
            parts.next().and_then(|s| s.parse::<u64>().ok()),
            parts.next().unwrap_or(""),
        );
        match (kind, seq) {
            ("READY", _) => ready = true,
            ("B", Some(n)) => {
                assert!(
                    open.is_none(),
                    "a call began while another was open: {line}"
                );
                match Effect::parse(rest) {
                    Some(effect) => open = Some((n, effect)),
                    // Only the very last line can be cut off by the kill.
                    None => assert!(
                        std::ptr::eq(line, &lines[lines.len() - 1]),
                        "bad line {line}"
                    ),
                }
            }
            ("E", Some(n)) => {
                let (began, effect) = open.take().unwrap_or_else(|| panic!("no call for {line}"));
                assert_eq!(began, n);
                resolved.push(effect);
            }
            ("F", Some(n)) => {
                let (began, _) = open.take().unwrap_or_else(|| panic!("no call for {line}"));
                assert_eq!(began, n);
            }
            ("X", _) => panic!("the child saw the core disagree with itself: {line}"),
            // The last line may be cut off by the kill.
            _ => {}
        }
    }
    (resolved, open.map(|(_, e)| e), ready)
}

/// Opens the directory after a kill and reads all ink, checking everything on the way.
fn inspect(dir: &Path, known: &Ink, totals: &mut Totals) -> Ink {
    {
        let mut backing =
            SqliteBacking::open(&dir.join(DATABASE_FILE)).expect("the database opens");
        assert!(
            backing.db().integrity_ok().expect("integrity_check runs"),
            "SQLite is damaged"
        );
        // A version the database noted for a document is the version of what it stores of it,
        // wherever the kill fell: the sync connection names it without loading the document
        // (issue 55), and one that is ahead of the stored ink would keep that ink from ever
        // being asked for.
        let noted = backing.versions().expect("the noted versions");
        for (doc, vv) in &noted {
            let stored = backing
                .load(*doc)
                .expect("the document loads")
                .expect("a noted version belongs to a document");
            let d = LoroDoc::new();
            for bytes in stored.snapshot.iter().chain(&stored.updates) {
                d.import(bytes).expect("stored updates import");
            }
            assert_eq!(
                decode_vv(vv),
                Some(d.oplog_vv()),
                "the version noted for {doc} is not that of what is stored"
            );
        }
        assert!(
            known.is_empty() || !noted.is_empty(),
            "pages were written, and no version is noted"
        );
        assert!(
            backing
                .db()
                .search_integrity_ok()
                .expect("the search check runs"),
            "the full-text index or its words disagree with the entries"
        );
    }
    let core = open(dir);
    // The search index on disk is exactly what the documents say.
    core.check_search_index().expect("the search index");
    let mut pages: BTreeSet<DocId> = known.keys().copied().collect();
    let mut summaries: BTreeMap<DocId, PageSummary> = BTreeMap::new();
    for course in core
        .run(&LibraryList {}, None)
        .expect("the library")
        .courses
    {
        let got = core
            .run(&CourseGet { course: course.id }, None)
            .expect("the course");
        for section in got.sections {
            let list = core
                .run(
                    &PageList {
                        course: course.id,
                        section: section.id,
                    },
                    None,
                )
                .expect("the pages");
            for p in list.pages {
                pages.insert(p.id);
                summaries.insert(p.id, p);
            }
        }
    }
    for item in core.run(&TrashList {}, None).expect("the trash").items {
        if let TrashRef::Page { page } = item.target {
            pages.insert(page);
        }
    }
    let mut ink = Ink::new();
    totals.strokes = 0;
    totals.pages = 0;
    for page in pages {
        // Loading a page runs the validators on its document.
        let batch = match core.ink(&InkPage { page }) {
            Ok(batch) => batch,
            Err(e) if e.code == ErrorCode::NotFound => continue,
            Err(e) => panic!("page {page} does not load: {e:?}"),
        };
        for r in &batch.records {
            assert!(
                paigares_ink::decode(&r.stroke).is_ok(),
                "half a stroke: {} on {page}",
                r.id
            );
            assert!(
                r.author.is_some(),
                "stroke {} on {page} has no author",
                r.id
            );
        }
        if let Some(s) = summaries.get(&page) {
            assert_eq!(s.strokes as usize, batch.records.len(), "summary of {page}");
            assert_eq!(s.rev, batch.rev, "rev of {page}");
        }
        totals.pages += 1;
        totals.strokes += batch.records.len();
        let ids: BTreeSet<StrokeId> = batch.records.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), batch.records.len(), "an id twice on {page}");
        if !ids.is_empty() {
            ink.insert(page, ids);
        }
    }
    ink
}

fn without_empty(mut ink: Ink) -> Ink {
    ink.retain(|_, ids| !ids.is_empty());
    ink
}

/// Starts a child on `dir`, kills it, and checks the directory against what the child reported
/// on top of `expected`, which then becomes what was found. With `wait`, the kill comes `delay`
/// after the child is ready and writing; without, `delay` after it was started.
fn kill_once(
    dir: &Path,
    seed: u32,
    wait: bool,
    delay: Duration,
    expected: &mut Ink,
    totals: &mut Totals,
) {
    let exe = std::env::current_exe().expect("this binary");
    let mut child = Command::new(&exe)
        .env(CHILD_DIR, dir)
        .env(CHILD_SEED, seed.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("the child starts");
    let stdout = child.stdout.take().expect("the child's stdout");
    let (tx, rx) = mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut lines: Vec<String> = Vec::new();
    if wait {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(line) => {
                    let ready = line == "READY";
                    lines.push(line);
                    if ready {
                        break;
                    }
                }
                Err(_) => assert!(Instant::now() < deadline, "the child never got ready"),
            }
            if let Ok(Some(status)) = child.try_wait() {
                panic!("the child ended on its own: {status}");
            }
        }
    }
    std::thread::sleep(delay);
    if let Ok(Some(status)) = child.try_wait() {
        panic!("the child ended on its own: {status}");
    }
    child.kill().expect("kill -9");
    child.wait().expect("the child is gone");
    reader.join().expect("the reader ends");
    lines.extend(rx.try_iter());

    let (resolved, in_flight, ready) = read_report(&lines);
    if !ready {
        totals.killed_while_starting += 1;
    }
    totals.resolved += resolved.len() as u64;
    for effect in &resolved {
        effect.apply(expected);
    }
    let found = inspect(dir, expected, totals);
    let before = without_empty(expected.clone());
    let mut after = expected.clone();
    if let Some(effect) = &in_flight {
        effect.apply(&mut after);
    }
    let after = without_empty(after);
    if found == before {
        if in_flight.is_some() && before != after {
            totals.in_flight_lost += 1;
        }
    } else if found == after {
        totals.in_flight_kept += 1;
    } else {
        let missing = |from: &Ink, to: &Ink| -> usize {
            from.iter()
                .map(|(page, ids)| {
                    ids.difference(to.get(page).unwrap_or(&BTreeSet::new()))
                        .count()
                })
                .sum()
        };
        panic!(
            "kill {seed}: the ink is neither the resolved calls nor those plus the call in \
             flight: {} resolved strokes lost, {} strokes nobody wrote; in flight: {in_flight:?}",
            missing(&before, &found),
            missing(&found, &after),
        );
    }
    *expected = found;
}

fn parent() {
    let runs: u32 = std::env::var("PAIGARES_KILL_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let mut rng = Rng::new(0x5eed);
    let mut totals = Totals::default();
    let started = Instant::now();

    // First starts: a kill within the first milliseconds of a new data directory, while the
    // database, the library and the first course come into being.
    let first_starts = (runs / 8).max(4);
    for run in 0..first_starts {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let delay = Duration::from_micros(rng.next_u64() % 25_000);
        let mut expected = Ink::new();
        kill_once(dir.path(), run, false, delay, &mut expected, &mut totals);
        // Whatever state the kill left, the next start must cope with it.
        kill_once(
            dir.path(),
            run,
            true,
            Duration::from_millis(5),
            &mut expected,
            &mut totals,
        );
    }
    let starting = std::mem::take(&mut totals.killed_while_starting);

    // The long run: one data directory, every child continues where the last one died.
    let dir = tempfile::tempdir().expect("a temporary directory");
    // A course from 0.3 with PDF slides comes first, so the child writes on pages that show a
    // PDF and hands over that PDF's text: the kills also hit indexing those pages.
    let mut expected = {
        let v03 = tempfile::tempdir().expect("a temporary directory");
        paigares_import_v03::synth::write(v03.path(), true).expect("a 0.3 library");
        let core = open(dir.path());
        let session = core.run(&SessionOpen {}, None).expect("a session").session;
        let report = core
            .run(
                &paigares_model::import::ImportV03 {
                    session,
                    root: v03.path().to_string_lossy().into_owned(),
                },
                None,
            )
            .expect("the import");
        assert!(report.ok, "{}", report.text());
        drop(core);
        inspect(dir.path(), &Ink::new(), &mut totals)
    };
    let (resolved_before, kept, lost) = (
        totals.resolved,
        totals.in_flight_kept,
        totals.in_flight_lost,
    );
    for run in 0..runs {
        // Every eighth kill comes without waiting: into the start, the recovery included.
        let (wait, delay) = if run % 8 == 7 {
            (false, rng.next_u64() % 30_000)
        } else {
            (true, 500 + rng.next_u64() % 400_000)
        };
        kill_once(
            dir.path(),
            run,
            wait,
            Duration::from_micros(delay),
            &mut expected,
            &mut totals,
        );
    }
    println!(
        "crash harness: {runs} kills while writing in {:.1} s ({} of them during a start), {} \
         resolved calls, 0 resolved strokes lost, 0 damaged documents; call in flight kept {} \
         times, lost whole {} times; {} strokes on {} pages at the end. Before that: {} kills \
         within 25 ms of a first start ({} before the child was ready), each followed by a \
         clean restart.",
        started.elapsed().as_secs_f64(),
        totals.killed_while_starting,
        totals.resolved - resolved_before,
        totals.in_flight_kept - kept,
        totals.in_flight_lost - lost,
        totals.strokes,
        totals.pages,
        first_starts,
        starting,
    );
    assert!(
        totals.resolved - resolved_before > u64::from(runs),
        "the children hardly wrote anything"
    );
}

/// The name the kill run has for test runners.
const TEST_NAME: &str = "kill_minus_nine";

fn main() {
    if let Some(dir) = std::env::var_os(CHILD_DIR) {
        let seed = std::env::var(CHILD_SEED)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        child(Path::new(&dir), seed);
        return;
    }
    // Enough of libtest's command line for `cargo test` filters and for cargo-nextest, which
    // lists the tests of a binary before it runs them one by one.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if has("--list") {
        if !has("--ignored") {
            println!("{TEST_NAME}: test");
        }
        return;
    }
    let filters: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if has("--ignored")
        || !(filters.is_empty() || filters.iter().any(|f| TEST_NAME.contains(f.as_str())))
    {
        return;
    }
    parent();
}
