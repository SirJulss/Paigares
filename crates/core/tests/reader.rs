//! The read loop end to end, with recorded replies instead of a model (`ReplayRecognizer`):
//! ink in, readings written, `typeset.get` shows them; corrections stay; changed strokes cancel
//! and are read again; an older kernel writes nothing; the pen never waits; two devices never
//! read the same region twice (plan "Erkennen und Korrigieren"; `docs/api/test3.md`).
//!
//! The rest times are shortened ([`fast`]) so the tests run in moments; the product's values
//! are checked in `the_rest_times_are_the_plans`.

mod support;
#[path = "../../geom/tests/synth/mod.rs"]
mod synth;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use paigares_core::{ReaderTiming, Recognizer, SchedulerConfig};
use paigares_doc::loro::{ExportMode, LoroDoc};
use paigares_doc::{ensure_peer, page};
use paigares_export::assemble::{exported, flows_on};
use paigares_ink::quant::to_quanta;
use paigares_ink::{Channels, Colour, Point, Stroke, Tool};
use paigares_model::ast::{Block, BlockStatus, Content, Doc, TypesetGet};
use paigares_model::ops::*;
use paigares_model::reading::{
    READING_VERSION, ReadBy, ReaderStatus, ReaderStatusGet, ReadingCorrect, ReadingRetry,
    ReadingV1, RegionHash,
};
use paigares_model::wire::InkRecord;
use paigares_model::{
    BlockType, CancelToken, DocId, Lang, ReadingRoute, RegionKind, SectionId, SessionId, StrokeId,
};
use paigares_recognize::chat::{RawReply, Token};
use paigares_recognize::crop::{CropStroke, crop};
use paigares_recognize::{
    BoxFuture, CropJob, Reading, RecError, RecognizerInfo, ReplayRecognizer, manifest,
};
use paigares_sync::{Imported, Replicas, Source, VersionVector};
use support::World;
use synth::{Fonts, M, Pen, T};

/// Rest times short enough for tests, in the plan's proportions.
fn fast() -> ReaderTiming {
    ReaderTiming {
        geometry_rest: Duration::from_millis(20),
        read_rest: Duration::from_millis(120),
        gap_grace: Duration::from_millis(900),
        scheduler: SchedulerConfig {
            pen_settle: Duration::from_millis(20),
            pen_session_idle: Duration::from_secs(120),
            retry_base: Duration::from_millis(10),
            unavailable_pause: Duration::from_millis(50),
        },
    }
}

fn model() -> String {
    manifest().default_reader().id().to_owned()
}

/// A stroke of the synthetic pen as the app would send it.
fn record(s: &synth::Stroke) -> InkRecord {
    let mut stroke = Stroke::new(Tool::Fountain, Colour::default(), 200);
    stroke.channels = Channels {
        pressure: false,
        tilt: false,
        time: false,
    };
    for p in &s.pts {
        stroke.points.push(Point {
            x: to_quanta(p.x).unwrap(),
            y: to_quanta(p.y).unwrap(),
            ..Point::default()
        });
    }
    InkRecord::new(s.id(), paigares_ink::encode(&stroke).unwrap())
}

fn write(w: &World, s: SessionId, page_id: DocId, strokes: &[synth::Stroke]) {
    w.add(s, page_id, strokes.iter().map(record).collect())
        .unwrap();
}

fn typeset(w: &World, course: DocId, section: SectionId) -> Doc {
    w.core.run(&TypesetGet { course, section }, None).unwrap()
}

/// Waits until `done` holds; fails after 20 s.
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until the read loop has nothing queued, nothing waiting and nothing unhandled.
fn settle(w: &World) {
    let mut quiet = 0;
    wait_for("the reader settles", || {
        quiet = if w.core.reader_load().is_idle() {
            quiet + 1
        } else {
            0
        };
        quiet >= 4
    });
}

fn readings(w: &World, page_id: DocId) -> Vec<(RegionHash, ReadingV1)> {
    let bytes = w
        .core
        .replicas()
        .export(page_id, &VersionVector::default())
        .unwrap();
    let doc = LoroDoc::new();
    doc.import(&bytes).unwrap();
    page::readings(&doc)
}

