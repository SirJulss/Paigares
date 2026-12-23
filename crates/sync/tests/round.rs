//! The change round of the client (CI on PR #35, 19 December 2026): a document the device
//! deletes while a round names it must not hold the round open.

use std::collections::BTreeSet;

use paigares_doc::loro::LoroDoc;
use paigares_model::{DeviceId, DocId, Id, PROTOCOL, ReadingRoute, Role, UserId};
use paigares_sync::link::encode_vv;
use paigares_sync::{
    Client, ClientConfig, Cursor, Frame, Imported, Replicas, Source, VersionVector, Welcome,
};

struct Dev {
    docs: BTreeSet<DocId>,
    vv: VersionVector,
}
impl Source for Dev {
    fn version(&mut self, d: DocId) -> Option<VersionVector> {
        self.docs.contains(&d).then(|| self.vv.clone())
    }
    fn export(&mut self, _: DocId, _: &VersionVector) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}
impl Replicas for Dev {
    fn held(&mut self) -> Vec<DocId> {
        self.docs.iter().copied().collect()
    }
    fn import(&mut self, _: DocId, _: &[u8]) -> Imported {
        Imported::Applied { changed: false }
    }
}

fn doc(n: u128) -> DocId {
    DocId(Id::from_u128(n))
}

/// The answers to `Changes` and `Join` are fed by hand, so the order is exact: the round
/// names two documents, the first is joined and caught up, then the device deletes it (an
/// undone course), then the second is joined. The round must end and the cursor move; before
/// the fix the deleted document was never caught up again, so the round stayed open for as
/// long as the connection lived, and no `Pong` could start another one.
#[test]
fn a_document_deleted_during_a_round_does_not_hold_it_open() {
    let l = LoroDoc::new();
    l.get_map("m").insert("k", 1).unwrap();
    l.commit();
    let vv = l.oplog_vv();
    let (gone, kept) = (doc(1), doc(2));
    let mut dev = Dev {
        docs: [gone, kept].into(),
        vv: vv.clone(),
    };
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    let now = 1_000_000u64;
    client.connect(now);
    let out = client.receive(
        Frame::Welcome(Welcome {
            protocol: PROTOCOL,
            server: "0.4.0".into(),
            min_client: "0.4.0-alpha.0".into(),
            user: UserId(Id::from_u128(9)),
            device: DeviceId(Id::from_u128(8)),
            hub_seq: 2,
            epoch: 1,
            now_ms: now,
        }),
        &mut dev,
        now,
    );
    let ask = out
        .iter()
        .find_map(|f| match f {
            Frame::Changes { ask, .. } => Some(*ask),
            _ => None,
        })
        .expect("a round starts");
    for (seq, d) in [(1, gone), (2, kept)] {
        client.receive(
            Frame::DocChanged {
                doc: d,
                hub_seq: seq,
                ask,
            },
            &mut dev,
            now,
        );
    }
    client.receive(
        Frame::ChangesDone {
            ask,
            hub_seq: 2,
            more: false,
            count: 2,
        },
        &mut dev,
        now,
    );
    let joined = |d| Frame::Joined {
        doc: d,
        role: Role::Owner,
        vv: encode_vv(&vv),
    };
    client.receive(joined(gone), &mut dev, now);
    // The device deletes `gone`; the core reports it among the changed documents.
    dev.docs.remove(&gone);
    client.changed(gone, &mut dev, now);
    client.receive(joined(kept), &mut dev, now);
    assert!(client.synced(&mut dev), "the round ended");
    assert_eq!(client.cursor().seq, 2, "the cursor moved past the round");
}

/// Found by the sync property with pages deleted for good (23 December 2026): the device
/// deletes a document while the answer to its `Join` is still on its way. That late `Joined`
/// used to mark the document joined again, with the server's version, while the server
/// believed the device held all of it. When the server named the document later, the device
/// did not ask again, nothing was ever sent, and the round waited for the document for as long
/// as the connection lived. Now the late answer is dropped and the next `DocChanged` asks.
#[test]
fn a_late_joined_for_a_deleted_document_does_not_stop_it_from_being_asked_for_again() {
    let l = LoroDoc::new();
    l.get_map("m").insert("k", 1).unwrap();
    l.commit();
    let vv = l.oplog_vv();
    let (gone, kept) = (doc(1), doc(2));
    let mut dev = Dev {
        docs: [gone, kept].into(),
        vv: vv.clone(),
    };
    let mut client = Client::new(
        ClientConfig::new("0.4.0-alpha.0", "linux", 1, ReadingRoute::Auto),
        Cursor::default(),
    );
    let now = 1_000_000u64;
    client.connect(now);
    let out = client.receive(
        Frame::Welcome(Welcome {
            protocol: PROTOCOL,
            server: "0.4.0".into(),
            min_client: "0.4.0-alpha.0".into(),
            user: UserId(Id::from_u128(9)),
            device: DeviceId(Id::from_u128(8)),
            hub_seq: 2,
            epoch: 1,
            now_ms: now,
        }),
        &mut dev,
        now,
    );
    let ask = out
        .iter()
        .find_map(|f| match f {
            Frame::Changes { ask, .. } => Some(*ask),
            _ => None,
        })
        .expect("a round starts");
    for (seq, d) in [(1, gone), (2, kept)] {
        client.receive(
            Frame::DocChanged {
                doc: d,
                hub_seq: seq,
                ask,
            },
            &mut dev,
            now,
        );
    }
    client.receive(
        Frame::ChangesDone {
            ask,
            hub_seq: 2,
            more: false,
            count: 2,
        },
        &mut dev,
        now,
    );
    let joined = |d| Frame::Joined {
        doc: d,
        role: Role::Owner,
        vv: encode_vv(&vv),
    };
    // The device deletes `gone` before the answer to its `Join` arrives.
    dev.docs.remove(&gone);
    client.changed(gone, &mut dev, now);
    client.receive(joined(kept), &mut dev, now);
    assert!(
        client.synced(&mut dev),
        "the round ended without the deleted document"
    );
    let late = client.receive(joined(gone), &mut dev, now);
    assert!(
        late.is_empty(),
        "nothing answers an answer nobody waits for"
    );
    assert!(client.synced(&mut dev));

    // Another device changes the document; the server names it.
    let out = client.receive(
        Frame::DocChanged {
            doc: gone,
            hub_seq: 3,
            ask: 0,
        },
        &mut dev,
        now,
    );
    assert!(
        out.iter()
            .any(|f| matches!(f, Frame::Join { doc, vv } if *doc == gone && *vv == encode_vv(&VersionVector::default()))),
        "the device asks for the document from nothing: {out:?}"
    );
}
