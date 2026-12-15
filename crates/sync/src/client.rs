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

use crate::link::{Inbox, Link, Source, ahead, decode_vv, encode_vv, update_end};
use crate::{ClockOffset, Frame, Hello, PING_INTERVAL_MS};

/// Requests without an answer after this long are sent again (`Hello`, `Changes`, `Join`).
pub const ASK_AGAIN_MS: u64 = crate::link::RESEND_MS;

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

impl Round {
    fn new(since: u64, now: u64) -> Round {
        Round {
            since,
            asked_at: now,
            named: BTreeSet::new(),
            page: BTreeSet::new(),
            done: None,
            head: None,
        }
    }

    /// Once every `DocChanged` of the page is in (frames may come in any order, or not at
    /// all, in which case the page is asked for again), answers the next `Changes` or ends
    /// the round.
    fn advance(&mut self, now: u64) -> Option<Frame> {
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
            self.asked_at = now;
            Some(Frame::Changes { since: seq })
        } else {
            self.head = Some(seq);
            None
        }
    }
}

/// The device side of one sync connection after another.
#[derive(Debug)]
pub struct Client {
    cfg: ClientConfig,
    phase: Phase,
    user: Option<UserId>,
    links: BTreeMap<DocId, Link>,
    inbox: Inbox,
    cursor: u64,
    round: Option<Round>,
    next_batch: u64,
    clock: ClockOffset,
    last_ping: u64,
    slow_until: u64,
    /// Documents the server rejected in this process, with the reason: they stay local until
    /// the app is updated (architecture §6.9).
    blocked: BTreeMap<DocId, String>,
}

impl Client {
    /// A client that starts from `cursor` (0 on the first start).
    pub fn new(cfg: ClientConfig, cursor: u64) -> Client {
        Client {
            cfg,
            phase: Phase::Offline,
            user: None,
            links: BTreeMap::new(),
            inbox: Inbox::default(),
            cursor,
            round: None,
            next_batch: 0,
            clock: ClockOffset::new(),
            last_ping: 0,
            slow_until: 0,
            blocked: BTreeMap::new(),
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
    pub fn cursor(&self) -> u64 {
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
        self.inbox = Inbox::default();
        self.round = None;
        self.slow_until = 0;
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
        true
    }

    fn join(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Option<Frame> {
        let link = self.links.entry(doc).or_default();
        if link.joined || link.asked_at.is_some() {
            return None;
        }
        if let Some(reason) = self.blocked.get(&doc) {
            link.blocked = Some(reason.clone());
        }
        link.asked_at = Some(now);
        let vv = store.version(doc).unwrap_or_default();
        Some(Frame::Join {
            doc,
            vv: encode_vv(&vv),
        })
    }

    fn flush(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
        if self.phase != Phase::Open || now < self.slow_until {
            return Vec::new();
        }
        match self.links.get_mut(&doc) {
            Some(link) => link.flush(doc, store, &mut self.next_batch, now),
            None => Vec::new(),
        }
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
            self.cursor = self.cursor.max(head);
            self.round = None;
        }
    }

    /// A local change of `doc` (a command of this device wrote it).
    pub fn changed(&mut self, doc: DocId, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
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
            round.asked_at = now;
            out.push(Frame::Changes { since: round.since });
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
                out.extend(self.join(doc, store, now));
                continue;
            }
            link.expire(now);
            out.extend(self.flush(doc, store, now));
        }
        if now.saturating_sub(self.last_ping) >= PING_INTERVAL_MS {
            self.last_ping = now;
            out.push(Frame::Ping { t0: now });
        }
        out
    }

    /// A frame from the server.
    pub fn receive(&mut self, frame: Frame, store: &mut dyn Replicas, now: u64) -> Vec<Frame> {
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
                    self.cursor = 0;
                }
                self.user = Some(w.user);
                if w.hub_seq < self.cursor {
                    // The server is behind this cursor (restored from a backup): ask for
                    // everything; version vectors take care of the rest.
                    self.cursor = 0;
                }
                self.phase = Phase::Open;
                self.last_ping = now;
                self.round = Some(Round::new(self.cursor, now));
                out.push(Frame::Changes { since: self.cursor });
                for doc in store.held() {
                    out.extend(self.join(doc, store, now));
                }
            }
            _ if self.phase != Phase::Open => {
                if let Frame::Error {
                    code: ErrorCode::UpgradeRequired,
                    ..
                } = frame
                {
                    self.phase = Phase::Upgrade;
                }
            }
            Frame::DocChanged { doc, hub_seq } => {
                if let Some(round) = &mut self.round
                    && round.head.is_none()
                {
                    round.named.insert(doc);
                    round.page.insert((hub_seq, doc));
                    out.extend(round.advance(now));
                }
                out.extend(self.join(doc, store, now));
                self.settle(store);
            }
            Frame::ChangesDone {
                hub_seq,
                more,
                count,
            } => {
                if let Some(round) = &mut self.round
                    && round.head.is_none()
                {
                    round.done = Some((hub_seq, more, count));
                    out.extend(round.advance(now));
                }
                self.settle(store);
            }
            Frame::Joined { doc, vv, .. } => {
                let Some(vv) = decode_vv(&vv) else {
                    return out;
                };
                let link = self.links.entry(doc).or_default();
                link.joined = true;
                link.asked_at = None;
                link.learn(&vv);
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
                    out.extend(self.flush(doc, store, now));
                }
                self.settle(store);
            }
            Frame::Pong { t0, ts, hub_seq } => {
                self.clock.observe(t0, ts, now);
                if self.round.is_none() && hub_seq > self.cursor {
                    self.round = Some(Round::new(self.cursor, now));
                    out.push(Frame::Changes { since: self.cursor });
                }
            }
            Frame::SlowDown { retry_after_ms } => {
                self.slow_until = now + u64::from(retry_after_ms);
                for link in self.links.values_mut() {
                    link.flight = None;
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
