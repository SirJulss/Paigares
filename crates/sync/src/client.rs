//! The device side of the protocol, as a state machine without sockets.
//!
//! The embedder owns the connection and the clock. It calls [`Client::connect`] when a
//! connection opens and sends what it answers, feeds every frame that arrives into
//! [`Client::receive`], reports local changes with [`Client::changed`], calls [`Client::tick`]
//! now and then (every second is plenty), and calls [`Client::disconnected`] when the
//! connection drops. Every call answers the frames to send, in order.
//!
//! A connection runs like this (plan "Sync, Server und Zusammenarbeit"):
//! 1. `Hello` → `Welcome`. An app older than `min_client` stops here ([`Phase::Upgrade`]).
//! 2. `Changes{since: cursor}` → `DocChanged`… `ChangesDone`: documents the server changed.
//! 3. `Join{doc, vv}` for every document held here and every document the server named →
//!    `Joined{vv}`; then each side sends the other what it lacks ([`crate::link`]).
//! 4. From then on, local changes go out as `Update` batches, and the server pushes what
//!    other devices write. `DocChanged` for a document not joined yet joins it.
//!
//! The cursor moves only when every document the server named up to it is here and caught up,
//! so a connection that drops half-way never skips a document; the embedder persists
//! [`Client::cursor`]. Every document held is joined on every connection, so local changes from
//! an earlier run are found without a persisted queue.

use std::collections::{BTreeMap, BTreeSet};

use paigares_model::{DocId, ErrorCode, ReadingRoute, UserId};
use serde::{Deserialize, Serialize};

use crate::link::{
    Batches, Inbox, Link, MAX_PART_BYTES, Source, ahead, decode_vv, encode_vv, update_end,
};
use crate::{ClockOffset, Frame, Hello, PING_INTERVAL_MS};

/// Requests without an answer after this long are sent again (`Hello`, `Changes`, `Join`).
pub const ASK_AGAIN_MS: u64 = crate::link::RESEND_MS;
/// Most `Join`s waiting for `Joined` at once; the rest wait their turn, so a first sync of
/// thousands of documents meets the server's rate with few `SlowDown`s.
pub const JOIN_WINDOW: usize = 32;
/// Most batches waiting for their `Ack` at once, across all documents.
pub const BATCH_WINDOW: usize = 8;

/// What an import did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Imported {
    /// The update is in and durable; `changed` is false when everything in it was here
    /// already.
    Applied {
        /// Something new arrived.
        changed: bool,
    },
    /// The update builds on changes that are not here; nothing was imported.
    Pending,
    /// The update breaks the schema or the rules; nothing was imported.
    Rejected(String),
    /// Storage failed; nothing was imported, and the sender will send again.
    Failed(String),
}

/// The documents of a device, as the client needs them.
pub trait Replicas: Source {
    /// Every document held here.
    fn held(&mut self) -> Vec<DocId>;
    /// Imports an update from the server; a document not held yet comes into being.
    fn import(&mut self, doc: DocId, bytes: &[u8]) -> Imported;
}

/// Who the client is, for `Hello`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    /// App version (semver).
    pub app: String,
    /// `linux`, `windows`, `macos`, `android` or `web`.
    pub platform: String,
    /// The Loro peer of the main replicas in this process.
    pub main_peer: u64,
    /// Where this device's handwriting is read.
    pub routing: ReadingRoute,
    /// Digest of the device's capabilities.
    pub caps_digest: u64,
    /// Largest part of a batch, and the size of parts it joins; [`MAX_PART_BYTES`] outside
    /// tests.
    pub part_bytes: usize,
}

impl ClientConfig {
    /// A device's settings with the protocol's part size.
    pub fn new(app: &str, platform: &str, main_peer: u64, routing: ReadingRoute) -> ClientConfig {
        ClientConfig {
            app: app.to_owned(),
            platform: platform.to_owned(),
            main_peer,
            routing,
            caps_digest: 0,
            part_bytes: MAX_PART_BYTES,
        }
    }
}

/// Where the connection stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// No connection.
    Offline,
    /// `Hello` sent at this time, no `Welcome` yet.
    Hello(u64),
    /// Syncing.
    Open,
    /// The server needs a newer app; nothing syncs until the app is updated.
    Upgrade,
    /// The server removed this device; local data stays.
    Revoked,
}