fn text_of(block: &Block) -> String {
    block.content.source()
}

fn block_with(doc: &Doc, stroke: StrokeId) -> &Block {
    doc.blocks
        .iter()
        .find(|b| b.strokes.binary_search(&stroke).is_ok())
        .unwrap_or_else(|| panic!("no block holds {stroke}"))
}

/// The crop the read loop draws of `block`, to record a reply for it.
fn crop_of(block: &Block, strokes: &[synth::Stroke]) -> CropJob {
    let decoded: Vec<(StrokeId, Stroke)> = strokes
        .iter()
        .filter(|s| block.strokes.binary_search(&s.id()).is_ok())
        .map(|s| {
            let r = record(s);
            (r.id, paigares_ink::decode(&r.stroke).unwrap())
        })
        .collect();
    let members: Vec<CropStroke<'_>> = decoded
        .iter()
        .map(|(id, stroke)| CropStroke {
            id: *id,
            stroke,
            xf: None,
            width: None,
        })
        .collect();
    crop(block.block_type, &members, Lang::De, &model(), 1).expect("a crop")
}

/// A reply the model was not sure of.
fn unsure(text: &str) -> RawReply {
    RawReply {
        text: text.to_owned(),
        tokens: vec![Token {
            bytes: text.as_bytes().to_vec(),
            logprob: 0.5f64.ln(),
            top: Vec::new(),
        }],
        truncated: false,
        model_ms: Some(3),
    }
}

/// A reader that answers lines and formulas from fixed replies.
fn replay() -> ReplayRecognizer {
    ReplayRecognizer::new(&model())
        .with_default(RegionKind::Line, "Ein DFA ist ein Tupel")
        .with_default(RegionKind::Math, "x^2 + 1")
}

/// A world that reads with `recognizer`, with short rest times.
fn reading_world(recognizer: Arc<dyn Recognizer>) -> World {
    let w = World::new();
    w.core.set_reader_timing(fast());
    w.core.set_reader(recognizer, &model(), 1);
    w.core.reader_start();
    w
}

/// A recognizer that holds every crop until the test opens it; a cancelled crop ends at once.
struct Gate {
    inner: ReplayRecognizer,
    open: Mutex<bool>,
    opened: Condvar,
    started: AtomicUsize,
    cancelled: AtomicUsize,
}

impl Gate {
    fn closed(inner: ReplayRecognizer) -> Arc<Gate> {
        Arc::new(Gate {
            inner,
            open: Mutex::new(false),
            opened: Condvar::new(),
            started: AtomicUsize::new(0),
            cancelled: AtomicUsize::new(0),
        })
    }

    fn set(&self, open: bool) {
        *self.open.lock().unwrap() = open;
        self.opened.notify_all();
    }

    fn started(&self) -> usize {
        self.started.load(Ordering::SeqCst)
    }
}

impl Recognizer for Gate {
    fn info(&self) -> RecognizerInfo {
        self.inner.info()
    }

    fn read(&self, job: CropJob, cancel: CancelToken) -> BoxFuture<'_, Result<Reading, RecError>> {
        Box::pin(async move {
            self.started.fetch_add(1, Ordering::SeqCst);
            let mut open = self.open.lock().unwrap();
            while !*open {
                if cancel.is_cancelled() {
                    self.cancelled.fetch_add(1, Ordering::SeqCst);
                    return Err(RecError::Cancelled);
                }
                open = self
                    .opened
                    .wait_timeout(open, Duration::from_millis(2))
                    .unwrap()
                    .0;
            }
            drop(open);
            self.inner.read_blocking(&job, &cancel)
        })
    }
}

/// A recognizer whose backend fails while `failing` is set.
struct Flaky {
    inner: ReplayRecognizer,
    failing: AtomicUsize,
    tries: AtomicUsize,
}

impl Recognizer for Flaky {
    fn info(&self) -> RecognizerInfo {
        self.inner.info()
    }

    fn read(&self, job: CropJob, cancel: CancelToken) -> BoxFuture<'_, Result<Reading, RecError>> {
        Box::pin(async move {
            self.tries.fetch_add(1, Ordering::SeqCst);
            if self.failing.load(Ordering::SeqCst) != 0 {
                return Err(RecError::Backend("the server crashed".into()));
            }
            self.inner.read_blocking(&job, &cancel)
        })
    }
}

