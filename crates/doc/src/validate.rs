//! Validators: what a document must look like before anything is built on it.
//!
//! [`check_doc`] checks a whole document; the core runs it on every document it loads, so a
//! damaged file is noticed at once and never half-read. [`check_update`] applies an update to a
//! fork and checks the result, so a malformed update never reaches the real document; the home
//! server will run it on every batch it receives.
//!
//! Unknown root containers and unknown fields of known entries are allowed: additive changes of
//! newer versions do not bump the schema. A document whose schema is newer than this build is
//! not checked beyond its header and opens read-only.

use loro::{LoroDoc, LoroValue, ValueOrContainer};
use paigares_model::ops::{Paper, check_title};

use crate::library::{self, CourseEntry, ImportedEntry};
use crate::notebook::{self, PageEntry, SectionEntry, TrashEntry};
use crate::page;
use crate::private::{self, PositionEntry};
use crate::value::{as_bytes, as_str, from_value, map_get, parse_id_key};
use crate::{Access, DocKind, Header, header, key};

/// Largest stroke in bytes. The format allows more (65,535 points at up to 18 bytes each), so
/// the limit is enforced where a stroke comes into being and where it arrives: the live stroke
/// ends before it (`paigares_ink::pipeline::LiveStroke::push`) and the core refuses a larger
/// one (`ink.add`, `ink.erase`), so no page ever holds a stroke its own check rejects.
pub const MAX_STROKE_BYTES: usize = paigares_ink::MAX_STROKE_BYTES;

/// Root containers that hold private data and must never appear in a shared document
/// (notebook or page): plan, invariant I15.
pub const PRIVATE_CONTAINERS: [&str; 7] = [
    "prefs",
    "identity",
    "groups",
    "marks",
    "cards_state",
    "reviews",
    "positions",
];

/// Why a document or update is rejected.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Invalid {
    /// The update is larger than the limit.
    #[error("the update has {len} bytes, more than {max}")]
    TooLarge {
        /// Its size.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// Loro could not decode or apply the update.
    #[error("the update does not import: {0}")]
    Import(String),
    /// The update builds on changes the document does not have.
    #[error("the update depends on changes that are missing")]
    Pending,
    /// `meta.kind` or `meta.schema` is missing or wrong.
    #[error("meta: {0}")]
    Meta(String),
    /// The document is not of the expected kind, or an update changed the kind.
    #[error("the document is a {found}, not a {expected}")]
    Kind {
        /// The kind asked for.
        expected: &'static str,
        /// The kind found.
        found: &'static str,
    },
    /// An update lowered `meta.schema`.
    #[error("meta.schema went back from {from} to {to}")]
    SchemaWentBack {
        /// Before the update.
        from: u32,
        /// After it.
        to: u32,
    },
    /// An update moved a page to another course.
    #[error("meta.notebook of a page changed")]
    NotebookChanged,
    /// A key or value of a root map breaks the schema.
    #[error("{map}[{key}]: {reason}")]
    Entry {
        /// The root map.
        map: &'static str,
        /// The key.
        key: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// A shared document carries a container with private data.
    #[error("private container {0:?} in a shared document")]
    PrivateData(&'static str),
}

/// Checks every entry of a root map; `f` answers what is wrong with a value. Values that are
/// containers are rejected: every field is a plain value.
fn each(
    doc: &LoroDoc,
    map: &'static str,
    mut f: impl FnMut(&str, &LoroValue) -> Result<(), &'static str>,
) -> Result<(), Invalid> {
    let mut first: Option<Invalid> = None;
    doc.get_map(map).for_each(|k, v| {
        if first.is_some() {
            return;
        }
        let result = match &v {
            ValueOrContainer::Value(v) => f(k, v),
            ValueOrContainer::Container(_) => Err("a container, not a plain value"),
        };
        if let Err(reason) = result {
            first = Some(Invalid::Entry {
                map,
                key: k.to_owned(),
                reason,
            });
        }
    });
    first.map_or(Ok(()), Err)
}

fn id_keyed(k: &str) -> Result<(), &'static str> {
    parse_id_key(k).map(|_| ()).ok_or("the key is not an id")
}

fn parses<T: serde::de::DeserializeOwned>(v: &LoroValue) -> Result<T, &'static str> {
    from_value(v).ok_or("the value has the wrong shape")
}

fn no_private_containers(doc: &LoroDoc) -> Result<(), Invalid> {
    for name in PRIVATE_CONTAINERS {
        if !doc.get_map(name).is_empty() {
            return Err(Invalid::PrivateData(name));
        }
    }
    Ok(())
}

