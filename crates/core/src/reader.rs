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
//! llama-server itself starts with the first crop.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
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

/// The directory of the reader's socket, log and pid file inside the data directory.
const RUN_DIR: &str = "reader";
/// While jobs wait or llama-server loads, the reader's state is looked at this often.
const STATUS_POLL: Duration = Duration::from_millis(500);
/// A pen contact that was never ended counts as over after this long, so a lost "up" cannot
/// hold the reader for ever.
const PEN_DOWN_MAX: Duration = Duration::from_secs(30);
/// [`ReadLoop::pen_since`] before the pen's first sign of life.
const NEVER: u64 = u64::MAX;

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// After a failed save the pages concerned are looked at again after this long.
const RETRY_SAVE: Duration = Duration::from_secs(30);

/// The rest times of the read loop; the defaults are the plan's.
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
}

impl Default for ReaderTiming {
    fn default() -> ReaderTiming {
        ReaderTiming {
            geometry_rest: Duration::from_millis(300),
            read_rest: Duration::from_millis(QUIET_BEFORE_READING_MS),
            gap_grace: Duration::from_secs(120),
            scheduler: SchedulerConfig::default(),
        }
    }
}

/// What the read loop is busy with, for tests and status lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReaderLoad {
    /// Jobs queued or running.
    pub jobs: usize,
    /// Pages that wait for a rest time to pass.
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
    Job(JobEvent),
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
}

/// What the loop reads with.
struct Backend {
    scheduler: Arc<Scheduler>,
    /// The llama-server reader; `None` for a recognizer that was put in.
    llama: Option<Arc<LlamaRecognizer>>,
    model: String,
    prompt: u16,
}

impl Backend {
    fn status(&self) -> ReaderStatus {
        match &self.llama {
            Some(llama) => llama.reader_status(),
            None => ReaderStatus::Ready {
                model: self.model.clone(),
                server: false,
            },
        }
    }
}

/// What the loop knows about a page.
struct PageState {
    /// When this device's pen last changed it; `None` when it never did in this run.
    changed_at: Option<Instant>,
    /// The strokes of that change: the block that holds one of them is still being written.
    fresh: HashSet<StrokeId>,
    /// Until when ink from another device waits for that device's reading.
    remote_until: Option<Instant>,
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
            remote_until: None,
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
    /// The loop reads: the setting is on and the backend is there.
    can_read: bool,
    /// The state last handed to the engine.
    status: Option<ReaderStatus>,
    poll_at: Option<Instant>,
    /// Pages with more background work than [`BACKGROUND_JOBS_MAX`] let in.
    backlog: VecDeque<DocId>,
    /// Finished jobs whose readings are not written yet.
    done: Vec<(Job, Reading)>,
    /// Pages whose blocks changed their standing with the reader.
    touched: BTreeSet<DocId>,
    status_out: Option<ReaderStatus>,
}

impl Work {
    fn view(&self) -> ReaderView {
        ReaderView {
            reading: self.jobs.keys().copied().collect(),
            unreadable: self.unreadable.keys().copied().collect(),
        }
    }
}

/// The read loop of one core.
pub(crate) struct ReadLoop {
    engine: Weak<Mutex<Engine>>,
    inbox: Mutex<Inbox>,
    wake: Condvar,
    /// The scheduler, for the pen path: held only to clone or replace the handle.
    scheduler: Mutex<Option<Arc<Scheduler>>>,
    pen_down: AtomicBool,
    /// Milliseconds since `epoch` of the pen's last sign of life: it went down, it lifted, or
    /// a stroke of it arrived. [`NEVER`] before the first.
    pen_since: AtomicU64,
    /// How long after that the engine is left to the pen, in ms (the scheduler's settle time).
    pen_settle_ms: AtomicU64,
    /// A native pen helper reports the contact; strokes are no longer taken for it.
    pen_reported: AtomicBool,
    epoch: Instant,
    setup: Mutex<Setup>,
    thread: Mutex<Option<JoinHandle<()>>>,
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
            pen_reported: AtomicBool::new(false),
            epoch: Instant::now(),
            setup: Mutex::new(Setup {
                data_dir,
                ..Setup::default()
            }),
            thread: Mutex::new(None),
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
    /// Never blocks: two atomics and the scheduler's own short lock.
    pub(crate) fn pen(&self, down: bool) {
        self.pen_reported.store(true, Ordering::Relaxed);
        self.pen_since.store(self.now_ms(), Ordering::Relaxed);
        self.pen_down.store(down, Ordering::Release);
        // Under the handle's lock, not on a clone: the pen's thread must never be the one that
        // drops the last handle, which waits for the scheduler's thread.
        if let Some(scheduler) = lock(&self.scheduler).as_ref() {
            if down {
                scheduler.pen_down();
            } else {
                scheduler.pen_up();
            }
        }
        if !down {
            self.wake.notify_all();
        }
    }