fn course_events(w: &World, course: DocId) -> Arc<Mutex<Vec<Event>>> {
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = seen.clone();
    w.core
        .subscribe(
            vec![Topic::Course { course }, Topic::Reader],
            None,
            Box::new(move |e| sink.lock().unwrap().push(e.clone())),
        )
        .unwrap();
    seen
}

#[test]
fn the_rest_times_are_the_plans() {
    let t = ReaderTiming::default();
    assert_eq!(t.geometry_rest, Duration::from_millis(300));
    assert_eq!(t.read_rest, Duration::from_millis(1500));
    assert_eq!(t.gap_grace, Duration::from_secs(120));
    assert_eq!(t.scheduler.pen_settle, Duration::from_millis(300));
}

/// Ink in, readings written, `typeset.get` shows formulas as math and lines as text, and an
/// uncertain reading stays ink in the export.
#[test]
fn ink_is_read_and_the_typeset_document_shows_it() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 1);
    let parts = synth::text_page(&mut pen, 40.0);
    let strokes = pen.strokes.clone();

    // Before any reader: the page is cut, everything waits as ink.
    let w = World::new();
    w.core.set_reader_timing(fast());
    w.core.reader_start();
    let s = w.session();
    let c = w.course(s, "Theoretische Informatik");
    let seen = course_events(&w, c.course);
    assert_eq!(
        w.core.run(&ReaderStatusGet {}, None).unwrap(),
        ReaderStatus::Off,
        "nothing to read with yet"
    );
    write(&w, s, c.page, &strokes);
    settle(&w);
    let before = typeset(&w, c.course, c.section);
    assert!(before.blocks.len() >= 8, "{}", before.blocks.len());
    assert!(
        before
            .blocks
            .iter()
            .all(|b| b.status == BlockStatus::Unread && b.content == Content::Ink)
    );
    let second_line = strokes[parts.lines[1].start].id();
    let unsure_block = block_with(&before, second_line).clone();
    assert_eq!(unsure_block.block_type, BlockType::Paragraph);
    // Issue 74: the second handwritten line goes on with the paragraph of the first.
    assert_eq!(unsure_block.continues, Some(true));
    let first_line = block_with(&before, strokes[parts.lines[0].start].id());
    assert_eq!(first_line.continues, None);

    // The model arrives: the page is read without another stroke.
    let recorded = crop_of(&unsure_block, &strokes);
    assert_eq!(Some(recorded.region), unsure_block.region);
    let reader = Arc::new(replay().with_crop(&recorded.png, unsure("Zuständen und Übergängen")));
    w.core.set_reader(reader.clone(), &model(), 1);
    wait_for("every block is read", || {
        typeset(&w, c.course, c.section)
            .blocks
            .iter()
            .all(|b| !matches!(b.status, BlockStatus::Unread | BlockStatus::Reading))
    });
    settle(&w);
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(doc.blocks.len(), before.blocks.len());

    let formula = block_with(&doc, strokes[parts.formula.start].id());
    assert_eq!(
        (formula.block_type, formula.status, &formula.content),
        (
            BlockType::Math,
            BlockStatus::Read,
            &Content::Math {
                tex: "x^2 + 1".into(),
                display: true
            }
        )
    );
    let heading = block_with(&doc, strokes[parts.heading.start].id());
    assert_eq!(heading.status, BlockStatus::Read);
    assert_eq!(text_of(heading), "Ein DFA ist ein Tupel");
    let line = block_with(&doc, strokes[parts.lines[0].start].id());
    assert_eq!(line.status, BlockStatus::Read);
    assert!(matches!(line.content, Content::Text { .. }));
    // The uncertain line shows its reading in the panel and exports as ink.
    let unsure_now = block_with(&doc, second_line);
    assert_eq!(unsure_now.status, BlockStatus::Uncertain);
    assert_eq!(text_of(unsure_now), "Zuständen und Übergängen");
    assert_eq!(exported(unsure_now), Content::Ink);
    assert_eq!(exported(line), line.content);
    // Unchecked text does not flow into the paragraph above it; checked text would.
    assert!(!flows_on(line, unsure_now));

    // Every reading is this device's, cut by this kernel, keyed by its block's region.
    let stored = readings(&w, c.page);
    let read_blocks: Vec<&Block> = doc
        .blocks
        .iter()
        .filter(|b| b.status != BlockStatus::Confirmed)
        .collect();
    assert_eq!(stored.len(), read_blocks.len());
    for (region, r) in &stored {
        assert!(read_blocks.iter().any(|b| b.region == Some(*region)));
        assert_eq!((r.v, r.kernel), (READING_VERSION, paigares_geom::KERNEL));
        assert_eq!(r.model, model());
        assert!(matches!(r.by, ReadBy::Device(_)));
        assert_eq!(r.check(), Ok(()));
    }
    assert_eq!(
        reader.seen().len(),
        stored.len(),
        "each region was read once"
    );
    assert_eq!(
        w.core.run(&ReaderStatusGet {}, None).unwrap(),
        ReaderStatus::Ready {
            model: model(),
            server: false
        }
    );
    let events = seen.lock().unwrap().clone();
    assert!(events.iter().any(
        |e| matches!(e, Event::ReadingsChanged { page, session: None, .. } if *page == c.page)
    ));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::ReaderChanged {
            status: ReaderStatus::Ready { .. }
        }
    )));

    // Nothing is read twice: more waiting changes nothing.
    std::thread::sleep(Duration::from_millis(200));
    settle(&w);
    assert_eq!(reader.seen().len(), stored.len());
}

