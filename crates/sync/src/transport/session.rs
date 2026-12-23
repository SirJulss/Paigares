//! The sync connection of a device: one WebSocket to `/api/v1/sync` after another, on a thread
//! of its own, carrying the frames of [`Client`].
//!
//! The thread connects with the device token, feeds what arrives into the client and sends
//! what it answers, and tells the [`Device`] where the connection stands. When the connection
//! drops it waits and connects again: 1 s, then twice as long each time up to a minute, each
//! wait a little shorter or longer at random so that devices do not return in step, or for as
//! long as the server's `Retry-After` says. The address is resolved and checked again before
//! every connection, so a name that did not resolve at the start is found once the network is
//! back, and one that now points elsewhere is not followed. A revoked device and an app the
//! server finds too old stop for good; a new [`spawn`] starts over.
//!
//! Reading never waits for writing: frames to send wait in a queue that the socket drains
//! while the loop keeps taking what arrives. Two sides that each send a large document
//! therefore cannot block each other.
//!
//! "Revoked" is believed only from the server the device paired with: before the thread gives
//! up, it asks `GET /api/v1/hello` and compares the installation id ([`Connect::instance`]).
//! Another server on the same address, or any program that answers `401`, leaves the device
//! offline with its token.
//!
//! Nothing is queued here: what a device wrote while it was offline is found again when the
//! client joins its documents on the next connection ([`crate::client`]).

use std::time::Duration;

use std::collections::VecDeque;

use futures_util::{SinkExt, StreamExt};
use paigares_model::{DocId, Id, ServerHello};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::{AUTHORIZATION, RETRY_AFTER, USER_AGENT};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

use super::tls::Stream;
use super::{CONNECT_TIMEOUT, Target, TransportError, http};
use crate::{
    Client, ClientConfig, Cursor, Frame, MAX_FRAME_BYTES, PING_INTERVAL_MS, Phase, Replicas,
};

/// Where the connection stands, as the device hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkStatus {
    /// The first connection is being opened.
    Connecting,
    /// Connected and welcomed; documents are being exchanged.
    Online,
    /// Connected, and nothing waits on either side as far as this side knows.
    Synced,
    /// No connection; the next try is scheduled.
    Offline,
    /// The server removed this device (or does not know its token). The thread ended.
    Revoked,
    /// The server needs a newer app. The thread ended.
    Upgrade,
}

/// What the connection needs from the device: its documents ([`Replicas`]), its clock, and a
/// place to report to. Called only on the connection's thread.
pub trait Device: Replicas + Send + 'static {
    /// Now, in ms since the Unix epoch.
    fn now_ms(&mut self) -> u64;
    /// Documents saved since the last call; asked after [`Link::changed`].
    fn take_changed(&mut self) -> Vec<DocId>;
    /// Documents the device's library or courses list and the device does not hold, found
    /// since the last call ([`Client::want`]).
    fn take_missing(&mut self) -> Vec<DocId> {
        Vec::new()
    }
    /// The change cursor moved: persist it.
    fn cursor_moved(&mut self, cursor: Cursor);
    /// The connection's state changed.
    fn status(&mut self, status: LinkStatus);
    /// Whether the device still exists; the thread ends when it does not.
    fn alive(&mut self) -> bool {
        true
    }
}

/// Timings of a connection. The defaults are the product's; tests shorten them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// The wait before the first reconnect.
    pub backoff_min: Duration,
    /// The longest wait between reconnects.
    pub backoff_max: Duration,
    /// Silence after which the connection counts as gone: the server answers every ping.
    pub silence: Duration,
    /// Longest wait for the socket to take one frame.
    pub send: Duration,
}

impl Default for Timing {
    fn default() -> Timing {
        Timing {
            backoff_min: Duration::from_secs(1),
            backoff_max: Duration::from_secs(60),
            silence: Duration::from_millis(PING_INTERVAL_MS * 5 / 2),
            send: Duration::from_secs(30),
        }
    }
}

/// How often the client's timers run while something is under way.
const TICK_BUSY: Duration = Duration::from_secs(1);
/// ... and while nothing is: only the ping is due then.
const TICK_QUIET: Duration = Duration::from_secs(10);
/// How long nothing must happen before the connection reports [`LinkStatus::Synced`].
const SETTLE: Duration = Duration::from_millis(200);

#[derive(Debug)]
enum Signal {
    Changed,
    Retry,
    Stop,
}

