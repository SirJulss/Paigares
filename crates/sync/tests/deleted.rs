//! A device that deletes its copy of a document and asks for it again on the same connection
//! (CI on macOS, 24 December 2026, found by the sync property with courses deleted for good).
//!
//! The hub keeps a lower bound of what each connection holds of a document and sends only what
//! lies beyond it. A batch from the device raises the bound: whoever sent it holds it. That is
//! true when the batch is sent, and stops being true when the device deletes its copy. The
//! device's next `Join` names what it holds now and puts the bound back, so the hub is right
//! again as long as the batch reaches it before that `Join`, which is the order they were sent
//! in and the order a WebSocket delivers.

use paigares_doc::loro::{ExportMode, LoroDoc};
use paigares_model::{DeviceId, DocId, Id, ReadingRoute, Role, UserId};
use paigares_sync::link::encode_vv;
use paigares_sync::{
    Author, Client, ClientConfig, Frame, Hub, HubConfig, HubStore, Imported, Out, Source,
    VersionVector,
};

/// One document on the hub.
struct Store(DocId, LoroDoc);

impl Source for Store {
    fn version(&mut self, doc: DocId) -> Option<VersionVector> {
        (doc == self.0).then(|| self.1.oplog_vv())
    }
    fn export(&mut self, _: DocId, since: &VersionVector) -> Result<Vec<u8>, String> {
        self.1
            .export(ExportMode::updates(since))
            .map_err(|e| e.to_string())
    }
}

impl HubStore for Store {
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
    fn import(&mut self, _: DocId, bytes: &[u8], _: &Author) -> Imported {
        let before = self.1.oplog_vv();
        match self.1.import(bytes) {
            Ok(_) => Imported::Applied {
                changed: self.1.oplog_vv() != before,
            },
            Err(e) => Imported::Failed(e.to_string()),
        }
    }
    fn seq(&mut self, _: DocId) -> u64 {
        1
    }
}

const START: u64 = 1_000_000;

/// The hub holds a page another device wrote; this device holds it too, joined it, and wrote
/// a stroke of its own. Answers the hub, its store, the device's first `Join`, the batch with
/// its stroke, and the `Join` it sends after it deleted its copy.
fn written_then_deleted() -> (Hub, Store, [Frame; 3]) {
    let doc = DocId(Id::from_u128(7));
    let page = LoroDoc::new();
    page.set_peer_id(1).unwrap();
    page.get_map("m").insert("theirs", 1).unwrap();
    page.commit();
    let theirs = page.oplog_vv();
    let mine = page.fork();
    mine.set_peer_id(2).unwrap();
    mine.get_map("m").insert("mine", 2).unwrap();
    mine.commit();
    let batch = mine.export(ExportMode::updates(&theirs)).unwrap();

    let mut store = Store(doc, page);
    let mut hub = Hub::new(HubConfig::new("0.4.0", "0.4.0-alpha.0"));
    let who = Author {
        user: UserId(Id::from_u128(1)),
        device: DeviceId(Id::from_u128(2)),
    };
    hub.open(1, who, START);
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 2, ReadingRoute::Auto),
        Default::default(),
    );
    let hello = client.connect(START).remove(0);
    hub.receive(1, hello, &mut store, START);
    let frames = [
        Frame::Join {
            doc,
            vv: encode_vv(&theirs),
        },
        Frame::Update {
            doc,
            batch: 1,
            part: 0,
            parts: 1,
            bytes: batch,
        },
        // The copy is gone: the device holds nothing of the document.
        Frame::Join { doc, vv: vec![] },
    ];
    (hub, store, frames)
}

/// What the device holds after it imported every batch among `outs` into an empty copy.
fn received(outs: &[Out]) -> VersionVector {
    let copy = LoroDoc::new();
    for out in outs {
        if let Out::Send(_, Frame::Update { bytes, .. }) = out {
            copy.import(bytes).unwrap();
        }
    }
    copy.oplog_vv()
}

#[test]
fn a_device_that_deleted_its_copy_gets_its_own_strokes_back_too() {
    let (mut hub, mut store, [join, batch, again]) = written_then_deleted();
    hub.receive(1, join, &mut store, START);
    let outs = hub.receive(1, batch, &mut store, START + 1);
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Send(1, Frame::Ack { .. }))),
        "the hub took the stroke"
    );
    let outs = hub.receive(1, again, &mut store, START + 2);
    assert_eq!(
        received(&outs),
        store.1.oplog_vv(),
        "the whole page comes back, the device's own stroke included"
    );
}

/// The same frames with the batch behind the second `Join`, which no connection does: the hub
/// then believes the device holds its stroke and never sends it. This is the one place where
/// the protocol leans on the order of a connection, and the reason the simulator of the sync
/// properties keeps that order for a document its device deleted
/// (`SimNet::in_order` in `paigares-testkit`). If this assertion fails, the protocol no longer
/// needs the order here, and the simulator can stop keeping it.
#[test]
fn the_order_of_a_connection_is_what_brings_them_back() {
    let (mut hub, mut store, [join, batch, again]) = written_then_deleted();
    hub.receive(1, join, &mut store, START);
    let mut outs = hub.receive(1, again, &mut store, START + 1);
    // The device acknowledges what the hub sent for the second `Join`.
    let acks: Vec<Frame> = outs
        .iter()
        .filter_map(|o| match o {
            Out::Send(_, Frame::Update { doc, batch, .. }) => Some(Frame::Ack {
                doc: *doc,
                batch: *batch,
            }),
            _ => None,
        })
        .collect();
    for ack in acks {
        outs.extend(hub.receive(1, ack, &mut store, START + 2));
    }
    outs.extend(hub.receive(1, batch, &mut store, START + 3));
    outs.extend(hub.tick(&mut store, START + 60_000));
    assert_ne!(
        received(&outs),
        store.1.oplog_vv(),
        "out of order the device's stroke stays on the hub"
    );
}