/// The line being written waits for the rest after the last stroke; a line the pen has left is
/// read at once ("or when a new line starts").
#[test]
fn a_finished_line_is_read_when_the_next_one_starts() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 3);
    pen.text("Erste Zeile hier", 60.0, 60.0, T);
    let first = pen.strokes.clone();
    pen.text("Zweite Zeile dort", 60.0, 118.0, T);
    let second = pen.strokes[first.len()..].to_vec();

    let reader = Arc::new(replay());
    let w = World::new();
    // A long rest for the line under the pen, so the test can see who waits for it.
    w.core.set_reader_timing(ReaderTiming {
        read_rest: Duration::from_secs(3600),
        ..fast()
    });
    w.core.set_reader(reader.clone(), &model(), 1);
    w.core.reader_start();
    let s = w.session();
    let c = w.course(s, "Kurs");
    write(&w, s, c.page, &first);
    std::thread::sleep(Duration::from_millis(150));
    assert!(reader.seen().is_empty(), "the line under the pen waits");
    // The pen starts the next line: the first one is read, the second waits.
    write(&w, s, c.page, &second[..1]);
    wait_for("the first line is read", || {
        block_with(&typeset(&w, c.course, c.section), first[0].id()).status == BlockStatus::Read
    });
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(block_with(&doc, second[0].id()).status, BlockStatus::Unread);
    assert_eq!(reader.seen().len(), 1);
}

