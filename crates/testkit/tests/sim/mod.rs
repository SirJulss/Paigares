//! The multi-device simulator: N cores (devices) and one hub, connected through
//! [`SimNet`], which drops, duplicates, reorders and partitions. Every frame goes through the
//! wire codec. Devices and the hub restart on their storage; device clocks are skewed.
//!
//! One thing the network leaves alone, because no connection does it and the protocol relies
//! on that (`paigares_sync::link`, "Order"): once a device has deleted its copy of a document,
//! the frames it sends about that document on that connection arrive in order and once each,
//! behind what was on its way ([`SimNet::in_order`]). Everything else keeps the faults.
//!
//! Knobs reach the paths a home network rarely takes: a small `Changes` page (several pages per
//! round), small parts (batches of many parts), a tight rate (`SlowDown`) and a hub that
//! rejects some batches. A hub can be restored from a backup while a device is away.
//!
//! The simulator drives the real pieces only: [`paigares_core::Core`] behind
//! [`paigares_sync::Client`] on each device, [`paigares_core::HubCore`] behind
//! [`paigares_sync::Hub`] on the server. What it adds is the embedder's part: connections,
//! timers and forwarding local changes.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use paigares_core::{Account, Core, Env, HubCore, HubOptions, ManualEnv, MemoryBacking, Options};
use paigares_doc::loro::{LoroDoc, LoroValue, VersionVector};
use paigares_doc::{library, notebook};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{
    ApiError, CoreRole, DeviceId, DocId, Id, IdGenerator, ReadingRoute, SessionId, StrokeId,
};
use paigares_sync::{
    Author, Client, ClientConfig, ConnId, Cursor, Frame, Hub, HubConfig, HubStore, Imported, Out,
    PING_INTERVAL_MS, Replicas, Source,
};
use paigares_testkit::net::{Faults, Lane, Node, SimNet};
use paigares_testkit::{Rng, synth};

pub const HUB: Node = 0;
pub const START_MS: u64 = 1_797_400_000_000;
pub const APP: &str = "0.4.0-alpha.0";
const TICK_MS: u64 = 1_000;
/// Most deliveries and ticks [`Sim::settle`] waits for quiet. Thousands of cases settled in
/// fewer than 15,000; a case that needs more is a device and the hub sending to each other
/// without end, and fails with its input instead of running for an hour (every step of it
/// asks the hub whether it is settled, which loads documents).
const SETTLE_STEPS: usize = 30_000;

/// Settings that steer the protocol into its rare paths.
#[derive(Clone, Copy, Debug)]
pub struct Knobs {
    /// Batches per second and burst of the hub's rate limit.
    pub rate: (u32, u32),
    /// Documents per `Changes` answer.
    pub changes_page: u32,
    /// Largest part of a batch, on both sides.
    pub part_bytes: usize,
    /// Batches the hub rejects while faults are on, per mille.
    pub reject_per_mille: u32,
    /// Bytes queued for a connection above which the hub starts no new batch.
    pub backlog_bytes: usize,
    /// Extra delay in ms of everything the hub sends to the last device: a slow device.
    pub slow_ms: u64,
}

impl Default for Knobs {
    fn default() -> Knobs {
        let cfg = HubConfig::new("0.4.0-alpha.0", APP);
        Knobs {
            rate: (cfg.updates_per_s, cfg.burst),
            changes_page: cfg.changes_page,
            part_bytes: cfg.part_bytes,
            reject_per_mille: 0,
            backlog_bytes: cfg.backlog_bytes,
            slow_ms: 0,
        }
    }
}

impl Knobs {
    fn hub(&self) -> HubConfig {
        let mut cfg = HubConfig::new("0.4.0-alpha.0", APP);
        (cfg.updates_per_s, cfg.burst) = self.rate;
        cfg.changes_page = self.changes_page;
        cfg.part_bytes = self.part_bytes;
        cfg.backlog_bytes = self.backlog_bytes;
        cfg
    }
}

/// The hub's store, recording every batch that changed a document (for I3). While `reject` is
/// set it turns batches down at random, as a server of another version might.
pub struct Recording {
    pub inner: HubCore,
    pub log: Vec<(DocId, Vec<u8>)>,
    pub reject_per_mille: u32,
    pub rejected: usize,
    rng: Rng,
}