#[derive(Debug)]
struct Round {
    since: u64,
    /// The `Changes` the page's frames must answer.
    ask: u32,
    asked_at: u64,
    /// Documents the server named in this round.
    named: BTreeSet<DocId>,
    /// `DocChanged` of the page asked for, with their `hub_seq`.
    page: BTreeSet<(u64, DocId)>,
    /// The page's `ChangesDone`: its cursor, whether more follow, how many documents it named.
    done: Option<(u64, bool, u32)>,
    /// The cursor the round reaches, once its last page is in.
    head: Option<u64>,
}

/// Hands out `Changes` ids: never 0 (a live `DocChanged`), and never the same twice in one
/// connection, also across rounds.
#[derive(Debug, Default)]
struct Asks(u32);

impl Asks {
    fn next(&mut self) -> u32 {
        self.0 = self.0.checked_add(1).unwrap_or(1);
        self.0
    }
}

impl Round {
    /// A round from `since`, and its first `Changes`.
    fn start(since: u64, asks: &mut Asks, now: u64) -> (Round, Frame) {
        let mut round = Round {
            since,
            ask: 0,
            asked_at: now,
            named: BTreeSet::new(),
            page: BTreeSet::new(),
            done: None,
            head: None,
        };
        let frame = round.ask(asks, now);
        (round, frame)
    }

    /// Asks for the page from `since` (again): frames of earlier answers no longer count.
    fn ask(&mut self, asks: &mut Asks, now: u64) -> Frame {
        self.ask = asks.next();
        self.asked_at = now;
        self.page.clear();
        self.done = None;
        Frame::Changes {
            since: self.since,
            ask: self.ask,
        }
    }

    /// Once every `DocChanged` of the page is in (frames may come in any order, or not at
    /// all, in which case the page is asked for again), answers the next `Changes` or ends
    /// the round.
    fn advance(&mut self, asks: &mut Asks, now: u64) -> Option<Frame> {
        let (seq, more, count) = self.done?;
        let since = self.since;
        let got: BTreeSet<DocId> = self
            .page
            .iter()
            .filter(|(s, _)| since < *s && *s <= seq)
            .map(|(_, d)| *d)
            .collect();
        if (got.len() as u64) < u64::from(count) {
            return None;
        }
        self.done = None;
        self.page.clear();
        if more {
            self.since = seq;
            Some(self.ask(asks, now))
        } else {
            self.head = Some(seq);
            None
        }
    }
}

/// How far the device has the server's changes: every document the server changed up to
/// `seq` in the counter's run `epoch` is here. The embedder persists it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// The run of the server's counter ([`crate::Welcome::epoch`]); 0 before the first one.
    pub epoch: u64,
    /// The server's change counter.
    pub seq: u64,
}

/// The device side of one sync connection after another.
#[derive(Debug)]
pub struct Client {
    cfg: ClientConfig,
    phase: Phase,
    user: Option<UserId>,
    links: BTreeMap<DocId, Link>,
    inbox: Inbox,
    cursor: Cursor,
    round: Option<Round>,
    asks: Asks,
    batches: Batches,
    clock: ClockOffset,
    last_ping: u64,
    slow_until: u64,
    /// No `Join` goes out before this time (`SlowDown` for a join).
    join_after: u64,
    /// Documents with a `Join` sent and no `Joined` yet ([`JOIN_WINDOW`]).
    joining: BTreeSet<DocId>,
    /// Documents to join once there is room.
    to_join: BTreeSet<DocId>,
    /// Documents with a batch in flight ([`BATCH_WINDOW`]).
    flying: BTreeSet<DocId>,
    /// Documents that may have something to send once there is room or the wait is over.
    waiting: BTreeSet<DocId>,
    /// Documents the server has no room for on this connection (`RateLimited` for a join):
    /// not asked again until the next connection.
    no_room: BTreeSet<DocId>,
    /// Documents the server rejected in this process, with the reason: they stay local until
    /// the app is updated (architecture §6.9).
    blocked: BTreeMap<DocId, String>,
    /// Documents the device's library or a course lists and the device does not hold
    /// ([`Client::want`]): joined on every connection until they are here.
    wanted: BTreeSet<DocId>,
}