/// No reading replaces a correction, and a block the person settled is not read again.
#[test]
fn a_correction_is_never_overwritten() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 5);
    pen.text("Endliche Automaten", 60.0, 60.0, T);
    let line = pen.strokes.clone();
    pen.text("sind", 520.0, 60.0, T);
    let more = pen.strokes[line.len()..].to_vec();

    let reader = Arc::new(replay());
    let w = reading_world(reader.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    write(&w, s, c.page, &line);
    wait_for("the line is read", || {
        block_with(&typeset(&w, c.course, c.section), line[0].id()).status == BlockStatus::Read
    });
    settle(&w);
    assert_eq!(reader.seen().len(), 1);
    let anchor = block_with(&typeset(&w, c.course, c.section), line[0].id()).strokes[0];
    w.core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor,
                text: "Endliche Automaten".into(),
            },
            None,
        )
        .unwrap();
    settle(&w);
    let block = block_with(&typeset(&w, c.course, c.section), line[0].id()).clone();
    assert_eq!(block.status, BlockStatus::Confirmed);
    assert_eq!(text_of(&block), "Endliche Automaten");
    assert_eq!(reader.seen().len(), 1, "a settled block is not read again");

    // The person writes on in the same line: the region is another one, the model reads it,
    // and the block still shows the person's text, now to be checked.
    write(&w, s, c.page, &more);
    wait_for("the changed line is read", || reader.seen().len() == 2);
    settle(&w);
    let block = block_with(&typeset(&w, c.course, c.section), line[0].id()).clone();
    assert!(block.strokes.contains(&more[0].id()), "one line");
    assert_eq!(block.status, BlockStatus::Stale);
    assert_eq!(text_of(&block), "Endliche Automaten");
    assert_eq!(block.origin.as_ref().map(|o| o.corrected), Some(true));
    assert!(
        block.alts.iter().any(|a| a.text == "Ein DFA ist ein Tupel"),
        "the new reading is offered, not applied"
    );
    // And a retry of that block reads nothing again: it shows a text.
    w.core
        .run(
            &ReadingRetry {
                page: c.page,
                anchor: Some(anchor),
            },
            None,
        )
        .unwrap();
    settle(&w);
    assert_eq!(reader.seen().len(), 2);
}

/// A stroke that changes a block cancels its job, and the block is read anew.
#[test]
fn changing_a_stroke_cancels_the_job_and_reads_again() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 7);
    pen.text("Kellerautomat", 60.0, 60.0, T);
    let line = pen.strokes.clone();
    pen.text("und", 420.0, 60.0, T);
    let more = pen.strokes[line.len()..].to_vec();

    let gate = Gate::closed(replay());
    let w = reading_world(gate.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    write(&w, s, c.page, &line);
    wait_for("the model works on the line", || gate.started() == 1);
    wait_for("the block shows that it is being read", || {
        block_with(&typeset(&w, c.course, c.section), line[0].id()).status == BlockStatus::Reading
    });
    let old = block_with(&typeset(&w, c.course, c.section), line[0].id()).clone();

    write(&w, s, c.page, &more);
    wait_for("the job of the old region is cancelled", || {
        gate.cancelled.load(Ordering::SeqCst) == 1
    });
    wait_for("the changed line is with the model", || gate.started() == 2);
    gate.set(true);
    wait_for("the changed line is read", || {
        block_with(&typeset(&w, c.course, c.section), line[0].id()).status == BlockStatus::Read
    });
    settle(&w);
    let new = block_with(&typeset(&w, c.course, c.section), line[0].id()).clone();
    assert_ne!(new.region, old.region);
    let stored = readings(&w, c.page);
    assert_eq!(stored.len(), 1, "nothing was written for the old region");
    assert_eq!(Some(stored[0].0), new.region);
    assert_eq!(
        gate.inner.seen().len(),
        1,
        "the cancelled crop was never read"
    );

    // Erasing the line ends it: nothing waits, nothing is read.
    let ids: Vec<StrokeId> = new.strokes.clone();
    w.erase(s, c.page, ids, Vec::new()).unwrap();
    settle(&w);
    assert!(typeset(&w, c.course, c.section).blocks.is_empty());
    assert_eq!(gate.inner.seen().len(), 1);
}

/// Stores a reading on the page as another device would: by sync.
fn read_by_sync(w: &World, page_id: DocId, region: RegionHash, r: &ReadingV1) {
    let bytes = w
        .core
        .replicas()
        .export(page_id, &VersionVector::default())
        .unwrap();
    let other = LoroDoc::new();
    other.import(&bytes).unwrap();
    let base = other.oplog_vv();
    other.set_peer_id(777).unwrap();
    ensure_peer(&other, w.core.account().user, w.id()).unwrap();
    page::put_reading(&other, region, r).unwrap();
    other.commit();
    let update = other.export(ExportMode::updates(&base)).unwrap();
    assert_eq!(
        w.core.sync_import(page_id, &update),
        Imported::Applied { changed: true }
    );
}

fn foreign_reading(kernel: u16) -> ReadingV1 {
    ReadingV1 {
        v: READING_VERSION,
        text: "von einem anderen Gerät".into(),
        conf: 90,
        tok: vec![90],
        alts: Vec::new(),
        model: model(),
        prompt: 1,
        kernel,
        kind: RegionKind::Line,
        lang: Lang::De,
        by: ReadBy::Server,
        at: support::START_MS,
        ms: 900,
    }
}

