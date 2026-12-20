//! Readings and corrections travel like every other field of a page: a batch that carries them
//! passes the server's check, and every replica ends up with the same values.

use paigares_doc::loro::{ExportMode, LoroDoc, LoroValue};
use paigares_doc::validate::Invalid;
use paigares_doc::{ensure_peer, new_page_at, page};
use paigares_model::ops::PageRect;
use paigares_model::reading::{
    Alt, Anchor, Correction, CorrectionOp, READING_VERSION, ReadBy, ReadingV1, RegionHash,
};
use paigares_model::{CorrectionId, DeviceId, DocId, Id, Lang, RegionKind, StrokeId, UserId};
use paigares_sync::Author;
use paigares_sync::validate::{Limits, Rejection, check_batch};

fn me() -> UserId {
    UserId(Id::from_u128(1))
}

fn author(device: u128) -> Author {
    Author {
        user: me(),
        device: DeviceId(Id::from_u128(device)),
    }
}

/// A page of the person, created and recorded by its own peer, as the server holds it.
fn base() -> LoroDoc {
    let doc = new_page_at(DocId(Id::from_u128(3)), 1, Some(7)).unwrap();
    ensure_peer(&doc, me(), Id::from_u128(11)).unwrap();
    doc.commit();
    doc
}

/// A device's replica of `base` under its own peer.
fn replica(base: &LoroDoc, peer: u64, device: u128) -> LoroDoc {
    let r = base.fork();
    r.set_peer_id(peer).unwrap();
    ensure_peer(&r, me(), Id::from_u128(device)).unwrap();
    r
}

/// What `from` has that `to` lacks.
fn update(from: &LoroDoc, to: &LoroDoc) -> Vec<u8> {
    from.commit();
    from.export(ExportMode::updates(&to.oplog_vv())).unwrap()
}

fn check(base: &LoroDoc, update: &[u8], device: u128) -> Result<LoroDoc, Rejection> {
    check_batch(
        Some(base),
        update,
        &author(device),
        &|_| None,
        0,
        &Limits::default(),
    )
    .map(|c| c.fork)
}

fn reading(text: &str, device: u128) -> ReadingV1 {
    ReadingV1 {
        v: READING_VERSION,
        text: text.to_owned(),
        conf: 82,
        tok: vec![98, 61, 97],
        alts: vec![Alt {
            text: r"\beta".to_owned(),
            conf: 22,
        }],
        model: "qwen3.5-2b-q8_0".to_owned(),
        prompt: 1,
        kernel: 1,
        kind: RegionKind::Math,
        lang: Lang::De,
        by: ReadBy::Device(DeviceId(Id::from_u128(device))),
        at: 1_797_400_000_000,
        ms: 1900,
    }
}

fn correction(text: &str, at: u64) -> Correction {
    Correction {
        op: CorrectionOp::Reading {
            text: text.to_owned(),
        },
        anchor: Anchor {
            strokes: vec![
                StrokeId(Id::v7(1_797_400_000_000, [1; 10])),
                StrokeId(Id::v7(1_797_400_000_000, [2; 10])),
            ],
            bbox: PageRect {
                x: 80.0,
                y: 100.0,
                w: 240.0,
                h: 36.0,
            },
            hash: RegionHash([0xc4; 16]),
        },
        by: me(),
        at,
    }
}