impl Client {
    /// A client that starts from `cursor` (the default on the first start).
    pub fn new(cfg: ClientConfig, cursor: Cursor) -> Client {
        let part_bytes = cfg.part_bytes;
        Client {
            cfg,
            phase: Phase::Offline,
            user: None,
            links: BTreeMap::new(),
            inbox: Inbox::new(part_bytes),
            cursor,
            round: None,
            asks: Asks::default(),
            batches: Batches::new(part_bytes),
            clock: ClockOffset::new(),
            last_ping: 0,
            slow_until: 0,
            join_after: 0,
            joining: BTreeSet::new(),
            to_join: BTreeSet::new(),
            flying: BTreeSet::new(),
            waiting: BTreeSet::new(),
            no_room: BTreeSet::new(),
            blocked: BTreeMap::new(),
            wanted: BTreeSet::new(),
        }
    }

    /// Where the connection stands.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The person the server signed in, once welcomed.
    pub fn user(&self) -> Option<UserId> {
        self.user
    }

    /// The change cursor to persist: every document the server changed up to it is here.
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// The measured clock offset to the server.
    pub fn clock(&self) -> &ClockOffset {
        &self.clock
    }

    /// Documents that do not sync, with the reason.
    pub fn blocked(&self) -> &BTreeMap<DocId, String> {
        &self.blocked
    }

    /// A connection opened: answers `Hello`.
    pub fn connect(&mut self, now: u64) -> Vec<Frame> {
        if matches!(self.phase, Phase::Upgrade | Phase::Revoked) {
            return Vec::new();
        }
        self.reset();
        self.phase = Phase::Hello(now);
        vec![self.hello()]
    }

    /// The connection dropped.
    pub fn disconnected(&mut self) {
        if matches!(self.phase, Phase::Hello(_) | Phase::Open) {
            self.phase = Phase::Offline;
        }
        self.reset();
    }

    fn reset(&mut self) {
        self.links.clear();
        self.inbox = Inbox::new(self.cfg.part_bytes);
        self.round = None;
        self.slow_until = 0;
        self.join_after = 0;
        self.joining.clear();
        self.to_join.clear();
        self.flying.clear();
        self.waiting.clear();
        self.no_room.clear();
    }

    fn hello(&self) -> Frame {
        Frame::Hello(Hello {
            protocol: paigares_model::PROTOCOL,
            app: self.cfg.app.clone(),
            platform: self.cfg.platform.clone(),
            main_peer: self.cfg.main_peer,
            routing: self.cfg.routing,
            caps_digest: self.cfg.caps_digest,
        })
    }

    /// Whether nothing is under way as far as this side knows, without reading a document:
    /// welcomed, the change round done, no join waiting or sent, no batch in flight and none
    /// held back. Cheaper than [`Client::synced`], which compares every document's version.
    pub fn quiet(&self) -> bool {
        self.phase == Phase::Open
            && self.round.is_none()
            && self.inbox.is_empty()
            && self.joining.is_empty()
            && self.to_join.is_empty()
            && self.flying.is_empty()
            && self.waiting.is_empty()
            // A document the server had no room for waits for the next connection.
            && self.no_room.is_empty()
    }