impl Source for Recording {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        self.inner.version(doc)
    }
    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        self.inner.export(doc, since)
    }
}

impl HubStore for Recording {
    fn head(&mut self) -> u64 {
        self.inner.head()
    }
    fn epoch(&mut self) -> u64 {
        self.inner.epoch()
    }
    fn changes(
        &mut self,
        user: paigares_model::UserId,
        since: u64,
        limit: usize,
    ) -> Vec<(DocId, u64)> {
        self.inner.changes(user, since, limit)
    }
    fn role(&mut self, user: paigares_model::UserId, doc: DocId) -> Option<paigares_model::Role> {
        self.inner.role(user, doc)
    }
    fn import(&mut self, doc: DocId, bytes: &[u8], author: &Author) -> Imported {
        if self.reject_per_mille > 0
            && self.rng.next_u64() % 1000 < u64::from(self.reject_per_mille)
        {
            self.rejected += 1;
            return Imported::Rejected("turned down by the simulator".into());
        }
        let r = self.inner.import(doc, bytes, author);
        if r == (Imported::Applied { changed: true }) {
            self.log.push((doc, bytes.to_vec()));
        }
        r
    }
    fn seq(&mut self, doc: DocId) -> u64 {
        self.inner.seq(doc)
    }
}

pub struct Device {
    pub core: Core,
    pub backing: MemoryBacking,
    pub env: Arc<ManualEnv>,
    pub client: Client,
    pub conn: Option<ConnId>,
    pub online: bool,
    pub session: SessionId,
    pub ids: IdGenerator,
    pub rng: Rng,
    pub seed: u64,
    pub options: Options,
    pub part_bytes: usize,
}

impl Device {
    fn new(seed: u64, skew_ms: i64, options: Options, part_bytes: usize) -> Device {
        let now = START_MS.saturating_add_signed(skew_ms);
        let env = Arc::new(ManualEnv::new(seed, now));
        let backing = MemoryBacking::new();
        let core = Core::with(
            CoreRole::Device,
            Box::new(backing.clone()),
            env.clone(),
            options,
        )
        .expect("a fresh core opens");
        let session = core.run(&SessionOpen {}, None).expect("a session").session;
        Device {
            core,
            backing,
            env,
            client: Client::new(config(seed, part_bytes), Cursor::default()),
            conn: None,
            online: true,
            session,
            ids: IdGenerator::new(),
            rng: Rng::new(seed ^ 0x5eed),
            seed,
            options,
            part_bytes,
        }
    }

    /// A fresh UUIDv7, as the UI makes one.
    pub fn id(&mut self) -> Id {
        let random = self.rng.id_bytes();
        self.ids.next(self.env.now_ms(), random)
    }

    /// A stroke with a fresh id.
    pub fn stroke(&mut self) -> InkRecord {
        let id = StrokeId(self.id());
        let x = self.rng.range(40.0, 900.0);
        let y = self.rng.range(40.0, 1300.0);
        let s = synth::stroke(&mut self.rng, x, y, 10.0, self.env.now_ms());
        InkRecord::new(
            id,
            paigares_ink::encode(&s).expect("a synthetic stroke encodes"),
        )
    }

    pub fn add(
        &mut self,
        page: DocId,
        new_page: Option<NewPage>,
        records: Vec<InkRecord>,
    ) -> Result<Applied, ApiError> {
        let batch = InkBatch {
            page,
            rev: 0,
            records,
        };
        self.core.run(
            &InkAdd {
                session: self.session,
                page,
                new_page,
            },
            Some(&batch),
        )
    }

    pub fn ink(&self, page: DocId) -> Option<Vec<(StrokeId, Vec<u8>)>> {
        self.core
            .ink(&InkPage { page })
            .ok()
            .map(|b| b.records.into_iter().map(|r| (r.id, r.stroke)).collect())
    }
}

fn config(seed: u64, part_bytes: usize) -> ClientConfig {
    let mut cfg = ClientConfig::new(APP, "linux", seed, ReadingRoute::Auto);
    cfg.part_bytes = part_bytes;
    cfg
}