#[test]
fn readings_and_corrections_round_trip_between_two_devices() {
    let server = base();
    let laptop = replica(&server, 21, 12);
    let tablet = replica(&server, 22, 13);
    let region = RegionHash([0xc4; 16]);

    // The laptop reads a formula and the person corrects it there.
    let read = reading(r"\alpha + \beta", 12);
    page::put_reading(&laptop, region, &read).unwrap();
    let fix = correction(r"\alpha + \beta^2", 5000);
    let first = CorrectionId(Id::from_u128(100));
    page::put_correction(&laptop, first, &fix).unwrap();
    let batch = update(&laptop, &server);

    // The server checks the batch on a fork and takes it; the tablet gets the same bytes.
    let checked = check(&server, &batch, 12).expect("the batch passes");
    assert_eq!(page::readings(&checked), [(region, read.clone())]);
    server.import(&batch).unwrap();
    tablet.import(&batch).unwrap();
    assert_eq!(page::readings(&tablet), [(region, read.clone())]);
    assert_eq!(
        page::readings_of(&tablet, region),
        std::slice::from_ref(&read)
    );
    let stored = page::corrections(&tablet);
    assert_eq!(stored.len(), 1);
    assert_eq!((stored[0].id, &stored[0].correction), (first, &fix));

    // Both devices read the same region offline: equal keys, so one reading remains.
    let again = reading(r"\alpha + \beta", 13);
    page::put_reading(&tablet, region, &again).unwrap();
    // Both correct the same block offline: both corrections stay, the newer one counts.
    let later = correction(r"\alpha + \beta^{2}", 9000);
    let second = CorrectionId(Id::from_u128(200));
    page::put_correction(&tablet, second, &later).unwrap();
    let earlier = correction(r"\alpha+\beta^2", 7000);
    let third = CorrectionId(Id::from_u128(300));
    page::put_correction(&laptop, third, &earlier).unwrap();

    let from_tablet = update(&tablet, &server);
    let from_laptop = update(&laptop, &server);
    check(&server, &from_tablet, 13).expect("the tablet's batch passes");
    server.import(&from_tablet).unwrap();
    check(&server, &from_laptop, 12).expect("the laptop's batch passes");
    server.import(&from_laptop).unwrap();
    laptop.import(&update(&server, &laptop)).unwrap();
    tablet.import(&update(&server, &tablet)).unwrap();

    for doc in [&server, &laptop, &tablet] {
        let readings = page::readings(doc);
        assert_eq!(readings.len(), 1, "one reading per region and model");
        assert_eq!(readings[0].1.text, r"\alpha + \beta");
        let all: Vec<CorrectionId> = page::corrections(doc).iter().map(|c| c.id).collect();
        assert_eq!(all, [first, third, second], "oldest first");
        let winner = page::winning_corrections(doc);
        assert_eq!(winner.len(), 1);
        assert_eq!((winner[0].id, &winner[0].correction), (second, &later));
    }
    assert_eq!(page::readings(&laptop), page::readings(&tablet));
    assert_eq!(
        laptop.get_deep_value(),
        tablet.get_deep_value(),
        "the replicas converged"
    );
}

#[test]
fn the_server_rejects_malformed_readings_and_corrections() {
    let server = base();
    let entry = |map: &'static str, key: String, value: LoroValue| {
        let device = replica(&server, 21, 12);
        device.get_map(map).insert(&key, value).unwrap();
        let batch = update(&device, &server);
        match check(&server, &batch, 12) {
            Err(Rejection::Invalid(Invalid::Entry { map: m, reason, .. })) => {
                assert_eq!(m, map);
                reason
            }
            other => panic!("{map}[{key}] passed or failed otherwise: {:?}", other.err()),
        }
    };
    let region = RegionHash([1; 16]);
    let good = reading("x", 12);
    let value = |r: &ReadingV1| LoroValue::from(serde_json::to_value(r).unwrap());

    // The key names another model than the value.
    entry(page::READINGS, format!("{region}/other"), value(&good));
    // Not a key at all.
    entry(page::READINGS, "latest".to_owned(), value(&good));
    // A confidence above 100.
    let loud = ReadingV1 {
        conf: 200,
        ..good.clone()
    };
    entry(
        page::READINGS,
        page::reading_key(region, &loud.model),
        value(&loud),
    );
    // Bytes where a map belongs (the CBOR form of the first draft).
    entry(
        page::READINGS,
        page::reading_key(region, &good.model),
        LoroValue::from(vec![0xa1u8, 0x61, 0x76, 0x01]),
    );

    let fix = correction("x", 1);
    let stored = page::encode_correction(&fix).unwrap();
    let id = CorrectionId(Id::from_u128(5));
    // A key that names a stroke outside the anchor.
    entry(
        page::CORRECTIONS,
        format!("reading:{}:{id}", StrokeId(Id::from_u128(9))),
        stored.clone(),
    );
    // A payload that does not fit its op.
    let key_of = |op: &str| format!("{op}:{}:{id}", fix.anchor.strokes[0]);
    entry(page::CORRECTIONS, key_of("type"), stored.clone());
    // No correction id.
    entry(
        page::CORRECTIONS,
        format!("reading:{}", fix.anchor.strokes[0]),
        stored.clone(),
    );

    // An op of a newer version passes and is left alone.
    let device = replica(&server, 21, 12);
    device
        .get_map(page::CORRECTIONS)
        .insert(&key_of("split"), stored)
        .unwrap();
    let batch = update(&device, &server);
    let fork = check(&server, &batch, 12).expect("an unknown op is kept");
    assert!(page::corrections(&fork).is_empty());
    assert_eq!(fork.get_map(page::CORRECTIONS).len(), 1);
}