/// A client whose kernel is older than one that read the page writes no readings into it.
#[test]
fn an_older_kernel_writes_nothing() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 9);
    pen.text("Turingmaschine", 60.0, 60.0, T);
    let line = pen.strokes.clone();

    let reader = Arc::new(replay());
    let w = reading_world(reader.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    // Another device, already on the next kernel, read something on this page.
    let newer = foreign_reading(paigares_geom::KERNEL + 1);
    read_by_sync(&w, c.page, RegionHash([9; 16]), &newer);
    write(&w, s, c.page, &line);
    std::thread::sleep(Duration::from_millis(400));
    settle(&w);
    assert!(reader.seen().is_empty(), "nothing is even asked");
    assert_eq!(readings(&w, c.page), [(RegionHash([9; 16]), newer)]);
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(block_with(&doc, line[0].id()).status, BlockStatus::Unread);

    // The same page of ink without that reading is read as usual.
    let c2 = w.course(s, "Zweiter Kurs");
    write(&w, s, c2.page, &line);
    wait_for("the other page is read", || {
        readings(&w, c2.page).len() == 1
    });
}

/// Commands never wait for the reader, whatever the model does; and while the pen is down
/// nothing starts and nothing is written.
#[test]
fn the_pen_never_waits_for_the_reader() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 11);
    pen.text("Pumping Lemma", 60.0, 60.0, T);
    let line = pen.strokes.clone();
    pen.text("x = y", 60.0, 520.0, M);
    let other = pen.strokes[line.len()..].to_vec();

    // The model hangs on the first crop for as long as the test wants.
    let gate = Gate::closed(replay());
    let w = reading_world(gate.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    write(&w, s, c.page, &line);
    wait_for("the model hangs on the line", || gate.started() == 1);

    // Strokes, the typeset document and the pen's own signal all answer meanwhile.
    let t0 = Instant::now();
    for stroke in &other {
        write(&w, s, c.page, std::slice::from_ref(stroke));
    }
    for _ in 0..20 {
        w.write(s, c.page);
        typeset(&w, c.course, c.section);
        w.core.pen(true);
        w.core.pen(false);
    }
    let took = t0.elapsed();
    assert_eq!(gate.started(), 1, "the model still hangs");
    assert!(
        took < Duration::from_secs(5),
        "commands waited for the reader: {took:?}"
    );

    // The pen goes down and stays: the job that ends now is not written, and no other starts.
    w.core.pen(true);
    let down = Instant::now();
    gate.set(true);
    wait_for("the model let go of the line", || {
        gate.inner.seen().len() == 1
    });
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        readings(&w, c.page).is_empty(),
        "nothing is written under the pen"
    );
    assert_eq!(gate.started(), 1, "no job starts under the pen");
    // A call of the pen's own path does not wait for the loop either.
    assert!(down.elapsed() < Duration::from_secs(5));
    w.write(s, c.page);

    // The pen lifts: the reading is written and the rest of the page is read.
    w.core.pen(false);
    wait_for("the readings are written after the pen lifted", || {
        readings(&w, c.page).len() >= 2
    });
    settle(&w);
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(block_with(&doc, other[0].id()).block_type, BlockType::Math);
    assert_eq!(block_with(&doc, other[0].id()).status, BlockStatus::Read);
}

/// Carries every document from one core to the other.
fn sync(from: &World, to: &World) {
    let mut docs = from.core.replicas().held();
    // The library first, so the courses are known when their pages arrive.
    let library = from.core.account().library;
    docs.sort_by_key(|d| *d != library);
    for doc in docs {
        let have = to.core.replicas().version(doc).unwrap_or_default();
        let bytes = from.core.replicas().export(doc, &have).unwrap();
        let imported = to.core.sync_import(doc, &bytes);
        assert!(
            matches!(imported, Imported::Applied { .. }),
            "{doc}: {imported:?}"
        );
    }
}

