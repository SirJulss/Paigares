//! The server side of the protocol, as a state machine without sockets.
//!
//! One [`Hub`] serves every connection of a server. The embedder (the server binary)
//! authenticates the upgrade, calls [`Hub::open`] with the signed-in person and device, feeds
//! every frame into [`Hub::receive`], calls [`Hub::tick`] now and then and [`Hub::close`] when
//! a connection ends. Every call answers [`Out`]s: frames for any connection (a change on one
//! is pushed to the others) and connections to close.
//!
//! - **Rooms:** `Join` needs read access, `Update` write access ([`HubStore::role`]).
//! - **Validation:** [`HubStore::import`] checks every batch on a fork before it touches the
//!   document ([`crate::validate::check_batch`]); a rejected batch gets `Error{rejected}`.
//! - **Rate:** three budgets per connection. Batches: 50 a second with a burst of 200, one
//!   token per batch however many parts it has. Bytes: 8 MiB a second with a burst of 16 MiB;
//!   a batch is let in while the budget is above zero and may take it into debt, so the
//!   largest batch always gets through and the sustained rate stays bounded. Joins of
//!   documents the server does not have yet: 200 a second with a burst of 1,000. Beyond that
//!   the batch or join is dropped and the client gets `SlowDown` naming it.
//! - **Bounds per connection:** at most [`HubConfig::max_links`] documents, and the parts of
//!   batches being joined at most twice the largest batch ([`Inbox::max_bytes`]).
//! - **Push:** after a change, every other connection joined to the document gets what it
//!   lacks; connections that may read it but have not joined get `DocChanged`.
//! - **Pacing:** the embedder reports the bytes still queued for each connection
//!   ([`Hub::backlog`]). No new batch starts while more than [`HubConfig::backlog_bytes`] (one
//!   largest batch) wait; the documents held back that way are kept per connection and sent
//!   by the next call that finds the queue low enough, whatever its frame. A batch still in a
//!   queue that long is not sent again. A slow but live device gets its documents one after
//!   another instead of a backlog the hub made itself.

use std::collections::{BTreeMap, BTreeSet};

use paigares_model::{DeviceId, DocId, ErrorCode, Role, UserId};

use crate::client::Imported;
use crate::link::{
    BadPart, Batches, Inbox, Link, MAX_BATCH_BYTES, MAX_PART_BYTES, Source, decode_vv, encode_vv,
    update_end,
};
use crate::{CHANGES_PAGE, Frame, HELLO_TIMEOUT_MS, Welcome};

/// Who is on a connection: the server knows this from the device token before any frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Author {
    /// The signed-in person.
    pub user: UserId,
    /// The paired device (a session id for browsers).
    pub device: DeviceId,
}

/// A connection, numbered by the embedder.
pub type ConnId = u64;

/// What the hub asks the embedder to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// Send a frame on a connection.
    Send(ConnId, Frame),
    /// Close a connection.
    Close(ConnId),
}

/// The documents of the server, as the hub needs them.
pub trait HubStore: Source {
    /// The change counter now.
    fn head(&mut self) -> u64;
    /// The run of the change counter: a new value whenever the counter may have gone back
    /// (a start on restored storage, or any start, when that cannot be told apart).
    fn epoch(&mut self) -> u64;
    /// Documents `user` may read that changed after `since`, in `hub_seq` order, at most
    /// `limit`.
    fn changes(&mut self, user: UserId, since: u64, limit: usize) -> Vec<(DocId, u64)>;
    /// The role of `user` for `doc`; `None` when they may not read it. A document that does
    /// not exist yet answers the role its creator would get.
    fn role(&mut self, user: UserId, doc: DocId) -> Option<Role>;
    /// Validates and stores a batch from `author`.
    fn import(&mut self, doc: DocId, bytes: &[u8], author: &Author) -> Imported;
    /// The change counter after the document's last change.
    fn seq(&mut self, doc: DocId) -> u64;
}

