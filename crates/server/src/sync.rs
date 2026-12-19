//! `/api/v1/sync`: one WebSocket per device, carrying the frames of `paigares-sync` to the hub
//! in the core (plan "Sync, Server und Zusammenarbeit", ADR-0009).
//!
//! The server only moves bytes: it authenticates the upgrade with the device token
//! ([`paigares_model::hub::DeviceAuth`]), decodes binary messages into [`Frame`]s, hands them
//! to [`Hub`] with the core's [`HubCore`] as its store, and sends what the hub answers to
//! whichever connection it names. Every decision (rooms, checks, rates, pushes) is the hub's.
//!
//! - One lock guards the hub, the store and the table of connections; calls into it run on
//!   the blocking pool, because the store writes SQLite.
//! - Each connection has a queue. Before every call the hub learns how many bytes wait in
//!   each queue ([`Hub::backlog`]) and starts no new batch while more than one largest batch
//!   waits, so a slow but live device is paced, never closed for a backlog the server made.
//!   A connection closes only when its socket takes no frame for [`SEND_TIMEOUT`] or the
//!   device says nothing for [`IDLE`] (twice the client's ping interval: a half-open
//!   connection); the device reconnects and catches up from its version vectors.
//! - A tick every second lets the hub close connections that never said `Hello` and send again
//!   what was not acknowledged.
//! - Revoking a device sends `Revoked` to its open connections and closes them.
//! - A device holds at most [`CONNS_PER_DEVICE`] connections. The upgrade takes one of the
//!   device's slots or answers `429` with `Retry-After`, before any `101`; the slot is given
//!   back when the connection ends or the upgrade fails. Opening the connection checks the
//!   token and the count again under the lock that registers it, so a revocation in between
//!   sends `Revoked` and closes with code 1008, and a count over the cap closes with 1013.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::extract::ws::{
    CloseFrame, Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection,
};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::response::{IntoResponse, Response};
use paigares_core::HubCore;
use paigares_model::hub::{Authorized, DeviceAuth, DeviceInfo, DeviceRevoke, HubCall};
use paigares_model::{ApiError, DeviceId, ErrorCode};
use paigares_sync::{
    Author, ConnId, Frame, Hub, HubConfig, MAX_FRAME_BYTES, Out, PING_INTERVAL_MS,
};
use tokio::sync::{mpsc, watch};

use crate::{AppState, error_response};

/// Longest wait for the socket to take one frame.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(30);

/// Silence after which a connection counts as gone: twice the client's ping interval.
pub const IDLE: Duration = Duration::from_millis(2 * PING_INTERVAL_MS);

/// Open connections one device may hold; the app needs one, a restart may briefly overlap.
pub const CONNS_PER_DEVICE: usize = 4;

/// How often the hub's timers run.
pub const TICK: Duration = Duration::from_secs(1);

/// Now, in ms since the Unix epoch.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

struct Conn {
    device: DeviceId,
    tx: mpsc::UnboundedSender<Vec<u8>>,
    /// Bytes queued and not yet taken by the socket.
    queued: Arc<AtomicUsize>,
}

/// The sending end of a connection's queue, counting bytes.
struct Queue {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    queued: Arc<AtomicUsize>,
}

/// The receiving end of a connection's queue.
struct Outbox {
    rx: mpsc::UnboundedReceiver<Vec<u8>>,
    queued: Arc<AtomicUsize>,
}

fn queue() -> (Queue, Outbox) {
    // Unbounded: the hub paces what it queues ([`Hub::backlog`]).
    let (tx, rx) = mpsc::unbounded_channel();
    let queued = Arc::new(AtomicUsize::new(0));
    (
        Queue {
            tx,
            queued: queued.clone(),
        },
        Outbox { rx, queued },
    )
}

impl Conn {
    /// Queues a frame; false when the connection's task is gone.
    fn push(&self, bytes: Vec<u8>) -> bool {
        // Counted before it is queued, so the sender never takes away more than was added.
        self.queued.fetch_add(bytes.len(), Ordering::AcqRel);
        self.tx.send(bytes).is_ok()
    }
}