/// One snapshot of a document: its version and its whole value.
pub type State = (VersionVector, LoroValue);

pub fn state(src: &mut dyn Source, doc: DocId) -> Option<State> {
    let vv = src.version(doc)?;
    let bytes = src.export(doc, &VersionVector::default()).ok()?;
    let d = LoroDoc::new();
    d.import(&bytes).ok()?;
    assert_eq!(d.oplog_vv(), vv, "an export holds the whole document");
    Some((vv, d.get_deep_value()))
}

pub fn loro(src: &mut dyn Source, doc: DocId) -> Option<LoroDoc> {
    let bytes = src.export(doc, &VersionVector::default()).ok()?;
    let d = LoroDoc::new();
    d.import(&bytes).ok()?;
    Some(d)
}

pub struct Sim {
    pub net: SimNet<Vec<u8>>,
    pub hub: Hub,
    pub store: Recording,
    pub hub_backing: MemoryBacking,
    pub hub_env: Arc<ManualEnv>,
    pub hub_options: HubOptions,
    pub devices: Vec<Device>,
    pub account: Account,
    pub knobs: Knobs,
    /// The hub's last backup.
    pub backup: Option<MemoryBacking>,
    /// How many accepted batches the log held when the backup was taken: a restore takes the
    /// hub back to exactly those.
    backup_log: usize,
    next_conn: ConnId,
    conns: BTreeMap<ConnId, usize>,
    clock: u64,
    last_tick: u64,
    pub trace: Vec<String>,
    /// Frames delivered, by name, and the rare shapes: `update_parts` (an update of a batch
    /// of several parts), `changes_more` (a `Changes` answer with another page).
    pub seen: BTreeMap<&'static str, usize>,
}

fn node(d: usize) -> Node {
    d + 1
}

/// The lane of a frame a device sends: the document it is about.
fn lane(frame: &Frame) -> Option<Lane> {
    match frame {
        Frame::Join { doc, .. }
        | Frame::Want { doc, .. }
        | Frame::Update { doc, .. }
        | Frame::Ack { doc, .. }
        | Frame::Error { doc: Some(doc), .. } => Some(doc.0.to_u128()),
        _ => None,
    }
}

impl Sim {
    /// `skews` gives each device's clock offset in ms; the first device's account is the
    /// account every other device adopts at pairing.
    pub fn new(
        seed: u64,
        skews: &[i64],
        faults: Faults,
        options: Options,
        hub_options: HubOptions,
    ) -> Sim {
        let mut sim = Sim::with(seed, skews, faults, options, hub_options, Knobs::default());
        for d in 1..sim.devices.len() {
            sim.pair(d);
        }
        sim
    }

    /// Devices that are not paired yet: each has its own account until [`Sim::pair`].
    pub fn with(
        seed: u64,
        skews: &[i64],
        faults: Faults,
        options: Options,
        hub_options: HubOptions,
        knobs: Knobs,
    ) -> Sim {
        let devices: Vec<Device> = skews
            .iter()
            .enumerate()
            .map(|(i, &skew)| {
                Device::new(
                    seed.wrapping_mul(31).wrapping_add(i as u64 + 1),
                    skew,
                    options,
                    knobs.part_bytes,
                )
            })
            .collect();
        let account = devices[0].core.account();
        let hub_backing = MemoryBacking::new();
        let hub_env = Arc::new(ManualEnv::new(seed ^ 0xbeef, START_MS));
        let inner = HubCore::open(Box::new(hub_backing.clone()), hub_env.clone(), hub_options)
            .expect("the hub opens");
        let mut net = SimNet::new(seed, START_MS, faults);
        if knobs.slow_ms > 0 {
            net.slow(node(devices.len() - 1), knobs.slow_ms);
        }
        Sim {
            net,
            hub: Hub::new(knobs.hub()),
            store: Recording {
                inner,
                log: Vec::new(),
                reject_per_mille: knobs.reject_per_mille,
                rejected: 0,
                rng: Rng::new(seed ^ 0x2e7),
            },
            hub_backing,
            hub_env,
            hub_options,
            devices,
            account,
            knobs,
            backup: None,
            backup_log: 0,
            next_conn: 0,
            conns: BTreeMap::new(),
            clock: START_MS,
            last_tick: START_MS,
            trace: Vec::new(),
            seen: BTreeMap::new(),
        }
    }

