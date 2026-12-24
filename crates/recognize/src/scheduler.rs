//! The reading queue of one machine (architecture §8, ADR-0012).
//!
//! One job runs at a time on a CPU, whatever the model. Jobs on a visible page come first, a
//! waiting job rises one level every ten minutes, and within a level the oldest goes first. No
//! job starts while the pen is down or within 300 ms after it lifted; a job that is already
//! running finishes (llama-server runs at nice 10 on half the cores during a pen session). A
//! failed job is tried twice more with a growing pause, then the region is reported as
//! unreadable; other jobs run during the pause, so a poison crop never blocks the queue.
//!
//! The key of a job is the region hash plus the model. Submitting a key again only updates its
//! priority; cancelling a region (its strokes changed) drops the queued job or closes the
//! connection of the running one.
//!
//! Round robin across people and several slots on a GPU belong to the home server's reader and
//! are not built yet: v1.0 reads for one owner on a CPU.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, JoinHandle, Thread};
use std::time::{Duration, Instant};

use paigares_model::CancelToken;
use paigares_model::RegionHash;

use crate::{
    BoxFuture, CropJob, JobPriority, MAX_RETRIES, PEN_SETTLE_MS, Reading, RecError, Recognizer,
};

/// Without the pen for this long, the pen session is over and the reader may use every core.
pub const PEN_SESSION_IDLE_MS: u64 = 120_000;
/// The pause before the first retry; each further retry waits four times as long.
pub const RETRY_BASE_MS: u64 = 500;

/// While the backend is not available (no model files, breaker open), the queue rests this
/// long between tries.
pub const UNAVAILABLE_PAUSE_MS: u64 = 5_000;

/// The longest the queue rests between two tries of a backend that stays away.
pub const UNAVAILABLE_PAUSE_MAX_MS: u64 = 10 * 60_000;

/// Drives a future to its end on the calling thread.
pub fn block_on<T>(mut fut: BoxFuture<'_, T>) -> T {
    struct Unpark(Thread, AtomicBool);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.1.store(true, Ordering::Release);
            self.0.unpark();
        }
    }
    let state = Arc::new(Unpark(thread::current(), AtomicBool::new(false)));
    let waker = Waker::from(state.clone());
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(value) = fut.as_mut().poll(&mut cx) {
            return value;
        }
        while !state.1.swap(false, Ordering::AcqRel) {
            thread::park();
        }
    }
}

/// What identifies a reading job.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JobKey {
    /// The region input hash.
    pub region: RegionHash,
    /// The model id.
    pub model: String,
}

impl JobKey {
    fn of(job: &CropJob) -> JobKey {
        JobKey {
            region: job.region,
            model: job.model.clone(),
        }
    }
}

/// What happened to a job. Called on the scheduler's thread (or the caller's, for a job
/// cancelled while it waited): keep the handler short and never call the scheduler from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobEvent {
    /// The model started on the crop.
    Started(JobKey),
    /// The crop was read.
    Read(JobKey, Reading),
    /// The crop could not be read: the model's output was unusable, or the job failed three
    /// times. Shown as "Nicht lesbar".
    Unreadable(JobKey, RecError),
    /// The job was cancelled before it produced a reading.
    Cancelled(JobKey),
}

/// The scheduler's timing; the defaults are the plan's numbers.
#[derive(Clone, Copy, Debug)]
pub struct SchedulerConfig {
    /// No start for this long after the pen lifted.
    pub pen_settle: Duration,
    /// The pen session ends after this long without the pen.
    pub pen_session_idle: Duration,
    /// The pause before the first retry.
    pub retry_base: Duration,
    /// How long the queue rests when the backend is not available for the second time in a row;
    /// each further time twice as long, up to [`UNAVAILABLE_PAUSE_MAX_MS`]. The first time may
    /// be a hiccup and rests [`SchedulerConfig::retry_base`] only.
    pub unavailable_pause: Duration,
}

impl Default for SchedulerConfig {
    fn default() -> SchedulerConfig {
        SchedulerConfig {
            pen_settle: Duration::from_millis(PEN_SETTLE_MS),
            pen_session_idle: Duration::from_millis(PEN_SESSION_IDLE_MS),
            retry_base: Duration::from_millis(RETRY_BASE_MS),
            unavailable_pause: Duration::from_millis(UNAVAILABLE_PAUSE_MS),
        }
    }
}