impl Outbox {
    async fn next(&mut self) -> Option<Vec<u8>> {
        let bytes = self.rx.recv().await?;
        self.queued.fetch_sub(bytes.len(), Ordering::AcqRel);
        Some(bytes)
    }
}

/// Why opening a connection was refused after the upgrade.
#[derive(Debug, PartialEq, Eq)]
enum Refused {
    /// The token stopped working: the device was revoked.
    Revoked,
    /// The device has [`CONNS_PER_DEVICE`] connections already.
    Full,
}

/// The hub, its store and the open connections.
pub struct Shared {
    hub: Hub,
    store: HubCore,
    conns: BTreeMap<ConnId, Conn>,
    next: ConnId,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("store", &self.store)
            .field("conns", &self.conns.len())
            .finish()
    }
}

impl Shared {
    /// The store of the hub: account, devices and documents.
    pub fn store(&mut self) -> &mut HubCore {
        &mut self.store
    }

    /// Ends a connection: the hub forgets it, and dropping its queue ends its task once the
    /// frames already queued are sent.
    fn drop_conn(&mut self, conn: ConnId) {
        self.conns.remove(&conn);
        self.hub.close(conn);
    }

    fn dispatch(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Send(conn, frame) => {
                    let Some(c) = self.conns.get(&conn) else {
                        continue;
                    };
                    if !c.push(frame.encode()) {
                        self.drop_conn(conn);
                    }
                }
                Out::Close(conn) => self.drop_conn(conn),
            }
        }
    }

    /// Checks the token and the device's connections, both under this lock, and registers
    /// the connection with the hub.
    fn open(&mut self, token: String, queue: Queue) -> Result<(ConnId, Authorized), Refused> {
        let who = self.admit(token).map_err(|e| match e.code {
            ErrorCode::RateLimited => Refused::Full,
            _ => Refused::Revoked,
        })?;
        self.next += 1;
        let conn = self.next;
        self.conns.insert(
            conn,
            Conn {
                device: who.device,
                tx: queue.tx,
                queued: queue.queued,
            },
        );
        self.hub.open(
            conn,
            Author {
                user: who.user,
                device: who.device,
            },
            now_ms(),
        );
        Ok((conn, who))
    }

    /// Who a token belongs to, if the device may open one more connection.
    fn admit(&self, token: String) -> Result<Authorized, ApiError> {
        let who = self.store.device_auth(&DeviceAuth { token })?;
        let open = self
            .conns
            .values()
            .filter(|c| c.device == who.device)
            .count();
        if open >= CONNS_PER_DEVICE {
            return Err(too_many());
        }
        Ok(who)
    }

    /// Tells the hub what waits in each connection's queue, so it paces new batches.
    fn report_backlogs(&mut self) {
        for (id, c) in &self.conns {
            self.hub.backlog(*id, c.queued.load(Ordering::Acquire));
        }
    }

    fn receive(&mut self, conn: ConnId, frame: Frame) {
        self.report_backlogs();
        let outs = self.hub.receive(conn, frame, &mut self.store, now_ms());
        self.dispatch(outs);
    }

    fn tick(&mut self) {
        self.report_backlogs();
        let outs = self.hub.tick(&mut self.store, now_ms());
        self.dispatch(outs);
    }

    /// Runs an operation of the server's command line and answers its JSON. A revocation
    /// closes the connections of every device it reached ([`Shared::revoke`]).
    pub fn call(&mut self, call: &HubCall) -> Result<serde_json::Value, ApiError> {
        match call {
            HubCall::DeviceRevoke(req) => {
                let devices = self.revoke(req)?;
                serde_json::to_value(devices).map_err(|e| {
                    ApiError::new(ErrorCode::Internal).with_param("reason", e.to_string())
                })
            }
            other => self.store.call(other),
        }
    }

    /// Revokes a device and every device paired through it, and closes all their open
    /// connections in the same step, from the list the store answers.
    pub fn revoke(&mut self, req: &DeviceRevoke) -> Result<Vec<DeviceInfo>, ApiError> {
        let devices = self.store.device_revoke(req)?;
        for d in &devices {
            self.revoked(d.id);
        }
        Ok(devices)
    }

    /// Tells the open connections of a revoked device and closes them.
    pub fn revoked(&mut self, device: DeviceId) {
        let conns: Vec<ConnId> = self
            .conns
            .iter()
            .filter(|(_, c)| c.device == device)
            .map(|(id, _)| *id)
            .collect();
        for conn in conns {
            if let Some(c) = self.conns.get(&conn) {
                let _ = c.push(Frame::Revoked.encode());
            }
            self.drop_conn(conn);
        }
    }

    /// Open connections.
    pub fn connections(&self) -> usize {
        self.conns.len()
    }
}

