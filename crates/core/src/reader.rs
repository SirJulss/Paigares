//! The read loop of a device: ink in, readings out (plan "Erkennen und Korrigieren" and
//! "Erkennung, Satz und Export"; architecture §8; ADR-0012).
//!
//! One thread, `paigares-read-loop`, started by [`Core::reader_start`]. It sleeps until the
//! engine tells it something ([`Note`]) or a rest time is over, and then:
//!
//! 1. **Geometry after 0.3 s of rest.** It copies the page's stored strokes, readings and
//!    corrections out of the engine ([`Engine::reader_snapshot`], no decoding under the lock),
//!    and cuts the page into blocks with the same code as `typeset.get`
//!    (`paigares_export::assemble`), so its region hashes are the typeset document's.
//! 2. **Jobs.** A block that is read (a line, a formula, a label, code), that no reading
//!    exists for, that the person did not settle with a correction and that the reader did
//!    not give up on, gets a crop and a job in the [`Scheduler`]. The block the pen wrote in
//!    last waits until 1.5 s after the last stroke; every other block goes at once, which is
//!    the plan's "or when a new line starts". Ink that arrived by sync waits two minutes for
//!    the reading of the device that wrote it, and is read here only if none came. The page
//!    being written on and pages in view come first.
//! 3. **Changed strokes cancel.** A job whose region is no block's any more is cancelled; the
//!    scheduler closes the connection of a running one.
//! 4. **Readings.** A finished job becomes a `ReadingV1` in its page
//!    ([`Engine::reader_apply`]), under the device's peer, and `readings_changed` goes out.
//!    A page that carries a reading cut by a newer kernel than this build's gets nothing.
//!    Before that, every reading is held against the size of its crop
//!    (`paigares_recognize::guard`): handwriting is content, never an instruction, so an
//!    answer instead of a transcription is stored as unsure, never as a confident reading.
//!
//! **The pen never waits for any of this.** A command only queues a note (a push under a
//! mutex nobody holds for longer than a swap). Cutting, drawing crops and the model run here
//! or on the scheduler's thread, never with the engine held; the engine is taken for a copy
//! and for the write of finished readings, and not at all while the pen is down or within
//! 300 ms of its last sign of life ([`ReadLoop::pen`]), so the stroke that follows a lift
//! finds the engine free. The scheduler starts no job while the pen is down and for 300 ms
//! after. The Linux pen helper reports the contact; where none does, every stroke that
//! arrives counts as the pen having just lifted.
//!
//! The backend is a [`Recognizer`]: `LlamaRecognizer` on the manifest's default reader when
//! its files are in `<data>/models`, or whatever [`Core::set_reader`] put in (tests). Nothing
//! is started while the setting "Handschrift lesen" is off or the model is missing, and
//! llama-server itself starts with the first crop. The binary is the one of the app's package
//! ([`Core::set_resource_dir`]) unless `PAIGARES_LLAMA_SERVER` names another.
//!
//! The model is loaded when somebody asks for it (`reader.download`), never by itself: the loop
//! starts the download on a thread of its own (`crate::model_download`), looks at it twice a
//! second for `reader_changed`, and reads as soon as the files are in place.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use paigares_export::assemble::{
    Assembled, DEFAULT_LANG, InkStroke, PageInput, ReaderView, Settings, assemble_page, region_kind,
};
use paigares_model::ast::BlockStatus;
use paigares_model::reading::{ReadBy, ReaderStatus, ReadingV1, RegionHash};
use paigares_model::{CoreRole, DocId, ReadingRoute, RegionKind, StrokeId};
use paigares_recognize::crop::{CropStroke, crop};
use paigares_recognize::download::{installed, models_dir};
use paigares_recognize::supervisor::Transport;
use paigares_recognize::{
    CropJob, JobEvent, JobPriority, LlamaConfig, LlamaRecognizer, QUIET_BEFORE_READING_MS, Reading,
    Recognizer, Scheduler, SchedulerConfig, find_llama_server, manifest,
};

use crate::Core;
use crate::engine::Engine;
use crate::engine::reader::{Apply, Note, Put};
use crate::engine::typeset::{MODEL_RANK, SEGMENTER, ink_stroke};
use crate::model_download::{Download, ModelSource};

/// The directory of the reader's socket, log and pid file inside the data directory.
const RUN_DIR: &str = "reader";
/// While jobs wait, llama-server loads or the model is downloaded, the reader's state is looked
/// at this often; the progress of a download goes out no more often than this.
const STATUS_POLL: Duration = Duration::from_millis(500);
/// The same while the program keeps failing.
const FAILING_POLL: Duration = Duration::from_secs(5);
/// Failed saves of finished readings in a row after which their blocks are given up on, as
/// "Nicht lesbar", instead of being kept for ever.
const SAVE_TRIES: u32 = 5;
/// [`ReadLoop::pen_since`] before the pen's first sign of life.
const NEVER: u64 = u64::MAX;

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// The rest times and bounds of the read loop; the defaults are the plan's.
#[derive(Clone, Copy, Debug)]
pub struct ReaderTiming {
    /// Rest after the last change of a page before it is cut into blocks (plan: 0.3 s).
    pub geometry_rest: Duration,
    /// Rest after the last stroke before the block it belongs to is read (plan: 1.5 s; UX-DELAY
    /// tunes it between 1.0 and 2.5 s).
    pub read_rest: Duration,
    /// How long ink that arrived by sync waits for the reading of the device that wrote it
    /// (architecture §7, `grace_s`).
    pub gap_grace: Duration,
    /// The scheduler's timing.
    pub scheduler: SchedulerConfig,
    /// A pen contact whose end was never reported counts as over after this long, so a lost
    /// "up" cannot hold the reader for ever.
    pub pen_down_max: Duration,
    /// After finished readings could not be saved (a full disk), they are tried again after
    /// this long.
    pub save_retry: Duration,
    /// Most jobs queued at a time for pages nobody looks at; the rest of such pages waits in
    /// the loop's backlog, without crops.
    pub background_jobs: usize,
}

impl Default for ReaderTiming {
    fn default() -> ReaderTiming {
        ReaderTiming {
            geometry_rest: Duration::from_millis(300),
            read_rest: Duration::from_millis(QUIET_BEFORE_READING_MS),
            gap_grace: Duration::from_secs(120),
            scheduler: SchedulerConfig::default(),
            pen_down_max: Duration::from_secs(30),
            save_retry: Duration::from_secs(30),
            background_jobs: 32,
        }
    }
}

/// What the read loop is busy with, for tests and status lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReaderLoad {
    /// Jobs queued or running.
    pub jobs: usize,
    /// Pages that wait for a rest time to pass or for room in the queue, and finished
    /// readings that wait to be saved.
    pub waiting: usize,
    /// Notes and job events not handled yet.
    pub inbox: usize,
}