    /// Whether the pen is on the page right now, as far as anybody told.
    fn pen_is_down(&self) -> bool {
        self.pen_down.load(Ordering::Acquire) && self.pen_quiet_for() < millis(PEN_DOWN_MAX)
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

    /// Ends the loop and waits for its thread and the scheduler's.
    pub(crate) fn stop(&self) {
        lock(&self.inbox).shutdown = true;
        self.wake.notify_all();
        let thread = lock(&self.thread).take();
        if let Some(thread) = thread
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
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
        self.pen_settle_ms
            .store(millis(timing.scheduler.pen_settle), Ordering::Relaxed);
        let mut w = Work {
            timing,
            pages: HashMap::new(),
            jobs: HashMap::new(),
            unreadable: HashMap::new(),
            backend: None,
            can_read: false,
            status: None,
            poll_at: None,
            backlog: VecDeque::new(),
            done: Vec::new(),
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
                .min();
            self.jobs.store(w.jobs.len(), Ordering::Relaxed);
            self.waiting.store(
                w.pages.values().filter(|p| p.plan_at.is_some()).count() + w.backlog.len(),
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
            // The queue has room again: the next page of the backlog.
            if w.jobs.len() < BACKGROUND_JOBS_MAX / 2
                && let Some(page) = w.backlog.pop_front()
            {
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
            engine
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .on_reader_note(None);
        }
    }

    fn handle(self: &Arc<Self>, w: &mut Work, msg: Msg) {
        let now = Instant::now();
        match msg {
            Msg::Reset => {
                self.stop_jobs(w);
                let old = lock(&self.scheduler).take();
                w.backend = None;
                drop(old);
                w.timing = lock(&self.setup).timing;
                self.pen_settle_ms
                    .store(millis(w.timing.scheduler.pen_settle), Ordering::Relaxed);
                w.can_read = false;
                self.refresh(w);
            }
            Msg::Note(Note::Refresh) => self.refresh(w),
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
                    // Without a pen helper, a stroke that arrives is the pen having lifted.
                    if !self.pen_reported.load(Ordering::Relaxed) {
                        self.pen_since.store(self.now_ms(), Ordering::Relaxed);
                        if let Some(backend) = &w.backend {
                            backend.scheduler.pen_down();
                            backend.scheduler.pen_up();
                        }
                    }
                } else {
                    state.remote_until = Some(now + grace);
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
                        backend
                            .scheduler
                            .submit(job.crop.clone(), JobPriority::Visible);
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
            Msg::Job(JobEvent::Started(_)) => {}
            Msg::Job(JobEvent::Read(key, reading)) => {
                let Some(page) = w.jobs.get(&key.region).map(|j| j.page) else {
                    return;
                };
                // The page changed since it was cut: only a region that is still a block's
                // gets its reading.
                if w.pages.get(&page).is_some_and(|p| p.dirty) {
                    self.plan(w, page);
                }
                if let Some(job) = w.jobs.remove(&key.region) {
                    w.touched.insert(job.page);
                    w.done.push((job, reading));
                }
            }
            Msg::Job(JobEvent::Unreadable(key, _)) => {
                if let Some(job) = w.jobs.remove(&key.region) {
                    w.unreadable.insert(key.region, job.page);
                    w.touched.insert(job.page);
                }
            }
            Msg::Job(JobEvent::Cancelled(key)) => {
                // A job the loop cancelled itself is gone from `jobs` already.
                if let Some(job) = w.jobs.remove(&key.region) {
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
            ReaderStatus::Off
        };
        self.set_status(w, status, wanted);
    }

    /// The backend's state while jobs wait or llama-server loads.
    fn poll(self: &Arc<Self>, w: &mut Work) {
        w.poll_at = None;
        if !w.can_read {
            return;
        }
        let status = self.backend_status(w);
        self.set_status(w, status, true);
    }

    fn set_status(&self, w: &mut Work, status: ReaderStatus, wanted: bool) {
        let can = wanted && matches!(status, ReaderStatus::Ready { .. } | ReaderStatus::Starting);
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
        if !wanted && let Some(llama) = w.backend.as_ref().and_then(|b| b.llama.as_ref()) {
            // The setting is off: llama-server goes, with its memory.
            llama.stop();
        }
        w.can_read = can;
        w.poll_at = (can && (!w.jobs.is_empty() || status == ReaderStatus::Starting))
            .then(|| Instant::now() + STATUS_POLL);
        if w.status.as_ref() != Some(&status) {
            w.status = Some(status.clone());
            w.status_out = Some(status);
        }
    }

    /// The backend's state; makes the backend when the model is there and there is none yet.
    fn backend_status(self: &Arc<Self>, w: &mut Work) -> ReaderStatus {
        if let Some(backend) = &w.backend {
            return backend.status();
        }
        let setup = lock(&self.setup).clone();
        let (recognizer, llama, model, prompt): (Arc<dyn Recognizer>, _, _, _) =
            if let Some(injected) = setup.injected {
                (injected.recognizer, None, injected.model, injected.prompt)
            } else if let Some(dir) = setup.data_dir {
                let spec = manifest().default_reader();
                let models = models_dir(&dir);
                if !installed(&models, &spec) {
                    return ReaderStatus::NoModel {
                        model: spec.id().to_owned(),
                        size: spec.files().iter().map(|f| f.size).sum(),
                    };
                }
                // The model is there but nothing can run it: nobody reads.
                let Some(binary) = find_llama_server(None) else {
                    return ReaderStatus::Off;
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
                let llama = Arc::new(llama);
                let prompt = llama.prompt_version();
                (
                    llama.clone() as Arc<dyn Recognizer>,
                    Some(llama),
                    spec.id().to_owned(),
                    prompt,
                )
            } else {
                // A core in memory without a recognizer has nothing to read with.
                return ReaderStatus::Off;
            };
        let inbox = Arc::downgrade(self);
        let scheduler = Arc::new(Scheduler::with_config(
            recognizer,
            w.timing.scheduler,
            move |event| {
                // On the scheduler's thread: queue and return.
                if let Some(this) = inbox.upgrade() {
                    this.post(Msg::Job(event));
                }
            },
        ));
        if self.pen_is_down() {
            scheduler.pen_down();
        }
        *lock(&self.scheduler) = Some(scheduler.clone());
        let backend = Backend {
            scheduler,
            llama,
            model,
            prompt,
        };
        let status = backend.status();
        w.backend = Some(backend);
        status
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
        // Readings that are finished but not written yet go into their pages first: the cut
        // below must see them, or their blocks would be queued a second time.
        if !w.done.is_empty() {
            self.flush(w);
        }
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
            } else if let Some(until) = state.remote_until.filter(|t| now < *t) {
                (until, JobPriority::Gap)
            } else if snap.visible {
                (now, JobPriority::Visible)
            } else if state.remote_until.is_some() {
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
                && w.jobs.len() + queued.len() >= BACKGROUND_JOBS_MAX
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
            let Some(job) = crop(a.block.block_type, &members, DEFAULT_LANG, &model, prompt) else {
                // Nothing of it is drawn (pencil only): nothing to read.
                continue;
            };
            // The crop's hash is the block's by construction; a reading is only ever stored
            // under the hash `typeset.get` shows.
            if job.region != region {
                continue;
            }
            queued.push((region, job, priority, forced));
        }
        state.plan_at = next;
        if more && !w.backlog.contains(&page) {
            w.backlog.push_back(page);
        }
        for (region, job, priority, replace) in queued {
            scheduler.submit(job.clone(), priority);
            w.jobs.insert(
                region,
                Job {
                    page,
                    crop: job,
                    replace,
                },
            );
            w.touched.insert(page);
        }
        if !w.jobs.is_empty() && w.poll_at.is_none() {
            w.poll_at = Some(now + STATUS_POLL);
        }
    }

    /// Hands the engine what is finished: readings, the regions being read, the state.
    fn flush(&self, w: &mut Work) {
        if w.done.is_empty() && w.touched.is_empty() && w.status_out.is_none() {
            return;
        }
        let done = std::mem::take(&mut w.done);
        let pages: Vec<DocId> = std::mem::take(&mut w.touched).into_iter().collect();
        let status = w.status_out.take();
        let view = w.view();
        let put_pages: Vec<DocId> = done.iter().map(|(job, _)| job.page).collect();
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
            e.begin();
            let applied = e.exec_with("reader", |e| e.reader_apply(apply));
            let ended = e.end();
            applied.and(ended)
        });
        if !matches!(saved, Some(Ok(()))) {
            // The readings are not on disk (a full disk, say): their pages are looked at
            // again later and read anew.
            let later = Instant::now() + RETRY_SAVE;
            for page in put_pages {
                if let Some(state) = w.pages.get_mut(&page) {
                    state.plan_by(later);
                }
            }
        }
    }
}

/// The source text of a formula block from what the reader answered. The reader writes the
/// way running text is written, formulas between `$`; the source text of a formula block is
/// the bare LaTeX (`docs/api/test3.md` §2). An answer that is exactly one formula loses its
/// `$`; anything else (text around a formula, several formulas) stays as it is and shows as
/// a reading that cannot be set, for the person to look at.
fn formula_source(text: &str) -> &str {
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
                return inner.trim();
            }
        }
    }
    text
}

/// A reading as its page stores it.
fn stored(reading: &Reading, job: &CropJob, by: ReadBy, at: u64) -> ReadingV1 {
    let mut v1 = reading.to_v1(job, paigares_geom::KERNEL, by, at);
    if job.kind == RegionKind::Math {
        v1.text = formula_source(&v1.text).to_owned();
        for alt in &mut v1.alts {
            alt.text = formula_source(&alt.text).to_owned();
        }
    }
    v1
}

/// Most jobs queued at a time for pages nobody looks at; the rest of such pages waits in the
/// loop's backlog, without crops.
const BACKGROUND_JOBS_MAX: usize = 32;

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
                reader.post(Msg::Note(note));
            }
        })));
        let reader = self.reader.clone();
        match std::thread::Builder::new()
            .name("paigares-read-loop".into())
            .spawn(move || reader.run())
        {
            Ok(handle) => *thread = Some(handle),
            Err(e) => {
                self.engine().on_reader_note(None);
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
}
