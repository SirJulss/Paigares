//! The core on its own thread.
//!
//! Callers (the Tauri commands of the app shell, on any thread) queue calls and get a
//! [`Pending`] answer; the core's thread takes everything that is waiting, runs it as one group
//! and saves it with one durable write. So a call never blocks its caller's thread, concurrent
//! calls share a commit, and no call is answered before its change is on disk. A group is cut
//! off after [`GROUP_MAX`] calls or [`GROUP_WINDOW`], so nothing waits longer than the plan's
//! 50 ms for its commit to start.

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

struct Shared<T> {
    slot: Mutex<(Option<T>, Option<Waker>)>,
    ready: Condvar,
}

/// The answer of a queued call: await it, or block on [`Pending::wait`].
pub struct Pending<T>(Arc<Shared<T>>);

struct Resolver<T>(Arc<Shared<T>>);

fn pending<T>() -> (Resolver<T>, Pending<T>) {
    let shared = Arc::new(Shared {
        slot: Mutex::new((None, None)),
        ready: Condvar::new(),
    });
    (Resolver(shared.clone()), Pending(shared))
}

impl<T> Resolver<T> {
    fn resolve(self, value: T) {
        let waker = {
            let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
            slot.0 = Some(value);
            slot.1.take()
        };
        self.0.ready.notify_all();
        if let Some(w) = waker {
            w.wake();
        }
    }
}

impl<T> Pending<T> {
    /// Blocks until the answer is there. `None` if the core's thread is gone.
    pub fn wait(self) -> Option<T> {
        let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(v) = slot.0.take() {
                return Some(v);
            }
            // Only the resolver and this handle hold the state: if the resolver is gone
            // without an answer, none will come.
            if Arc::strong_count(&self.0) == 1 {
                return None;
            }
            slot = self
                .0
                .ready
                .wait_timeout(slot, Duration::from_millis(200))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

impl<T> Future for Pending<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = slot.0.take() {
            return Poll::Ready(Some(v));
        }
        if Arc::strong_count(&self.0) == 1 {
            return Poll::Ready(None);
        }
        slot.1 = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl<T> Drop for Resolver<T> {
    fn drop(&mut self) {
        // Dropped without an answer (the core's thread ended): wake the waiter so it sees it.
        let waker = self
            .0
            .slot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1
            .take();
        self.0.ready.notify_all();
        if let Some(w) = waker {
            w.wake();
        }
    }
}

enum Message {
    Call(Request, Resolver<Result<Reply, ApiError>>),
    Subscribe(Vec<Topic>, Option<String>, EventSink, Resolver<u32>),
    Unsubscribe(u32),
    Release(String),
}

/// A handle to a core that runs on its own thread. Cheap to clone; the thread ends when the
/// last handle is dropped, after it finished what was queued.
#[derive(Clone)]
pub struct CoreHandle {
    tx: Sender<Message>,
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
        let spawned = std::thread::Builder::new()
            .name("paigares-core".into())
            .spawn(move || run(&core, &rx));
        if let Err(e) = spawned {
            // Without the thread every call answers `unavailable`: the receiver is dropped.
            eprintln!("paigares-core: no thread: {e}");
        }
        CoreHandle { tx }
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

    /// Subscribes `sink` to the events of `topics`; answers the subscription's id. Events of
    /// calls queued after this one are never missed.
    pub fn subscribe(
        &self,
        topics: Vec<Topic>,
        owner: Option<String>,
        sink: EventSink,
    ) -> Pending<u32> {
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
}

fn run(core: &Core, rx: &Receiver<Message>) {
    let mut held: Option<Message> = None;
    loop {
        let first = match held.take() {
            Some(m) => m,
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
        };
        let (request, resolver) = match first {
            Message::Call(request, resolver) => (request, resolver),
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
                Ok(Message::Call(request, resolver)) => {
                    requests.push(request);
                    resolvers.push(resolver);
                }
                // Subscriptions keep their place in the order of things: after this group.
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
    }
}
