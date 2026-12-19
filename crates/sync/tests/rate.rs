//! The rate limit of the hub (review of PR #32): a batch of many parts must get through after
//! `SlowDown`, however long the limit holds it back.

use std::collections::BTreeMap;

use paigares_doc::loro::LoroDoc;
use paigares_model::{DeviceId, DocId, Id, ReadingRoute, Role, UserId};
use paigares_sync::{
    Author, Client, ClientConfig, Cursor, Frame, Hub, HubConfig, HubStore, Imported, Out, Replicas,
    Source, VersionVector,
};

struct HubSide {
    stored: BTreeMap<DocId, usize>,
    /// How often a document was read.
    reads: usize,
}
impl Source for HubSide {
    fn version(&mut self, _: DocId) -> Option<VersionVector> {
        self.reads += 1;
        None
    }
    fn export(&mut self, _: DocId, _: &VersionVector) -> Result<Vec<u8>, String> {
        Err("none".into())
    }
}
impl HubStore for HubSide {
    fn head(&mut self) -> u64 {
        0
    }
    fn epoch(&mut self) -> u64 {
        1
    }
    fn changes(&mut self, _: UserId, _: u64, _: usize) -> Vec<(DocId, u64)> {
        vec![]
    }
    fn role(&mut self, _: UserId, _: DocId) -> Option<Role> {
        Some(Role::Owner)
    }
    fn import(&mut self, doc: DocId, bytes: &[u8], _: &Author) -> Imported {
        self.stored.insert(doc, bytes.len());
        Imported::Applied { changed: false }
    }
    fn seq(&mut self, _: DocId) -> u64 {
        0
    }
}

struct Dev {
    docs: BTreeMap<DocId, usize>,
    vv: VersionVector,
    /// How often a document was read.
    reads: usize,
}
impl Source for Dev {
    fn version(&mut self, d: DocId) -> Option<VersionVector> {
        self.reads += 1;
        self.docs.contains_key(&d).then(|| self.vv.clone())
    }
    fn export(&mut self, d: DocId, _: &VersionVector) -> Result<Vec<u8>, String> {
        Ok(vec![7u8; self.docs[&d]])
    }
}
impl Replicas for Dev {
    fn held(&mut self) -> Vec<DocId> {
        self.docs.keys().copied().collect()
    }
    fn import(&mut self, _: DocId, _: &[u8]) -> Imported {
        Imported::Applied { changed: false }
    }
}

/// Runs a hub and one client against each other for up to `seconds`: every frame is delivered
/// at once, then the clock moves one second and both sides tick. Stops early once `done`.
/// Answers the seconds taken and the `SlowDown` frames seen.
fn run(
    dev: &mut Dev,
    store: &mut HubSide,
    seconds: u32,
    done: impl Fn(&HubSide) -> bool,
) -> (u32, usize) {
    let mut hub = Hub::new(HubConfig::new("0.4.0", "0.4.0-alpha.0"));
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    let who = Author {
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
    };
    let mut now = 1_000_000u64;
    hub.open(1, who, now);
    let mut to_hub: Vec<Frame> = client.connect(now);
    let mut slow = 0;
    for second in 0..seconds {
        if done(store) {
            return (second, slow);
        }
        while !to_hub.is_empty() {
            let mut to_client = Vec::new();
            for f in std::mem::take(&mut to_hub) {
                let f = Frame::decode(&f.encode()).unwrap();
                for o in hub.receive(1, f, store, now) {
                    if let Out::Send(_, fr) = o {
                        if matches!(fr, Frame::SlowDown { .. }) {
                            slow += 1;
                        }
                        to_client.push(fr);
                    }
                }
            }
            for f in to_client {
                to_hub.extend(client.receive(f, dev, now));
            }
        }
        now += 1000;
        for o in hub.tick(store, now) {
            if let Out::Send(_, fr) = o {
                to_hub.extend(client.receive(fr, dev, now));
            }
        }
        to_hub.extend(client.tick(dev, now));
    }
    (seconds, slow)
}

fn device(docs: impl IntoIterator<Item = (u128, usize)>) -> Dev {
    let l = LoroDoc::new();
    l.get_map("m").insert("k", 1).unwrap();
    l.commit();
    Dev {
        docs: docs
            .into_iter()
            .map(|(id, len)| (DocId(Id::from_u128(id)), len))
            .collect(),
        vv: l.oplog_vv(),
        reads: 0,
    }
}

fn hub_side() -> HubSide {
    HubSide {
        stored: BTreeMap::new(),
        reads: 0,
    }
}