/// What the routes share for sync: the hub behind one lock, and the signal that ends every
/// connection when the server stops.
#[derive(Debug)]
pub struct Sync {
    shared: Arc<Mutex<Shared>>,
    stop: watch::Sender<bool>,
    /// [`IDLE`], in ms; tests shorten it.
    idle_ms: AtomicU64,
    /// Connections each device holds or is upgrading; never more than [`CONNS_PER_DEVICE`].
    slots: Arc<Mutex<BTreeMap<DeviceId, usize>>>,
}

/// One of a device's [`CONNS_PER_DEVICE`] slots, from the upgrade until the connection ends;
/// dropping it gives the slot back, also when the upgrade fails.
struct Slot {
    slots: Arc<Mutex<BTreeMap<DeviceId, usize>>>,
    device: DeviceId,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = slots.get_mut(&self.device) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                slots.remove(&self.device);
            }
        }
    }
}

impl Sync {
    /// The hub on `store`, for a server of `version` that accepts apps from `min_client`.
    pub fn new(store: HubCore, version: &str, min_client: &str) -> Sync {
        Sync {
            shared: Arc::new(Mutex::new(Shared {
                hub: Hub::new(HubConfig::new(version, min_client)),
                store,
                conns: BTreeMap::new(),
                next: 0,
            })),
            stop: watch::channel(false).0,
            idle_ms: AtomicU64::new(u64::try_from(IDLE.as_millis()).unwrap_or(u64::MAX)),
            slots: Arc::default(),
        }
    }

    /// Takes one of `device`'s slots, if it has one free. Its own lock, held only to count.
    fn slot(&self, device: DeviceId) -> Option<Slot> {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        let n = slots.entry(device).or_insert(0);
        if *n >= CONNS_PER_DEVICE {
            return None;
        }
        *n += 1;
        Some(Slot {
            slots: self.slots.clone(),
            device,
        })
    }

    /// Sets the silence after which a connection counts as gone, for connections opened from
    /// now on. [`IDLE`] unless a test needs it shorter.
    pub fn set_idle_timeout(&self, idle: Duration) {
        let ms = u64::try_from(idle.as_millis()).unwrap_or(u64::MAX);
        self.idle_ms.store(ms, Ordering::Relaxed);
    }

    fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
        // A panic while the lock was held leaves the hub as consistent as the store: every
        // write of the store is atomic.
        shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Runs `f` on the hub, off the async workers.
    pub async fn with<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Shared) -> T + Send + 'static,
    ) -> Result<T, ApiError> {
        let shared = self.shared.clone();
        tokio::task::spawn_blocking(move || f(&mut Sync::lock(&shared)))
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal).with_param("reason", e.to_string()))
    }

    /// Completes when the server stops.
    pub fn stopped(&self) -> watch::Receiver<bool> {
        self.stop.subscribe()
    }

    /// Ends every connection and the tick: the server stops.
    pub fn stop(&self) {
        self.stop.send_replace(true);
    }

    /// Runs the hub's timers until the server stops.
    pub async fn tick(self: Arc<Self>) {
        let stop = stopped(self.stop.subscribe());
        tokio::pin!(stop);
        let mut every = tokio::time::interval(TICK);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = every.tick() => {
                    let _ = self.with(Shared::tick).await;
                }
                () = &mut stop => return,
            }
        }
    }
}

/// Completes once the stop signal is set; the guard of the value never lives across an await.
pub(crate) async fn stopped(mut rx: watch::Receiver<bool>) {
    let _ = rx.wait_for(|s| *s).await;
}

/// The device token of a request: `Authorization: Bearer <token>`.
pub(crate) fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