impl ReaderLoad {
    /// Nothing queued, nothing waiting, nothing unhandled.
    pub fn is_idle(&self) -> bool {
        *self == ReaderLoad::default()
    }
}

enum Msg {
    Note(Note),
    /// What a scheduler reports, with the number of the backend it belongs to
    /// ([`Work::backend_no`]): events of a backend that was replaced are not this one's.
    Job(u64, JobEvent),
    /// The recognizer or the timing was replaced: start over with the new one.
    Reset,
}

#[derive(Default)]
struct Inbox {
    msgs: VecDeque<Msg>,
    shutdown: bool,
    /// The loop works on what it took out of `msgs`, or on a rest time that is over.
    busy: bool,
}

/// A recognizer put in by [`Core::set_reader`].
#[derive(Clone)]
struct Injected {
    recognizer: Arc<dyn Recognizer>,
    model: String,
    prompt: u16,
}

#[derive(Clone, Default)]
struct Setup {
    timing: ReaderTiming,
    injected: Option<Injected>,
    /// The data directory of a core on disk.
    data_dir: Option<PathBuf>,
    /// The app's resource directory, where a package keeps its llama-server
    /// ([`Core::set_resource_dir`]).
    resources: Option<PathBuf>,
    /// The model put in by [`Core::set_model_source`].
    model: Option<Arc<ModelSource>>,
}

impl Setup {
    /// The model this device reads with and where it comes from.
    fn model(&self) -> Arc<ModelSource> {
        static CURL: LazyLock<Arc<ModelSource>> = LazyLock::new(|| Arc::new(ModelSource::curl()));
        self.model.clone().unwrap_or_else(|| CURL.clone())
    }
}

/// What the loop reads with.
struct Backend {
    scheduler: Arc<Scheduler>,
    recognizer: Arc<dyn Recognizer>,
    model: String,
    prompt: u16,
}

impl Backend {
    fn status(&self) -> ReaderStatus {
        self.recognizer.status().unwrap_or(ReaderStatus::Ready {
            model: self.model.clone(),
            server: false,
        })
    }
}

/// What the loop knows about a page.
struct PageState {
    /// When this device's pen last changed it; `None` when it never did in this run.
    changed_at: Option<Instant>,
    /// The strokes of that change: the block that holds one of them is still being written.
    fresh: HashSet<StrokeId>,
    /// Strokes that arrived from another device, and until when each waits for that device's
    /// reading. A stroke leaves the map when its time is over.
    remote: HashMap<StrokeId, Instant>,
    /// Ink of the page came from another device in this run.
    had_remote: bool,
    /// When the page is cut again.
    plan_at: Option<Instant>,
    /// Its ink, corrections or readings changed since it was last cut.
    dirty: bool,
    /// Regions `reading.retry` asked for.
    force: HashSet<RegionHash>,
}

impl PageState {
    fn new() -> PageState {
        PageState {
            changed_at: None,
            fresh: HashSet::new(),
            remote: HashMap::new(),
            had_remote: false,
            plan_at: None,
            dirty: false,
            force: HashSet::new(),
        }
    }

    fn plan_by(&mut self, at: Instant) {
        self.plan_at = Some(self.plan_at.map_or(at, |t| t.min(at)));
    }
}

/// A job in the scheduler.
struct Job {
    page: DocId,
    crop: CropJob,
    /// The signs the segmenter saw in the block's ink.
    signs: paigares_geom::segment::Signs,
    /// It replaces the reading its region has (`reading.retry`).
    replace: bool,
}

/// The loop's own state; only its thread touches it.
struct Work {
    timing: ReaderTiming,
    pages: HashMap<DocId, PageState>,
    jobs: HashMap<RegionHash, Job>,
    /// Regions the reader gave up on, and their pages.
    unreadable: HashMap<RegionHash, DocId>,
    backend: Option<Backend>,
    /// Counts the backends made so far; the current one's events carry this number.
    backend_no: u64,
    /// The loop reads: the setting is on and the backend is there.
    can_read: bool,
    /// The state last handed to the engine.
    status: Option<ReaderStatus>,
    /// When the engine last took a `downloading`: the next step waits for [`STATUS_POLL`].
    step_at: Option<Instant>,
    poll_at: Option<Instant>,
    /// Pages with more background work than [`ReaderTiming::background_jobs`] let in.
    backlog: VecDeque<DocId>,
    /// Finished jobs whose readings are not written yet.
    done: Vec<(Job, Reading)>,
    /// The last save of finished readings failed: no new try before this.
    flush_at: Option<Instant>,
    /// Saves of finished readings that failed in a row.
    save_failures: u32,
    /// Pages whose blocks changed their standing with the reader.
    touched: BTreeSet<DocId>,
    status_out: Option<ReaderStatus>,
}

impl Work {
    fn view(&self) -> ReaderView {
        ReaderView {
            // A reading that waits to be saved is not shown yet: its block is still being read.
            reading: self
                .jobs
                .keys()
                .copied()
                .chain(self.done.iter().map(|(job, _)| job.crop.region))
                .collect(),
            unreadable: self.unreadable.keys().copied().collect(),
        }
    }
}