    /// Whether everything is in sync: welcomed, the change round done, every document held
    /// here joined, and nothing pending or in flight on either side as far as this side knows.
    pub fn synced(&self, store: &mut dyn Replicas) -> bool {
        if self.phase != Phase::Open || self.round.is_some() || !self.inbox.is_empty() {
            return false;
        }
        for doc in store.held() {
            if self.blocked.contains_key(&doc) {
                continue;
            }
            let Some(link) = self.links.get(&doc) else {
                return false;
            };
            if !link.joined || link.flight.is_some() {
                return false;
            }
            let local = store.version(doc);
            if link.pending(local.as_ref()) {
                return false;
            }
            // The server's version is all here.
            if let (Some(peer), Some(local)) = (&link.peer, &local)
                && ahead(peer, local)
            {
                return false;
            }
        }
        // A document asked for because something lists it: the server has answered, and what
        // it has of it is here (nothing, when the server does not have it either).
        for doc in &self.wanted {
            if self.blocked.contains_key(doc) || self.no_room.contains(doc) {
                continue;
            }
            if store.version(*doc).is_some() {
                continue;
            }
            match self.links.get(doc) {
                Some(link) if link.joined => {
                    if link.peer.as_ref().is_some_and(|peer| !peer.is_empty()) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        true
    }

    /// The device's library or one of its courses lists `doc`, and the device does not hold
    /// it (it deleted its copy as a leftover, and another device brought the entry back): asks
    /// the server for it, now and on every later connection until it is here.
    pub fn want(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        if store.version(doc).is_some() {
            self.wanted.remove(&doc);
            return Vec::new();
        }
        self.wanted.insert(doc);
        if self.phase != Phase::Open {
            return Vec::new();
        }
        self.join(doc, store, now).into_iter().collect()
    }

    /// Joins `doc`, or queues it while [`JOIN_WINDOW`] joins are open or the server asked
    /// to wait.
    fn join(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Option<Frame> {
        if self.no_room.contains(&doc) {
            return None;
        }
        let full = self.joining.len() >= JOIN_WINDOW || now < self.join_after;
        let link = self.links.entry(doc).or_default();
        if link.joined || link.asked_at.is_some() {
            return None;
        }
        if let Some(reason) = self.blocked.get(&doc) {
            link.blocked = Some(reason.clone());
        }
        if full {
            self.to_join.insert(doc);
            return None;
        }
        link.asked_at = Some(now);
        self.to_join.remove(&doc);
        self.joining.insert(doc);
        let vv = store.version(doc).unwrap_or_default();
        Some(Frame::Join {
            doc,
            vv: encode_vv(&vv),
        })
    }

    /// Sends what `doc` has to send, or keeps it waiting while [`BATCH_WINDOW`] batches are
    /// in flight or the server asked to wait.
    fn flush(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        if self.phase != Phase::Open {
            return Vec::new();
        }
        let full = self.flying.len() >= BATCH_WINDOW || now < self.slow_until;
        let Some(link) = self.links.get_mut(&doc) else {
            return Vec::new();
        };
        if !link.joined || link.blocked.is_some() || link.flight.is_some() {
            return Vec::new();
        }
        if full {
            self.waiting.insert(doc);
            return Vec::new();
        }
        self.waiting.remove(&doc);
        let frames = link.flush(doc, store, &mut self.batches, now);
        if link.flight.is_some() {
            self.flying.insert(doc);
        }
        frames
    }

    /// Fills the windows from the queues.
    fn more(&mut self, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        let mut out = Vec::new();
        if self.phase != Phase::Open {
            return out;
        }
        while self.joining.len() < JOIN_WINDOW && now >= self.join_after {
            let Some(doc) = self.to_join.pop_first() else {
                break;
            };
            out.extend(self.join(doc, store, now));
        }
        while self.flying.len() < BATCH_WINDOW && now >= self.slow_until {
            let Some(doc) = self.waiting.pop_first() else {
                break;
            };
            out.extend(self.flush(doc, store, now));
        }
        out
    }

    /// A batch of `doc` is no longer in flight.
    fn landed(&mut self, doc: DocId) {
        self.flying.remove(&doc);
    }

    fn caught_up(&self, doc: DocId, store: &mut dyn Replicas) -> bool {
        if self.blocked.contains_key(&doc) {
            return true;
        }
        let Some(link) = self.links.get(&doc) else {
            return false;
        };
        if !link.joined {
            return false;
        }
        match (&link.peer, store.version(doc)) {
            (Some(peer), Some(local)) => !ahead(peer, &local),
            (Some(peer), None) => peer.is_empty(),
            _ => false,
        }
    }

    /// Lets go of a document this device deleted: it is not joined, sent or waited for any
    /// more, and the change round no longer waits for it to catch up, which it never would.
    /// A later change from another device joins it again.
    fn forget(&mut self, doc: DocId, store: &mut dyn Replicas) {
        self.wanted.remove(&doc);
        self.links.remove(&doc);
        self.joining.remove(&doc);
        self.to_join.remove(&doc);
        self.flying.remove(&doc);
        self.waiting.remove(&doc);
        if let Some(round) = &mut self.round {
            round.named.remove(&doc);
        }
        self.settle(store);
    }

    /// Moves the cursor once the round's documents are all caught up.
    fn settle(&mut self, store: &mut dyn Replicas) {
        let Some(round) = &self.round else {
            return;
        };
        let Some(head) = round.head else {
            return;
        };
        let named: Vec<DocId> = round.named.iter().copied().collect();
        if named.into_iter().all(|d| self.caught_up(d, store)) {
            self.cursor.seq = self.cursor.seq.max(head);
            self.round = None;
        }
    }

    /// A local change of `doc` (a command of this device wrote or deleted it).
    pub fn changed(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        if store.version(doc).is_none() {
            self.forget(doc, store);
            return Vec::new();
        }
        if self.phase != Phase::Open {
            return Vec::new();
        }
        if self.links.get(&doc).is_some_and(|l| l.joined) {
            return self.flush(doc, store, now);
        }
        self.join(doc, store, now).into_iter().collect()
    }

    /// Timers: asks again what was not answered, sends again what was not acknowledged, and
    /// pings for the clock offset.
    pub fn tick(&mut self, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        let mut out = Vec::new();
        match self.phase {
            Phase::Hello(at) if now.saturating_sub(at) >= ASK_AGAIN_MS => {
                self.phase = Phase::Hello(now);
                out.push(self.hello());
                return out;
            }
            Phase::Open => {}
            _ => return out,
        }
        self.inbox.expire(now);
        if let Some(round) = &mut self.round
            && round.head.is_none()
            && now.saturating_sub(round.asked_at) >= ASK_AGAIN_MS
        {
            out.push(round.ask(&mut self.asks, now));
        }
        let docs: Vec<DocId> = self.links.keys().copied().collect();
        for doc in docs {
            let Some(link) = self.links.get_mut(&doc) else {
                continue;
            };
            if !link.joined
                && link
                    .asked_at
                    .is_some_and(|at| now.saturating_sub(at) >= ASK_AGAIN_MS)
            {
                link.asked_at = None;
                self.joining.remove(&doc);
                out.extend(self.join(doc, store, now));
                continue;
            }
            // Only a batch that waited too long goes again here. Everything else is sent when
            // it happens (a local change, `Joined`, `Ack`, `Want`) or waits in `waiting`, so a
            // quiet tick reads no document.
            if link.expire(now) {
                self.flying.remove(&doc);
                out.extend(self.flush(doc, store, now));
            }
        }
        // The windows hold only what is really open: batches that expired above left, and so
        // did joins the server answered some other way.
        self.flying = self
            .links
            .iter()
            .filter(|(_, l)| l.flight.is_some())
            .map(|(d, _)| *d)
            .collect();
        self.joining = self
            .links
            .iter()
            .filter(|(_, l)| !l.joined && l.asked_at.is_some())
            .map(|(d, _)| *d)
            .collect();
        out.extend(self.more(store, now));
        if now.saturating_sub(self.last_ping) >= PING_INTERVAL_MS {
            self.last_ping = now;
            out.push(Frame::Ping { t0: now });
        }
        out
    }

    /// A frame from the server.
    pub fn receive(&mut self, frame: Frame, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        let mut out = self.answer(frame, store, now);
        out.extend(self.more(store, now));
        out
    }

    fn answer(&mut self, frame: Frame, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        let mut out = Vec::new();
        match frame {
            Frame::Welcome(w) => {
                if !matches!(self.phase, Phase::Hello(_)) {
                    return out;
                }
                if !crate::semver::accepts(&w.min_client, &self.cfg.app) {
                    self.phase = Phase::Upgrade;
                    return out;
                }
                if w.protocol != paigares_model::PROTOCOL {
                    self.phase = Phase::Upgrade;
                    return out;
                }
                if self.user.is_some_and(|u| u != w.user) {
                    // Another account: start over rather than mix cursors.
                    self.cursor = Cursor::default();
                }
                self.user = Some(w.user);
                if w.epoch != self.cursor.epoch || w.hub_seq < self.cursor.seq {
                    // Another run of the server's counter (it started again, maybe on a
                    // restored backup, where the same numbers name other changes): ask for
                    // everything; version vectors take care of the rest.
                    self.cursor = Cursor {
                        epoch: w.epoch,
                        seq: 0,
                    };
                }
                self.phase = Phase::Open;
                self.last_ping = now;
                let (round, ask) = Round::start(self.cursor.seq, &mut self.asks, now);
                self.round = Some(round);
                out.push(ask);
                for doc in store.held() {
                    out.extend(self.join(doc, store, now));
                }
                self.wanted.retain(|doc| store.version(*doc).is_none());
                for doc in self.wanted.clone() {
                    out.extend(self.join(doc, store, now));
                }
            }
            _ if self.phase != Phase::Open => match frame {
                Frame::Error {
                    code: ErrorCode::UpgradeRequired,
                    ..
                } => self.phase = Phase::Upgrade,
                // The server sends `Revoked` in place of `Welcome` when the device was
                // removed between the upgrade and the opening of the connection.
                Frame::Revoked if matches!(self.phase, Phase::Hello(_)) => {
                    self.phase = Phase::Revoked;
                    self.reset();
                }
                _ => {}
            },
            Frame::DocChanged { doc, hub_seq, ask } => {
                if let Some(round) = &mut self.round
                    && round.head.is_none()
                {
                    round.named.insert(doc);
                    // Only the answer to the page's own `Changes` counts towards it.
                    if ask == round.ask {
                        round.page.insert((hub_seq, doc));
                        out.extend(round.advance(&mut self.asks, now));
                    }
                }
                out.extend(self.join(doc, store, now));
                self.settle(store);
            }
            Frame::ChangesDone {
                ask,
                hub_seq,
                more,
                count,
            } => {
                if let Some(round) = &mut self.round
                    && round.head.is_none()
                    && ask == round.ask
                {
                    round.done = Some((hub_seq, more, count));
                    out.extend(round.advance(&mut self.asks, now));
                }
                self.settle(store);
            }
            Frame::Joined { doc, vv, .. } => {
                let Some(vv) = decode_vv(&vv) else {
                    return out;
                };
                // An answer nobody waits for: the device deleted the document after it had asked
                // (the frame was on its way), or the frame came twice. Taking it would mark the
                // document joined with what the server holds, while the server believes the
                // device has it all, as the `Join` said; a later `DocChanged` would then not
                // ask again, and the change round would wait for the document for as long as
                // the connection lives.
                let Some(link) = self.links.get_mut(&doc) else {
                    return out;
                };
                if !link.joined && link.asked_at.is_none() {
                    return out;
                }
                link.joined = true;
                link.asked_at = None;
                link.learn(&vv);
                self.joining.remove(&doc);
                self.to_join.remove(&doc);
                out.extend(self.flush(doc, store, now));
                self.settle(store);
            }
            Frame::Want { doc, vv } => {
                let Some(vv) = decode_vv(&vv) else {
                    return out;
                };
                if let Some(link) = self.links.get_mut(&doc) {
                    link.peer = Some(vv);
                    link.flight = None;
                }
                self.landed(doc);
                out.extend(self.flush(doc, store, now));
            }
            Frame::Update {
                doc,
                batch,
                part,
                parts,
                bytes,
            } => {
                let whole = match self.inbox.accept(doc, batch, part, parts, bytes, now) {
                    Ok(Some(w)) => w,
                    Ok(None) => return out,
                    Err(_) => return out,
                };
                out.extend(self.import(doc, batch, &whole, store, now));
                self.settle(store);
            }
            Frame::Ack { doc, batch } => {
                if let Some(link) = self.links.get_mut(&doc)
                    && link.acked(batch)
                {
                    self.landed(doc);
                    out.extend(self.flush(doc, store, now));
                }
                self.settle(store);
            }
            Frame::Pong {
                t0,
                ts,
                hub_seq,
                epoch,
            } => {
                self.clock.observe(t0, ts, now);
                let restarted = epoch != self.cursor.epoch;
                if restarted {
                    self.cursor = Cursor { epoch, seq: 0 };
                }
                if restarted || (self.round.is_none() && hub_seq > self.cursor.seq) {
                    let (round, ask) = Round::start(self.cursor.seq, &mut self.asks, now);
                    self.round = Some(round);
                    out.push(ask);
                }
            }
            Frame::SlowDown {
                retry_after_ms,
                doc,
                batch,
            } => {
                // Only the refused batch or join goes again, after the wait; batches the server
                // took keep their `Ack`.
                let until = now + u64::from(retry_after_ms);
                let Some(doc) = doc else {
                    self.slow_until = self.slow_until.max(until);
                    return out;
                };
                let Some(link) = self.links.get_mut(&doc) else {
                    return out;
                };
                if batch == 0 {
                    if !link.joined && link.asked_at.is_some() {
                        link.asked_at = None;
                        self.joining.remove(&doc);
                        self.to_join.insert(doc);
                        self.join_after = self.join_after.max(until);
                    }
                } else if link.flight.as_ref().is_some_and(|f| f.batch == batch) {
                    link.flight = None;
                    self.landed(doc);
                    self.waiting.insert(doc);
                    self.slow_until = self.slow_until.max(until);
                }
            }
            Frame::RoleChanged { doc, role } => {
                // Rebase comes with sharing (after v1.0); until then a lost write role stops
                // sending this document, and nothing local is dropped.
                if !matches!(
                    role,
                    Some(paigares_model::Role::Owner | paigares_model::Role::Editor)
                ) {
                    self.block(doc, "the write role was removed".into());
                }
            }
            Frame::Revoked => {
                self.phase = Phase::Revoked;
                self.reset();
            }
            Frame::Error { doc, code, reason } => match (doc, code) {
                (_, ErrorCode::UpgradeRequired) => {
                    self.phase = Phase::Upgrade;
                    self.reset();
                }
                (
                    Some(doc),
                    ErrorCode::Rejected
                    | ErrorCode::Forbidden
                    | ErrorCode::PayloadTooLarge
                    | ErrorCode::BadRequest,
                ) => {
                    let why = format!("{}: {}", code.as_str(), reason.unwrap_or_default());
                    self.block(doc, why);
                    self.settle(store);
                }
                // The server holds as many documents on this connection as it allows: this
                // join waits for the next connection and frees its place in the window.
                (Some(doc), ErrorCode::RateLimited) => {
                    if let Some(link) = self.links.get_mut(&doc)
                        && !link.joined
                    {
                        link.asked_at = None;
                        self.joining.remove(&doc);
                        self.to_join.remove(&doc);
                        self.no_room.insert(doc);
                    }
                }
                // Storage full, internal errors: the batch stays unacknowledged and goes again.
                _ => {}
            },
            Frame::Hello(_)
            | Frame::Changes { .. }
            | Frame::Join { .. }
            | Frame::Ping { .. }
            | Frame::Ephemeral { .. }
            | Frame::Claim { .. } => {}
        }
        out
    }

    fn block(&mut self, doc: DocId, why: String) {
        self.blocked.insert(doc, why.clone());
        let link = self.links.entry(doc).or_default();
        link.blocked = Some(why);
        link.flight = None;
        // The server answered: the join is over, and the document leaves both windows.
        link.asked_at = None;
        self.landed(doc);
        self.joining.remove(&doc);
        self.to_join.remove(&doc);
        self.waiting.remove(&doc);
    }

    fn import(
        &mut self,
        doc: DocId,
        batch: u64,
        bytes: &[u8],
        store: &mut dyn Replicas,
        now: u64,
    ) -> Vec<Frame> {
        match store.import(doc, bytes) {
            Imported::Applied { .. } => {
                let link = self.links.entry(doc).or_default();
                if let Some(end) = update_end(bytes) {
                    // The server holds what it sent; sending it back would be an echo.
                    if link.peer.is_some() {
                        link.learn(&end);
                    }
                }
                let mut out = vec![Frame::Ack { doc, batch }];
                out.extend(self.flush(doc, store, now));
                out
            }
            Imported::Pending => {
                let vv = store.version(doc).unwrap_or_default();
                vec![Frame::Want {
                    doc,
                    vv: encode_vv(&vv),
                }]
            }
            Imported::Rejected(reason) => {
                self.block(doc, format!("an update from the server: {reason}"));
                vec![Frame::Error {
                    doc: Some(doc),
                    code: ErrorCode::Rejected,
                    reason: Some(reason),
                }]
            }
            // Not acknowledged: the server sends it again.
            Imported::Failed(_) => Vec::new(),
        }
    }
}
