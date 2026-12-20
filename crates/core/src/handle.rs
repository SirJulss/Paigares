//! The core on its own thread.
//!
//! Callers (the Tauri commands of the app shell, on any thread) queue calls and get a
//! [`Pending`] answer; the core's thread takes everything that is waiting, runs it as one group
//! and saves it with one durable write. So a call never blocks its caller's thread, concurrent
//! calls share a commit, and no call is answered before its change is on disk. A group is cut
//! off after [`GROUP_MAX`] calls or [`GROUP_WINDOW`], so nothing waits longer than the plan's
//! 50 ms for its commit to start. A search among them saves the changes before it first
//! ([`Core::group`]).

use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use paigares_model::ops::Topic;
use paigares_model::{ApiError, ErrorCode};

use crate::{Core, EventSink, Reply, Request};

/// Most calls in one group.
pub const GROUP_MAX: usize = 64;
/// Longest time the core collects calls for one group before it saves them.
pub const GROUP_WINDOW: Duration = Duration::from_millis(20);
/// Background work (the search index catching up) waits this long after the last call: while
/// someone writes, calls come more often, and the work stays out of their way.
pub const QUIET: Duration = Duration::from_millis(300);
/// Longest slice of background work. A call that arrives during one waits at most this long
/// (plan, budget row 9: a stroke is saved within 50 ms).
pub const SLICE_MS: u64 = 8;
/// Longest wait before background work is tried again after failed slices (a full disk): the
/// wait doubles from [`QUIET`] with every failure in a row, up to this.
pub const BACKOFF_MAX: Duration = Duration::from_secs(60);

/// How long background work rests after `failures` failed slices in a row.
fn backoff(failures: u32) -> Duration {
    if failures == 0 {
        return Duration::ZERO;
    }
    QUIET.saturating_mul(1 << failures.min(16)).min(BACKOFF_MAX)
}

/// What the resolver and the waiter share.
struct Slot<T> {
    value: Option<T>,
    waker: Option<Waker>,
    /// The resolver is gone: what is not in `value` now never comes.
    closed: bool,
}

struct Shared<T> {
    slot: Mutex<Slot<T>>,
    ready: Condvar,
}

/// The answer of a queued call: await it, or block on [`Pending::wait`].
pub struct Pending<T>(Arc<Shared<T>>);

struct Resolver<T>(Arc<Shared<T>>);

fn pending<T>() -> (Resolver<T>, Pending<T>) {
    let shared = Arc::new(Shared {
        slot: Mutex::new(Slot {
            value: None,
            waker: None,
            closed: false,
        }),
        ready: Condvar::new(),
    });
    (Resolver(shared.clone()), Pending(shared))
}

impl<T> Resolver<T> {
    fn resolve(self, value: T) {
        self.0.slot.lock().unwrap_or_else(|e| e.into_inner()).value = Some(value);
        // Dropping `self` closes the slot and wakes the waiter.
    }
}