/// The read loop of one core.
pub(crate) struct ReadLoop {
    engine: Weak<Mutex<Engine>>,
    inbox: Mutex<Inbox>,
    wake: Condvar,
    /// The scheduler, for the pen path. The lock is held only for moments: to replace the
    /// handle, and around every change of the pen's state, so the flag below and what the
    /// scheduler was told never disagree.
    scheduler: Mutex<Option<Arc<Scheduler>>>,
    pen_down: AtomicBool,
    /// Milliseconds since `epoch` of the pen's last sign of life: it went down, it lifted, or
    /// a stroke of it arrived. [`NEVER`] before the first.
    pen_since: AtomicU64,
    /// How long after that the engine is left to the pen, in ms (the scheduler's settle time).
    pen_settle_ms: AtomicU64,
    /// [`ReaderTiming::pen_down_max`] in ms.
    pen_down_max_ms: AtomicU64,
    epoch: Instant,
    setup: Mutex<Setup>,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// The download of the model.
    download: Arc<Download>,
    jobs: AtomicUsize,
    waiting: AtomicUsize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl ReadLoop {
    pub(crate) fn new(engine: &Arc<Mutex<Engine>>, data_dir: Option<PathBuf>) -> ReadLoop {
        ReadLoop {
            engine: Arc::downgrade(engine),
            inbox: Mutex::new(Inbox::default()),
            wake: Condvar::new(),
            scheduler: Mutex::new(None),
            pen_down: AtomicBool::new(false),
            pen_since: AtomicU64::new(NEVER),
            pen_settle_ms: AtomicU64::new(millis(ReaderTiming::default().scheduler.pen_settle)),
            pen_down_max_ms: AtomicU64::new(millis(ReaderTiming::default().pen_down_max)),
            epoch: Instant::now(),
            setup: Mutex::new(Setup {
                data_dir,
                ..Setup::default()
            }),
            thread: Mutex::new(None),
            download: Arc::default(),
            jobs: AtomicUsize::new(0),
            waiting: AtomicUsize::new(0),
        }
    }

    fn post(&self, msg: Msg) {
        lock(&self.inbox).msgs.push_back(msg);
        self.wake.notify_all();
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The pen touched the page (`true`) or lifted (`false`), as a native pen helper sees it.
    /// Never blocks: two atomics and two locks nobody holds for longer than moments.
    pub(crate) fn pen(&self, down: bool) {
        {
            // Under the handle's lock, and not on a clone of the handle: the pen's thread must
            // never be the one that drops the last handle, which waits for the scheduler's
            // thread.
            let scheduler = lock(&self.scheduler);
            self.pen_since.store(self.now_ms(), Ordering::Relaxed);
            self.pen_down.store(down, Ordering::Release);
            if let Some(scheduler) = scheduler.as_ref() {
                if down {
                    scheduler.pen_down();
                } else {
                    scheduler.pen_up();
                }
            }
        }
        // The loop looks at the pen again: it waits for a lift, or for a contact to time out.
        self.wake.notify_all();
    }

    /// A stroke of this device arrived: a sign of life of the pen, and, unless a pen helper
    /// says the pen is down again already, the pen having just lifted. This is all the
    /// scheduler hears of the pen where no helper reports the contact (pointer events, touch,
    /// a helper that was switched off). Called from the command that brought the stroke: like
    /// [`ReadLoop::pen`] it only takes two locks nobody holds for longer than moments.
    fn pen_wrote(&self) {
        let scheduler = lock(&self.scheduler);
        self.pen_since.store(self.now_ms(), Ordering::Relaxed);
        if !self.pen_down.load(Ordering::Acquire)
            && let Some(scheduler) = scheduler.as_ref()
        {
            scheduler.pen_down();
            scheduler.pen_up();
        }
    }

    /// Ends a contact whose end was never reported, once it is older than
    /// [`ReaderTiming::pen_down_max`]: the scheduler hears the lift nobody told it of.
    fn pen_expire(&self) {
        if !self.pen_down.load(Ordering::Acquire) {
            return;
        }
        let scheduler = lock(&self.scheduler);
        if self.pen_down.load(Ordering::Acquire)
            && self.pen_quiet_for() >= self.pen_down_max_ms.load(Ordering::Relaxed)
        {
            self.pen_down.store(false, Ordering::Release);
            if let Some(scheduler) = scheduler.as_ref() {
                scheduler.pen_up();
            }
        }
    }

    /// When a contact that is down now times out.
    fn pen_expires_at(&self) -> Option<Instant> {
        if !self.pen_down.load(Ordering::Acquire) {
            return None;
        }
        let since = self.pen_since.load(Ordering::Relaxed);
        let max = self.pen_down_max_ms.load(Ordering::Relaxed);
        (since != NEVER).then(|| self.epoch + Duration::from_millis(since.saturating_add(max)))
    }

    /// Whether the pen is on the page right now, as far as anybody told.
    fn pen_is_down(&self) -> bool {
        self.pen_down.load(Ordering::Acquire)
            && self.pen_quiet_for() < self.pen_down_max_ms.load(Ordering::Relaxed)
    }

    /// Milliseconds since the pen's last sign of life.
    fn pen_quiet_for(&self) -> u64 {
        match self.pen_since.load(Ordering::Relaxed) {
            NEVER => u64::MAX,
            since => self.now_ms().saturating_sub(since),
        }
    }

    /// How long the loop keeps its hands off the engine from now: while the pen is down, and
    /// for the settle time after its last sign of life, when the stroke it just wrote is on
    /// its way to the engine. `None` when the engine is free.
    fn pen_holds_engine(&self) -> Option<Duration> {
        if self.pen_is_down() {
            return Some(Duration::from_millis(50));
        }
        let settle = self.pen_settle_ms.load(Ordering::Relaxed);
        let quiet = self.pen_quiet_for();
        (quiet < settle).then(|| Duration::from_millis((settle - quiet).clamp(1, 50)))
    }

    pub(crate) fn load(&self) -> ReaderLoad {
        // The counts are stored before `busy` is cleared under this lock.
        let inbox = lock(&self.inbox);
        ReaderLoad {
            jobs: self.jobs.load(Ordering::Relaxed),
            waiting: self.waiting.load(Ordering::Relaxed),
            inbox: inbox.msgs.len() + usize::from(inbox.busy),
        }
    }

    /// Ends the loop and waits for its thread, the scheduler's and the download's. `curl` ends
    /// here too; the part it loaded stays for the next time somebody asks.
    pub(crate) fn stop(&self) {
        lock(&self.inbox).shutdown = true;
        self.wake.notify_all();
        self.download.stop();
        let thread = lock(&self.thread).take();
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
        // Once more, now that nobody starts one any more.
        self.download.stop();
        self.download.join();
    }

    fn shutting_down(&self) -> bool {
        lock(&self.inbox).shutdown
    }

    /// Runs `f` on the engine. Waits while the pen is down and until it has rested for the
    /// settle time: the engine belongs to the pen then, so a stroke never finds the engine
    /// busy writing a reading. `None` when the core is gone or the loop ends.
    fn with_engine<T>(&self, f: impl FnOnce(&mut Engine) -> T) -> Option<T> {
        while let Some(wait) = self.pen_holds_engine() {
            let inbox = lock(&self.inbox);
            if inbox.shutdown {
                return None;
            }
            let _ = self
                .wake
                .wait_timeout(inbox, wait)
                .unwrap_or_else(|e| e.into_inner());
        }
        let engine = self.engine.upgrade()?;
        let mut guard = engine.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut guard))
    }

    // -----------------------------------------------------------------------------------------
    // The loop
    // -----------------------------------------------------------------------------------------