/// Two devices of one account, both with a model: a region is read once.
#[test]
fn two_devices_never_read_the_same_region_twice() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 13);
    pen.text("Chomsky Hierarchie", 60.0, 60.0, T);
    let line = pen.strokes.clone();
    pen.text("Typ 3", 60.0, 240.0, T);
    let later = pen.strokes[line.len()..].to_vec();

    let (reader_a, reader_b) = (Arc::new(replay()), Arc::new(replay()));
    let a = reading_world(reader_a.clone());
    let b = reading_world(reader_b.clone());
    // The writer gets 3 s here (2 min in the product): long enough that a slow machine
    // running this test still reads its own line in time.
    let grace = Duration::from_secs(3);
    b.core.set_reader_timing(ReaderTiming {
        gap_grace: grace,
        ..fast()
    });
    b.core.adopt_account(a.core.account()).unwrap();
    let s = a.session();
    let c = a.course(s, "Kurs");

    // The laptop gets the ink before the tablet that wrote it has read it. It waits for the
    // writer's reading instead of reading the same line itself.
    write(&a, s, c.page, &line);
    sync(&a, &b);
    let on_b = typeset(&b, c.course, c.section);
    assert_eq!(on_b.blocks.len(), 1);
    wait_for("the writer reads its line", || {
        readings(&a, c.page).len() == 1
    });
    std::thread::sleep(Duration::from_millis(100));
    assert!(reader_b.seen().is_empty(), "the other device waits");
    sync(&a, &b);
    settle(&b);
    std::thread::sleep(grace + Duration::from_millis(300));
    settle(&b);
    assert!(
        reader_b.seen().is_empty(),
        "the reading arrived: nothing is read twice"
    );
    assert_eq!(readings(&b, c.page), readings(&a, c.page));
    let on_b = typeset(&b, c.course, c.section);
    assert_eq!(on_b.blocks[0].status, BlockStatus::Read);
    assert_eq!(
        on_b.blocks[0].region,
        typeset(&a, c.course, c.section).blocks[0].region
    );
    assert_eq!(reader_a.seen().len(), 1);

    // A device that reads nothing itself (the setting is off) leaves a gap; the other one
    // fills it once the writer had its time.
    a.core
        .run(
            &PrefsSet {
                reader: Some(ReadingRoute::Off),
                ..PrefsSet::default()
            },
            None,
        )
        .unwrap();
    assert_eq!(
        a.core.run(&ReaderStatusGet {}, None).unwrap(),
        ReaderStatus::Off
    );
    write(&a, s, c.page, &later);
    sync(&a, &b);
    std::thread::sleep(Duration::from_millis(300));
    assert!(reader_b.seen().is_empty(), "inside the writer's time");
    wait_for("the gap is filled", || readings(&b, c.page).len() == 2);
    assert_eq!(reader_b.seen().len(), 1);
    settle(&a);
    assert_eq!(reader_a.seen().len(), 1, "off means off");
    // The reading travels back; the writer shows it without reading.
    sync(&b, &a);
    settle(&a);
    assert_eq!(readings(&a, c.page).len(), 2);
    assert_eq!(reader_a.seen().len(), 1);
}