/// `GET /api/v1/sync`: authenticates the device, then upgrades to the WebSocket.
pub async fn upgrade(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let Some(token) = bearer(&headers) else {
        return error_response(
            ApiError::new(ErrorCode::Unauthorized).with_key("error.token_missing"),
        );
    };
    let checked = token.clone();
    let who = match state
        .sync
        .with(move |s| s.admit(checked))
        .await
        .and_then(|r| r)
    {
        Ok(who) => who,
        Err(e) => return error_response(e),
    };
    // The slot is taken before the `101`, so a crowd of upgrades gets `429`, not a socket
    // that closes at once.
    let Some(slot) = state.sync.slot(who.device) else {
        return error_response(too_many());
    };
    let ws = match ws {
        Ok(ws) => ws,
        Err(rejection) => return rejection.into_response(),
    };
    ws.max_message_size(MAX_FRAME_BYTES)
        .max_frame_size(MAX_FRAME_BYTES)
        .on_upgrade(move |socket| connection(state, token, slot, socket))
}

fn too_many() -> ApiError {
    ApiError::new(ErrorCode::RateLimited)
        .with_key("error.too_many_connections")
        .with_param("retry_after_s", 5u32)
}

/// WebSocket close code for a revoked device: policy violation.
const CLOSE_REVOKED: u16 = 1008;
/// WebSocket close code for a device over its connection cap: try again later.
const CLOSE_TRY_LATER: u16 = 1013;

async fn connection(state: Arc<AppState>, token: String, slot: Slot, mut socket: WebSocket) {
    // Held until the connection ends.
    let _slot = slot;
    let sync = &state.sync;
    let (queue, mut outbox) = queue();
    // The token and the count again, now under the lock that registers the connection: a
    // revocation or other upgrades may have come between the upgrade and this point.
    let (conn, who) = match sync.with(move |s| s.open(token, queue)).await {
        Ok(Ok(opened)) => opened,
        Ok(Err(refused)) => {
            let (code, reason) = match refused {
                Refused::Revoked => {
                    let _ = socket
                        .send(Message::Binary(Frame::Revoked.encode().into()))
                        .await;
                    (CLOSE_REVOKED, "device revoked")
                }
                Refused::Full => (CLOSE_TRY_LATER, "too many connections"),
            };
            let close = CloseFrame {
                code,
                reason: reason.into(),
            };
            let _ = socket.send(Message::Close(Some(close))).await;
            return;
        }
        Err(_) => return,
    };
    tracing::debug!(conn, device = %who.device, "sync connection opened");
    let idle = Duration::from_millis(sync.idle_ms.load(Ordering::Relaxed));
    let stop = stopped(sync.stop.subscribe());
    tokio::pin!(stop);
    let mut heard = tokio::time::Instant::now();
    loop {
        tokio::select! {
            message = socket.recv() => {
                heard = tokio::time::Instant::now();
                let bytes = match message {
                    Some(Ok(Message::Binary(bytes))) => bytes,
                    // The WebSocket layer answers pings itself.
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    // Text, a close, an error or the end of the stream.
                    _ => break,
                };
                let Ok(frame) = Frame::decode(&bytes) else {
                    tracing::debug!(conn, "a frame does not decode; closing");
                    break;
                };
                if sync.with(move |s| s.receive(conn, frame)).await.is_err() {
                    break;
                }
            }
            out = outbox.next() => match out {
                Some(bytes) => {
                    let sent = tokio::select! {
                        sent = tokio::time::timeout(
                            SEND_TIMEOUT,
                            socket.send(Message::Binary(bytes.into())),
                        ) => matches!(sent, Ok(Ok(()))),
                        () = &mut stop => false,
                    };
                    if !sent {
                        tracing::debug!(conn, "the socket does not take frames; closing");
                        break;
                    }
                }
                // The hub closed the connection; what it queued before is sent.
                None => break,
            },
            () = tokio::time::sleep_until(heard + idle) => {
                tracing::debug!(conn, "the device went silent; closing");
                break;
            }
            () = &mut stop => break,
        }
    }
    let _ = sync.with(move |s| s.drop_conn(conn)).await;
    // A socket that stopped taking frames gets no long goodbye.
    let _ = tokio::time::timeout(Duration::from_secs(1), socket.send(Message::Close(None))).await;
    tracing::debug!(conn, "sync connection closed");
}
