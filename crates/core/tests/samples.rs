//! Handwriting samples for measuring the reader (`Core::samples`).

mod support;

use paigares_model::BlockType;
use paigares_model::ast::TypesetGet;
use paigares_model::reading::{ReadingCorrect, ReadingSetType};
use support::{World, key};

/// The files of a stored zip, by its local headers.
fn unzip(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let u16_at = |i: usize| usize::from(u16::from_le_bytes([zip[i], zip[i + 1]]));
    let u32_at = |i: usize| u32::from_le_bytes(zip[i..i + 4].try_into().unwrap()) as usize;
    let (mut at, mut out) = (0, Vec::new());
    while zip[at..].starts_with(b"PK\x03\x04") {
        let (size, name, extra) = (u32_at(at + 18), u16_at(at + 26), u16_at(at + 28));
        let body = at + 30 + name + extra;
        let name = String::from_utf8(zip[at + 30..at + 30 + name].to_vec()).unwrap();
        out.push((name, zip[body..body + size].to_vec()));
        at = body + size;
    }
    out
}

fn json(files: &[(String, Vec<u8>)], name: &str) -> serde_json::Value {
    let (_, bytes) = files.iter().find(|(n, _)| n == name).expect(name);
    serde_json::from_slice(bytes).unwrap()
}

/// Without a course the package holds what the person checked and nothing else of the notes;
/// with one it holds the whole course. No title is in it.
#[test]
fn samples_hold_what_was_checked_or_one_course() {
    let w = World::new();
    let s = w.session();
    let lecture = w.course(s, "Lineare Algebra");
    let other = w.course(s, "Tagebuch");
    // Two lines on one page, one of them checked, and a page of another course.
    w.add(s, lecture.page, vec![w.stroke(100.0, 100.0)])
        .unwrap();
    w.add(s, lecture.page, vec![w.stroke(100.0, 400.0)])
        .unwrap();
    w.add(s, other.page, vec![w.stroke(100.0, 100.0)]).unwrap();

    let (_, none) = w.core.samples(None).unwrap();
    assert_eq!((none.items, none.checked, none.pages), (0, 0, 0));

    let doc = w
        .core
        .run(
            &TypesetGet {
                course: lecture.course,
                section: lecture.section,
            },
            None,
        )
        .unwrap();
    let anchor = doc.blocks[0].strokes[0];
    w.core
        .run(
            &ReadingSetType {
                session: s,
                page: lecture.page,
                anchor,
                block_type: BlockType::Paragraph,
            },
            None,
        )
        .unwrap();
    w.core
        .run(
            &ReadingCorrect {
                session: s,
                page: lecture.page,
                anchor,
                others: Vec::new(),
                text: "Sei $A$ regulär".into(),
            },
            None,
        )
        .unwrap();

    let (zip, n) = w.core.samples(None).unwrap();
    assert_eq!((n.items, n.checked, n.pages), (1, 1, 1));
    let files = unzip(&zip);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "LIESMICH.txt",
            "crops/S0001.png",
            "strokes/S0001.json",
            "manifest.json"
        ]
    );
    let manifest = json(&files, "manifest.json");
    let item = &manifest["items"][0];
    assert_eq!(item["gt"], "Sei $A$ regulär");
    assert_eq!(
        (&item["kind"], &item["lang"]),
        (&"text".into(), &"de".into())
    );
    assert_eq!(item["checked"], true);
    assert_eq!(
        (&item["page"], &item["page_number"]),
        (&1.into(), &1.into())
    );
    assert!(files[1].1.starts_with(b"\x89PNG"));
    let strokes = json(&files, "strokes/S0001.json");
    assert_eq!(strokes["strokes"].as_array().unwrap().len(), 1);
    assert!(strokes["strokes"][0]["pts"][0][0].as_f64().unwrap() > 90.0);

    // The whole course, its title in any case, with the page as it was written.
    let (zip, n) = w.core.samples(Some("lineare algebra ")).unwrap();
    assert_eq!((n.items, n.checked, n.pages), (2, 1, 1));
    let files = unzip(&zip);
    let page = json(&files, "pages/001.json");
    assert_eq!(page["strokes"].as_array().unwrap().len(), 2);
    let manifest = json(&files, "manifest.json");
    assert_eq!(manifest["items"][1]["gt"], "");
    assert_eq!(manifest["items"][1]["checked"], false);
    for (name, bytes) in &files {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains("Algebra") && !text.contains("Tagebuch"),
            "{name}"
        );
    }

    let missing = w.core.samples(Some("Analysis")).unwrap_err();
    assert_eq!(key(&missing), "error.course_not_found");
}