impl<T> Pending<T> {
    /// Blocks until the answer is there. `None` if the core's thread is gone.
    pub fn wait(self) -> Option<T> {
        let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(v) = slot.value.take() {
                return Some(v);
            }
            if slot.closed {
                return None;
            }
            slot = self.0.ready.wait(slot).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl<T> Future for Pending<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = slot.value.take() {
            return Poll::Ready(Some(v));
        }
        // Read under the lock the resolver closes under: a poll that runs while the resolver is
        // being dropped (the woken task, on another thread) either sees `closed` or leaves a
        // waker the resolver has not taken yet. Counting the handles instead would miss the
        // moment between the wake and the release of the resolver's handle.
        if slot.closed {
            return Poll::Ready(None);
        }
        slot.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl<T> Drop for Resolver<T> {
    fn drop(&mut self) {
        // With an answer or without one (the core's thread ended): nothing more will come.
        let waker = {
            let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
            slot.closed = true;
            slot.waker.take()
        };
        self.0.ready.notify_all();
        if let Some(w) = waker {
            w.wake();
        }
    }
}

enum Message {
    Call(Request, Resolver<Result<Reply, ApiError>>),
    Subscribe(
        Vec<Topic>,
        Option<String>,
        EventSink,
        Resolver<Result<u32, ApiError>>,
    ),
    Unsubscribe(u32),
    Release(String),
    Grant(crate::DroppedFile, String),
    Hover(String, bool, u32),
}

/// A handle to a core that runs on its own thread. Cheap to clone; the thread ends when the
/// last handle is dropped, after it finished what was queued.
#[derive(Clone)]
pub struct CoreHandle {
    tx: Sender<Message>,
    /// The read loop, for the pen ([`CoreHandle::pen`]): reached without the core's queue.
    reader: Arc<crate::reader::ReadLoop>,
}

impl std::fmt::Debug for CoreHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CoreHandle")
    }
}

fn gone() -> ApiError {
    ApiError::new(ErrorCode::Unavailable)
}

impl CoreHandle {
    /// Starts the core's thread.
    pub fn spawn(core: Arc<Core>) -> CoreHandle {
        let (tx, rx) = mpsc::channel();
        // A device reads its handwriting; the loop has its own thread and starts nothing
        // before there is ink to read.
        core.reader_start();
        let reader = core.reader_loop();
        // A paired device starts to sync. On a thread of its own: the server's name may take
        // a while to resolve, and no call waits for that.
        let starting = core.clone();
        let _ = std::thread::Builder::new()
            .name("paigares-sync-start".into())
            .spawn(move || starting.server_start());
        let spawned = std::thread::Builder::new()
            .name("paigares-core".into())
            .spawn(move || run(&core, &rx));
        if let Err(e) = spawned {
            // Without the thread every call answers `unavailable`: the receiver is dropped.
            eprintln!("paigares-core: no thread: {e}");
        }
        CoreHandle { tx, reader }
    }

    /// Queues a call. The answer comes after its change is durable.
    pub fn call(&self, request: Request) -> Pending<Result<Reply, ApiError>> {
        let (resolver, answer) = pending();
        if let Err(mpsc::SendError(Message::Call(_, resolver))) =
            self.tx.send(Message::Call(request, resolver))
        {
            resolver.resolve(Err(gone()));
        }
        answer
    }

    /// Queues a call and blocks until it is answered.
    pub fn call_blocking(&self, request: Request) -> Result<Reply, ApiError> {
        self.call(request).wait().unwrap_or_else(|| Err(gone()))
    }

    /// The pen touched the page (`true`) or lifted (`false`), from the app's native pen
    /// helper. Never blocks and never waits for the core's thread ([`Core::pen`]).
    pub fn pen(&self, down: bool) {
        self.reader.pen(down);
    }

    /// Ends the read loop, llama-server and `curl` ([`Core::reader_stop`]). For the app's exit:
    /// its process ends without dropping the core, and the model must not stay in memory.
    pub fn reader_stop(&self) {
        self.reader.stop();
    }

    /// Subscribes `sink` to the events of `topics`; answers the subscription's id. Events of
    /// calls queued after this one are never missed.
    pub fn subscribe(
        &self,
        topics: Vec<Topic>,
        owner: Option<String>,
        sink: EventSink,
    ) -> Pending<Result<u32, ApiError>> {
        let (resolver, answer) = pending();
        let _ = self
            .tx
            .send(Message::Subscribe(topics, owner, sink, resolver));
        answer
    }

    /// Ends a subscription; unknown ids are ignored.
    pub fn unsubscribe(&self, id: u32) {
        let _ = self.tx.send(Message::Unsubscribe(id));
    }

    /// Closes every session and subscription of `owner`: its window closed or reloaded.
    pub fn release(&self, owner: &str) {
        let _ = self.tx.send(Message::Release(owner.to_owned()));
    }

