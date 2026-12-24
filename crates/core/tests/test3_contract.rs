//! The Test 3 contract against the core: the operations of the Reinschrift panel, the reader
//! and the export. Every operation decodes its arguments; those whose handlers are not built yet
//! answer `not_implemented` with their name (`tests/typeset.rs` and `tests/export.rs` cover the
//! built ones); the three new preferences work.

mod support;

use std::sync::{Arc, Mutex};

use paigares_core::Request;
use paigares_model::ast::TypesetGet;
use paigares_model::export::{
    ExportCancel, ExportChoose, ExportInfo, ExportRead, ExportRun, ExportSlide, ExportTarget,
};
use paigares_model::ops::*;
use paigares_model::reading::{
    ReaderDownload, ReaderRetry, ReaderStatusGet, ReadingAccept, ReadingCorrect,
    ReadingCorrectSame, ReadingRetry, ReadingSetType,
};
use paigares_model::{
    ApiError, BlockType, ErrorCode, ExportFormat, Hash, JobId, ReadingRoute, StrokeId, TypesetView,
};
use serde_json::{Value, json};
use support::{World, key};

/// The operations Test 3 adds, in the order of the `api!` list.
const TEST3: [&str; 15] = [
    "typeset.get",
    "reading.accept",
    "reading.correct",
    "reading.correct_same",
    "reading.set_type",
    "reading.retry",
    "reader.status",
    "reader.download",
    "reader.retry",
    "export.info",
    "export.choose",
    "export.run",
    "export.cancel",
    "export.read",
    "export.slide",
];

/// The operations whose handlers are built.
const BUILT: [&str; 14] = [
    "typeset.get",
    "reading.accept",
    "reading.correct",
    "reading.correct_same",
    "reading.set_type",
    "reading.retry",
    "reader.status",
    "reader.retry",
    "export.info",
    "export.choose",
    "export.run",
    "export.cancel",
    "export.read",
    "export.slide",
];

fn is_test3(name: &str) -> bool {
    ["typeset.", "reading.", "reader.", "export."]
        .iter()
        .any(|noun| name.starts_with(noun))
}

/// Valid arguments of every Test 3 operation, built from the request types so a renamed field
/// fails here.
fn requests(w: &World) -> Vec<(&'static str, Value)> {
    let s = w.session();
    let c = w.course(s, "Theoretische Informatik");
    let stroke = w.write(s, c.page);
    let anchor: StrokeId = stroke;
    fn entry<O: Operation>(request: &O) -> (&'static str, Value) {
        (O::NAME, serde_json::to_value(request).unwrap())
    }
    let job = JobId(w.id());
    vec![
        entry(&TypesetGet {
            course: c.course,
            section: c.section,
        }),
        entry(&ReadingAccept {
            session: s,
            page: c.page,
            anchor,
            text: r"\frac{1}{3}".into(),
            others: vec![],
        }),
        entry(&ReadingCorrect {
            session: s,
            page: c.page,
            anchor,
            text: r"\frac{1}{2}".into(),
            others: vec![],
        }),
        entry(&ReadingCorrectSame {
            session: s,
            page: c.page,
            anchor,
        }),
        entry(&ReadingSetType {
            session: s,
            page: c.page,
            anchor,
            block_type: BlockType::Code,
        }),
        entry(&ReadingRetry {
            page: c.page,
            anchor: Some(anchor),
        }),
        entry(&ReaderStatusGet {}),
        entry(&ReaderDownload {}),
        entry(&ReaderRetry {}),
        entry(&ExportInfo {
            course: c.course,
            section: c.section,
        }),
        entry(&ExportChoose {
            format: ExportFormat::InkPdf,
            pages: 1,
            name: "Theoretische Informatik, Vorlesung 1, Handschrift".into(),
        }),
        entry(&ExportRun {
            course: c.course,
            section: c.section,
            pages: vec![c.page],
            format: ExportFormat::Png,
            target: ExportTarget::Memory {
                name: "Theoretische Informatik, Vorlesung 1, Seite 1.png".into(),
            },
        }),
        entry(&ExportCancel { job }),
        entry(&ExportRead {
            job,
            offset: 0,
            len: 1024,
        }),
        entry(&ExportSlide {
            job,
            blob: Hash::of(b"slides.pdf"),
            page: 1,
        }),
    ]
}

fn command(e: &ApiError) -> Option<&str> {
    match e.params.get("command") {
        Some(paigares_model::ErrorParam::Text(t)) => Some(t.as_str()),
        _ => None,
    }
}