/// The handle to a running connection. Dropping it ends the connection.
#[derive(Debug)]
pub struct Link {
    tx: mpsc::UnboundedSender<Signal>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Tells a connection that documents changed, from wherever they are saved. Cheap to clone
/// and to call; it outlives the connection without harm.
#[derive(Clone, Debug)]
pub struct LinkWaker(mpsc::UnboundedSender<Signal>);

impl LinkWaker {
    /// Documents changed on the device: the connection asks [`Device::take_changed`].
    pub fn changed(&self) {
        let _ = self.0.send(Signal::Changed);
    }
}

impl Link {
    /// Documents changed on the device: the connection asks [`Device::take_changed`].
    pub fn changed(&self) {
        let _ = self.tx.send(Signal::Changed);
    }

    /// A handle that reports changes without holding the connection.
    pub fn waker(&self) -> LinkWaker {
        LinkWaker(self.tx.clone())
    }

    /// Connects now instead of waiting out the backoff (the person asked, the network is
    /// back).
    pub fn retry(&self) {
        let _ = self.tx.send(Signal::Retry);
    }

    /// Whether the thread has ended (revoked, upgrade needed, or the device is gone).
    pub fn ended(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }

    /// Ends the connection and waits for its thread. Never call it while holding a lock the
    /// [`Device`] takes.
    pub fn stop(mut self) {
        let _ = self.tx.send(Signal::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.tx.send(Signal::Stop);
    }
}

/// Where and as whom the connection is made.
pub struct Connect {
    /// Resolves and checks the server's address; called before every connection.
    pub target: Box<dyn FnMut() -> Result<Target, TransportError> + Send>,
    /// The device token.
    pub token: String,
    /// The server installation the device paired with ([`ServerHello::instance`]). With it, a
    /// refusal counts as "revoked" only when `hello` still names this installation.
    pub instance: Option<Id>,
}

impl std::fmt::Debug for Connect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connect")
            .field("instance", &self.instance)
            .finish_non_exhaustive()
    }
}

/// Starts the sync connection of a device on a thread of its own. `cursor` is what
/// [`Device::cursor_moved`] last saved.
pub fn spawn<D: Device>(
    connect: Connect,
    config: ClientConfig,
    cursor: Cursor,
    timing: Timing,
    device: D,
) -> std::io::Result<Link> {
    let (tx, rx) = mpsc::unbounded_channel();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?;
    let thread = std::thread::Builder::new()
        .name("paigares-sync".into())
        .spawn(move || {
            let session = Session {
                connect,
                timing,
                client: Client::new(config.clone(), cursor),
                config,
                device,
                rx,
                failures: 0,
            };
            runtime.block_on(session.run());
        })?;
    Ok(Link {
        tx,
        thread: Some(thread),
    })
}

/// How a connection ended.
enum End {
    /// The handle asked, or the device is gone.
    Stop,
    Revoked,
    Upgrade,
    /// The connection dropped or never opened; `Some` wait when the server named one.
    Lost(Option<Duration>),
}

type Socket = WebSocketStream<Stream>;

struct Session<D: Device> {
    connect: Connect,
    timing: Timing,
    client: Client,
    /// For a fresh client after a refusal that was not the paired server's.
    config: ClientConfig,
    device: D,
    rx: mpsc::UnboundedReceiver<Signal>,
    /// Connections in a row that did not reach `Welcome`.
    failures: u32,
}

/// The wait before reconnect number `failures`: doubling from `min` to `max`, then between
/// three and five quarters of that, by `random`.
fn backoff(timing: &Timing, failures: u32, random: u64) -> Duration {
    let exp = failures.saturating_sub(1).min(16);
    let base = timing
        .backoff_min
        .saturating_mul(1 << exp)
        .min(timing.backoff_max);
    let quarter = base / 4;
    let span = u64::try_from(quarter.as_millis() * 2)
        .unwrap_or(u64::MAX)
        .max(1);
    base - quarter + Duration::from_millis(random % span)
}