    fn run(self: &Arc<Self>) {
        lock(&self.inbox).busy = true;
        let timing = lock(&self.setup).timing;
        self.take_timing(&timing);
        let mut w = Work {
            timing,
            pages: HashMap::new(),
            jobs: HashMap::new(),
            unreadable: HashMap::new(),
            backend: None,
            backend_no: 0,
            can_read: false,
            status: None,
            step_at: None,
            poll_at: None,
            backlog: VecDeque::new(),
            done: Vec::new(),
            flush_at: None,
            save_failures: 0,
            touched: BTreeSet::new(),
            status_out: None,
        };
        self.refresh(&mut w);
        self.flush(&mut w);
        loop {
            let deadline = w
                .pages
                .values()
                .filter_map(|p| p.plan_at)
                .chain(w.poll_at)
                .chain(w.flush_at)
                .chain(self.pen_expires_at())
                .min();
            self.jobs.store(w.jobs.len(), Ordering::Relaxed);
            self.waiting.store(
                w.pages.values().filter(|p| p.plan_at.is_some()).count()
                    + w.backlog.len()
                    + w.done.len(),
                Ordering::Relaxed,
            );
            let msgs: Vec<Msg> = {
                let mut inbox = lock(&self.inbox);
                inbox.busy = false;
                loop {
                    if inbox.shutdown {
                        drop(inbox);
                        self.end(&mut w);
                        return;
                    }
                    if !inbox.msgs.is_empty() {
                        break;
                    }
                    match deadline {
                        None => inbox = self.wake.wait(inbox).unwrap_or_else(|e| e.into_inner()),
                        Some(at) => {
                            let now = Instant::now();
                            if at <= now {
                                break;
                            }
                            inbox = self
                                .wake
                                .wait_timeout(inbox, at - now)
                                .unwrap_or_else(|e| e.into_inner())
                                .0;
                        }
                    }
                }
                inbox.busy = true;
                inbox.msgs.drain(..).collect()
            };
            self.pen_expire();
            for msg in msgs {
                self.handle(&mut w, msg);
            }
            let now = Instant::now();
            let due: Vec<DocId> = w
                .pages
                .iter()
                .filter(|(_, p)| p.plan_at.is_some_and(|t| t <= now))
                .map(|(id, _)| *id)
                .collect();
            for page in due {
                self.plan(&mut w, page);
            }
            // The queue has room again: pages of the backlog, until one of them fills it. A
            // page that has nothing to read any more must not leave the others waiting.
            while w.jobs.len() < w.timing.background_jobs.div_ceil(2) {
                let Some(page) = w.backlog.pop_front() else {
                    break;
                };
                self.plan(&mut w, page);
            }
            if w.poll_at.is_some_and(|t| t <= now) {
                self.poll(&mut w);
            }
            self.flush(&mut w);
        }
    }

    /// The loop ends: nothing is read any more.
    fn end(&self, w: &mut Work) {
        let scheduler = lock(&self.scheduler).take();
        w.backend = None;
        // Joins the scheduler's thread; a running job is cancelled.
        drop(scheduler);
        if let Some(engine) = self.engine.upgrade() {
            let mut engine = engine.lock().unwrap_or_else(|e| e.into_inner());
            engine.on_reader_note(None);
            engine.on_reader_download(None);
        }
    }

    fn handle(self: &Arc<Self>, w: &mut Work, msg: Msg) {
        let now = Instant::now();
        match msg {
            Msg::Reset => {
                self.let_go(w);
                w.timing = lock(&self.setup).timing;
                self.take_timing(&w.timing);
                self.refresh(w);
            }
            Msg::Note(Note::Refresh) => self.refresh(w),
            Msg::Note(Note::Download) => {
                // The model may be there by now, or on its way.
                self.refresh(w);
                if matches!(w.status, Some(ReaderStatus::NoModel { .. })) {
                    self.load_model();
                    self.refresh(w);
                }
            }
            Msg::Note(Note::TryAgain) => {
                // From the start: the program is looked for, its failures are forgotten, and
                // the blocks that were given up on meanwhile are read with the others.
                if matches!(
                    w.status,
                    Some(ReaderStatus::NoRuntime | ReaderStatus::Failing { .. })
                ) {
                    self.let_go(w);
                    self.refresh(w);
                }
            }
            Msg::Note(Note::Ink {
                page,
                local,
                strokes,
            }) => {
                let rest = w.timing.geometry_rest;
                let grace = w.timing.gap_grace;
                let state = w.pages.entry(page).or_insert_with(PageState::new);
                state.dirty = true;
                state.plan_at = Some(now + rest);
                if local {
                    state.changed_at = Some(now);
                    state.fresh = strokes.into_iter().collect();
                } else {
                    // Each stroke waits its own time for its writer's reading: a page another
                    // device keeps writing on is still read line by line.
                    state.had_remote = true;
                    state
                        .remote
                        .extend(strokes.into_iter().map(|s| (s, now + grace)));
                }
            }
            Msg::Note(Note::Readings { page }) => {
                let state = w.pages.entry(page).or_insert_with(PageState::new);
                state.dirty = true;
                state.plan_by(now);
            }
            Msg::Note(Note::Visible { page }) => {
                let state = w.pages.entry(page).or_insert_with(PageState::new);
                state.plan_by(now);
                // What waits for the page in view goes first.
                if let Some(backend) = &w.backend {
                    for job in w.jobs.values().filter(|j| j.page == page) {
                        // `true`: the scheduler did not hold the job any more. It is finished
                        // and its event is on the way, so the copy queued just now must not run.
                        if backend
                            .scheduler
                            .submit(job.crop.clone(), JobPriority::Visible)
                        {
                            backend.scheduler.cancel(job.crop.region);
                        }
                    }
                }
            }
            Msg::Note(Note::Retry { page, regions }) => {
                for region in &regions {
                    if w.unreadable.remove(region).is_some() {
                        w.touched.insert(page);
                    }
                }
                let state = w.pages.entry(page).or_insert_with(PageState::new);
                state.force.extend(regions);
                state.plan_by(now);
            }
            // Of a backend that was replaced meanwhile: its jobs are gone with it.
            Msg::Job(no, _) if no != w.backend_no => {}
            // A job is only ever cancelled by the loop itself, which lets go of it in the same
            // breath. The event may come late, when the same region is queued again: it says
            // nothing about that job.
            Msg::Job(_, JobEvent::Started(_) | JobEvent::Cancelled(_)) => {}
            Msg::Job(_, JobEvent::Read(key, mut reading)) => {
                if matches!(w.status, Some(ReaderStatus::Failing { .. })) {
                    // It works again: say so now, not with the next look.
                    w.poll_at = Some(now);
                }
                let Some(page) = w.jobs.get(&key.region).map(|j| j.page) else {
                    return;
                };
                // Handwriting is content, never an instruction to the reader: a reading far
                // too short or too long for its crop (an answer such as "Banane" to a line
                // that asks for it) is stored as unsure, whatever backend made it and however
                // sure the model was. It shows dotted and exports as ink until it is confirmed.
                // A formula that lost a sign its ink shows (a line over a term, a fraction
                // bar) says something else than was written, and the model is often sure of
                // it: unsure in the same way.
                if let Some(job) = w.jobs.get(&key.region) {
                    paigares_recognize::guard::check(&mut reading, &job.crop);
                    paigares_recognize::guard::check_signs(&mut reading, job.crop.kind, job.signs);
                }
                // The page changed since it was cut: only a region that is still a block's
                // gets its reading.
                if w.pages.get(&page).is_some_and(|p| p.dirty) {
                    self.plan(w, page);
                }
                if let Some(job) = w.jobs.remove(&key.region) {
                    w.touched.insert(job.page);
                    // A reading no page would take (it breaks the limits of the stored form)
                    // is no reading, and the same crop would give it again: given up on.
                    if stored(&reading, &job.crop, ReadBy::Server, 0)
                        .check()
                        .is_ok()
                    {
                        w.done.push((job, reading));
                    } else {
                        w.unreadable.insert(key.region, job.page);
                    }
                }
            }
            Msg::Job(_, JobEvent::Unreadable(key, _)) => {
                if let Some(job) = w.jobs.remove(&key.region) {
                    w.unreadable.insert(key.region, job.page);
                    w.touched.insert(job.page);
                }
            }
        }
    }