    /// Device `d` adopts the first device's account, with whatever it wrote before.
    pub fn pair(&mut self, d: usize) {
        self.disconnect(d);
        let account = self.account;
        let dev = &mut self.devices[d];
        dev.core
            .adopt_account(account)
            .expect("pairing adopts the account");
        dev.session = dev
            .core
            .run(&SessionOpen {}, None)
            .expect("a session")
            .session;
    }

    fn sync_clocks(&mut self) {
        let now = self.net.now();
        let d = now.saturating_sub(self.clock);
        if d > 0 {
            self.hub_env.advance(d);
            for dev in &self.devices {
                dev.env.advance(d);
            }
            self.clock = now;
        }
    }

    /// Moves all clocks forward.
    pub fn wait(&mut self, ms: u64) {
        self.net.advance(ms);
        self.sync_clocks();
    }

    fn hub_now(&self) -> u64 {
        self.hub_env.now_ms()
    }

    fn send_from(&mut self, d: usize, frames: Vec<Frame>) {
        for f in frames {
            self.net.send_on(node(d), HUB, lane(&f), f.encode());
        }
    }

    /// Tells the hub what is on its way to each device, as the server reports its queues;
    /// counts the calls that find a backlog over the limit (`paced`).
    fn report_backlogs(&mut self) {
        for (&conn, &d) in &self.conns {
            let queued = self.net.queued(HUB, node(d), Vec::len);
            if queued > self.knobs.backlog_bytes {
                *self.seen.entry("paced").or_default() += 1;
            }
            self.hub.backlog(conn, queued);
        }
    }

