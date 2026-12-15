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
}
impl Source for HubSide {
    fn version(&mut self, _: DocId) -> Option<VersionVector> {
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
}
impl Source for Dev {
    fn version(&mut self, d: DocId) -> Option<VersionVector> {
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

/// 150 small pending documents and one 15 MiB page (61 parts) after them: the first burst
/// spends the bucket, the page gets SlowDown, and every later attempt finds only ~50 tokens
/// (one second of refill at a one-second tick) for 61 parts.
#[test]
fn a_large_batch_gets_through_after_slow_down() {
    let l = LoroDoc::new();
    l.get_map("m").insert("k", 1).unwrap();
    l.commit();
    let mut dev = Dev {
        docs: BTreeMap::new(),
        vv: l.oplog_vv(),
    };
    for i in 0..150u128 {
        dev.docs.insert(DocId(Id::from_u128(i + 1)), 100);
    }
    let big = DocId(Id::from_u128(1000));
    dev.docs.insert(big, 15 * 1024 * 1024);
    let mut store = HubSide {
        stored: BTreeMap::new(),
    };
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
    for _round in 0..120 {
        // Deliver everything both ways until quiet, then tick one second later.
        loop {
            if to_hub.is_empty() {
                break;
            }
            let mut to_client = Vec::new();
            for f in std::mem::take(&mut to_hub) {
                let f = Frame::decode(&f.encode()).unwrap();
                for o in hub.receive(1, f, &mut store, now) {
                    if let Out::Send(_, fr) = o {
                        if matches!(fr, Frame::SlowDown { .. }) {
                            slow += 1;
                        }
                        to_client.push(fr);
                    }
                }
            }
            for f in to_client {
                to_hub.extend(client.receive(f, &mut dev, now));
            }
        }
        now += 1000;
        for o in hub.tick(&mut store, now) {
            if let Out::Send(_, fr) = o {
                to_hub.extend(client.receive(fr, &mut dev, now));
            }
        }
        to_hub.extend(client.tick(&mut dev, now));
    }
    let small = store.stored.keys().filter(|d| **d != big).count();
    assert_eq!(small, 150);
    assert!(slow > 0, "the test must reach SlowDown");
    assert!(
        store.stored.contains_key(&big),
        "the 15 MiB page never reached the hub in 2 minutes"
    );
}

fn open_hub(cfg: HubConfig) -> (Hub, HubSide, u64) {
    let mut hub = Hub::new(cfg);
    let mut store = HubSide {
        stored: BTreeMap::new(),
    };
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
    cfg.max_links = 1_000;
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
    assert_eq!(links, 200, "the burst, then the rate");
    assert_eq!(slow, 4_800);
    // Over time the rate lets more in, up to the bound.
    for i in 0..5_000u128 {
        now += 20;
        let doc = DocId(Id::from_u128(20_000 + i));
        hub.receive(1, Frame::Join { doc, vv: vec![] }, &mut store, now);
    }
    assert_eq!(hub.state(1).unwrap().0, 1_000);
}