/// 400 small pending documents and one 15 MiB page (61 parts) after them: the small ones
/// spend the burst of 200 batches, the page gets SlowDown, and every later attempt finds only
/// ~50 tokens (one second of refill at a one-second tick) for 61 parts.
#[test]
fn a_large_batch_gets_through_after_slow_down() {
    let big = DocId(Id::from_u128(1000));
    let mut dev = device((1..=400).map(|i| (i, 100)).chain([(1000, 15 << 20)]));
    let mut store = hub_side();
    let (_, slow) = run(&mut dev, &mut store, 120, |_| false);
    let small = store.stored.keys().filter(|d| **d != big).count();
    assert_eq!(small, 400);
    assert!(slow > 0, "the test must reach SlowDown");
    assert!(
        store.stored.contains_key(&big),
        "the 15 MiB page never reached the hub in 2 minutes"
    );
}

/// Review finding: a refused join waited for the 10 s retry, so 5,000 new documents took
/// 245 s and 72,500 `SlowDown` frames. The first batch of each document still costs one of
/// the 50 batch tokens a second, so about 100 s is the floor.
#[test]
fn the_first_sync_of_many_new_documents_is_paced_by_the_rate_alone() {
    let mut dev = device((1..=5_000).map(|i| (i, 100)));
    let mut store = hub_side();
    let (secs, slow) = run(&mut dev, &mut store, 3_600, |s| s.stored.len() == 5_000);
    eprintln!("5,000 new documents: {secs} s, {slow} SlowDown frames");
    assert_eq!(store.stored.len(), 5_000);
    assert!(secs <= 110, "5,000 new documents took {secs} s");
    assert!(slow <= 1_500, "{slow} SlowDown frames");
}

/// Review finding: with one token per batch, a device could push 50 batches of 16 MiB a
/// second. A byte budget beside it holds one connection to its rate after the burst.
#[test]
fn one_connection_is_held_to_the_byte_rate() {
    let mut dev = device((1..=40).map(|i| (i, 15 << 20)));
    let mut store = hub_side();
    run(&mut dev, &mut store, 10, |_| false);
    let bytes: usize = store.stored.values().sum();
    // The plan's budget: a burst of 16 MiB, 8 MiB a second, and the one batch the debt lets
    // in at the end.
    let most = (16 << 20) + 10 * (8 << 20) + (16 << 20);
    assert!(bytes > 0);
    assert!(bytes <= most, "{} MiB in 10 s", bytes >> 20);
}

fn open_hub(cfg: HubConfig) -> (Hub, HubSide, u64) {
    let mut hub = Hub::new(cfg);
    let mut store = hub_side();
    let who = Author {
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
    };
    let now = 1_000_000;
    hub.open(1, who, now);
    let hello = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    )
    .connect(now);
    for f in hello {
        hub.receive(1, f, &mut store, now);
    }
    (hub, store, now)
}

/// Review finding (security): joins of made-up document ids and errors naming any document
/// grew the hub's state per connection without bound.
#[test]
fn joins_and_errors_cannot_grow_a_connection_without_bound() {
    let mut cfg = HubConfig::new("0.4.0", "0.4.0-alpha.0");
    cfg.max_links = 2_000;
    let (mut hub, mut store, mut now) = open_hub(cfg);
    let mut slow = 0;
    for i in 0..5_000u128 {
        let doc = DocId(Id::from_u128(10_000 + i));
        for o in hub.receive(1, Frame::Join { doc, vv: vec![] }, &mut store, now) {
            if matches!(o, Out::Send(_, Frame::SlowDown { .. })) {
                slow += 1;
            }
        }
        let error = Frame::Error {
            doc: Some(DocId(Id::from_u128(900_000 + i))),
            code: paigares_model::ErrorCode::Rejected,
            reason: None,
        };
        hub.receive(1, error, &mut store, now);
    }
    let (links, _) = hub.state(1).unwrap();
    assert_eq!(links, 1_000, "the burst of joins, then their rate");
    assert_eq!(slow, 4_000);
    // Over time the rate lets more in, up to the bound.
    for i in 0..5_000u128 {
        now += 20;
        let doc = DocId(Id::from_u128(20_000 + i));
        hub.receive(1, Frame::Join { doc, vv: vec![] }, &mut store, now);
    }
    assert_eq!(hub.state(1).unwrap().0, 2_000);
}

/// Found by 10,000 sync cases: a `Join` the server answered with an error (a page the person
/// may no longer read) stayed in the client's join window, so after 32 of them no other
/// document was ever joined, and the case never went quiet.
#[test]
fn joins_the_server_refused_leave_the_join_window() {
    let mut dev = device((1..=100).map(|i| (i, 100)));
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    let mut now = 1_000_000u64;
    client.connect(now);
    let welcome = Frame::Welcome(paigares_sync::Welcome {
        protocol: paigares_model::PROTOCOL,
        server: "0.4.0".into(),
        min_client: "0.4.0-alpha.0".into(),
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
        hub_seq: 0,
        epoch: 1,
        now_ms: now,
    });
    let mut out = client.receive(welcome, &mut dev, now);
    let mut joined = std::collections::BTreeSet::new();
    for _ in 0..100 {
        let mut next = Vec::new();
        for f in std::mem::take(&mut out) {
            let Frame::Join { doc, .. } = f else { continue };
            // The first 40 documents are refused, the rest joined.
            let answer = if doc <= DocId(Id::from_u128(40)) {
                Frame::Error {
                    doc: Some(doc),
                    code: paigares_model::ErrorCode::Forbidden,
                    reason: None,
                }
            } else {
                joined.insert(doc);
                Frame::Joined {
                    doc,
                    role: Role::Owner,
                    vv: vec![],
                }
            };
            next.extend(client.receive(answer, &mut dev, now));
        }
        now += 1_000;
        next.extend(client.tick(&mut dev, now));
        out = next;
    }
    assert_eq!(
        joined.len(),
        60,
        "every document the server allows is joined"
    );
}