impl<D: Device> Session<D> {
    async fn run(mut self) {
        loop {
            if !self.device.alive() {
                return;
            }
            if self.failures == 0 {
                self.device.status(LinkStatus::Connecting);
            }
            let end = match self.connect().await {
                Ok(socket) => self.serve(socket).await,
                // The token is not accepted. `403` is the server refusing the request itself
                // (its `Host` check), never a removal.
                Err(TransportError::Refused { status: 401, .. }) => End::Revoked,
                Err(TransportError::Refused { retry_after, .. }) => {
                    End::Lost(retry_after.map(Duration::from_secs))
                }
                Err(_) => End::Lost(None),
            };
            let end = match end {
                End::Revoked if !self.paired_server_answers().await => {
                    // Someone else said so: the client forgets it, the device stays paired.
                    self.client = Client::new(self.config.clone(), self.client.cursor());
                    End::Lost(None)
                }
                end => end,
            };
            self.client.disconnected();
            let wait = match end {
                End::Stop => return,
                End::Revoked => {
                    self.device.status(LinkStatus::Revoked);
                    return;
                }
                End::Upgrade => {
                    self.device.status(LinkStatus::Upgrade);
                    return;
                }
                End::Lost(wait) => wait,
            };
            self.device.status(LinkStatus::Offline);
            self.failures = self.failures.saturating_add(1);
            let random = self.device.now_ms().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20;
            // The server's wish counts between the shortest and the longest wait of our own:
            // `Retry-After: 0` must not become a loop of connections.
            let wait = wait
                .unwrap_or_else(|| backoff(&self.timing, self.failures, random))
                .clamp(
                    self.timing.backoff_min,
                    self.timing.backoff_max.max(self.timing.backoff_min),
                );
            let until = Instant::now() + wait;
            loop {
                tokio::select! {
                    () = tokio::time::sleep_until(until) => break,
                    signal = self.rx.recv() => match signal {
                        None | Some(Signal::Stop) => return,
                        Some(Signal::Retry) => break,
                        // Found again when the documents are joined.
                        Some(Signal::Changed) => {}
                    },
                }
            }
        }
    }

    /// Whether the server at the address is the installation the device paired with. Without
    /// a known installation there is nothing to compare, and the refusal stands.
    async fn paired_server_answers(&mut self) -> bool {
        let Some(instance) = self.connect.instance else {
            return true;
        };
        let Ok(target) = (self.connect.target)() else {
            return false;
        };
        let asking = http::send(&target, "GET", "/api/v1/hello", None, None);
        let Ok(Ok(answer)) = tokio::time::timeout(super::REQUEST_TIMEOUT, asking).await else {
            return false;
        };
        answer.status == 200
            && serde_json::from_slice::<ServerHello>(&answer.body)
                .is_ok_and(|hello| hello.instance == instance)
    }