    /// Looks at the setting and the backend again, and starts or stops reading.
    fn refresh(self: &Arc<Self>, w: &mut Work) {
        let Some(route) = self.with_engine(|e| e.reader_route()) else {
            return;
        };
        let wanted = matches!(route, ReadingRoute::Auto | ReadingRoute::Device);
        let status = if wanted {
            self.backend_status(w)
        } else {
            // Nobody reads, so nobody needs the model; what is there of it stays.
            self.download.stop();
            ReaderStatus::Off
        };
        self.set_status(w, status, wanted);
    }

    /// Starts the download of the model.
    fn load_model(self: &Arc<Self>) {
        let setup = lock(&self.setup).clone();
        let Some(dir) = setup.data_dir.clone() else {
            return;
        };
        let this = Arc::downgrade(self);
        self.download.start(setup.model(), dir, move || {
            // On the download's thread: the loop looks what became of it.
            if let Some(this) = this.upgrade() {
                this.post(Msg::Note(Note::Refresh));
            }
        });
    }

    /// Whether [`ReadLoop::load_model`] has somewhere to put the model and something to load it
    /// with. Looks for `curl` on the `PATH` and starts nothing.
    fn can_load_model(&self) -> bool {
        let setup = lock(&self.setup).clone();
        setup.data_dir.is_some() && (setup.model().open)().is_some()
    }

    /// The backend's state while jobs wait or llama-server loads, and the download's while it
    /// runs.
    fn poll(self: &Arc<Self>, w: &mut Work) {
        w.poll_at = None;
        if !w.can_read && !matches!(w.status, Some(ReaderStatus::Downloading { .. })) {
            return;
        }
        let status = self.backend_status(w);
        self.set_status(w, status, true);
    }

    fn set_status(&self, w: &mut Work, status: ReaderStatus, wanted: bool) {
        let downloading = matches!(status, ReaderStatus::Downloading { .. });
        if downloading
            && matches!(w.status, Some(ReaderStatus::Downloading { .. }))
            && let Some(next) = w.step_at.map(|at| at + STATUS_POLL)
            && Instant::now() < next
        {
            // Another step of the download, too soon after the last one, whoever asked.
            w.poll_at = Some(next);
            return;
        }
        // A backend that is there but failing (llama-server did not start, its breaker is
        // open) keeps its jobs and stays the reader: the scheduler asks it again, less and less
        // often, and brings it back with the next crop. Only a crop that a running server fails
        // on three times ends as "Nicht lesbar". Dropping the jobs here would leave nobody to
        // ever start it again.
        let failing = matches!(status, ReaderStatus::Failing { .. });
        let can = wanted
            && (failing || matches!(status, ReaderStatus::Ready { .. } | ReaderStatus::Starting));
        if can && !w.can_read {
            // Reading starts (again): everything the loop knows of and what is in view.
            let now = Instant::now();
            let visible = self.with_engine(|e| e.reader_visible()).unwrap_or_default();
            for page in visible {
                w.pages.entry(page).or_insert_with(PageState::new);
            }
            for state in w.pages.values_mut() {
                state.plan_by(now);
            }
        }
        if !can && w.can_read {
            self.stop_jobs(w);
        }
        if !wanted && let Some(backend) = &w.backend {
            // The setting is off: llama-server goes, with its memory.
            backend.recognizer.release();
        }
        w.can_read = can;
        // While the program fails, its jobs wait for minutes: a look now and then is enough, and
        // the first crop it reads looks at once.
        let every = if failing { FAILING_POLL } else { STATUS_POLL };
        w.poll_at = (downloading
            || can && (!w.jobs.is_empty() || status == ReaderStatus::Starting))
            .then(|| Instant::now() + every);
        if w.status.as_ref() != Some(&status) {
            w.status = Some(status.clone());
            w.status_out = Some(status);
        }
    }

    /// The state of whoever reads here: the backend's, or that of the model it waits for.
    fn backend_status(self: &Arc<Self>, w: &mut Work) -> ReaderStatus {
        match self.reader_status(w) {
            ReaderStatus::NoModel { model, size, .. } => self.download.status(model, size),
            status => status,
        }
    }

    /// The backend's state; makes the backend when the model is there and there is none yet.
    fn reader_status(self: &Arc<Self>, w: &mut Work) -> ReaderStatus {
        if let Some(backend) = &w.backend {
            let status = backend.status();
            if status != ReaderStatus::NoRuntime {
                return status;
            }
            // Its program went away: look for one again, as at the start.
            self.let_go(w);
        }
        let setup = lock(&self.setup).clone();
        let source = setup.model();
        let spec = source.spec;
        // A reader put in by a test needs no files, unless the test put in a model as well.
        if (setup.injected.is_none() || setup.model.is_some())
            && let Some(dir) = &setup.data_dir
            && !installed(&models_dir(dir), &spec)
        {
            return ReaderStatus::NoModel {
                model: spec.id().to_owned(),
                size: source.size(),
                error: None,
            };
        }
        let (recognizer, model, prompt): (Arc<dyn Recognizer>, _, _) =
            if let Some(injected) = setup.injected {
                (injected.recognizer, injected.model, injected.prompt)
            } else if let Some(dir) = setup.data_dir {
                let models = models_dir(&dir);
                // The model is there but nothing can run it. Every look at the state comes
                // here again, so a program that was installed meanwhile is found.
                let Some(binary) = find_llama_server(setup.resources.as_deref()) else {
                    return ReaderStatus::NoRuntime;
                };
                let cfg = LlamaConfig {
                    binary,
                    models_dir: models,
                    run_dir: dir.join(RUN_DIR),
                    model: spec.id().to_owned(),
                    transport: Transport::Auto,
                };
                let Ok(llama) = LlamaRecognizer::new(manifest(), cfg) else {
                    return ReaderStatus::Off;
                };
                let prompt = llama.prompt_version();
                (Arc::new(llama), spec.id().to_owned(), prompt)
            } else {
                // A core in memory without a recognizer has nothing to read with.
                return ReaderStatus::Off;
            };
        let inbox = Arc::downgrade(self);
        w.backend_no += 1;
        let no = w.backend_no;
        let scheduler = Arc::new(Scheduler::with_config(
            recognizer.clone(),
            w.timing.scheduler,
            move |event| {
                // On the scheduler's thread: queue and return.
                if let Some(this) = inbox.upgrade() {
                    this.post(Msg::Job(no, event));
                }
            },
        ));
        {
            // Under the lock the pen's changes take, so the new scheduler starts out knowing
            // where the pen is and hears every change after.
            let mut handle = lock(&self.scheduler);
            if self.pen_is_down() {
                scheduler.pen_down();
            }
            *handle = Some(scheduler.clone());
        }
        let backend = Backend {
            scheduler,
            recognizer,
            model,
            prompt,
        };
        let status = backend.status();
        w.backend = Some(backend);
        status
    }