    fn apply(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Send(conn, frame) => {
                    if let Some(&d) = self.conns.get(&conn) {
                        self.net.send(HUB, node(d), frame.encode());
                    }
                }
                Out::Close(conn) => {
                    if let Some(d) = self.conns.remove(&conn) {
                        self.devices[d].conn = None;
                        self.devices[d].client.disconnected();
                        self.net.reset(node(d), HUB);
                    }
                }
            }
        }
    }

    pub fn connect(&mut self, d: usize) {
        if self.devices[d].conn.is_some() || !self.devices[d].online {
            return;
        }
        self.next_conn += 1;
        let conn = self.next_conn;
        self.conns.insert(conn, d);
        let who = Author {
            user: self.account.user,
            device: DeviceId(Id::from_u128(d as u128 + 1)),
        };
        let now = self.hub_now();
        self.hub.open(conn, who, now);
        let dev = &mut self.devices[d];
        dev.conn = Some(conn);
        let out = dev.client.connect(dev.env.now_ms());
        self.send_from(d, out);
    }

    pub fn disconnect(&mut self, d: usize) {
        if let Some(conn) = self.devices[d].conn.take() {
            self.hub.close(conn);
            self.conns.remove(&conn);
        }
        self.net.reset(node(d), HUB);
        self.devices[d].client.disconnected();
    }

    /// The device goes offline (and stays so until [`Sim::heal`]).
    pub fn partition(&mut self, d: usize) {
        self.disconnect(d);
        self.devices[d].online = false;
        self.net.partition(node(d));
    }

    pub fn heal(&mut self, d: usize) {
        self.net.heal(node(d));
        self.devices[d].online = true;
        self.connect(d);
    }

    /// The device's process ends and starts again on its storage.
    pub fn restart_device(&mut self, d: usize) {
        self.disconnect(d);
        let dev = &mut self.devices[d];
        let cursor = dev.client.cursor();
        dev.core = Core::with(
            CoreRole::Device,
            Box::new(dev.backing.clone()),
            dev.env.clone(),
            dev.options,
        )
        .expect("a device restarts on its storage");
        dev.session = dev
            .core
            .run(&SessionOpen {}, None)
            .expect("a session")
            .session;
        dev.client = Client::new(config(dev.seed, dev.part_bytes), cursor);
        self.connect(d);
    }

    /// The server's process ends and starts again on its storage.
    pub fn restart_hub(&mut self) {
        for d in 0..self.devices.len() {
            self.disconnect(d);
        }
        self.store.inner = HubCore::open(
            Box::new(self.hub_backing.clone()),
            self.hub_env.clone(),
            self.hub_options,
        )
        .expect("the hub restarts on its storage");
        self.hub = Hub::new(self.knobs.hub());
        for d in 0..self.devices.len() {
            self.connect(d);
        }
    }

    /// Takes a backup of the hub's storage, as `paigares backup` does.
    pub fn take_backup(&mut self) {
        let to = MemoryBacking::new();
        copy_hub(&mut self.store.inner, &to);
        self.backup = Some(to);
        self.backup_log = self.store.log.len();
    }

    /// Restores the last backup: the hub stops, its storage goes back, and it starts again.
    pub fn restore_backup(&mut self) {
        let Some(backup) = &self.backup else {
            return;
        };
        let mut from = HubCore::open(
            Box::new(backup.clone()),
            self.hub_env.clone(),
            self.hub_options,
        )
        .expect("the backup opens");
        let to = MemoryBacking::new();
        copy_hub(&mut from, &to);
        self.hub_backing = to;
        // Batches accepted after the backup are gone from the hub; what the devices send
        // again is logged again.
        self.store.log.truncate(self.backup_log);
        self.restart_hub();
    }

    /// The hub's storage loses its last writes while the hub keeps running: connections stay
    /// and still believe the hub has what it acknowledged (a disk that lied about a sync).
    pub fn forget_on_the_hub(&mut self) {
        let Some(backup) = &self.backup else {
            return;
        };
        let mut from = HubCore::open(
            Box::new(backup.clone()),
            self.hub_env.clone(),
            self.hub_options,
        )
        .expect("the backup opens");
        let to = MemoryBacking::new();
        copy_hub(&mut from, &to);
        self.hub_backing = to.clone();
        self.store.inner = HubCore::open(Box::new(to), self.hub_env.clone(), self.hub_options)
            .expect("the hub opens");
        self.store.log.truncate(self.backup_log);
    }

    fn deliver(&mut self, from: Node, to: Node, bytes: Vec<u8>) {
        let frame = Frame::decode(&bytes).expect("every frame on the wire decodes");
        *self.seen.entry(frame.name()).or_default() += 1;
        match &frame {
            Frame::Update { parts, .. } if *parts > 1 => {
                *self.seen.entry("update_parts").or_default() += 1;
            }
            Frame::ChangesDone { more: true, .. } => {
                *self.seen.entry("changes_more").or_default() += 1;
            }
            _ => {}
        }
        if to == HUB {
            let d = from - 1;
            let Some(conn) = self.devices[d].conn else {
                return;
            };
            let now = self.hub_now();
            self.report_backlogs();
            let outs = self.hub.receive(conn, frame, &mut self.store, now);
            self.apply(outs);
        } else {
            let d = to - 1;
            let dev = &mut self.devices[d];
            if dev.conn.is_none() {
                return;
            }
            let now = dev.env.now_ms();
            let out = dev.client.receive(frame, &mut dev.core.replicas(), now);
            self.send_from(d, out);
        }
    }

    fn forward_local(&mut self) {
        for d in 0..self.devices.len() {
            let dev = &mut self.devices[d];
            let changed = dev.core.sync_changed();
            let now = dev.env.now_ms();
            let mut out = Vec::new();
            // Noted also without a connection: the next one asks for them.
            for doc in dev.core.sync_missing() {
                out.extend(dev.client.want(doc, &mut dev.core.replicas(), now));
            }
            if dev.conn.is_none() {
                continue;
            }
            for doc in changed {
                // The device deleted its copy. Between two endpoints a document's version only
                // grows, which is why frames may be lost, doubled or overtaken; a deleted copy
                // is the one step back. What the hub believes of this device it corrects from
                // the next `Join`, and that holds only if nothing the device sent before the
                // deletion arrives after it. The transport gives that order, so the simulator
                // gives it too, for this document on this connection from here on.
                if dev.core.replicas().version(doc).is_none() {
                    self.net.in_order(node(d), HUB, doc.0.to_u128());
                }
                out.extend(dev.client.changed(doc, &mut dev.core.replicas(), now));
            }
            self.send_from(d, out);
        }
    }

    fn tick(&mut self) {
        self.last_tick = self.net.now();
        let now = self.hub_now();
        self.report_backlogs();
        let outs = self.hub.tick(&mut self.store, now);
        self.apply(outs);
        for d in 0..self.devices.len() {
            if self.devices[d].online && self.devices[d].conn.is_none() {
                self.connect(d);
                continue;
            }
            let dev = &mut self.devices[d];
            if dev.conn.is_none() {
                continue;
            }
            let now = dev.env.now_ms();
            let out = dev.client.tick(&mut dev.core.replicas(), now);
            self.send_from(d, out);
        }
    }

    /// Whether every online device and the hub agree there is nothing left to send. Only what
    /// the endpoints themselves know counts: the hub's counter against a device's cursor would
    /// hide a device that wrongly believes it is caught up.
    pub fn quiet(&mut self) -> bool {
        if !self.net.idle() || !self.hub.settled(&mut self.store) {
            return false;
        }
        self.devices.iter_mut().all(|dev| {
            !dev.online || (dev.conn.is_some() && dev.client.synced(&mut dev.core.replicas()))
        })
    }

    /// Lets time pass for `ms` with everything running: frames, ticks, pings.
    pub fn run_for(&mut self, ms: u64) {
        let until = self.net.now() + ms;
        while self.net.now() < until {
            self.forward_local();
            if self.net.now().saturating_sub(self.last_tick) >= TICK_MS {
                self.tick();
            }
            match self.net.deliver() {
                Some((from, to, bytes)) => {
                    self.sync_clocks();
                    self.deliver(from, to, bytes);
                }
                None => {
                    self.wait(TICK_MS);
                    self.tick();
                }
            }
        }
    }

    /// Lets frames flow for at most `steps` deliveries or ticks; answers whether everything
    /// went quiet.
    pub fn pump(&mut self, steps: usize) -> bool {
        for _ in 0..steps {
            self.forward_local();
            if self.net.now().saturating_sub(self.last_tick) >= TICK_MS {
                self.tick();
            }
            match self.net.deliver() {
                Some((from, to, bytes)) => {
                    self.sync_clocks();
                    self.deliver(from, to, bytes);
                }
                None => {
                    self.forward_local();
                    if self.net.idle() && self.quiet() {
                        return true;
                    }
                    if self.net.idle() {
                        self.wait(TICK_MS);
                        self.tick();
                    }
                }
            }
        }
        false
    }

    /// Heals everything, makes the network perfect and runs until all is quiet. A device that
    /// had a document turned down starts again (the app after an update); then everything
    /// runs a little more than one ping interval, so what only a ping finds is found, and
    /// must be quiet again.
    pub fn settle(&mut self) {
        self.net.set_faults(Faults::PERFECT);
        self.store.reject_per_mille = 0;
        for d in 0..self.devices.len() {
            if !self.devices[d].online {
                self.heal(d);
            }
            self.connect(d);
        }
        // A device that was turned down keeps the document to itself until it restarts. A
        // rejection still on the wire when the faults stop arrives during this pump, so the
        // restart repeats until no device is blocked.
        for _ in 0..=self.devices.len() {
            assert!(
                self.pump(SETTLE_STEPS),
                "the replicas did not go quiet in {SETTLE_STEPS} steps; stats {:?}",
                self.net.stats()
            );
            let blocked: Vec<usize> = (0..self.devices.len())
                .filter(|d| !self.devices[*d].client.blocked().is_empty())
                .collect();
            if blocked.is_empty() {
                break;
            }
            for d in blocked {
                self.restart_device(d);
            }
        }
        self.run_for(PING_INTERVAL_MS + 2 * TICK_MS);
        assert!(
            self.pump(SETTLE_STEPS),
            "the replicas did not go quiet after a ping in {SETTLE_STEPS} steps; stats {:?}",
            self.net.stats()
        );
    }

    /// The versions a device names are those of what it stores. For every document it holds,
    /// the version it answers the sync connection ([`Source::version`]) and the version its
    /// storage noted, if any, are the version of the document read from the storage as a start
    /// of the app reads it. A version that lags only makes the hub send something again; one
    /// that is ahead would make the hub hold back a change the device lacks, and the device
    /// keep back one the hub lacks.
    pub fn check_versions(&mut self) -> Result<(), String> {
        use paigares_core::Backing;
        for (i, dev) in self.devices.iter_mut().enumerate() {
            let mut backing = dev.backing.clone();
            let noted: BTreeMap<DocId, Vec<u8>> = backing
                .versions()
                .map_err(|e| format!("device {i}: {e}"))?
                .into_iter()
                .collect();
            for doc in dev.core.replicas().held() {
                let stored = backing
                    .load(doc)
                    .map_err(|e| format!("device {i}: {e}"))?
                    .ok_or_else(|| format!("device {i} holds {doc} without data"))?;
                let d = LoroDoc::new();
                for bytes in stored.snapshot.iter().chain(&stored.updates) {
                    d.import(bytes)
                        .map_err(|e| format!("device {i}: {doc} does not load: {e}"))?;
                }
                let is = d.oplog_vv();
                if let Some(vv) = noted.get(&doc)
                    && paigares_sync::link::decode_vv(vv).as_ref() != Some(&is)
                {
                    return Err(format!(
                        "device {i}: the version noted for {doc} is not that of what is stored"
                    ));
                }
                if dev.core.replicas().version(doc).as_ref() != Some(&is) {
                    return Err(format!(
                        "device {i}: the version answered for {doc} is not that of what is stored"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The device's app is one of before the versions were noted: its storage has none, and
    /// the process starts again on it.
    pub fn as_an_earlier_build(&mut self, d: usize) {
        self.disconnect(d);
        self.devices[d].backing.forget_versions();
        self.restart_device(d);
    }

    /// The documents a library reaches: its courses and their pages.
    pub fn reachable(&mut self) -> BTreeSet<DocId> {
        let mut out = BTreeSet::new();
        let lib_id = self.account.library;
        out.insert(lib_id);
        out.insert(self.account.private);
        let Some(lib) = loro(&mut self.store.inner, lib_id) else {
            return out;
        };
        for (course, _) in library::courses(&lib) {
            out.insert(course);
            if let Some(nb) = loro(&mut self.store.inner, course) {
                for (page, _) in notebook::pages(&nb) {
                    out.insert(page);
                }
            }
        }
        out
    }

    /// I1: every document the library reaches is on the hub and on every device with the same
    /// version and value; any other document is the same wherever it is.
    pub fn check_converged(&mut self) -> Result<(), String> {
        let reach = self.reachable();
        let mut all: BTreeSet<DocId> = self.store.inner.held().into_iter().collect();
        for dev in &mut self.devices {
            all.extend(dev.core.replicas().held());
        }
        for doc in all {
            let hub = state(&mut self.store.inner, doc);
            let mut seen: Vec<(String, Option<State>)> = vec![("hub".into(), hub)];
            for (i, dev) in self.devices.iter_mut().enumerate() {
                seen.push((format!("device {i}"), state(&mut dev.core.replicas(), doc)));
            }
            let must = reach.contains(&doc);
            let first = seen.iter().find_map(|(_, s)| s.clone());
            for (who, s) in &seen {
                match s {
                    None if must => {
                        return Err(format!("{who} lacks the reachable document {doc}"));
                    }
                    Some(s) if Some(s) != first.as_ref() => {
                        return Err(format!("{who} differs on {doc}"));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// Copies every document of a hub into another backing, as a backup does.
pub fn copy_hub(hub: &mut HubCore, to: &MemoryBacking) {
    use paigares_core::{Backing, Write};
    let mut to = to.clone();
    let mut writes = Vec::new();
    for meta in hub.catalogue() {
        writes.push(Write::Create {
            doc: meta.id,
            kind: meta.kind,
            parent: meta.parent,
            at: 0,
        });
        writes.push(Write::Append {
            doc: meta.id,
            data: hub.snapshot(meta.id).expect("the hub loads its documents"),
            peer: 0,
            at: 0,
        });
        writes.push(Write::HubSeq {
            doc: meta.id,
            seq: meta.hub_seq,
        });
    }
    to.apply(writes).expect("the copy is written");
}