    /// Opens the WebSocket: the address resolved and checked now, the stream it allows, then
    /// the upgrade with the token.
    async fn connect(&mut self) -> Result<Socket, TransportError> {
        let protocol = |e: &dyn std::fmt::Display| TransportError::Protocol(e.to_string());
        let target = (self.connect.target)()?;
        let scheme = if target.pin().is_some() { "wss" } else { "ws" };
        let url = format!("{scheme}://{}/api/v1/sync", target.authority());
        let mut request = url.into_client_request().map_err(|e| protocol(&e))?;
        let bearer = HeaderValue::from_str(&format!("Bearer {}", self.connect.token))
            .map_err(|e| protocol(&e))?;
        request.headers_mut().insert(AUTHORIZATION, bearer);
        if let Ok(agent) = HeaderValue::from_str(&http::user_agent()) {
            request.headers_mut().insert(USER_AGENT, agent);
        }
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_FRAME_BYTES))
            .max_frame_size(Some(MAX_FRAME_BYTES));
        let opening = async {
            let stream = target.open().await?;
            match tokio_tungstenite::client_async_with_config(request, stream, Some(config)).await {
                Ok((socket, _)) => Ok(socket),
                Err(WsError::Http(response)) => Err(TransportError::Refused {
                    status: response.status().as_u16(),
                    retry_after: response
                        .headers()
                        .get(RETRY_AFTER)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.trim().parse().ok()),
                }),
                Err(WsError::Io(e)) => Err(TransportError::Unreachable(e.kind().to_string())),
                Err(e) => Err(protocol(&e)),
            }
        };
        match tokio::time::timeout(CONNECT_TIMEOUT, opening).await {
            Ok(socket) => socket,
            Err(_) => Err(TransportError::Unreachable("timed out".into())),
        }
    }

    /// Runs one connection until it ends.
    async fn serve(&mut self, socket: Socket) -> End {
        use std::future::poll_fn;
        let (mut sink, mut stream) = socket.split();
        let now = self.device.now_ms();
        // Frames waiting for the socket, and whether some were handed over but not flushed.
        let mut queue: VecDeque<Frame> = self.client.connect(now).into();
        // Noted now, joined once the server has welcomed the device.
        for doc in self.device.take_missing() {
            queue.extend(self.client.want(doc, &mut self.device, now));
        }
        let mut unflushed = false;
        // When the socket last took a frame while some waited.
        let mut progress = Instant::now();
        let mut heard = Instant::now();
        let mut next_tick = Instant::now() + TICK_BUSY;
        let mut online = false;
        let mut synced = false;
        let mut settle: Option<Instant> = Some(Instant::now() + SETTLE);
        let mut cursor = self.client.cursor();
        let end = loop {
            let feeding = !queue.is_empty();
            let writing = feeding || unflushed;
            let frames = tokio::select! {
                message = stream.next() => {
                    heard = Instant::now();
                    match message {
                        Some(Ok(Message::Binary(bytes))) => match Frame::decode(&bytes) {
                            Ok(frame) => {
                                let now = self.device.now_ms();
                                self.client.receive(frame, &mut self.device, now)
                            }
                            // A server that speaks another protocol: not ours to guess at.
                            Err(_) => break End::Lost(None),
                        },
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                        // Text, a close, an error or the end of the stream.
                        _ => break End::Lost(None),
                    }
                }
                // Room for a frame: hand over the next one; nothing left to hand over: flush.
                // Waiting is all this branch does, so dropping it for another loses nothing.
                wrote = poll_fn(|cx| if feeding {
                    sink.poll_ready_unpin(cx)
                } else {
                    sink.poll_flush_unpin(cx)
                }), if writing => {
                    if wrote.is_err() {
                        break End::Lost(None);
                    }
                    match queue.pop_front() {
                        Some(frame) if feeding => {
                            let message = Message::Binary(frame.encode().into());
                            if sink.start_send_unpin(message).is_err() {
                                break End::Lost(None);
                            }
                            unflushed = true;
                        }
                        _ => unflushed = false,
                    }
                    progress = Instant::now();
                    continue;
                }
                // The socket takes nothing: the connection is gone in all but name.
                () = tokio::time::sleep_until(progress + self.timing.send), if writing => {
                    break End::Lost(None);
                }
                signal = self.rx.recv() => match signal {
                    None | Some(Signal::Stop) => break End::Stop,
                    Some(Signal::Retry) => continue,
                    Some(Signal::Changed) => {
                        let now = self.device.now_ms();
                        let mut frames = Vec::new();
                        for doc in self.device.take_changed() {
                            frames.extend(self.client.changed(doc, &mut self.device, now));
                        }
                        for doc in self.device.take_missing() {
                            frames.extend(self.client.want(doc, &mut self.device, now));
                        }
                        frames
                    }
                },
                () = tokio::time::sleep_until(next_tick) => {
                    if !self.device.alive() {
                        break End::Stop;
                    }
                    if heard.elapsed() > self.timing.silence {
                        break End::Lost(None);
                    }
                    let quiet = self.client.quiet();
                    next_tick = Instant::now() + if quiet { TICK_QUIET } else { TICK_BUSY };
                    let now = self.device.now_ms();
                    let frames = self.client.tick(&mut self.device, now);
                    if quiet && frames.is_empty() {
                        continue;
                    }
                    frames
                }
                () = async { tokio::time::sleep_until(settle.unwrap_or_else(Instant::now)).await },
                    if settle.is_some() =>
                {
                    settle = None;
                    // A document the server refused does not sync: that is not "in sync".
                    if self.client.quiet() && self.client.blocked().is_empty() && !writing {
                        if !synced {
                            synced = true;
                            self.device.status(LinkStatus::Synced);
                        }
                    } else if !self.client.quiet() || writing {
                        // Still under way: look again, and keep the timers running.
                        settle = Some(Instant::now() + SETTLE);
                        next_tick = next_tick.min(Instant::now() + TICK_BUSY);
                    }
                    continue;
                }
            };
            if queue.is_empty() && !unflushed {
                progress = Instant::now();
            }
            queue.extend(frames);
            match self.client.phase() {
                Phase::Revoked => break End::Revoked,
                Phase::Upgrade => break End::Upgrade,
                Phase::Open if !online => {
                    online = true;
                    self.failures = 0;
                    self.device.status(LinkStatus::Online);
                }
                _ => {}
            }
            if self.client.cursor() != cursor {
                cursor = self.client.cursor();
                self.device.cursor_moved(cursor);
            }
            if online {
                synced = false;
                settle = Some(Instant::now() + SETTLE);
                next_tick = next_tick.min(Instant::now() + TICK_BUSY);
            }
        };
        // A goodbye when the socket still takes one; the server notices either way.
        let _ = tokio::time::timeout(Duration::from_secs(1), sink.close()).await;
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_to_its_cap_and_varies_by_a_quarter() {
        let t = Timing::default();
        for (failures, base) in [(1u32, 1u64), (2, 2), (3, 4), (6, 32), (7, 60), (40, 60)] {
            let base = Duration::from_secs(base);
            for random in [0u64, 1, 499, 12_345, u64::MAX] {
                let wait = backoff(&t, failures, random);
                assert!(wait >= base * 3 / 4, "{failures}: {wait:?}");
                assert!(wait < base * 5 / 4, "{failures}: {wait:?}");
            }
        }
        assert_ne!(backoff(&t, 3, 0), backoff(&t, 3, 777));
    }
}