/// A snapshot for the reader's status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulerStatus {
    /// Jobs waiting, including those pausing before a retry.
    pub queued: usize,
    /// The job the model is working on.
    pub running: Option<JobKey>,
    /// The pen is down.
    pub pen_down: bool,
}

struct Entry {
    job: CropJob,
    priority: JobPriority,
    enqueued: Instant,
    /// Failed attempts so far.
    failures: u8,
    not_before: Instant,
    seq: u64,
}

#[derive(Default)]
struct State {
    queue: Vec<Entry>,
    running: Option<(JobKey, CancelToken)>,
    pen_down: bool,
    last_pen: Option<Instant>,
    /// The recognizer was told that a pen session is on.
    session_told: bool,
    shutdown: bool,
    seq: u64,
    /// The backend was not available: nothing starts before this.
    paused_until: Option<Instant>,
    /// How often in a row the backend was not available.
    unavailable: u32,
}

type Handler = Box<dyn Fn(JobEvent) + Send + Sync>;

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    recognizer: Arc<dyn Recognizer>,
    on_event: Handler,
    cfg: SchedulerConfig,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The reading queue with its worker thread.
pub struct Scheduler {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Scheduler {
    /// Starts the queue on `recognizer` with the plan's timing. `on_event` hears about every
    /// job.
    pub fn start(
        recognizer: Arc<dyn Recognizer>,
        on_event: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Scheduler {
        Scheduler::with_config(recognizer, SchedulerConfig::default(), on_event)
    }

    /// Starts the queue with explicit timing.
    pub fn with_config(
        recognizer: Arc<dyn Recognizer>,
        cfg: SchedulerConfig,
        on_event: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Scheduler {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            recognizer,
            on_event: Box::new(on_event),
            cfg,
        });
        let for_worker = shared.clone();
        let worker = thread::Builder::new()
            .name("paigares-reader".into())
            .spawn(move || work(&for_worker))
            .expect("the reader thread starts");
        Scheduler {
            shared,
            worker: Some(worker),
        }
    }

    /// Queues a crop, or updates the priority of the job with the same region and model. A job
    /// that is already running is left alone. Returns whether the job is new.
    pub fn submit(&self, job: CropJob, priority: JobPriority) -> bool {
        let key = JobKey::of(&job);
        let mut state = self.shared.lock();
        // A running job that was cancelled is only winding down: the same key may queue again.
        let running = state
            .running
            .as_ref()
            .is_some_and(|(k, token)| *k == key && !token.is_cancelled());
        if state.shutdown || running {
            return false;
        }
        if let Some(entry) = state.queue.iter_mut().find(|e| JobKey::of(&e.job) == key) {
            entry.priority = priority;
            drop(state);
            self.shared.wake.notify_all();
            return false;
        }
        let now = Instant::now();
        state.seq += 1;
        let seq = state.seq;
        state.queue.push(Entry {
            job,
            priority,
            enqueued: now,
            failures: 0,
            not_before: now,
            seq,
        });
        drop(state);
        self.shared.wake.notify_all();
        true
    }

    /// Cancels every job of a region: its strokes changed, so its hash is gone. A queued job is
    /// dropped; a running one has its connection closed.
    pub fn cancel(&self, region: RegionHash) {
        self.cancel_where(|key| key.region == region);
    }

    /// Cancels everything, for example when the notebook closes.
    pub fn cancel_all(&self) {
        self.cancel_where(|_| true);
    }

    fn cancel_where(&self, gone: impl Fn(&JobKey) -> bool) {
        let mut dropped = Vec::new();
        {
            let mut state = self.shared.lock();
            state.queue.retain(|e| {
                let key = JobKey::of(&e.job);
                let hit = gone(&key);
                if hit {
                    dropped.push(key);
                }
                !hit
            });
            if let Some((key, token)) = &state.running
                && gone(key)
            {
                // the worker reports it when the read returns
                token.cancel();
            }
        }
        for key in dropped {
            (self.shared.on_event)(JobEvent::Cancelled(key));
        }
    }

