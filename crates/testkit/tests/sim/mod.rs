//! The multi-device simulator: N cores (devices) and one hub, connected through
//! [`SimNet`], which drops, duplicates, reorders and partitions. Every frame goes through the
//! wire codec. Devices and the hub restart on their storage; device clocks are skewed.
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
    Author, Client, ClientConfig, ConnId, Frame, Hub, HubConfig, HubStore, Imported, Out, Replicas,
    Source,
};
use paigares_testkit::net::{Faults, Node, SimNet};
use paigares_testkit::{Rng, synth};

pub const HUB: Node = 0;
pub const START_MS: u64 = 1_797_400_000_000;
pub const APP: &str = "0.4.0-alpha.0";
const TICK_MS: u64 = 1_000;

/// The hub's store, recording every batch that changed a document (for I3).
pub struct Recording {
    pub inner: HubCore,
    pub log: Vec<(DocId, Vec<u8>)>,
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
}

impl Device {
    fn new(seed: u64, skew_ms: i64, options: Options) -> Device {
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
            client: Client::new(config(seed), 0),
            conn: None,
            online: true,
            session,
            ids: IdGenerator::new(),
            rng: Rng::new(seed ^ 0x5eed),
            seed,
            options,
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

fn config(seed: u64) -> ClientConfig {
    ClientConfig {
        app: APP.to_owned(),
        platform: "linux".to_owned(),
        main_peer: seed,
        routing: ReadingRoute::Auto,
        caps_digest: 0,
    }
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
    next_conn: ConnId,
    conns: BTreeMap<ConnId, usize>,
    clock: u64,
    last_tick: u64,
    pub trace: Vec<String>,
}

fn node(d: usize) -> Node {
    d + 1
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
        let mut devices: Vec<Device> = skews
            .iter()
            .enumerate()
            .map(|(i, &skew)| {
                Device::new(
                    seed.wrapping_mul(31).wrapping_add(i as u64 + 1),
                    skew,
                    options,
                )
            })
            .collect();
        let account = devices[0].core.account();
        for d in devices.iter_mut().skip(1) {
            d.core
                .adopt_account(account)
                .expect("pairing adopts the account");
            d.session = d
                .core
                .run(&SessionOpen {}, None)
                .expect("a session")
                .session;
        }
        let hub_backing = MemoryBacking::new();
        let hub_env = Arc::new(ManualEnv::new(seed ^ 0xbeef, START_MS));
        let inner = HubCore::open(Box::new(hub_backing.clone()), hub_env.clone(), hub_options)
            .expect("the hub opens");
        Sim {
            net: SimNet::new(seed, START_MS, faults),
            hub: Hub::new(HubConfig::new("0.4.0-alpha.0", APP)),
            store: Recording {
                inner,
                log: Vec::new(),
            },
            hub_backing,
            hub_env,
            hub_options,
            devices,
            account,
            next_conn: 0,
            conns: BTreeMap::new(),
            clock: START_MS,
            last_tick: START_MS,
            trace: Vec::new(),
        }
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
            self.net.send(node(d), HUB, f.encode());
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
        dev.client = Client::new(config(dev.seed), cursor);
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
        self.hub = Hub::new(HubConfig::new("0.4.0-alpha.0", APP));
        for d in 0..self.devices.len() {
            self.connect(d);
        }
    }

    fn deliver(&mut self, from: Node, to: Node, bytes: Vec<u8>) {
        let frame = Frame::decode(&bytes).expect("every frame on the wire decodes");
        if to == HUB {
            let d = from - 1;
            let Some(conn) = self.devices[d].conn else {
                return;
            };
            let now = self.hub_now();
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
            if dev.conn.is_none() {
                continue;
            }
            let now = dev.env.now_ms();
            let mut out = Vec::new();
            for doc in changed {
                out.extend(dev.client.changed(doc, &mut dev.core.replicas(), now));
            }
            self.send_from(d, out);
        }
    }

    fn tick(&mut self) {
        self.last_tick = self.net.now();
        let now = self.hub_now();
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

    /// Whether every online device and the hub agree there is nothing left to send.
    pub fn quiet(&mut self) -> bool {
        if !self.net.idle() || !self.hub.settled(&mut self.store) {
            return false;
        }
        let head = self.store.head();
        self.devices.iter_mut().all(|dev| {
            !dev.online
                || (dev.conn.is_some()
                    && dev.client.cursor() >= head
                    && dev.client.synced(&mut dev.core.replicas()))
        })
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

    /// Heals everything, makes the network perfect and runs until all is quiet.
    pub fn settle(&mut self) {
        self.net.set_faults(Faults::PERFECT);
        for d in 0..self.devices.len() {
            if !self.devices[d].online {
                self.heal(d);
            }
            self.connect(d);
        }
        assert!(
            self.pump(200_000),
            "the replicas did not go quiet; stats {:?}",
            self.net.stats()
        );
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