/// Settings of the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HubConfig {
    /// Server version (semver).
    pub server: String,
    /// Oldest app version accepted.
    pub min_client: String,
    /// Batches per second per connection.
    pub updates_per_s: u32,
    /// Batches a connection may send at once before the rate applies.
    pub burst: u32,
    /// Bytes of batches per second per connection.
    pub bytes_per_s: usize,
    /// Bytes a connection may send at once; at least the largest batch.
    pub byte_burst: usize,
    /// Joins of documents the server does not have yet, per second per connection.
    pub joins_per_s: u32,
    /// Such joins a connection may send at once.
    pub join_burst: u32,
    /// Documents named in one `Changes` answer.
    pub changes_page: u32,
    /// Largest part of a batch the hub sends, and the size of parts it joins.
    pub part_bytes: usize,
    /// Most documents one connection may join or be told about.
    pub max_links: usize,
    /// Bytes queued for a connection above which no new batch starts ([`Hub::backlog`]).
    pub backlog_bytes: usize,
}

impl HubConfig {
    /// The plan's values for a server of version `server` that accepts apps from `min_client`.
    pub fn new(server: &str, min_client: &str) -> HubConfig {
        HubConfig {
            server: server.to_owned(),
            min_client: min_client.to_owned(),
            updates_per_s: 50,
            burst: 200,
            bytes_per_s: 8 << 20,
            byte_burst: MAX_BATCH_BYTES,
            joins_per_s: 200,
            join_burst: 1_000,
            changes_page: CHANGES_PAGE,
            part_bytes: MAX_PART_BYTES,
            max_links: 65_536,
            backlog_bytes: MAX_BATCH_BYTES,
        }
    }
}

/// A token bucket, in thousandths of a unit (a batch, a join, a byte).
#[derive(Debug)]
struct Bucket {
    /// Units per second.
    per_s: u64,
    /// Most units it holds.
    burst: u64,
    /// May a cost take it below zero (bytes), as long as it is above zero before?
    debt: bool,
    milli: i64,
    at: u64,
}

impl Bucket {
    fn new(per_s: u64, burst: u64, debt: bool, now: u64) -> Bucket {
        Bucket {
            per_s: per_s.max(1),
            burst,
            debt,
            milli: i64::try_from(burst.saturating_mul(1000)).unwrap_or(i64::MAX),
            at: now,
        }
    }

    fn refill(&mut self, now: u64) {
        let cap = i64::try_from(self.burst.saturating_mul(1000)).unwrap_or(i64::MAX);
        let add = now.saturating_sub(self.at).saturating_mul(self.per_s);
        self.milli = self
            .milli
            .saturating_add(i64::try_from(add).unwrap_or(i64::MAX))
            .min(cap);
        self.at = now;
    }

    /// Milliseconds until `cost` may be spent; 0 when it may now.
    fn wait(&self, cost: u64) -> u32 {
        let need = if self.debt {
            1
        } else {
            i64::try_from(cost.saturating_mul(1000)).unwrap_or(i64::MAX)
        };
        if self.milli >= need {
            return 0;
        }
        let short = u64::try_from(need.saturating_sub(self.milli)).unwrap_or(u64::MAX);
        u32::try_from(short.div_ceil(self.per_s).max(1)).unwrap_or(u32::MAX)
    }

    fn spend(&mut self, cost: u64) {
        let milli = i64::try_from(cost.saturating_mul(1000)).unwrap_or(i64::MAX);
        self.milli = self.milli.saturating_sub(milli);
    }

