//! The shared vectors of `docs/api/test1-vectors.json`: ids, the id generator, the ink batch and
//! the call frame. `packages/api/src/vectors.test.ts` checks the TypeScript side against the
//! same file, so both implementations agree byte for byte.

use paigares_ink::{Colour, CustomColour, HighlighterId, Tone};
use paigares_model::ops::{Matrix, first_page_id};
use paigares_model::wire::{CallFrame, InkBatch, InkRecord, StyleOverride};
use paigares_model::{DocId, Id, IdGenerator, SectionId, StrokeId, UserId};
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../docs/api/test1-vectors.json")).unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn random(v: &Value) -> [u8; 10] {
    unhex(v["random_hex"].as_str().unwrap()).try_into().unwrap()
}

fn id(v: &Value) -> Id {
    Id::parse(v.as_str().unwrap()).unwrap()
}

#[test]
fn ids() {
    let v = vectors();
    let known = &v["ids"]["known"];
    let n = u128::from_str_radix(known["u128_hex"].as_str().unwrap(), 16).unwrap();
    assert_eq!(
        Id::from_u128(n).to_string(),
        known["text"].as_str().unwrap()
    );
    for case in v["ids"]["v7"].as_array().unwrap() {
        let ms = case["unix_ms"].as_u64().unwrap();
        let got = Id::v7(ms, random(case));
        assert_eq!(got.to_string(), case["text"].as_str().unwrap(), "{case}");
        assert_eq!(
            got.to_bytes().to_vec(),
            unhex(case["bytes_hex"].as_str().unwrap())
        );
    }
    for run in v["ids"]["generator"].as_array().unwrap() {
        let mut generator = IdGenerator::new();
        let steps = run["steps"].as_array().unwrap();
        let texts = run["texts"].as_array().unwrap();
        for (step, want) in steps.iter().zip(texts) {
            let got = generator.next(step["unix_ms"].as_u64().unwrap(), random(step));
            assert_eq!(got.to_string(), want.as_str().unwrap());
        }
    }
}

#[test]
fn ink_batch() {
    let v = vectors();
    let b = &v["ink_batch"];
    let records = b["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let mut rec = InkRecord::new(
                StrokeId(id(&r["id"])),
                unhex(r["stroke_hex"].as_str().unwrap()),
            );
            if let Some(xf) = r.get("xf") {
                let m: Vec<f32> = xf
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap() as f32)
                    .collect();
                rec.xf = Some(Matrix(m.try_into().unwrap()));
            }
            if let Some(s) = r.get("style") {
                let colour = s.get("colour_code").map(|c| {
                    let code = c.as_u64().unwrap() as u8;
                    match s.get("custom_rgbt") {
                        Some(rgbt) => {
                            let p: Vec<u8> = rgbt
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|x| x.as_u64().unwrap() as u8)
                                .collect();
                            Colour::Custom(CustomColour {
                                r: p[0],
                                g: p[1],
                                b: p[2],
                                tone: Tone::from_code(p[3]).unwrap(),
                            })
                        }
                        None => Colour::Highlighter(HighlighterId::from_code(code).unwrap()),
                    }
                });
                let width = s.get("width").map(|w| w.as_u64().unwrap() as u16);
                rec.style = Some(StyleOverride { colour, width });
            }
            if let Some(a) = r.get("author") {
                rec.author = Some(UserId(id(a)));
            }
            rec
        })
        .collect();
    let batch = InkBatch {
        page: DocId(id(&b["page"])),
        rev: b["rev"].as_u64().unwrap(),
        records,
    };
    let bytes = unhex(b["hex"].as_str().unwrap());
    assert_eq!(batch.encode(), bytes);
    assert_eq!(InkBatch::decode(&bytes).unwrap(), batch);
    // Every stroke in the vector is a valid stroke v1.
    for r in &batch.records {
        paigares_ink::decode(&r.stroke).unwrap();
    }

    let empty = &v["empty_batch"];
    let e = InkBatch {
        page: DocId(id(&empty["page"])),
        rev: 0,
        records: Vec::new(),
    };
    assert_eq!(e.encode(), unhex(empty["hex"].as_str().unwrap()));
}

#[test]
fn call_frame() {
    let v = vectors();
    let f = &v["call_frame"];
    let payload = unhex(f["payload_hex"].as_str().unwrap());
    let frame = CallFrame {
        name: f["name"].as_str().unwrap(),
        args: f["args"].as_str().unwrap().as_bytes(),
        payload: &payload,
    };
    let bytes = unhex(f["hex"].as_str().unwrap());
    assert_eq!(frame.encode(), bytes);
    assert_eq!(CallFrame::decode(&bytes).unwrap(), frame);
}

/// The first page of a section is derived, so it never changes for the same section. This pins
/// the derivation: changing it would split pages that two devices created offline.
#[test]
fn first_page_is_pinned() {
    let v = vectors();
    let section = SectionId(id(&v["first_page"]["section"]));
    assert_eq!(
        first_page_id(section).to_string(),
        v["first_page"]["page"].as_str().unwrap()
    );
}

/// The demo strokes of the mock backend (`packages/api/src/stroke.ts`) are valid strokes v1.
#[test]
fn synthetic_stroke_decodes() {
    let v = vectors();
    let s = &v["synthetic_stroke"];
    let stroke = paigares_ink::decode(&unhex(s["hex"].as_str().unwrap())).unwrap();
    assert_eq!(stroke.tool, paigares_ink::Tool::Fountain);
    assert_eq!(stroke.colour, Colour::Ink(paigares_ink::InkId::Blue));
    assert_eq!(stroke.width, 240);
    assert_eq!(stroke.t0, s["t0"].as_u64().unwrap());
    assert_eq!(stroke.input, paigares_ink::InputKind::Synthetic);
    let ys: Vec<i32> = stroke.points.iter().map(|p| p.y).collect();
    assert_eq!(ys, [400, 500, 1600]);
}

/// Request batches that decode but that the core rejects: an author in a request, a stroke id
/// that is not a UUIDv7. The mock backend rejects the same cases.
#[test]
fn request_rejects() {
    let v = vectors();
    let r = &v["request_rejects"];
    let page = DocId(id(&r["page"]));
    for case in r["cases"].as_array().unwrap() {
        let batch = InkBatch::decode(&unhex(case["hex"].as_str().unwrap())).unwrap();
        let err = batch.check_request(page).unwrap_err();
        assert_eq!(err.msg_key, case["msg_key"].as_str().unwrap(), "{case}");
        assert_eq!(
            err.params["reason"],
            case["reason"].as_str().unwrap().into(),
            "{case}"
        );
        assert_eq!(
            err.params["index"],
            case["index"].as_u64().unwrap().into(),
            "{case}"
        );
    }
}