    /// Grants a file dropped on the window `window` ([`Core::grant_file`]); that window hears
    /// of it through `file_dropped`. Never blocks the caller (the window's event loop) nor the
    /// core: the file is opened on a thread of its own, which a hung mount holds alone.
    pub fn grant_file(&self, path: std::path::PathBuf, window: &str) {
        let tx = self.tx.clone();
        let window = window.to_owned();
        let spawned = std::thread::Builder::new()
            .name("paigares-drop".into())
            .spawn(move || {
                let file = crate::open_dropped(&path);
                let _ = tx.send(Message::Grant(file, window));
            });
        if let Err(e) = spawned {
            eprintln!("paigares-core: no thread for a drop: {e}");
        }
    }

    /// Files are dragged over the window `window` (`over`), or left it ([`Core::file_hover`]).
    /// Never blocks the caller.
    pub fn file_hover(&self, window: &str, over: bool) {
        let _ = self.tx.send(Message::Hover(window.to_owned(), over, 0));
    }

    /// Files were dropped on the window `window`: the drag ends there, and a single file is
    /// granted ([`CoreHandle::grant_file`]). Several at once grant none, one file at a time
    /// (`docs/screens/pdf-import.md`); the window learns how many it got from `file_hover`.
    pub fn drop_files(&self, paths: &[std::path::PathBuf], window: &str) {
        let count = u32::try_from(paths.len()).unwrap_or(u32::MAX);
        let _ = self
            .tx
            .send(Message::Hover(window.to_owned(), false, count));
        if let [path] = paths {
            self.grant_file(path.clone(), window);
        }
    }
}

/// Runs the calls that read a file ([`Core::runs_alone`]) off the core's queue, so it goes on
/// meanwhile: `pdf.read` on one reader thread, in order; `pdf.import` on a thread of its own,
/// one at a time (another one meanwhile is refused at once, without a thread).
struct Files {
    core: Arc<Core>,
    reads: Option<std::sync::mpsc::Sender<FileCall>>,
}

/// A file call and where its answer goes.
type FileCall = (Request, Resolver<Result<Reply, ApiError>>);

impl Files {
    fn run(&mut self, request: Request, resolver: Resolver<Result<Reply, ApiError>>) {
        // An export may wait for the save dialog: on a thread of its own, never in front of the
        // reads of slide PDFs.
        if request.name == "export.choose" || request.name == "export.run" {
            let core = self.core.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("paigares-export-call".into())
                .spawn(move || resolver.resolve(core.request(&request)))
            {
                eprintln!("paigares-core: no export thread: {e}");
            }
            return;
        }
        if request.name == <paigares_model::pdf::PdfImport as paigares_model::ops::Operation>::NAME
        {
            if self.core.import_running() {
                resolver.resolve(Err(ApiError::new(paigares_model::ErrorCode::Conflict)
                    .with_key("error.pdf_import_running")));
                return;
            }
            let core = self.core.clone();
            // Without a thread the resolver is dropped with the closure: the call answers
            // `None`, which the caller turns into `unavailable`.
            if let Err(e) = std::thread::Builder::new()
                .name("paigares-import".into())
                .spawn(move || resolver.resolve(core.request(&request)))
            {
                eprintln!("paigares-core: no import thread: {e}");
            }
            return;
        }
        if Core::waits_for_person(&request) {
            // The file dialog stays open as long as the person needs: on a thread of its own,
            // never in front of the reads of slide PDFs.
            let core = self.core.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("paigares-dialog".into())
                .spawn(move || resolver.resolve(core.request(&request)))
            {
                eprintln!("paigares-core: no thread for a dialog: {e}");
            }
            return;
        }
        if Core::waits_for_network(&request) {
            // Rare, and each may wait for a server that does not answer: none of them holds
            // up another call.
            let core = self.core.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("paigares-server-call".into())
                .spawn(move || resolver.resolve(core.request(&request)))
            {
                eprintln!("paigares-core: no thread for a server call: {e}");
            }
            return;
        }
        let tx = self.reads.get_or_insert_with(|| {
            let (tx, rx) = std::sync::mpsc::channel::<FileCall>();
            let core = self.core.clone();
            let spawned = std::thread::Builder::new()
                .name("paigares-files".into())
                .spawn(move || {
                    while let Ok((request, resolver)) = rx.recv() {
                        resolver.resolve(core.request(&request));
                    }
                });
            if let Err(e) = spawned {
                eprintln!("paigares-core: no file thread: {e}");
            }
            tx
        });
        if let Err(std::sync::mpsc::SendError((_, resolver))) = tx.send((request, resolver)) {
            drop(resolver);
            self.reads = None;
        }
    }
}