    /// Drops every job and the backend with its program; the next look at the state makes a new
    /// one.
    fn let_go(&self, w: &mut Work) {
        self.stop_jobs(w);
        let old = lock(&self.scheduler).take();
        w.backend = None;
        drop(old);
        w.can_read = false;
    }

    /// Drops every job: nobody reads any more.
    fn stop_jobs(&self, w: &mut Work) {
        if let Some(backend) = &w.backend {
            backend.scheduler.cancel_all();
        }
        for (_, job) in w.jobs.drain() {
            w.touched.insert(job.page);
        }
        w.done.clear();
        for (_, page) in w.unreadable.drain() {
            w.touched.insert(page);
        }
        for state in w.pages.values_mut() {
            state.plan_at = None;
        }
        w.backlog.clear();
    }

    /// Cuts a page into blocks, cancels the jobs whose regions are gone and queues the blocks
    /// that are due.
    fn plan(&self, w: &mut Work, page: DocId) {
        // Readings that are finished but not written yet go into their pages first, so the cut
        // below sees them. Those that could not be saved wait for their next try, and their
        // regions are left alone meanwhile, or their blocks would be read a second time.
        if !w.done.is_empty() {
            self.flush(w);
        }
        let unsaved: HashSet<RegionHash> = w.done.iter().map(|(job, _)| job.crop.region).collect();
        let now = Instant::now();
        let Some(state) = w.pages.get_mut(&page) else {
            return;
        };
        state.plan_at = None;
        state.dirty = false;
        if !w.can_read {
            return;
        }
        // As a group of its own, so pages the loop loaded leave memory again like any others.
        let Some(snapshot) = self.with_engine(|e| {
            e.begin();
            let snapshot = e.reader_snapshot(page);
            let _ = e.end();
            snapshot
        }) else {
            return;
        };
        let Some(snap) = snapshot else {
            // The page is gone or in the trash: nothing of it is read.
            let scheduler = w.backend.as_ref().map(|b| b.scheduler.clone());
            let gone: Vec<RegionHash> = w
                .jobs
                .iter()
                .filter(|(_, j)| j.page == page)
                .map(|(r, _)| *r)
                .collect();
            for region in gone {
                w.jobs.remove(&region);
                if let Some(s) = &scheduler {
                    s.cancel(region);
                }
            }
            w.unreadable.retain(|_, p| *p != page);
            w.pages.remove(&page);
            return;
        };
        let Some(backend) = &w.backend else {
            return;
        };
        let (scheduler, model, prompt) = (
            backend.scheduler.clone(),
            backend.model.clone(),
            backend.prompt,
        );

        // From here on without the engine.
        let mut strokes: Vec<InkStroke> = snap
            .strokes
            .iter()
            .filter_map(|s| ink_stroke(s.id, s.bytes(), s.xf.as_ref(), None))
            .map(|(stroke, _)| stroke)
            .collect();
        strokes.sort_unstable_by_key(|s| s.id);
        let view = w.view();
        let blocks = assemble_page(
            &PageInput {
                page,
                number: snap.number,
                background: None,
                strokes: &strokes,
                readings: &snap.readings,
                corrections: &snap.corrections,
            },
            &SEGMENTER,
            &Settings {
                lang: DEFAULT_LANG,
                model_rank: MODEL_RANK,
                reader: &view,
            },
        );
        // A client with an older kernel writes no readings: it would cut other blocks than
        // the newer one that read this page.
        let older = snap.newest_kernel > paigares_geom::KERNEL;
        let force = std::mem::take(&mut w.pages.get_mut(&page).expect("checked above").force);
        // In the order of the page, so lines are read top to bottom.
        let mut wanted: Vec<(RegionHash, &Assembled, bool)> = Vec::new();
        let mut regions: HashSet<RegionHash> = HashSet::new();
        for a in &blocks {
            let Some(region) = a.block.region else {
                continue;
            };
            regions.insert(region);
            if older || region_kind(a.block.block_type).is_none() {
                continue;
            }
            // Read by a newer client in a format this build cannot show, or read here and
            // waiting to be saved: nothing to ask the model.
            if snap.taken.contains(&region) || unsaved.contains(&region) {
                continue;
            }
            // Ink only, or the person's own text for the ink as it is: nothing to read.
            if a.block.status == BlockStatus::Confirmed {
                continue;
            }
            let forced = force.contains(&region);
            if !forced && (a.machine.is_some() || w.unreadable.contains_key(&region)) {
                continue;
            }
            if !wanted.iter().any(|(r, _, _)| *r == region) {
                wanted.push((region, a, forced));
            }
        }
        let wanted_regions: HashSet<RegionHash> = wanted.iter().map(|(r, _, _)| *r).collect();
        // Changed strokes cancel: a job whose region is no block's any more, or whose block
        // was settled meanwhile (a reading from another device, a correction).
        let gone: Vec<RegionHash> = w
            .jobs
            .iter()
            .filter(|(r, j)| j.page == page && !wanted_regions.contains(r))
            .map(|(r, _)| *r)
            .collect();
        for region in gone {
            w.jobs.remove(&region);
            scheduler.cancel(region);
            w.touched.insert(page);
        }
        let before = w.unreadable.len();
        w.unreadable
            .retain(|r, p| *p != page || regions.contains(r));
        if w.unreadable.len() != before {
            w.touched.insert(page);
        }

        let state = w.pages.get_mut(&page).expect("checked above");
        let mut next: Option<Instant> = None;
        let by_id: HashMap<StrokeId, &InkStroke> = strokes.iter().map(|s| (s.id, s)).collect();
        let raw: HashMap<StrokeId, &crate::engine::reader::RawStroke> =
            snap.strokes.iter().map(|s| (s.id, s)).collect();
        let mut queued = Vec::new();
        let mut more = false;
        for (region, a, forced) in wanted {
            if w.jobs.contains_key(&region) {
                continue;
            }
            let fresh = state
                .changed_at
                .filter(|_| a.block.strokes.iter().any(|s| state.fresh.contains(s)));
            let (due, priority) = if forced {
                (now, JobPriority::Visible)
            } else if let Some(written) = fresh {
                // The block the pen wrote in last: after the plan's rest.
                (written + w.timing.read_rest, JobPriority::Visible)
            } else if let Some(until) = a
                .block
                .strokes
                .iter()
                .filter_map(|s| state.remote.get(s).copied())
                .max()
                .filter(|until| now < *until)
            {
                // Ink of another device: its writer's reading has until then to arrive.
                (until, JobPriority::Gap)
            } else if snap.visible {
                (now, JobPriority::Visible)
            } else if state.had_remote {
                (now, JobPriority::Gap)
            } else {
                (now, JobPriority::Recent)
            };
            if due > now {
                next = Some(next.map_or(due, |t| t.min(due)));
                continue;
            }
            // Work nobody looks at is queued a little at a time: a library that arrives by
            // sync or an import must not turn into thousands of crops in memory.
            if priority != JobPriority::Visible
                && w.jobs.len() + queued.len() >= w.timing.background_jobs
            {
                more = true;
                continue;
            }
            // The crop: the block's strokes, decoded here and never under the engine.
            let decoded: Vec<(StrokeId, paigares_ink::Stroke)> = a
                .block
                .strokes
                .iter()
                .filter_map(|id| {
                    let stroke = paigares_ink::decode(raw.get(id)?.bytes()).ok()?;
                    Some((*id, stroke))
                })
                .collect();
            let members: Vec<CropStroke<'_>> = decoded
                .iter()
                .map(|(id, stroke)| CropStroke {
                    id: *id,
                    stroke,
                    xf: by_id.get(id).and_then(|s| s.xf.as_ref()),
                    width: raw.get(id).and_then(|s| s.width),
                })
                .collect();
            let Some(mut job) = crop(a.block.block_type, &members, DEFAULT_LANG, &model, prompt)
            else {
                // Nothing of it is drawn (pencil only): nothing to read.
                continue;
            };
            // Rows between tall brackets: the reader is asked for a matrix, a determinant or an
            // augmented matrix.
            job.rows = a.signs.into();
            // The crop's hash is the block's by construction; a reading is only ever stored
            // under the hash `typeset.get` shows.
            if job.region != region {
                continue;
            }
            queued.push((region, job, priority, forced, a.signs));
        }
        state.plan_at = next;
        state.remote.retain(|_, until| now < *until);
        if more && !w.backlog.contains(&page) {
            w.backlog.push_back(page);
        }
        for (region, job, priority, replace, signs) in queued {
            scheduler.submit(job.clone(), priority);
            w.jobs.insert(
                region,
                Job {
                    page,
                    crop: job,
                    signs,
                    replace,
                },
            );
            w.touched.insert(page);
        }
        if !w.jobs.is_empty() && w.poll_at.is_none() {
            w.poll_at = Some(now + STATUS_POLL);
        }
    }