/// A crop the model cannot read is given up on after its retries, shown as such, and read
/// again on `reading.retry`.
#[test]
fn an_unreadable_block_is_retried_on_request() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 15);
    pen.text("Halteproblem", 60.0, 60.0, T);
    let line = pen.strokes.clone();

    // The backend fails on every try for now.
    let flaky = Arc::new(Flaky {
        inner: replay(),
        failing: AtomicUsize::new(1),
        tries: AtomicUsize::new(0),
    });
    let w = reading_world(flaky.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    write(&w, s, c.page, &line);
    wait_for("the reader gives up", || {
        block_with(&typeset(&w, c.course, c.section), line[0].id()).status
            == BlockStatus::Unreadable
    });
    settle(&w);
    assert_eq!(
        flaky.tries.load(Ordering::SeqCst),
        3,
        "one try and two retries"
    );
    assert!(readings(&w, c.page).is_empty());

    // The backend recovers. Nothing is read again by itself: a poison crop never loops.
    flaky.failing.store(0, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(300));
    settle(&w);
    assert_eq!(flaky.tries.load(Ordering::SeqCst), 3);
    let anchor = block_with(&typeset(&w, c.course, c.section), line[0].id()).strokes[0];
    w.core
        .run(
            &ReadingRetry {
                page: c.page,
                anchor: Some(anchor),
            },
            None,
        )
        .unwrap();
    wait_for("the retry reads the block", || {
        block_with(&typeset(&w, c.course, c.section), line[0].id()).status == BlockStatus::Read
    });
    let e = w
        .core
        .run(
            &ReadingRetry {
                page: c.page,
                anchor: Some(StrokeId(w.id())),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(support::key(&e), "error.block_not_found");
    let e = w
        .core
        .run(
            &ReadingRetry {
                page: DocId(w.id()),
                anchor: None,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(support::key(&e), "error.page_not_found");
}

/// The setting "Handschrift lesen": off reads nothing and says so, on reads what waited.
#[test]
fn the_setting_turns_reading_off_and_on() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 17);
    pen.text("Entscheidbar", 60.0, 60.0, T);
    let line = pen.strokes.clone();

    let reader = Arc::new(replay());
    let w = reading_world(reader.clone());
    let s = w.session();
    let c = w.course(s, "Kurs");
    let seen = course_events(&w, c.course);
    settle(&w);
    let set = |route| {
        w.core
            .run(
                &PrefsSet {
                    reader: Some(route),
                    ..PrefsSet::default()
                },
                None,
            )
            .unwrap()
    };
    set(ReadingRoute::Off);
    assert_eq!(
        w.core.run(&ReaderStatusGet {}, None).unwrap(),
        ReaderStatus::Off
    );
    assert!(seen.lock().unwrap().iter().any(|e| matches!(
        e,
        Event::ReaderChanged {
            status: ReaderStatus::Off
        }
    )));
    write(&w, s, c.page, &line);
    std::thread::sleep(Duration::from_millis(300));
    settle(&w);
    assert!(reader.seen().is_empty());
    assert_eq!(
        typeset(&w, c.course, c.section).blocks[0].status,
        BlockStatus::Unread
    );

    seen.lock().unwrap().clear();
    set(ReadingRoute::Device);
    wait_for("what waited is read", || {
        typeset(&w, c.course, c.section).blocks[0].status == BlockStatus::Read
    });
    assert!(seen.lock().unwrap().iter().any(|e| matches!(
        e,
        Event::ReaderChanged {
            status: ReaderStatus::Ready { .. }
        }
    )));
    // The home server does not read yet: with "Heimserver" nobody does.
    set(ReadingRoute::Server);
    assert_eq!(
        w.core.run(&ReaderStatusGet {}, None).unwrap(),
        ReaderStatus::Off
    );
}

/// A page nobody looks at never puts more than a handful of crops into the queue at a time,
/// and still gets read to the end.
#[test]
fn background_pages_are_read_a_little_at_a_time() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 19);
    for n in 0..40 {
        pen.text(
            &format!("Zeile {n} hier"),
            60.0,
            60.0 + 70.0 * f64::from(n),
            T,
        );
    }
    let lines = pen.strokes.clone();

    // One device writes and reads nothing; the other gets the page by sync.
    let a = World::new();
    let gate = Gate::closed(replay());
    let b = reading_world(gate.clone());
    b.core.adopt_account(a.core.account()).unwrap();
    let s = a.session();
    let c = a.course(s, "Kurs");
    write(&a, s, c.page, &lines);
    sync(&a, &b);
    let blocks = typeset(&b, c.course, c.section).blocks.len();
    assert!(blocks >= 40, "{blocks} blocks");
    wait_for(
        "the writer's time is over and the first crop is with the model",
        || gate.started() == 1,
    );
    std::thread::sleep(Duration::from_millis(100));
    let load = b.core.reader_load();
    assert!(load.jobs <= 32, "{load:?}");
    assert!(load.waiting >= 1, "the rest of the page waits: {load:?}");
    gate.set(true);
    wait_for("the whole page is read", || {
        readings(&b, c.page).len() == blocks
    });
    settle(&b);
    assert_eq!(gate.inner.seen().len(), blocks);
}