fn run(core: &Arc<Core>, rx: &Receiver<Message>) {
    let mut files = Files {
        core: core.clone(),
        reads: None,
    };
    let mut held: Option<Message> = None;
    // Background work starts no earlier than this: a while after the last call, longer after
    // failed slices.
    let mut next_slice = Instant::now() + QUIET;
    loop {
        let first = match held.take() {
            Some(m) => m,
            // Nothing queued and work waiting: a slice of it once it has been quiet for a
            // while, and only between calls. With nothing waiting the thread sleeps until the
            // next call, so an idle core never wakes.
            None if core.index_pending() > 0 => {
                match rx.recv_timeout(next_slice.saturating_duration_since(Instant::now())) {
                    Ok(m) => m,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        core.index_step(SLICE_MS);
                        // A failed slice is not tried again at once: that would spin.
                        next_slice = Instant::now() + backoff(core.index_failures());
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
        };
        let (request, resolver) = match first {
            Message::Call(request, resolver) if Core::runs_alone(&request) => {
                files.run(request, resolver);
                continue;
            }
            Message::Call(request, resolver) => (request, resolver),
            Message::Grant(file, window) => {
                core.grant_dropped(file, &window);
                continue;
            }
            Message::Hover(window, over, dropped) => {
                core.file_hover(&window, over, dropped);
                continue;
            }
            Message::Subscribe(topics, owner, sink, resolver) => {
                resolver.resolve(core.subscribe(topics, owner, sink));
                continue;
            }
            Message::Unsubscribe(id) => {
                core.unsubscribe(id);
                continue;
            }
            Message::Release(owner) => {
                core.release(&owner);
                continue;
            }
        };
        // Everything that queued up while the last group was being saved joins this one.
        let started = Instant::now();
        let (mut requests, mut resolvers) = (vec![request], vec![resolver]);
        while requests.len() < GROUP_MAX && started.elapsed() < GROUP_WINDOW {
            match rx.try_recv() {
                Ok(Message::Call(request, resolver)) if !Core::runs_alone(&request) => {
                    requests.push(request);
                    resolvers.push(resolver);
                }
                // A call that reads a file and subscriptions keep their place in the order of
                // things: after this group. A file call starts after the calls before it; the
                // calls after it may finish before its copy does (its commit checks everything
                // again).
                Ok(other) => {
                    held = Some(other);
                    break;
                }
                Err(_) => break,
            }
        }
        let replies = core.group(&requests);
        for (resolver, reply) in resolvers.into_iter().zip(replies) {
            resolver.resolve(reply);
        }
        next_slice = next_slice.max(Instant::now() + QUIET);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;

    use super::*;

    #[test]
    fn a_failing_slice_waits_longer_each_time() {
        use crate::{MemoryBacking, Options, SystemEnv};
        use paigares_model::ops::{CourseCreate, SessionOpen};
        use paigares_model::search::SearchRebuild;
        use paigares_model::{CoreRole, DocId, Id, SectionId};

        let backing = MemoryBacking::new();
        let core = Core::with(
            CoreRole::Device,
            Box::new(backing.clone()),
            Arc::new(SystemEnv),
            Options::default(),
        )
        .unwrap();
        let session = core.run(&SessionOpen {}, None).unwrap().session;
        core.run(
            &CourseCreate {
                session,
                id: DocId(Id::from_u128(1)),
                section: SectionId(Id::from_u128(2)),
                title: "Kurs".into(),
            },
            None,
        )
        .unwrap();
        core.run(&SearchRebuild { session }, None).unwrap();
        assert!(core.index_pending() > 0);
        // The disk is full: every save fails from now on.
        backing.fail_always(Some(crate::BackingError::Other("disk full".into())));
        let before = backing.applies();
        let handle = CoreHandle::spawn(Arc::new(core));
        std::thread::sleep(Duration::from_millis(1500));
        let tried = backing.applies() - before;
        // After 300 ms quiet, then 600 ms, then 1,200 ms: two tries, not a spin.
        assert!((1..=4).contains(&tried), "{tried} tries in 1.5 s");
        drop(handle);
        assert_eq!(backoff(1), QUIET * 2);
        assert_eq!(backoff(40), BACKOFF_MAX);
    }

    type Answer = Pin<Box<Pending<u32>>>;

    /// A waker that polls the future again right inside `wake`, as a multi-threaded runtime may
    /// do on another thread before the one that woke it has moved on.
    struct Eager {
        future: Mutex<Option<Answer>>,
        polls: Mutex<Vec<Poll<Option<u32>>>>,
        wakes: AtomicUsize,
    }

    impl Eager {
        fn poll(self: &Arc<Self>) {
            let Some(mut future) = self.future.lock().unwrap().take() else {
                return;
            };
            let waker = Waker::from(self.clone());
            let poll = future.as_mut().poll(&mut Context::from_waker(&waker));
            self.polls.lock().unwrap().push(poll);
            if poll.is_pending() {
                *self.future.lock().unwrap() = Some(future);
            }
        }
    }

    impl Wake for Eager {
        fn wake(self: Arc<Self>) {
            self.wakes.fetch_add(1, Ordering::SeqCst);
            self.poll();
        }
    }

    fn eager(answer: Pending<u32>) -> Arc<Eager> {
        Arc::new(Eager {
            future: Mutex::new(Some(Box::pin(answer))),
            polls: Mutex::new(Vec::new()),
            wakes: AtomicUsize::new(0),
        })
    }

    #[test]
    fn a_dropped_resolver_ends_a_poll_that_runs_inside_its_wake() {
        let (resolver, answer) = pending::<u32>();
        let task = eager(answer);
        task.poll();
        assert_eq!(*task.polls.lock().unwrap(), vec![Poll::Pending]);
        // The core's thread ends with the call still queued.
        drop(resolver);
        assert_eq!(task.wakes.load(Ordering::SeqCst), 1);
        // The poll inside that one wake has to see the end: nobody will wake it again.
        assert_eq!(
            *task.polls.lock().unwrap(),
            vec![Poll::Pending, Poll::Ready(None)]
        );
    }

    #[test]
    fn an_answer_reaches_the_future_and_the_blocking_caller() {
        let (resolver, answer) = pending::<u32>();
        let task = eager(answer);
        task.poll();
        resolver.resolve(7);
        assert_eq!(
            *task.polls.lock().unwrap(),
            vec![Poll::Pending, Poll::Ready(Some(7))]
        );

        let (resolver, answer) = pending::<u32>();
        let waiter = std::thread::spawn(move || answer.wait());
        resolver.resolve(8);
        assert_eq!(waiter.join().unwrap(), Some(8));

        let (resolver, answer) = pending::<u32>();
        let waiter = std::thread::spawn(move || answer.wait());
        drop(resolver);
        assert_eq!(waiter.join().unwrap(), None);
    }
}