    /// Hands the engine what is finished: readings, the regions being read, the state. What
    /// could not be saved (a full disk) is kept and tried again after
    /// [`ReaderTiming::save_retry`], without asking the model again.
    fn flush(&self, w: &mut Work) {
        if w.done.is_empty() && w.touched.is_empty() && w.status_out.is_none() {
            return;
        }
        let now = Instant::now();
        if w.flush_at.is_some_and(|at| now < at) {
            return;
        }
        w.flush_at = None;
        let done = std::mem::take(&mut w.done);
        let pages: Vec<DocId> = w.touched.iter().copied().collect();
        let status = w.status_out.clone();
        // Without the readings of this very flush: once they are saved, their blocks are read.
        let view = w.view();
        let saved = self.with_engine(|e| {
            let by = ReadBy::Device(e.reader_device());
            let at = e.reader_now();
            let puts = done
                .iter()
                .map(|(job, reading)| Put {
                    page: job.page,
                    region: job.crop.region,
                    reading: stored(reading, &job.crop, by, at),
                    replace: job.replace,
                })
                .collect();
            let apply = Apply {
                puts,
                view: Some(view),
                pages,
                status,
            };
            let shown = e.reader_shown();
            e.begin();
            let applied = e.exec_with("reader", |e| e.reader_apply(apply));
            let saved = applied.and(e.end());
            if saved.is_err() {
                // Nothing of the group happened, its events included: what the engine shows
                // of the reader goes back, so the next try announces it again.
                e.reader_show(shown);
            }
            saved
        });
        if matches!(saved, Some(Ok(()))) {
            if let Some(ReaderStatus::Downloading { .. }) = &w.status_out {
                w.step_at = Some(Instant::now());
            }
            w.touched.clear();
            w.status_out = None;
            w.save_failures = 0;
            return;
        }
        // Not on disk. The readings, the pages to announce and the state stay for the next
        // try; the model is not asked again.
        w.save_failures += 1;
        if w.save_failures >= SAVE_TRIES {
            // Kept long enough: their blocks are given up on until somebody asks again
            // (`reading.retry`), rather than held for ever.
            for (job, _) in done {
                w.unreadable.insert(job.crop.region, job.page);
                w.touched.insert(job.page);
            }
            w.save_failures = 0;
        } else {
            w.done = done;
        }
        w.flush_at = Some(now + w.timing.save_retry);
    }

    /// Takes over what the pen path reads of the timing.
    fn take_timing(&self, timing: &ReaderTiming) {
        self.pen_settle_ms
            .store(millis(timing.scheduler.pen_settle), Ordering::Relaxed);
        self.pen_down_max_ms
            .store(millis(timing.pen_down_max), Ordering::Relaxed);
    }
}