    /// The pen touched the page: no job starts until [`PEN_SETTLE_MS`] after
    /// [`Scheduler::pen_up`]. Cheap and never blocks on the model: safe on the pen path.
    pub fn pen_down(&self) {
        let mut state = self.shared.lock();
        state.pen_down = true;
        state.last_pen = Some(Instant::now());
        if !state.session_told {
            state.session_told = true;
            // under the lock, so "began" and "over" reach the recognizer in order
            self.shared.recognizer.pen_session(true);
        }
    }

    /// The pen lifted.
    pub fn pen_up(&self) {
        let mut state = self.shared.lock();
        state.pen_down = false;
        state.last_pen = Some(Instant::now());
        drop(state);
        self.shared.wake.notify_all();
    }

    /// Queue length, running job and pen state.
    pub fn status(&self) -> SchedulerStatus {
        let state = self.shared.lock();
        SchedulerStatus {
            queued: state.queue.len(),
            running: state.running.as_ref().map(|(k, _)| k.clone()),
            pen_down: state.pen_down,
        }
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        {
            let mut state = self.shared.lock();
            state.shutdown = true;
            state.queue.clear();
            if let Some((_, token)) = &state.running {
                token.cancel();
            }
        }
        self.shared.wake.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// How long the queue rests after the backend was not available `times` times in a row.
fn rest(cfg: &SchedulerConfig, times: u32) -> Duration {
    if times <= 1 {
        return cfg.retry_base;
    }
    cfg.unavailable_pause
        .saturating_mul(1 << (times - 2).min(16))
        .min(Duration::from_millis(UNAVAILABLE_PAUSE_MAX_MS))
}

/// The pause before retry number `failures` (1 or 2): the base, four times the base, each with
/// up to a quarter added. The jitter comes from the region hash: it only has to keep several
/// machines from retrying in step.
fn backoff(base: Duration, failures: u8, region: &RegionHash) -> Duration {
    let factor = 4u32.saturating_pow(u32::from(failures.saturating_sub(1)));
    let pause = base.saturating_mul(factor);
    pause + pause.mul_f64(f64::from(region.0[usize::from(failures) % 16]) / 1024.0)
}

/// What the worker should do next.
enum Next {
    Run(Entry),
    Wait(Option<Duration>),
}

fn next(state: &mut State, cfg: &SchedulerConfig, now: Instant) -> Next {
    let mut wait: Option<Duration> = None;
    let mut sooner = |d: Duration| wait = Some(wait.map_or(d, |w: Duration| w.min(d)));
    let settled_at = state.last_pen.map(|t| t + cfg.pen_settle);
    let pen_blocks = state.pen_down || settled_at.is_some_and(|t| now < t);
    if !state.pen_down
        && let Some(t) = settled_at
        && now < t
    {
        sooner(t - now);
    }
    if state.session_told
        && !state.pen_down
        && let Some(last) = state.last_pen
    {
        let ends = last + cfg.pen_session_idle;
        if now < ends {
            sooner(ends - now);
        }
    }
    let paused = state.paused_until.is_some_and(|t| now < t);
    if let Some(t) = state.paused_until
        && now < t
    {
        sooner(t - now);
    }
    let mut best: Option<usize> = None;
    for (i, e) in state.queue.iter().enumerate() {
        if e.not_before > now {
            sooner(e.not_before - now);
            continue;
        }
        let rank = |e: &Entry| {
            let waited =
                u64::try_from(now.duration_since(e.enqueued).as_millis()).unwrap_or(u64::MAX);
            // Waiting lifts background work to just below the visible page, never onto it.
            let level = match e.priority {
                JobPriority::Visible => JobPriority::Visible,
                other => other.aged(waited).max(JobPriority::Recent),
            };
            (level, e.seq)
        };
        if best.is_none_or(|b| rank(e) < rank(&state.queue[b])) {
            best = Some(i);
        }
    }
    match best {
        Some(i) if !pen_blocks && !paused => Next::Run(state.queue.swap_remove(i)),
        _ => Next::Wait(wait),
    }
}

fn work(shared: &Shared) {
    let mut state = shared.lock();
    loop {
        if state.shutdown {
            return;
        }
        let now = Instant::now();
        // the pen session ends after two minutes without the pen
        if state.session_told
            && !state.pen_down
            && state
                .last_pen
                .is_none_or(|t| now.duration_since(t) >= shared.cfg.pen_session_idle)
        {
            state.session_told = false;
            // under the lock, as in `pen_down`
            shared.recognizer.pen_session(false);
            continue;
        }
        let mut entry = match next(&mut state, &shared.cfg, now) {
            Next::Run(entry) => entry,
            Next::Wait(Some(pause)) => {
                state = shared
                    .wake
                    .wait_timeout(state, pause)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
                continue;
            }
            Next::Wait(None) => {
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
        };
        let key = JobKey::of(&entry.job);
        let cancel = CancelToken::new();
        state.running = Some((key.clone(), cancel.clone()));
        drop(state);

        (shared.on_event)(JobEvent::Started(key.clone()));
        let result = block_on(shared.recognizer.read(entry.job.clone(), cancel.clone()));

        state = shared.lock();
        state.running = None;
        if !matches!(result, Err(RecError::Unavailable(_) | RecError::Cancelled)) {
            state.unavailable = 0;
        }
        let event = match result {
            _ if cancel.is_cancelled() => Some(JobEvent::Cancelled(key)),
            Ok(reading) => Some(JobEvent::Read(key, reading)),
            Err(RecError::Cancelled) => Some(JobEvent::Cancelled(key)),
            // The crop is not at fault: keep it as it is and rest the whole queue for a while.
            Err(RecError::Unavailable(_)) if !state.shutdown => {
                state.unavailable = state.unavailable.saturating_add(1);
                state.paused_until = Some(Instant::now() + rest(&shared.cfg, state.unavailable));
                state.queue.push(entry);
                None
            }
            // the same crop gives the same output: no retry
            Err(RecError::Unusable) => Some(JobEvent::Unreadable(key, RecError::Unusable)),
            Err(e) if entry.failures >= MAX_RETRIES => Some(JobEvent::Unreadable(key, e)),
            Err(_) if state.shutdown => None,
            Err(_) => {
                entry.failures += 1;
                entry.not_before =
                    Instant::now() + backoff(shared.cfg.retry_base, entry.failures, &key.region);
                state.queue.push(entry);
                None
            }
        };
        if let Some(event) = event {
            drop(state);
            (shared.on_event)(event);
            state = shared.lock();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::mpsc::{Receiver, channel};

    use paigares_model::Accel;
    use paigares_model::{Lang, RegionKind};

    use crate::RecognizerInfo;

    /// A recognizer driven by the test: each read takes the next scripted result; `Hold` blocks
    /// until the test releases it or the job is cancelled.
    #[derive(Default)]
    struct Scripted {
        script: Mutex<VecDeque<Step>>,
        release: Mutex<bool>,
        released: Condvar,
        pen_sessions: Mutex<Vec<bool>>,
        started_at: Mutex<Vec<(u8, Instant)>>,
    }

    enum Step {
        Answer(Result<Reading, RecError>),
        Hold,
    }

    fn reading(text: &str) -> Reading {
        Reading {
            text: text.into(),
            conf: 90,
            token_conf: vec![90],
            alts: Vec::new(),
            ms: 1,
        }
    }

    impl Scripted {
        fn with(steps: Vec<Step>) -> Arc<Scripted> {
            let s = Scripted::default();
            *s.script.lock().unwrap() = steps.into();
            Arc::new(s)
        }

        fn release(&self) {
            *self.release.lock().unwrap() = true;
            self.released.notify_all();
        }
    }

    impl Recognizer for Scripted {
        fn info(&self) -> RecognizerInfo {
            RecognizerInfo {
                backend: "scripted".into(),
                accel: Accel::Cpu,
                slots: 1,
                models: vec!["m".into()],
            }
        }

        fn read(
            &self,
            job: CropJob,
            cancel: CancelToken,
        ) -> BoxFuture<'_, Result<Reading, RecError>> {
            Box::pin(async move {
                self.started_at
                    .lock()
                    .unwrap()
                    .push((job.region.0[0], Instant::now()));
                let step = self.script.lock().unwrap().pop_front();
                match step {
                    Some(Step::Answer(result)) => result,
                    Some(Step::Hold) => {
                        let mut go = self.release.lock().unwrap();
                        while !*go {
                            if cancel.is_cancelled() {
                                return Err(RecError::Cancelled);
                            }
                            go = self
                                .released
                                .wait_timeout(go, Duration::from_millis(5))
                                .unwrap()
                                .0;
                        }
                        Ok(reading("held"))
                    }
                    None => Ok(reading(&format!("r{}", job.region.0[0]))),
                }
            })
        }

        fn pen_session(&self, active: bool) {
            self.pen_sessions.lock().unwrap().push(active);
        }
    }

    fn job(n: u8) -> CropJob {
        CropJob {
            region: RegionHash([n; 16]),
            kind: RegionKind::Line,
            lang: Lang::De,
            model: "m".into(),
            prompt: 1,
            png: Vec::new(),
            rows: Default::default(),
        }
    }

    fn key(n: u8) -> JobKey {
        JobKey::of(&job(n))
    }

    fn fast() -> SchedulerConfig {
        SchedulerConfig {
            pen_settle: Duration::from_millis(40),
            pen_session_idle: Duration::from_millis(120),
            retry_base: Duration::from_millis(5),
            unavailable_pause: Duration::from_millis(60),
        }
    }

    fn start(rec: &Arc<Scripted>, cfg: SchedulerConfig) -> (Scheduler, Receiver<JobEvent>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let scheduler = Scheduler::with_config(rec.clone(), cfg, move |e| {
            let _ = tx.lock().unwrap().send(e);
        });
        (scheduler, rx)
    }

    fn recv(rx: &Receiver<JobEvent>) -> JobEvent {
        rx.recv_timeout(Duration::from_secs(10))
            .expect("an event in time")
    }

    /// The events that end a job, in order, skipping `Started`.
    fn outcomes(rx: &Receiver<JobEvent>, n: usize) -> Vec<JobEvent> {
        let mut out = Vec::new();
        while out.len() < n {
            match recv(rx) {
                JobEvent::Started(_) => {}
                e => out.push(e),
            }
        }
        out
    }

    #[test]
    fn block_on_waits_for_a_wake_from_another_thread() {
        let (tx, rx) = channel::<u8>();
        struct Chan(Receiver<u8>, bool);
        impl Future for Chan {
            type Output = u8;
            fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u8> {
                if !self.1 {
                    self.1 = true;
                    let waker = cx.waker().clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(20));
                        waker.wake();
                    });
                    return Poll::Pending;
                }
                Poll::Ready(self.0.recv().unwrap())
            }
        }
        tx.send(7).unwrap();
        assert_eq!(block_on(Box::pin(Chan(rx, false))), 7);
    }

    #[test]
    fn the_visible_page_comes_first_then_the_oldest() {
        let rec = Scripted::with(vec![Step::Hold]);
        let (s, rx) = start(&rec, fast());
        assert!(s.submit(job(1), JobPriority::Gap));
        assert_eq!(recv(&rx), JobEvent::Started(key(1)));
        // queued while the first job runs
        assert!(s.submit(job(2), JobPriority::Reread));
        assert!(s.submit(job(3), JobPriority::Recent));
        assert!(s.submit(job(4), JobPriority::Visible));
        assert!(s.submit(job(5), JobPriority::Visible));
        assert!(
            !s.submit(job(2), JobPriority::Recent),
            "a known key only changes priority"
        );
        assert!(
            !s.submit(job(1), JobPriority::Visible),
            "the running job is left alone"
        );
        assert_eq!(
            s.status(),
            SchedulerStatus {
                queued: 4,
                running: Some(key(1)),
                pen_down: false
            }
        );
        rec.release();
        let order: Vec<JobKey> = outcomes(&rx, 5)
            .into_iter()
            .map(|e| match e {
                JobEvent::Read(k, _) => k,
                other => panic!("{other:?}"),
            })
            .collect();
        // 2 was raised to Recent and is older than 3
        assert_eq!(order, [key(1), key(4), key(5), key(2), key(3)]);
    }

    #[test]
    fn nothing_starts_while_the_pen_is_down_or_just_lifted() {
        let rec = Scripted::with(vec![]);
        let cfg = SchedulerConfig {
            pen_settle: Duration::from_millis(300),
            ..fast()
        };
        let (s, rx) = start(&rec, cfg);
        s.pen_down();
        s.submit(job(1), JobPriority::Visible);
        assert!(
            rx.recv_timeout(Duration::from_millis(150)).is_err(),
            "the pen is down"
        );
        assert_eq!(s.status().queued, 1);
        let lifted = Instant::now();
        s.pen_up();
        assert_eq!(recv(&rx), JobEvent::Started(key(1)));
        assert_eq!(outcomes(&rx, 1), [JobEvent::Read(key(1), reading("r1"))]);
        // looked at after the job ended: `Started` is sent before the recognizer is called
        let (_, started) = rec.started_at.lock().unwrap()[0];
        assert!(
            started.duration_since(lifted) >= Duration::from_millis(300),
            "300 ms after the pen"
        );
    }

    #[test]
    fn the_recognizer_hears_about_the_pen_session() {
        let rec = Scripted::with(vec![]);
        let (s, _rx) = start(&rec, fast());
        s.pen_down();
        s.pen_up();
        s.pen_down();
        s.pen_up();
        let deadline = Instant::now() + Duration::from_secs(10);
        while rec.pen_sessions.lock().unwrap().len() < 2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        // told once when the session began and once when it was over
        assert_eq!(*rec.pen_sessions.lock().unwrap(), [true, false]);
    }

    #[test]
    fn two_retries_then_unreadable_and_other_jobs_are_not_blocked() {
        let fail = || Step::Answer(Err(RecError::Timeout));
        let rec = Scripted::with(vec![
            fail(),
            Step::Answer(Ok(reading("other"))),
            fail(),
            fail(),
        ]);
        let cfg = SchedulerConfig {
            retry_base: Duration::from_millis(30),
            ..fast()
        };
        let (s, rx) = start(&rec, cfg);
        // both are queued before the first one starts
        s.pen_down();
        s.submit(job(1), JobPriority::Visible);
        s.submit(job(2), JobPriority::Reread);
        s.pen_up();
        let got = outcomes(&rx, 2);
        // job 2 ran while job 1 paused before its retry
        assert_eq!(got[0], JobEvent::Read(key(2), reading("other")));
        assert_eq!(got[1], JobEvent::Unreadable(key(1), RecError::Timeout));
        let starts: Vec<u8> = rec
            .started_at
            .lock()
            .unwrap()
            .iter()
            .map(|(n, _)| *n)
            .collect();
        assert_eq!(starts, [1, 2, 1, 1], "one try and two retries");
        let times: Vec<Instant> = rec
            .started_at
            .lock()
            .unwrap()
            .iter()
            .filter(|(n, _)| *n == 1)
            .map(|(_, t)| *t)
            .collect();
        assert!(times[1] - times[0] >= Duration::from_millis(30));
        assert!(
            times[2] - times[1] >= Duration::from_millis(120),
            "the second pause is four times as long"
        );
        assert_eq!(s.status().queued, 0);
    }

    /// No model or an open breaker is not the crop's fault: nothing becomes unreadable, the
    /// queue rests and reads when the backend is back.
    #[test]
    fn an_unavailable_backend_keeps_the_jobs() {
        let down = || Step::Answer(Err(RecError::Unavailable("the model is missing".into())));
        let rec = Scripted::with(vec![down(), down(), down(), down(), down()]);
        let (s, rx) = start(&rec, fast());
        s.submit(job(1), JobPriority::Visible);
        s.submit(job(2), JobPriority::Visible);
        let got = outcomes(&rx, 2);
        assert!(
            got.iter().all(|e| matches!(e, JobEvent::Read(..))),
            "{got:?}"
        );
        let starts = rec.started_at.lock().unwrap().clone();
        assert_eq!(
            starts.len(),
            7,
            "five tries while it was down, then both jobs"
        );
        // the queue rested between the tries instead of burning through them
        assert!(starts[5].1 - starts[0].1 >= Duration::from_millis(5 * 60));
    }

    /// Once is a hiccup; a backend that stays away is asked less and less often.
    #[test]
    fn the_queue_rests_longer_each_time_the_backend_is_away() {
        let cfg = SchedulerConfig::default();
        let seconds: Vec<f64> = (1..=10).map(|n| rest(&cfg, n).as_secs_f64()).collect();
        assert_eq!(
            seconds,
            [0.5, 5.0, 10.0, 20.0, 40.0, 80.0, 160.0, 320.0, 600.0, 600.0]
        );
        assert_eq!(rest(&cfg, u32::MAX).as_secs(), 600);
    }

    /// Background work that has waited for hours ranks below a line on the visible page.
    #[test]
    fn aged_background_work_never_passes_the_visible_page() {
        let mut state = State::default();
        let now = Instant::now();
        let long_ago = now
            .checked_sub(Duration::from_secs(3 * 3600))
            .unwrap_or(now);
        let mut push = |n: u8, priority, enqueued| {
            state.seq += 1;
            let seq = state.seq;
            state.queue.push(Entry {
                job: job(n),
                priority,
                enqueued,
                failures: 0,
                not_before: enqueued,
                seq,
            });
        };
        push(1, JobPriority::Reread, long_ago);
        push(2, JobPriority::Gap, long_ago);
        push(3, JobPriority::Visible, now);
        let mut order = Vec::new();
        while let Next::Run(e) = next(&mut state, &fast(), now) {
            order.push(e.job.region.0[0]);
        }
        assert_eq!(order, [3, 1, 2]);
    }

    /// Cancel and submit again while the cancelled read is still winding down.
    #[test]
    fn a_key_can_be_queued_again_while_its_cancelled_job_winds_down() {
        let rec = Scripted::with(vec![Step::Hold]);
        let (s, rx) = start(&rec, fast());
        s.submit(job(1), JobPriority::Visible);
        assert_eq!(recv(&rx), JobEvent::Started(key(1)));
        // hold the worker inside the cancelled read by keeping the state lock
        let guard = s.shared.lock();
        guard.running.as_ref().unwrap().1.cancel();
        drop(guard);
        assert!(
            s.submit(job(1), JobPriority::Visible),
            "queued again, not dropped"
        );
        assert_eq!(
            outcomes(&rx, 2),
            [
                JobEvent::Cancelled(key(1)),
                JobEvent::Read(key(1), reading("r1"))
            ]
        );
    }

    #[test]
    fn unusable_output_is_not_retried() {
        let rec = Scripted::with(vec![Step::Answer(Err(RecError::Unusable))]);
        let (s, rx) = start(&rec, fast());
        s.submit(job(1), JobPriority::Visible);
        assert_eq!(
            outcomes(&rx, 1),
            [JobEvent::Unreadable(key(1), RecError::Unusable)]
        );
        assert_eq!(rec.started_at.lock().unwrap().len(), 1);
    }

    #[test]
    fn cancel_drops_a_queued_job_and_stops_the_running_one() {
        let rec = Scripted::with(vec![Step::Hold]);
        let (s, rx) = start(&rec, fast());
        s.submit(job(1), JobPriority::Visible);
        assert_eq!(recv(&rx), JobEvent::Started(key(1)));
        s.submit(job(2), JobPriority::Visible);
        s.submit(job(3), JobPriority::Visible);
        s.cancel(RegionHash([2; 16]));
        assert_eq!(recv(&rx), JobEvent::Cancelled(key(2)));
        s.cancel(RegionHash([1; 16]));
        assert_eq!(
            outcomes(&rx, 2),
            [
                JobEvent::Cancelled(key(1)),
                JobEvent::Read(key(3), reading("r3"))
            ]
        );
        // a cancelled key can be submitted again
        assert!(s.submit(job(1), JobPriority::Visible));
        assert_eq!(outcomes(&rx, 1), [JobEvent::Read(key(1), reading("r1"))]);
    }

    #[test]
    fn dropping_the_scheduler_cancels_the_running_job() {
        let rec = Scripted::with(vec![Step::Hold]);
        let (s, rx) = start(&rec, fast());
        s.submit(job(1), JobPriority::Visible);
        s.submit(job(2), JobPriority::Visible);
        assert_eq!(recv(&rx), JobEvent::Started(key(1)));
        drop(s);
        assert_eq!(
            rec.started_at.lock().unwrap().len(),
            1,
            "the queue is dropped, not drained"
        );
    }

    #[test]
    fn retries_pause_longer_each_time() {
        let region = RegionHash([0; 16]);
        let base = Duration::from_millis(500);
        assert_eq!(backoff(base, 1, &region), Duration::from_millis(500));
        assert_eq!(backoff(base, 2, &region), Duration::from_millis(2_000));
        let jittered = backoff(base, 1, &RegionHash([255; 16]));
        assert!(jittered > base && jittered <= base.mul_f64(1.25));
    }
}