#[test]
fn the_list_holds_exactly_the_test3_operations() {
    let listed: Vec<&str> = OPS.iter().map(|o| o.name).filter(|n| is_test3(n)).collect();
    assert_eq!(listed, TEST3);
    let undo: Vec<&str> = OPS
        .iter()
        .filter(|o| is_test3(o.name) && o.undo)
        .map(|o| o.name)
        .collect();
    assert_eq!(
        undo,
        [
            "reading.accept",
            "reading.correct",
            "reading.correct_same",
            "reading.set_type"
        ]
    );
}

#[test]
fn every_unbuilt_test3_operation_dispatches_and_answers_not_implemented() {
    let w = World::new();
    let requests = requests(&w);
    assert_eq!(
        requests.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        TEST3,
        "one request per operation"
    );
    let before = w.library();
    for (name, args) in requests.iter().filter(|(n, _)| !BUILT.contains(n)) {
        // As JSON, the way the UI calls.
        let e = w.core.call(name, args).unwrap_err();
        assert_eq!(
            (e.code, key(&e), command(&e)),
            (
                ErrorCode::NotImplemented,
                "error.not_implemented",
                Some(*name)
            ),
            "{name}"
        );
        assert!(!e.retryable, "{name}: asking again does not help");
        // And as a request, the way the app's IPC hands it over.
        let e = w
            .core
            .request(&Request::json(name, args.clone()))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::NotImplemented, "{name}");
    }
    assert_eq!(w.library(), before, "a stub changes nothing");
}

#[test]
fn test3_operations_check_their_arguments_before_they_answer() {
    let w = World::new();
    for (name, args) in requests(&w) {
        let Value::Object(fields) = &args else {
            panic!("{name}: arguments are an object")
        };
        // Each required field missing in turn: the call is malformed, not "not built".
        for field in fields.keys() {
            if name == "reading.retry" && field == "anchor" {
                continue;
            }
            let mut broken = fields.clone();
            broken.remove(field);
            let e = w.core.call(name, &Value::Object(broken)).unwrap_err();
            assert_eq!(
                (e.code, key(&e), command(&e)),
                (ErrorCode::BadRequest, "error.bad_arguments", Some(name)),
                "{name} without {field}"
            );
        }
        let e = w.core.call(name, &json!([1, 2])).unwrap_err();
        assert_eq!(e.code, ErrorCode::BadRequest, "{name} with a list");
    }
    // Values outside the enums are malformed too.
    let s = w.session();
    let c = w.course(s, "Analysis");
    for (name, args) in [
        (
            "export.run",
            json!({"course": c.course, "section": c.section, "pages": [c.page],
                   "format": "docx", "target": {"kind": "memory", "name": "x.docx"}}),
        ),
        (
            "export.run",
            json!({"course": c.course, "section": c.section, "pages": [c.page],
                   "format": "png", "target": {"kind": "path", "path": "/tmp/x.png"}}),
        ),
        (
            "reading.accept",
            json!({"session": s, "page": c.page, "anchor": "not-an-id", "text": "x"}),
        ),
        // A block is named by one stroke, not by a list (review of PR 49).
        (
            "reading.accept",
            json!({"session": s, "page": c.page, "anchor": [w.id()], "text": "x"}),
        ),
    ] {
        let e = w.core.call(name, &args).unwrap_err();
        assert_eq!(e.code, ErrorCode::BadRequest, "{name} {args}");
    }
    // A block type of a newer version decodes, and this build refuses to set it.
    let e = w
        .core
        .call(
            "reading.set_type",
            &json!({"session": s, "page": c.page, "anchor": w.id(), "block_type": "karnaugh_map"}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.bad_arguments")
    );
}

#[test]
fn reader_panel_and_export_format_are_device_preferences() {
    let mut w = World::new();
    let prefs: Prefs = w.core.run(&PrefsGet {}, None).unwrap();
    assert_eq!(
        (prefs.reader, prefs.typeset_view, prefs.export_format),
        (
            ReadingRoute::Auto,
            TypesetView::Auto,
            ExportFormat::StudyPdf
        )
    );

    let events: Arc<Mutex<Vec<Event>>> = Arc::default();
    let seen = events.clone();
    w.core
        .subscribe(
            vec![Topic::Prefs],
            None,
            Box::new(move |e| seen.lock().unwrap().push(e.clone())),
        )
        .unwrap();
    let patch = PrefsSet {
        reader: Some(ReadingRoute::Off),
        typeset_view: Some(TypesetView::Open),
        export_format: Some(ExportFormat::Png),
        ..PrefsSet::default()
    };
    let after: Prefs = w.core.run(&patch, None).unwrap();
    assert_eq!(
        (after.reader, after.typeset_view, after.export_format),
        (ReadingRoute::Off, TypesetView::Open, ExportFormat::Png)
    );
    assert_eq!(
        Prefs {
            reader: prefs.reader,
            typeset_view: prefs.typeset_view,
            export_format: prefs.export_format,
            ..after.clone()
        },
        prefs,
        "nothing else changed"
    );
    assert_eq!(
        *events.lock().unwrap(),
        [Event::PrefsChanged {
            prefs: after.clone()
        }]
    );

    // One at a time: the others stay.
    let full: Prefs = w
        .core
        .run(
            &PrefsSet {
                typeset_view: Some(TypesetView::Full),
                ..PrefsSet::default()
            },
            None,
        )
        .unwrap();
    assert_eq!(
        (full.reader, full.typeset_view, full.export_format),
        (ReadingRoute::Off, TypesetView::Full, ExportFormat::Png)
    );
    w.restart();
    assert_eq!(w.core.run(&PrefsGet {}, None).unwrap(), full);

    let e = w
        .core
        .call("prefs.set", &json!({"export_format": "docx"}))
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest);
}