    /// Spends `cost` now, or answers how long to wait.
    fn take(&mut self, cost: u64, now: u64) -> Result<(), u32> {
        self.refill(now);
        match self.wait(cost) {
            0 => {
                self.spend(cost);
                Ok(())
            }
            wait => Err(wait),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ConnPhase {
    AwaitHello(u64),
    Open,
}

#[derive(Debug)]
struct Conn {
    who: Author,
    phase: ConnPhase,
    links: BTreeMap<DocId, Link>,
    roles: BTreeMap<DocId, Role>,
    inbox: Inbox,
    /// Batches, bytes of batches, and joins of documents the server lacks.
    batch_budget: Bucket,
    byte_budget: Bucket,
    join_budget: Bucket,
    out: Outbound,
}

/// What a connection has on its way out, for pacing.
#[derive(Debug)]
struct Outbound {
    batches: Batches,
    /// Above this many bytes queued, no new batch starts.
    limit: usize,
    /// Bytes queued for the connection and not yet taken by its socket, as the embedder last
    /// reported them ([`Hub::backlog`]).
    reported: usize,
    /// [`Outbound::reported`] plus the batches started during the current call.
    backlog: usize,
    /// Documents whose batch was held back because too much was queued.
    held: BTreeSet<DocId>,
}

impl Outbound {
    /// Sends what `doc` lacks on `link`, or holds the document back while too much is queued.
    fn flush(
        &mut self,
        conn: ConnId,
        doc: DocId,
        link: &mut Link,
        store: &mut dyn HubStore,
        now: u64,
    ) -> Vec<Out> {
        if self.backlog > self.limit {
            self.held.insert(doc);
            return Vec::new();
        }
        self.held.remove(&doc);
        let frames = link.flush(doc, store, &mut self.batches, now);
        self.backlog += batch_bytes(&frames);
        frames.into_iter().map(|f| send(conn, f)).collect()
    }
}

/// Bytes of the batches among `frames`, for the backlog.
fn batch_bytes(frames: &[Frame]) -> usize {
    frames
        .iter()
        .map(|f| match f {
            Frame::Update { bytes, .. } => bytes.len(),
            _ => 0,
        })
        .sum()
}

/// The server side of all sync connections.
#[derive(Debug)]
pub struct Hub {
    cfg: HubConfig,
    conns: BTreeMap<ConnId, Conn>,
}

fn send(conn: ConnId, frame: Frame) -> Out {
    Out::Send(conn, frame)
}

fn error(conn: ConnId, doc: Option<DocId>, code: ErrorCode, reason: &str) -> Out {
    Out::Send(
        conn,
        Frame::Error {
            doc,
            code,
            reason: Some(reason.to_owned()),
        },
    )
}

impl Hub {
    /// A hub without connections.
    pub fn new(cfg: HubConfig) -> Hub {
        Hub {
            cfg,
            conns: BTreeMap::new(),
        }
    }

    /// The open connections.
    pub fn connections(&self) -> impl Iterator<Item = ConnId> + '_ {
        self.conns.keys().copied()
    }

    /// What a connection holds: documents it joined or blocked, and batches being joined.
    pub fn state(&self, conn: ConnId) -> Option<(usize, usize)> {
        self.conns
            .get(&conn)
            .map(|c| (c.links.len(), c.inbox.len()))
    }

    /// Whether every open connection has everything the store holds of the documents it
    /// joined, as far as the hub knows: nothing in flight, nothing pending.
    pub fn settled(&self, store: &mut dyn HubStore) -> bool {
        self.conns.values().all(|c| {
            c.inbox.is_empty()
                && c.links.iter().all(|(doc, link)| {
                    link.blocked.is_some()
                        || (link.flight.is_none() && !link.pending(store.version(*doc).as_ref()))
                })
        })
    }

    /// An authenticated connection opened; `Hello` must follow within 5 s.
    pub fn open(&mut self, conn: ConnId, who: Author, now: u64) {
        self.conns.insert(
            conn,
            Conn {
                who,
                phase: ConnPhase::AwaitHello(now),
                links: BTreeMap::new(),
                roles: BTreeMap::new(),
                inbox: Inbox::new(self.cfg.part_bytes),
                batch_budget: Bucket::new(
                    u64::from(self.cfg.updates_per_s),
                    u64::from(self.cfg.burst),
                    false,
                    now,
                ),
                byte_budget: Bucket::new(
                    self.cfg.bytes_per_s as u64,
                    self.cfg.byte_burst.max(MAX_BATCH_BYTES) as u64,
                    true,
                    now,
                ),
                join_budget: Bucket::new(
                    u64::from(self.cfg.joins_per_s),
                    u64::from(self.cfg.join_burst),
                    false,
                    now,
                ),
                out: Outbound {
                    batches: Batches::new(self.cfg.part_bytes),
                    limit: self.cfg.backlog_bytes,
                    reported: 0,
                    backlog: 0,
                    held: BTreeSet::new(),
                },
            },
        );
    }

    /// The bytes queued for `conn` that its socket has not taken yet. The embedder reports
    /// this before each call; the hub starts no new batch while more than one largest batch
    /// waits, and sends none again while anything waits.
    pub fn backlog(&mut self, conn: ConnId, bytes: usize) {
        if let Some(c) = self.conns.get_mut(&conn) {
            c.out.reported = bytes;
        }
    }

    /// Starts a call: what was queued is what the embedder last reported (an embedder that
    /// never reports leaves every backlog at zero, and nothing is paced), and the documents
    /// held back go out where the queue is low enough now.
    fn begin(&mut self, store: &mut dyn HubStore, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        for (&id, c) in &mut self.conns {
            c.out.backlog = c.out.reported;
            if c.phase != ConnPhase::Open {
                continue;
            }
            for doc in std::mem::take(&mut c.out.held) {
                if let Some(link) = c.links.get_mut(&doc) {
                    out.extend(c.out.flush(id, doc, link, store, now));
                }
            }
        }
        out
    }

    /// A connection ended.
    pub fn close(&mut self, conn: ConnId) {
        self.conns.remove(&conn);
    }

    /// Timers: closes connections that never said `Hello`, sends again what was not
    /// acknowledged.
    pub fn tick(&mut self, store: &mut dyn HubStore, now: u64) -> Vec<Out> {
        let mut out = self.begin(store, now);
        let ids: Vec<ConnId> = self.conns.keys().copied().collect();
        for id in ids {
            let Some(c) = self.conns.get_mut(&id) else {
                continue;
            };
            match c.phase {
                ConnPhase::AwaitHello(at) => {
                    if now.saturating_sub(at) >= HELLO_TIMEOUT_MS {
                        self.conns.remove(&id);
                        out.push(Out::Close(id));
                    }
                }
                ConnPhase::Open => {
                    c.inbox.expire(now);
                    // Only a batch that waited too long goes again; every other push happens
                    // when its cause arrives (a change, `Joined`, `Ack`, `Want`), so a quiet
                    // tick reads no document.
                    for (doc, link) in &mut c.links {
                        if c.out.backlog > c.out.limit {
                            // A batch still in a long queue was not lost: its clock starts
                            // once the queue is low again.
                            if let Some(flight) = &mut link.flight {
                                flight.at = now;
                            }
                        } else if link.expire(now) {
                            out.extend(c.out.flush(id, *doc, link, store, now));
                        }
                    }
                }
            }
        }
        out
    }

    /// A frame from a connection.
    pub fn receive(
        &mut self,
        conn: ConnId,
        frame: Frame,
        store: &mut dyn HubStore,
        now: u64,
    ) -> Vec<Out> {
        let mut out = self.begin(store, now);
        let cfg = self.cfg.clone();
        let Some(c) = self.conns.get_mut(&conn) else {
            return out;
        };
        if let Frame::Hello(h) = &frame {
            if h.protocol != paigares_model::PROTOCOL
                || !crate::semver::accepts(&cfg.min_client, &h.app)
            {
                out.push(error(
                    conn,
                    None,
                    ErrorCode::UpgradeRequired,
                    "the app is older than min_client",
                ));
                out.push(Out::Close(conn));
                self.conns.remove(&conn);
                return out;
            }
            c.phase = ConnPhase::Open;
            out.push(send(
                conn,
                Frame::Welcome(Welcome {
                    protocol: paigares_model::PROTOCOL,
                    server: cfg.server.clone(),
                    min_client: cfg.min_client.clone(),
                    user: c.who.user,
                    device: c.who.device,
                    hub_seq: store.head(),
                    epoch: store.epoch(),
                    now_ms: now,
                }),
            ));
            return out;
        }
        if c.phase != ConnPhase::Open {
            out.push(error(conn, None, ErrorCode::BadRequest, "hello first"));
            return out;
        }
        match frame {
            Frame::Changes { since, ask } => {
                let page = cfg.changes_page.max(1) as usize;
                let list = store.changes(c.who.user, since, page);
                let more = list.len() >= page;
                let count = list.len() as u32;
                let last = list.last().map(|(_, s)| *s);
                for (doc, hub_seq) in list {
                    out.push(send(conn, Frame::DocChanged { doc, hub_seq, ask }));
                }
                let hub_seq = if more {
                    last.unwrap_or(since)
                } else {
                    store.head().max(since)
                };
                out.push(send(
                    conn,
                    Frame::ChangesDone {
                        ask,
                        hub_seq,
                        more,
                        count,
                    },
                ));
            }
            Frame::Join { doc, vv } => {
                let Some(vv) = decode_vv(&vv) else {
                    out.push(error(
                        conn,
                        Some(doc),
                        ErrorCode::BadRequest,
                        "version vector",
                    ));
                    return out;
                };
                let Some(role) = store.role(c.who.user, doc) else {
                    out.push(error(
                        conn,
                        Some(doc),
                        ErrorCode::Forbidden,
                        "no read access",
                    ));
                    return out;
                };
                if !c.links.contains_key(&doc) && c.links.len() >= cfg.max_links {
                    out.push(error(
                        conn,
                        Some(doc),
                        ErrorCode::RateLimited,
                        "too many documents on one connection",
                    ));
                    return out;
                }
                // A document the server does not have yet costs a token, as its first batch
                // will: joins of made-up ids cannot grow the hub's state faster than updates.
                let known = store.version(doc).is_some();
                if !known
                    && !c.links.contains_key(&doc)
                    && let Err(wait) = c.join_budget.take(1, now)
                {
                    out.push(send(
                        conn,
                        Frame::SlowDown {
                            retry_after_ms: wait,
                            doc: Some(doc),
                            batch: 0,
                        },
                    ));
                    return out;
                }
                c.roles.insert(doc, role);
                let link = c.links.entry(doc).or_default();
                link.joined = true;
                link.peer = Some(vv);
                link.flight = None;
                let ours = store.version(doc).unwrap_or_default();
                out.push(send(
                    conn,
                    Frame::Joined {
                        doc,
                        role,
                        vv: encode_vv(&ours),
                    },
                ));
                out.extend(c.out.flush(conn, doc, link, store, now));
            }
            Frame::Update {
                doc,
                batch,
                part,
                parts,
                bytes,
            } => {
                if !c.links.get(&doc).is_some_and(|l| l.joined) {
                    out.push(error(conn, Some(doc), ErrorCode::BadRequest, "join first"));
                    return out;
                }
                if !matches!(c.roles.get(&doc), Some(Role::Owner | Role::Editor)) {
                    out.push(error(
                        conn,
                        Some(doc),
                        ErrorCode::Forbidden,
                        "no write access",
                    ));
                    return out;
                }
                // The first of a batch's parts to arrive pays for all of them, one batch token
                // and the bytes the batch can hold at most, so a batch of many parts gets
                // through under any rate.
                if !c.inbox.knows(doc, batch) {
                    let size = if parts <= 1 {
                        bytes.len()
                    } else {
                        (parts as usize)
                            .saturating_mul(cfg.part_bytes)
                            .min(MAX_BATCH_BYTES)
                    } as u64;
                    c.batch_budget.refill(now);
                    c.byte_budget.refill(now);
                    let wait = c.batch_budget.wait(1).max(c.byte_budget.wait(size));
                    if wait > 0 {
                        out.push(send(
                            conn,
                            Frame::SlowDown {
                                retry_after_ms: wait,
                                doc: Some(doc),
                                batch,
                            },
                        ));
                        return out;
                    }
                    c.batch_budget.spend(1);
                    c.byte_budget.spend(size);
                }
                let whole = match c.inbox.accept(doc, batch, part, parts, bytes, now) {
                    Ok(Some(w)) => w,
                    Ok(None) => return out,
                    Err(BadPart::Full) => {
                        out.push(send(
                            conn,
                            Frame::SlowDown {
                                retry_after_ms: 1_000,
                                doc: Some(doc),
                                batch,
                            },
                        ));
                        return out;
                    }
                    Err(BadPart::Invalid) => {
                        out.push(error(conn, Some(doc), ErrorCode::BadRequest, "bad part"));
                        return out;
                    }
                };
                let who = c.who;
                match store.import(doc, &whole, &who) {
                    Imported::Applied { changed } => {
                        if let Some(link) = c.links.get_mut(&doc) {
                            if let Some(end) = update_end(&whole) {
                                link.learn(&end);
                            }
                            out.push(send(conn, Frame::Ack { doc, batch }));
                            out.extend(c.out.flush(conn, doc, link, store, now));
                        }
                        if changed {
                            out.extend(self.changed(doc, conn, store, now));
                        }
                    }
                    Imported::Pending => {
                        let ours = store.version(doc).unwrap_or_default();
                        out.push(send(
                            conn,
                            Frame::Want {
                                doc,
                                vv: encode_vv(&ours),
                            },
                        ));
                    }
                    Imported::Rejected(reason) => {
                        out.push(error(conn, Some(doc), ErrorCode::Rejected, &reason));
                    }
                    Imported::Failed(reason) => {
                        out.push(error(conn, Some(doc), ErrorCode::Internal, &reason));
                    }
                }
            }
            Frame::Ack { doc, batch } => {
                if let Some(link) = c.links.get_mut(&doc)
                    && link.acked(batch)
                {
                    out.extend(c.out.flush(conn, doc, link, store, now));
                }
            }
            Frame::Want { doc, vv } => {
                let Some(vv) = decode_vv(&vv) else {
                    return out;
                };
                if let Some(link) = c.links.get_mut(&doc) {
                    link.peer = Some(vv);
                    link.flight = None;
                    out.extend(c.out.flush(conn, doc, link, store, now));
                }
            }
            Frame::Ping { t0 } => out.push(send(
                conn,
                Frame::Pong {
                    t0,
                    ts: now,
                    hub_seq: store.head(),
                    epoch: store.epoch(),
                },
            )),
            Frame::Error {
                doc: Some(doc),
                code: ErrorCode::Rejected,
                reason,
            } => {
                // The device cannot import what we send; stop sending it. Only a document
                // this connection joined: an error never adds state.
                if let Some(link) = c.links.get_mut(&doc) {
                    link.blocked = Some(reason.unwrap_or_default());
                    link.flight = None;
                }
            }
            _ => {}
        }
        out
    }

    /// After `doc` changed through `origin`: push it to the other joined connections and tell
    /// the others that may read it.
    fn changed(
        &mut self,
        doc: DocId,
        origin: ConnId,
        store: &mut dyn HubStore,
        now: u64,
    ) -> Vec<Out> {
        let mut out = Vec::new();
        let hub_seq = store.seq(doc);
        for (&id, c) in &mut self.conns {
            if id == origin || c.phase != ConnPhase::Open {
                continue;
            }
            match c.links.get_mut(&doc) {
                Some(link) if link.joined => {
                    out.extend(c.out.flush(id, doc, link, store, now));
                }
                _ => {
                    if store.role(c.who.user, doc).is_some() {
                        out.push(send(
                            id,
                            Frame::DocChanged {
                                doc,
                                hub_seq,
                                ask: 0,
                            },
                        ));
                    }
                }
            }
        }
        out
    }
}