/// Review finding: a `Join` answered with `RateLimited` (the hub's cap of documents per
/// connection) held its place in the join window and was asked again every 10 s, so up to 32
/// of them blocked every other join on that connection.
#[test]
fn joins_over_the_hubs_cap_leave_the_join_window() {
    let mut dev = device((1..=100).map(|i| (i, 100)));
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    let mut now = 1_000_000u64;
    client.connect(now);
    let welcome = Frame::Welcome(paigares_sync::Welcome {
        protocol: paigares_model::PROTOCOL,
        server: "0.4.0".into(),
        min_client: "0.4.0-alpha.0".into(),
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
        hub_seq: 0,
        epoch: 1,
        now_ms: now,
    });
    let mut out = client.receive(welcome, &mut dev, now);
    let mut joined = std::collections::BTreeSet::new();
    let mut refused = 0;
    for _ in 0..60 {
        let mut next = Vec::new();
        for f in std::mem::take(&mut out) {
            let Frame::Join { doc, .. } = f else { continue };
            // The hub is full for the first 40 documents.
            let answer = if doc <= DocId(Id::from_u128(40)) {
                refused += 1;
                Frame::Error {
                    doc: Some(doc),
                    code: paigares_model::ErrorCode::RateLimited,
                    reason: Some("too many documents on one connection".into()),
                }
            } else {
                joined.insert(doc);
                Frame::Joined {
                    doc,
                    role: Role::Owner,
                    vv: vec![],
                }
            };
            next.extend(client.receive(answer, &mut dev, now));
        }
        now += 1_000;
        next.extend(client.tick(&mut dev, now));
        out = next;
    }
    assert_eq!(joined.len(), 60, "every other document is joined");
    assert_eq!(
        refused, 40,
        "a refused join is not asked again on this connection"
    );
}

/// Review finding: every tick flushed every joined document, which loads each one in the core
/// (and pushes others out of its cache): once a second on a phone, and the main cost of the
/// sync property. A tick with nothing to resend reads no document.
#[test]
fn a_quiet_tick_reads_no_document() {
    let mut dev = device((1..=100).map(|i| (i, 100)));
    let mut store = hub_side();
    run(&mut dev, &mut store, 20, |s| s.stored.len() == 100);
    assert_eq!(store.stored.len(), 100);
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    // A client with every document joined and nothing to send.
    let now = 1_000_000u64;
    client.connect(now);
    let welcome = Frame::Welcome(paigares_sync::Welcome {
        protocol: paigares_model::PROTOCOL,
        server: "0.4.0".into(),
        min_client: "0.4.0-alpha.0".into(),
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
        hub_seq: 0,
        epoch: 1,
        now_ms: now,
    });
    let vv = dev.vv.encode();
    let mut joins: Vec<Frame> = client.receive(welcome, &mut dev, now);
    while !joins.is_empty() {
        let mut next = Vec::new();
        for f in std::mem::take(&mut joins) {
            if let Frame::Join { doc, .. } = f {
                let joined = Frame::Joined {
                    doc,
                    role: Role::Owner,
                    vv: vv.clone(),
                };
                next.extend(client.receive(joined, &mut dev, now));
            }
        }
        joins = next;
    }
    dev.reads = 0;
    for s in 1..=5 {
        let out = client.tick(&mut dev, now + s * 1_000);
        assert!(
            out.iter().all(|f| matches!(f, Frame::Ping { .. })),
            "{out:?}"
        );
    }
    assert_eq!(dev.reads, 0, "documents read by five quiet ticks");
}

/// The same on the server: a tick with nothing to resend reads no document of any connection.
#[test]
fn a_quiet_hub_tick_reads_no_document() {
    let (mut hub, mut store, now) = open_hub(HubConfig::new("0.4.0", "0.4.0-alpha.0"));
    for i in 0..100u128 {
        let doc = DocId(Id::from_u128(10_000 + i));
        hub.receive(1, Frame::Join { doc, vv: vec![] }, &mut store, now);
    }
    store.reads = 0;
    for s in 1..=5 {
        hub.tick(&mut store, now + s * 1_000);
    }
    assert_eq!(store.reads, 0, "documents read by five quiet ticks");
}
