//! Pacing by the embedder's backlog (review of PR #37): a batch the hub holds back while too
//! much is queued for a connection goes out with the next call that finds the queue low
//! enough, whatever that call is, and never depends on the tick flushing every document.

use paigares_doc::loro::{ExportMode, LoroDoc};
use paigares_model::{DeviceId, DocId, Id, ReadingRoute, Role, UserId};
use paigares_sync::{
    Author, Client, ClientConfig, Frame, Hub, HubConfig, HubStore, Imported, MAX_BATCH_BYTES, Out,
    Source, VersionVector,
};

/// Documents of the hub, each with one change.
struct Docs(Vec<(DocId, LoroDoc)>);

impl Docs {
    fn new(n: u128) -> Docs {
        Docs(
            (0..n)
                .map(|i| {
                    let l = LoroDoc::new();
                    l.get_map("m").insert("k", i as i64).unwrap();
                    l.commit();
                    (DocId(Id::from_u128(100 + i)), l)
                })
                .collect(),
        )
    }

    fn doc(&self, doc: DocId) -> Option<&LoroDoc> {
        self.0.iter().find(|(d, _)| *d == doc).map(|(_, l)| l)
    }
}

impl Source for Docs {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        self.doc(doc).map(LoroDoc::oplog_vv)
    }
    fn export(&mut self, doc: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        let l = self.doc(doc).ok_or("missing")?;
        l.export(ExportMode::updates(since))
            .map_err(|e| e.to_string())
    }
}

impl HubStore for Docs {
    fn head(&mut self) -> u64 {
        1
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
    fn import(&mut self, _: DocId, _: &[u8], _: &Author) -> Imported {
        Imported::Applied { changed: false }
    }
    fn seq(&mut self, _: DocId) -> u64 {
        1
    }
}

const START: u64 = 1_000_000;

/// A hub with one open connection (id 1).
fn open(store: &mut Docs) -> Hub {
    let mut hub = Hub::new(HubConfig::new("0.4.0", "0.4.0-alpha.0"));
    let who = Author {
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
    };
    hub.open(1, who, START);
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Default::default(),
    );
    let hello = client.connect(START).remove(0);
    hub.receive(1, hello, store, START);
    hub
}

fn updates(outs: &[Out]) -> Vec<DocId> {
    let mut docs: Vec<DocId> = outs
        .iter()
        .filter_map(|o| match o {
            Out::Send(_, Frame::Update { doc, .. }) => Some(*doc),
            _ => None,
        })
        .collect();
    docs.dedup();
    docs
}

fn join(doc: DocId) -> Frame {
    Frame::Join { doc, vv: vec![] }
}

#[test]
fn a_held_back_batch_goes_out_with_the_next_frame() {
    let mut store = Docs::new(1);
    let doc = store.0[0].0;
    let mut hub = open(&mut store);
    hub.backlog(1, 20 << 20);
    let outs = hub.receive(1, join(doc), &mut store, START);
    assert!(updates(&outs).is_empty(), "held back by the backlog");
    // The queue drained; the next frame of any kind lets the batch go.
    hub.backlog(1, 0);
    let outs = hub.receive(1, Frame::Ping { t0: 1 }, &mut store, START + 10);
    assert_eq!(updates(&outs), vec![doc]);
}

#[test]
fn a_held_back_batch_goes_out_with_the_next_tick() {
    // The reviewer's case: nothing but ticks after the queue drains.
    let mut store = Docs::new(1);
    let doc = store.0[0].0;
    let mut hub = open(&mut store);
    hub.backlog(1, 20 << 20);
    assert!(updates(&hub.receive(1, join(doc), &mut store, START)).is_empty());
    // Still too much queued: the tick keeps holding it back.
    assert!(updates(&hub.tick(&mut store, START + 1_000)).is_empty());
    hub.backlog(1, 0);
    let outs = hub.tick(&mut store, START + 2_000);
    assert_eq!(
        updates(&outs),
        vec![doc],
        "the first tick with room sends it"
    );
    // Sent once: later ticks within the resend time send nothing more.
    let mut again = 0;
    for s in 3..10 {
        again += updates(&hub.tick(&mut store, START + s * 1_000)).len();
    }
    assert_eq!(again, 0);
}

#[test]
fn a_slow_socket_gets_one_batch_after_another() {
    // Four documents joined at once while the socket takes nothing: the hub starts batches
    // only up to the limit, and each further one when the backlog falls below it again.
    let mut store = Docs::new(4);
    let docs: Vec<DocId> = store.0.iter().map(|(d, _)| *d).collect();
    let mut hub = open(&mut store);
    let mut sent = Vec::new();
    let mut queued = MAX_BATCH_BYTES + 1;
    hub.backlog(1, queued);
    for doc in &docs {
        sent.extend(updates(&hub.receive(1, join(*doc), &mut store, START)));
    }
    assert!(sent.is_empty(), "nothing starts over the limit");
    let mut now = START;
    while sent.len() < docs.len() {
        // The socket takes a little; one more batch may start.
        queued = MAX_BATCH_BYTES;
        hub.backlog(1, queued);
        now += 1_000;
        let out = updates(&hub.tick(&mut store, now));
        assert!(!out.is_empty(), "a tick with room sends a held document");
        sent.extend(out);
        // What it sent now waits in the queue too.
        hub.backlog(1, MAX_BATCH_BYTES + 1);
        now += 1_000;
        assert!(updates(&hub.tick(&mut store, now)).is_empty());
    }
    sent.sort_unstable();
    let mut want = docs.clone();
    want.sort_unstable();
    assert_eq!(sent, want, "each document once");
}