/// Readings and corrections that arrive by sync are checked, stored and handed on unchanged,
/// before any handler of this device writes them itself.
#[test]
fn readings_and_corrections_from_another_device_are_stored_and_synced_on() {
    use paigares_doc::loro::{ExportMode, LoroDoc, LoroValue};
    use paigares_doc::{ensure_peer, page};
    use paigares_model::ops::PageRect;
    use paigares_model::reading::{
        Anchor, Correction, CorrectionOp, READING_VERSION, ReadBy, ReadingV1, RegionHash,
    };
    use paigares_model::{CorrectionId, DeviceId, Lang, RegionKind};
    use paigares_sync::{Imported, Source, VersionVector};

    let mut w = World::new();
    let s = w.session();
    let c = w.course(s, "Lineare Algebra");
    let stroke = w.write(s, c.page);
    let user = w.core.account().user;

    // The other device: the page as this core holds it, under another peer.
    let pull = |w: &World| {
        let bytes = w
            .core
            .replicas()
            .export(c.page, &VersionVector::default())
            .unwrap();
        let doc = LoroDoc::new();
        doc.import(&bytes).unwrap();
        doc
    };
    let other = pull(&w);
    let base = other.oplog_vv();
    other.set_peer_id(4242).unwrap();
    ensure_peer(&other, user, w.id()).unwrap();

    let region = RegionHash([0x5e; 16]);
    let reading = ReadingV1 {
        v: READING_VERSION,
        text: r"A \cdot A^{-1} = E".into(),
        conf: 93,
        tok: vec![99, 96, 90],
        alts: Vec::new(),
        model: "qwen3.5-2b-q8_0".into(),
        prompt: 1,
        kernel: 1,
        kind: RegionKind::Math,
        lang: Lang::De,
        by: ReadBy::Device(DeviceId(w.id())),
        at: support::START_MS,
        ms: 2100,
    };
    page::put_reading(&other, region, &reading).unwrap();
    let fix = Correction {
        op: CorrectionOp::Reading {
            text: r"A \cdot A^{-1} = E_n".into(),
        },
        anchor: Anchor {
            strokes: vec![stroke],
            bbox: PageRect {
                x: 100.0,
                y: 100.0,
                w: 60.0,
                h: 20.0,
            },
            hash: region,
        },
        by: user,
        at: support::START_MS + 1,
    };
    let id = CorrectionId(w.id());
    page::put_correction(&other, id, &fix).unwrap();
    other.commit();
    let update = other.export(ExportMode::updates(&base)).unwrap();

    assert_eq!(
        w.core.sync_import(c.page, &update),
        Imported::Applied { changed: true }
    );
    assert_eq!(
        w.core.sync_import(c.page, &update),
        Imported::Applied { changed: false },
        "the same update again changes nothing"
    );
    let check = |w: &World| {
        let doc = pull(w);
        assert_eq!(page::readings(&doc), [(region, reading.clone())]);
        let stored = page::corrections(&doc);
        assert_eq!(stored.len(), 1);
        assert_eq!((stored[0].id, &stored[0].correction), (id, &fix));
    };
    check(&w);
    assert!(
        w.core.sync_changed().contains(&c.page),
        "the page goes on to the server"
    );
    // The ink is untouched: a correction never changes a stroke.
    assert_eq!(w.ids_on(c.page), [stroke]);
    w.restart();
    check(&w);

    // A reading that breaks the format never reaches the page.
    let bad = pull(&w);
    let base = bad.oplog_vv();
    bad.set_peer_id(4343).unwrap();
    ensure_peer(&bad, user, w.id()).unwrap();
    bad.get_map(page::READINGS)
        .insert("not-a-key", LoroValue::from("text"))
        .unwrap();
    bad.commit();
    let update = bad.export(ExportMode::updates(&base)).unwrap();
    assert!(matches!(
        w.core.sync_import(c.page, &update),
        Imported::Rejected(_)
    ));
    check(&w);
}