fn check_page(doc: &LoroDoc) -> Result<(), Invalid> {
    let notebook = map_get(doc, key::META, key::NOTEBOOK);
    if notebook
        .as_ref()
        .and_then(as_str)
        .and_then(parse_id_key)
        .is_none()
    {
        return Err(Invalid::Meta("notebook is missing or not an id".into()));
    }
    no_private_containers(doc)?;
    if let Some(v) = map_get(doc, key::META, page::BG) {
        let bg: paigares_model::ops::PageBackground =
            parses(&v).map_err(|reason| Invalid::Entry {
                map: key::META,
                key: page::BG.to_owned(),
                reason,
            })?;
        if !page::background_valid(&bg) {
            return Err(Invalid::Entry {
                map: key::META,
                key: page::BG.to_owned(),
                reason: "not a PDF page from 1 with a finite rectangle of positive size",
            });
        }
    }
    let authors = doc.get_map(page::INK_AUTHOR);
    each(doc, page::INK, |k, v| {
        id_keyed(k)?;
        let bytes = as_bytes(v).ok_or("the stroke is not bytes")?;
        if bytes.len() > MAX_STROKE_BYTES {
            return Err("the stroke is too large");
        }
        paigares_ink::decode(bytes).map_err(|_| "the stroke does not decode")?;
        if authors.get(k).is_none() {
            return Err("the stroke has no author");
        }
        Ok(())
    })?;
    each(doc, page::INK_AUTHOR, |k, v| {
        id_keyed(k)?;
        page::decode_author(v)
            .map(|_| ())
            .ok_or("the author is not a user id")
    })?;
    each(doc, page::INK_XF, |k, v| {
        id_keyed(k)?;
        page::decode_xf(v)
            .map(|_| ())
            .ok_or("not a transform v1 with a finite, invertible matrix")
    })?;
    each(doc, page::INK_STYLE, |k, v| {
        id_keyed(k)?;
        page::decode_style(v)
            .map(|_| ())
            .ok_or("not a style override v1")
    })?;
    each(doc, page::READINGS, page::check_reading)?;
    each(doc, page::CORRECTIONS, page::check_correction)
}

fn check_notebook(doc: &LoroDoc) -> Result<(), Invalid> {
    no_private_containers(doc)?;
    let meta = |k: &'static str, reason: &'static str| Invalid::Entry {
        map: key::META,
        key: k.to_owned(),
        reason,
    };
    if let Some(v) = map_get(doc, key::META, notebook::TITLE) {
        let title = as_str(&v).ok_or_else(|| meta(notebook::TITLE, "not text"))?;
        if check_title(title) != Ok(title) {
            return Err(meta(
                notebook::TITLE,
                "not a trimmed title of 1 to 120 characters",
            ));
        }
    }
    if let Some(v) = map_get(doc, key::META, notebook::PAPER) {
        parses::<Paper>(&v).map_err(|reason| meta(notebook::PAPER, reason))?;
    }
    each(doc, notebook::SECTIONS, |k, v| {
        id_keyed(k)?;
        let entry: SectionEntry = parses(v)?;
        if entry.number == 0 {
            return Err("section numbers start at 1");
        }
        Ok(())
    })?;
    each(doc, notebook::PAGE_INDEX, |k, v| {
        id_keyed(k)?;
        parses::<PageEntry>(v).map(|_| ())
    })?;
    each(doc, notebook::BACKGROUNDS, |k, v| {
        id_keyed(k)?;
        let bg: paigares_model::ops::PageBackground = parses(v)?;
        if page::background_valid(&bg) {
            Ok(())
        } else {
            Err("not a PDF page from 1 with a rectangle a page can show")
        }
    })?;
    each(doc, notebook::TRASH, |k, v| {
        id_keyed(k)?;
        parses::<TrashEntry>(v).map(|_| ())
    })
}

fn check_library(doc: &LoroDoc) -> Result<(), Invalid> {
    each(doc, library::COURSES, |k, v| {
        id_keyed(k)?;
        parses::<CourseEntry>(v).map(|_| ())
    })?;
    each(doc, library::TRASH, |k, v| {
        id_keyed(k)?;
        parses::<TrashEntry>(v).map(|_| ())
    })?;
    each(doc, library::IMPORTED, |k, v| {
        id_keyed(k)?;
        parses::<ImportedEntry>(v).map(|_| ())
    })
}

fn check_private(doc: &LoroDoc) -> Result<(), Invalid> {
    each(doc, private::PREFS, |_, _| Ok(()))?;
    each(doc, private::POSITIONS, |k, v| {
        id_keyed(k)?;
        let entry: PositionEntry = parses(v)?;
        if !entry.y.is_finite() {
            return Err("the position is not finite");
        }
        Ok(())
    })
}