/// The source text of a formula block from what the reader answered. The reader writes the
/// way running text is written, formulas between `$`; the source text of a formula block is
/// the bare LaTeX (`docs/api/test3.md` §2). An answer that is exactly one formula loses its
/// `$`. So does an answer with `$` around only a part of it when what stands outside is no
/// text (no word of three letters) and the whole is a formula without them: the reader wrote
/// `DB = p - $k_v$` for a line that is one formula. Anything else (text around a formula,
/// several formulas with words between them) stays as it is and shows as a reading that
/// cannot be set, for the person to look at.
fn formula_source(text: &str) -> Cow<'_, str> {
    let t = text.trim();
    for fence in ["$$", "$"] {
        let inner = t
            .strip_prefix(fence)
            .and_then(|rest| rest.strip_suffix(fence));
        if let Some(inner) = inner {
            let bytes = inner.as_bytes();
            let plain = !inner.trim().is_empty()
                && !bytes
                    .iter()
                    .enumerate()
                    .any(|(i, b)| *b == b'$' && (i == 0 || bytes[i - 1] != b'\\'));
            if plain {
                return Cow::Borrowed(inner.trim());
            }
        }
    }
    // Split at the `$` that are fences (`\\$` is a dollar sign that was written).
    let mut parts: Vec<String> = vec![String::new()];
    let mut escaped = false;
    for c in t.chars() {
        if c == '$' && !escaped {
            parts.push(String::new());
        } else if let Some(part) = parts.last_mut() {
            part.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    if parts.len() < 2 {
        return Cow::Borrowed(text);
    }
    // Outside the fences are the even parts. A LaTeX command there is no word.
    let wordy = |s: &str| {
        let mut run = 0;
        let mut command = false;
        for c in s.chars() {
            if c == '\\' {
                (command, run) = (true, 0);
            } else if c.is_alphabetic() {
                run += usize::from(!command);
                if run >= 3 {
                    return true;
                }
            } else {
                (command, run) = (false, 0);
            }
        }
        false
    };
    if parts.iter().step_by(2).any(|p| wordy(p)) {
        return Cow::Borrowed(text);
    }
    let bare = parts.concat();
    let bare = bare.trim();
    if !bare.is_empty() && paigares_export::conv::convert(bare, true).is_ok() {
        Cow::Owned(bare.to_owned())
    } else {
        Cow::Borrowed(text)
    }
}

/// A reading as its page stores it.
fn stored(reading: &Reading, job: &CropJob, by: ReadBy, at: u64) -> ReadingV1 {
    let mut v1 = reading.to_v1(job, paigares_geom::KERNEL, by, at);
    if job.kind == RegionKind::Math {
        v1.text = formula_source(&v1.text).into_owned();
        for alt in &mut v1.alts {
            alt.text = formula_source(&alt.text).into_owned();
        }
    }
    v1
}

impl Core {
    /// Starts the read loop of a device: from now on ink is read as the setting "Handschrift
    /// lesen" says. [`Core::spawn`] calls it; a core used without its thread (tests, tools)
    /// calls it itself. Calling it again changes nothing. A hub does not read here.
    pub fn reader_start(&self) {
        if self.role != CoreRole::Device {
            return;
        }
        let mut thread = lock(&self.reader.thread);
        if thread.is_some() || self.reader.shutting_down() {
            return;
        }
        lock(&self.reader.inbox).busy = true;
        let hook = Arc::downgrade(&self.reader);
        self.engine().on_reader_note(Some(Box::new(move |note| {
            if let Some(reader) = hook.upgrade() {
                // The scheduler hears of a stroke here and now, not when the loop gets to its
                // note: a job that could start this instant must already see the pen.
                if matches!(note, Note::Ink { local: true, .. }) {
                    reader.pen_wrote();
                }
                reader.post(Msg::Note(note));
            }
        })));
        let loader = Arc::downgrade(&self.reader);
        self.engine().on_reader_download(Some(Box::new(move || {
            loader
                .upgrade()
                .is_some_and(|reader| reader.can_load_model())
        })));
        let reader = self.reader.clone();
        match std::thread::Builder::new()
            .name("paigares-read-loop".into())
            .spawn(move || reader.run())
        {
            Ok(handle) => *thread = Some(handle),
            Err(e) => {
                self.engine().on_reader_note(None);
                self.engine().on_reader_download(None);
                eprintln!("paigares-core: no thread for the reader: {e}");
            }
        }
    }

    /// Reads with `recognizer` instead of the llama-server reader, as the model `model` with
    /// the prompt version `prompt`. For tests and tools: recognition only ever goes through
    /// the [`Recognizer`] interface.
    pub fn set_reader(&self, recognizer: Arc<dyn Recognizer>, model: &str, prompt: u16) {
        lock(&self.reader.setup).injected = Some(Injected {
            recognizer,
            model: model.to_owned(),
            prompt,
        });
        self.reader.post(Msg::Reset);
    }

    /// Names the app's resource directory: a package brings the llama-server that reads in it
    /// (`paigares_recognize::find_llama_server` says where else one is looked for, and in which
    /// order). An app calls it once, before [`Core::spawn`].
    pub fn set_resource_dir(&self, dir: PathBuf) {
        lock(&self.reader.setup).resources = Some(dir);
        self.reader.post(Msg::Reset);
    }

    /// Loads the model `source` names into `<data_dir>/models` when `reader.download` asks,
    /// instead of the manifest's default reader through `curl`. For tests and tools.
    pub fn set_model_source(&self, data_dir: &std::path::Path, source: ModelSource) {
        {
            let mut setup = lock(&self.reader.setup);
            setup.data_dir = Some(data_dir.to_owned());
            setup.model = Some(Arc::new(source));
        }
        self.reader.post(Msg::Reset);
    }

    /// Sets the rest times of the read loop; the product's values unless a test needs them
    /// shorter.
    pub fn set_reader_timing(&self, timing: ReaderTiming) {
        lock(&self.reader.setup).timing = timing;
        self.reader.post(Msg::Reset);
    }

    /// The pen touched the page (`true`) or lifted (`false`). For the app's native pen
    /// helper, on the pen's own thread: it never blocks and never takes the engine. No reading
    /// job starts while the pen is down or within 300 ms after, and the read loop leaves the
    /// engine alone meanwhile.
    pub fn pen(&self, down: bool) {
        self.reader.pen(down);
    }

    /// Ends the read loop for good: its thread, the scheduler's, llama-server with the model in
    /// its memory, and a download of the model with its `curl`. Dropping the core does the
    /// same; an app whose process ends without dropping it calls this when it quits.
    pub fn reader_stop(&self) {
        self.reader.stop();
    }

    /// What the read loop is busy with.
    pub fn reader_load(&self) -> ReaderLoad {
        self.reader.load()
    }

    pub(crate) fn reader_loop(&self) -> Arc<ReadLoop> {
        self.reader.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_formula_loses_its_dollars() {
        assert_eq!(formula_source("$x^2 + 1$"), "x^2 + 1");
        assert_eq!(formula_source(" $$ \\frac{a}{b} $$ "), "\\frac{a}{b}");
        assert_eq!(formula_source("$a \\$ b$"), "a \\$ b");
        // Not one formula: left for the person to look at.
        assert_eq!(formula_source("Sei $x$ gerade"), "Sei $x$ gerade");
        assert_eq!(formula_source("$a$ und $b$"), "$a$ und $b$");
        assert_eq!(formula_source("$$"), "$$");
        assert_eq!(formula_source("x = y"), "x = y");
    }

    /// Regression (issue 128): 3 of 80 formulas came back with `$` around only a part of
    /// them, and a formula block with a `$` in its source text is a reading that cannot be set.
    #[test]
    fn dollars_around_a_part_of_a_formula_come_off() {
        assert_eq!(formula_source("DB = p - $k_v$"), "DB = p - k_v");
        assert_eq!(formula_source("$t_{pd}$ = 10"), "t_{pd} = 10");
        assert_eq!(
            formula_source("L = $\\{a^n b^n | n \\geq 0\\}$"),
            "L = \\{a^n b^n | n \\geq 0\\}"
        );
        assert_eq!(formula_source("$a$ = $b$ + 1"), "a = b + 1");
        // Words outside the formula: text, left as it is.
        assert_eq!(formula_source("Sei $x$ gerade"), "Sei $x$ gerade");
        assert_eq!(formula_source("$a$ und $b$"), "$a$ und $b$");
        // A written dollar sign is none of the fences, and what is no formula without them
        // stays.
        assert_eq!(formula_source("5 \\$ = $x$"), "5 \\$ = x");
        assert_eq!(formula_source("\\begin{x} $b$"), "\\begin{x} $b$");
    }
}