/// Checks a whole document against the schema of its kind and answers its header. With
/// `expect`, any other kind is an error.
pub fn check_doc(doc: &LoroDoc, expect: Option<DocKind>) -> Result<Header, Invalid> {
    let head = header(doc).map_err(|e| Invalid::Meta(e.to_string()))?;
    if let Some(expected) = expect.filter(|k| *k != head.kind) {
        return Err(Invalid::Kind {
            expected: expected.as_str(),
            found: head.kind.as_str(),
        });
    }
    if head.access() == Access::ReadOnly {
        return Ok(head);
    }
    each(doc, key::META, |_, _| Ok(()))?;
    each(doc, key::PEERS, |k, _| {
        k.parse::<u64>()
            .map(|_| ())
            .map_err(|_| "the key is not a peer id")
    })?;
    match head.kind {
        DocKind::Library => check_library(doc)?,
        DocKind::Notebook => check_notebook(doc)?,
        DocKind::Page => check_page(doc)?,
        DocKind::Private => check_private(doc)?,
    }
    Ok(head)
}

/// Applies `update` to a fork of `base` and checks the result: the update is at most `max`
/// bytes, imports completely, keeps the document's kind (and a page's course), never lowers
/// the schema, and leaves a document that passes [`check_doc`]. Answers the fork, so the caller
/// can read what would change; `base` is never touched.
pub fn check_update(base: &LoroDoc, update: &[u8], max: usize) -> Result<LoroDoc, Invalid> {
    if update.len() > max {
        return Err(Invalid::TooLarge {
            len: update.len(),
            max,
        });
    }
    let before = header(base).ok();
    let course_before = map_get(base, key::META, key::NOTEBOOK);
    let fork = base.fork();
    let status = fork
        .import(update)
        .map_err(|e| Invalid::Import(e.to_string()))?;
    if status.pending.is_some() {
        return Err(Invalid::Pending);
    }
    let after = check_doc(&fork, before.map(|h| h.kind))?;
    if let Some(before) = before {
        if after.schema < before.schema {
            return Err(Invalid::SchemaWentBack {
                from: before.schema,
                to: after.schema,
            });
        }
        if before.kind == DocKind::Page && map_get(&fork, key::META, key::NOTEBOOK) != course_before
        {
            return Err(Invalid::NotebookChanged);
        }
    }
    Ok(fork)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{id_key, map_set, to_value};
    use crate::{new_doc, new_page};
    use loro::ExportMode;
    use paigares_ink::{Colour, InkId, Point, Stroke, Tool};
    use paigares_model::ops::Matrix;
    use paigares_model::{DocId, Id, StrokeId, UserId};
    use proptest::prelude::*;

    const MAX: usize = 4 * 1024 * 1024;

    fn stroke_bytes() -> Vec<u8> {
        let mut s = Stroke::new(Tool::Ballpoint, Colour::Ink(InkId::Ink), 160);
        s.points = vec![
            Point::default(),
            Point {
                x: 40,
                y: 20,
                ..Point::default()
            },
        ];
        paigares_ink::encode(&s).unwrap()
    }

    fn course() -> DocId {
        DocId(Id::v7(1_797_400_000_000, [1; 10]))
    }

    /// The update a second replica produces by running `edit` on a copy of `base`.
    fn update_from(base: &LoroDoc, edit: impl FnOnce(&LoroDoc)) -> Vec<u8> {
        let other = base.fork();
        edit(&other);
        other.commit();
        other.export(ExportMode::updates(&base.oplog_vv())).unwrap()
    }

    fn add_stroke(doc: &LoroDoc, id: StrokeId) {
        let k = id_key(id.0);
        map_set(doc, page::INK, &k, Some(&LoroValue::from(stroke_bytes()))).unwrap();
        let author = page::encode_author(UserId(Id::from_u128(5)));
        map_set(doc, page::INK_AUTHOR, &k, Some(&author)).unwrap();
    }

    #[test]
    fn a_good_update_passes_and_leaves_the_base_alone() {
        let base = new_page(course()).unwrap();
        let id = StrokeId(Id::v7(1_797_400_000_001, [2; 10]));
        let update = update_from(&base, |d| {
            add_stroke(d, id);
            let xf = page::encode_xf(Matrix([1.0, 0.0, 0.0, 1.0, 5.0, 5.0]));
            map_set(d, page::INK_XF, &id_key(id.0), Some(&xf)).unwrap();
        });
        let fork = check_update(&base, &update, MAX).unwrap();
        assert!(page::has_stroke(&fork, id));
        assert!(!page::has_stroke(&base, id));
    }

    #[test]
    fn malformed_updates_are_rejected() {
        let base = new_page(course()).unwrap();
        let id = StrokeId(Id::v7(1_797_400_000_001, [2; 10]));
        let k = id_key(id.0);
        let entry = |map: &'static str| move |e: Invalid| matches!(e, Invalid::Entry { map: m, .. } if m == map);
        type Expected = Box<dyn Fn(Invalid) -> bool>;
        let cases: Vec<(&str, Vec<u8>, Expected)> = vec![
            (
                "a stroke that does not decode",
                update_from(&base, |d| {
                    add_stroke(d, id);
                    map_set(d, page::INK, &k, Some(&LoroValue::from(vec![1u8, 2, 3]))).unwrap();
                }),
                Box::new(entry(page::INK)),
            ),
            (
                "a stroke without an author",
                update_from(&base, |d| {
                    map_set(d, page::INK, &k, Some(&LoroValue::from(stroke_bytes()))).unwrap();
                }),
                Box::new(entry(page::INK)),
            ),
            (
                "a stroke under a key that is no id",
                update_from(&base, |d| {
                    map_set(
                        d,
                        page::INK,
                        "first",
                        Some(&LoroValue::from(stroke_bytes())),
                    )
                    .unwrap();
                }),
                Box::new(entry(page::INK)),
            ),
            (
                "a stroke that is text",
                update_from(&base, |d| {
                    add_stroke(d, id);
                    map_set(d, page::INK, &k, Some(&LoroValue::from("stroke"))).unwrap();
                }),
                Box::new(entry(page::INK)),
            ),
            (
                "a transform that is not invertible",
                update_from(&base, |d| {
                    let mut zero = vec![0u8; 25];
                    zero[0] = 1;
                    map_set(d, page::INK_XF, &k, Some(&LoroValue::from(zero))).unwrap();
                }),
                Box::new(entry(page::INK_XF)),
            ),
            (
                "a style with unknown flags",
                update_from(&base, |d| {
                    let v = LoroValue::from(vec![1u8, 0x80, 0, 0, 0, 0, 0, 0, 0]);
                    map_set(d, page::INK_STYLE, &k, Some(&v)).unwrap();
                }),
                Box::new(entry(page::INK_STYLE)),
            ),
            (
                "an author that is no user id",
                update_from(&base, |d| {
                    map_set(d, page::INK_AUTHOR, &k, Some(&LoroValue::from(7i64))).unwrap();
                }),
                Box::new(entry(page::INK_AUTHOR)),
            ),
            (
                "a nested container where a stroke belongs",
                update_from(&base, |d| {
                    d.get_map(page::INK)
                        .insert_container(&k, loro::LoroMap::new())
                        .unwrap();
                }),
                Box::new(entry(page::INK)),
            ),
            (
                "a page that moves to another course",
                update_from(&base, |d| {
                    let other = LoroValue::from(DocId(Id::from_u128(77)).to_string());
                    map_set(d, key::META, key::NOTEBOOK, Some(&other)).unwrap();
                }),
                Box::new(|e| e == Invalid::NotebookChanged),
            ),
            (
                "a page that turns into a library",
                update_from(&base, |d| {
                    map_set(d, key::META, key::KIND, Some(&LoroValue::from("library"))).unwrap();
                }),
                Box::new(|e| matches!(e, Invalid::Kind { .. })),
            ),
            (
                "a kind nobody knows",
                update_from(&base, |d| {
                    map_set(d, key::META, key::KIND, Some(&LoroValue::from("folder"))).unwrap();
                }),
                Box::new(|e| matches!(e, Invalid::Meta(_))),
            ),
            (
                "private marks in a page",
                update_from(&base, |d| {
                    map_set(d, "marks", "m", Some(&LoroValue::from(true))).unwrap();
                }),
                Box::new(|e| e == Invalid::PrivateData("marks")),
            ),
            (
                "bytes that are no update",
                b"not a loro update".to_vec(),
                Box::new(|e| matches!(e, Invalid::Import(_))),
            ),
        ];
        for (name, update, expected) in cases {
            let err = check_update(&base, &update, MAX).expect_err(name);
            assert!(expected(err.clone()), "{name}: {err}");
        }
        assert!(matches!(
            check_update(&base, &[0u8; 64], 16),
            Err(Invalid::TooLarge { len: 64, max: 16 })
        ));
        assert_eq!(page::stroke_count(&base), 0, "the base never changes");
    }

    #[test]
    fn readings_and_corrections_are_checked_in_updates() {
        let base = crate::new_page(course()).unwrap();
        let reject = |map: &'static str, key: &str, value: LoroValue| {
            let key = key.to_owned();
            let update = update_from(&base, move |d| {
                d.get_map(map).insert(&key, value).unwrap();
            });
            match check_update(&base, &update, usize::MAX) {
                Err(Invalid::Entry { map: m, .. }) => assert_eq!(m, map),
                other => panic!("{map}: {other:?}"),
            }
        };
        reject(page::READINGS, "not-a-key", LoroValue::from(1));
        reject(
            page::READINGS,
            &format!("{}/m", "00".repeat(16)),
            LoroValue::from("text"),
        );
        reject(page::CORRECTIONS, "reading", LoroValue::from(1));
        // A nested container would hide entries behind one key.
        let update = update_from(&base, |d| {
            d.get_map(page::READINGS)
                .insert_container(&format!("{}/m", "00".repeat(16)), loro::LoroMap::new())
                .unwrap();
        });
        assert!(matches!(
            check_update(&base, &update, usize::MAX),
            Err(Invalid::Entry {
                reason: "a container, not a plain value",
                ..
            })
        ));
    }

    #[test]
    fn an_update_that_skips_changes_is_pending() {
        let base = new_page(course()).unwrap();
        let other = base.fork();
        add_stroke(&other, StrokeId(Id::v7(1, [1; 10])));
        other.commit();
        let middle = other.oplog_vv();
        add_stroke(&other, StrokeId(Id::v7(2, [2; 10])));
        other.commit();
        let tail = other.export(ExportMode::updates(&middle)).unwrap();
        assert_eq!(
            check_update(&base, &tail, MAX).err(),
            Some(Invalid::Pending)
        );
    }

    #[test]
    fn schema_never_goes_back_and_newer_documents_pass_unchecked() {
        let base = new_doc(DocKind::Notebook).unwrap();
        map_set(&base, key::META, key::SCHEMA, Some(&LoroValue::from(3i64))).unwrap();
        base.commit();
        // Newer than this build: nothing but the header is checked.
        let odd = update_from(&base, |d| {
            map_set(d, notebook::SECTIONS, "x", Some(&LoroValue::from(1i64))).unwrap();
        });
        assert!(check_update(&base, &odd, MAX).is_ok());
        let back = update_from(&base, |d| {
            map_set(d, key::META, key::SCHEMA, Some(&LoroValue::from(1i64))).unwrap();
        });
        assert_eq!(
            check_update(&base, &back, MAX).err(),
            Some(Invalid::SchemaWentBack { from: 3, to: 1 })
        );
    }

    #[test]
    fn notebooks_and_libraries_check_their_entries() {
        let nb = notebook::new_notebook("Analysis", Paper::default(), 1, None).unwrap();
        assert!(check_doc(&nb, Some(DocKind::Notebook)).is_ok());
        assert!(matches!(
            check_doc(&nb, Some(DocKind::Page)),
            Err(Invalid::Kind { .. })
        ));
        let bad_title = update_from(&nb, |d| {
            map_set(d, key::META, notebook::TITLE, Some(&LoroValue::from("  "))).unwrap();
        });
        assert!(check_update(&nb, &bad_title, MAX).is_err());
        let bad_section = update_from(&nb, |d| {
            let v = to_value(&serde_json::json!({"kind": "lecture", "number": 0, "created": 1}))
                .unwrap();
            map_set(d, notebook::SECTIONS, &id_key(Id::from_u128(3)), Some(&v)).unwrap();
        });
        assert!(check_update(&nb, &bad_section, MAX).is_err());
        let newer_field = update_from(&nb, |d| {
            let v = to_value(&serde_json::json!(
                {"kind": "lecture", "number": 2, "created": 1, "title": "Automaten"}
            ))
            .unwrap();
            map_set(d, notebook::SECTIONS, &id_key(Id::from_u128(3)), Some(&v)).unwrap();
        });
        assert!(
            check_update(&nb, &newer_field, MAX).is_ok(),
            "additive fields pass"
        );

        let lib = library::new_library(UserId(Id::from_u128(1)), 1).unwrap();
        let bad_course = update_from(&lib, |d| {
            map_set(d, library::COURSES, "course", Some(&LoroValue::from(1i64))).unwrap();
        });
        assert!(check_update(&lib, &bad_course, MAX).is_err());
    }

    proptest! {
        #[test]
        fn random_bytes_never_panic_and_never_pass(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let base = new_page(course()).unwrap();
            prop_assert!(check_update(&base, &bytes, MAX).is_err());
        }
    }
}
