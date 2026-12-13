//! # paigares-doc
//!
//! The four kinds of Loro document and everything that guards their shape (plan "Datenmodell und
//! Speicher", architecture §4.2 and §4.9):
//!
//! ```text
//! LIBRARY   one per person: courses, inbox (photos without a lecture)
//! NOTEBOOK  one per course, shared: meta (title, language, subject profile, code language, paper,
//!           learned slots), sections, page_index, tray, cards
//! PAGE      belongs to one course for life: meta (paper, background), ink, ink_author, ink_xf,
//!           ink_style, items, readings, corrections
//! PRIVATE   one per person, never shared: prefs, identity, groups, marks, cards_state, reviews
//! all       meta {kind, schema}, peers (peer -> {user, device})
//! ```
//!
//! Later milestones add typed accessors, the validators the server runs on a fork of every batch
//! (sizes, schema, decodable strokes, peer binding, `ink_author`, no marks in pages), and
//! migrations. Schema rules: additive fields do not change the version; a breaking change bumps
//! it and ships a pure, idempotent migration; a document with a newer schema than this build knows
//! opens read-only. Loro is pinned to `=1.20.0`, and every upgrade passes the doc-zoo test first.
//!
//! Loro peers are random 64-bit values per replica and process start and are never stored, which
//! is what [`LoroDoc::new`] does.

use loro::{LoroDoc, LoroValue, ValueOrContainer};
use paigares_model::DocId;

pub use loro;

/// Root container and key names.
pub mod key {
    /// `meta` map, in every document.
    pub const META: &str = "meta";
    /// `peers` map (peer -> {user, device}), in every document.
    pub const PEERS: &str = "peers";
    /// `meta.kind`: the document kind.
    pub const KIND: &str = "kind";
    /// `meta.schema`: the schema version.
    pub const SCHEMA: &str = "schema";
    /// `meta.notebook` of a page: the course it belongs to, never changed.
    pub const NOTEBOOK: &str = "notebook";
}

/// Schema version this build writes for library documents.
pub const SCHEMA_LIBRARY: u32 = 1;
/// Schema version this build writes for notebook (course) documents.
pub const SCHEMA_NOTEBOOK: u32 = 1;
/// Schema version this build writes for page documents.
pub const SCHEMA_PAGE: u32 = 1;
/// Schema version this build writes for private documents.
pub const SCHEMA_PRIVATE: u32 = 1;

/// The kind of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocKind {
    /// A person's library: their courses and the inbox.
    Library,
    /// A course, shared with its members.
    Notebook,
    /// A page of a course.
    Page,
    /// A person's private data: preferences, identity, marks, card reviews.
    Private,
}

impl DocKind {
    /// Every kind.
    pub const ALL: [DocKind; 4] = [
        DocKind::Library,
        DocKind::Notebook,
        DocKind::Page,
        DocKind::Private,
    ];

    /// The value of `meta.kind`.
    pub const fn as_str(self) -> &'static str {
        match self {
            DocKind::Library => "library",
            DocKind::Notebook => "notebook",
            DocKind::Page => "page",
            DocKind::Private => "private",
        }
    }

    /// The kind for a `meta.kind` value.
    pub fn parse(s: &str) -> Option<DocKind> {
        DocKind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// The schema version this build writes, and the newest it can edit.
    pub const fn schema(self) -> u32 {
        match self {
            DocKind::Library => SCHEMA_LIBRARY,
            DocKind::Notebook => SCHEMA_NOTEBOOK,
            DocKind::Page => SCHEMA_PAGE,
            DocKind::Private => SCHEMA_PRIVATE,
        }
    }

    /// The root containers of this kind besides `meta` and `peers`.
    pub const fn containers(self) -> &'static [&'static str] {
        match self {
            DocKind::Library => &["courses", "inbox"],
            DocKind::Notebook => &["sections", "page_index", "tray", "cards"],
            DocKind::Page => &[
                "ink",
                "ink_author",
                "ink_xf",
                "ink_style",
                "items",
                "readings",
                "corrections",
            ],
            DocKind::Private => &[
                "prefs",
                "identity",
                "groups",
                "marks",
                "cards_state",
                "reviews",
            ],
        }
    }
}

/// What every document says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// The kind.
    pub kind: DocKind,
    /// The schema version.
    pub schema: u32,
}

/// Whether this build may edit a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// The schema is known.
    ReadWrite,
    /// The document comes from a newer version: show it, but do not change it ("Paigares
    /// aktualisieren").
    ReadOnly,
}

impl Header {
    /// Read-only if the document's schema is newer than this build knows.
    pub const fn access(self) -> Access {
        if self.schema > self.kind.schema() {
            Access::ReadOnly
        } else {
            Access::ReadWrite
        }
    }
}

/// A document is missing or breaks its schema.
#[derive(Debug, thiserror::Error)]
pub enum DocError {
    /// Loro failed.
    #[error("loro: {0}")]
    Loro(#[from] loro::LoroError),
    /// `meta.kind` or `meta.schema` is missing or has the wrong type.
    #[error("the document has no valid meta.{0}")]
    Meta(&'static str),
    /// `meta.kind` names no known kind.
    #[error("unknown document kind {0:?}")]
    UnknownKind(String),
}

/// A new, empty document of `kind` with `meta.kind` and `meta.schema` set and committed.
/// Pages get their course with [`new_page`].
pub fn new_doc(kind: DocKind) -> Result<LoroDoc, DocError> {
    let doc = LoroDoc::new();
    let meta = doc.get_map(key::META);
    meta.insert(key::KIND, kind.as_str())?;
    meta.insert(key::SCHEMA, i64::from(kind.schema()))?;
    doc.commit();
    Ok(doc)
}

/// A new page of the course `notebook`. A page belongs to that course for its whole life, which
/// keeps access control unambiguous.
pub fn new_page(notebook: DocId) -> Result<LoroDoc, DocError> {
    let doc = new_doc(DocKind::Page)?;
    doc.get_map(key::META)
        .insert(key::NOTEBOOK, notebook.to_string())?;
    doc.commit();
    Ok(doc)
}

/// Reads `meta.kind` and `meta.schema`.
pub fn header(doc: &LoroDoc) -> Result<Header, DocError> {
    let meta = doc.get_map(key::META);
    let kind = match meta.get(key::KIND) {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => {
            let s: &str = s.as_ref();
            DocKind::parse(s).ok_or_else(|| DocError::UnknownKind(s.to_owned()))?
        }
        _ => return Err(DocError::Meta(key::KIND)),
    };
    let schema = match meta.get(key::SCHEMA) {
        Some(ValueOrContainer::Value(LoroValue::I64(v))) => {
            u32::try_from(v).map_err(|_| DocError::Meta(key::SCHEMA))?
        }
        _ => return Err(DocError::Meta(key::SCHEMA)),
    };
    Ok(Header { kind, schema })
}

#[cfg(test)]
mod tests {
    use super::*;
    use loro::ExportMode;
    use paigares_model::Id;

    #[test]
    fn kinds_and_containers() {
        for kind in DocKind::ALL {
            assert_eq!(DocKind::parse(kind.as_str()), Some(kind));
            assert!(!kind.containers().contains(&key::META));
            assert_eq!(kind.schema(), 1);
        }
        assert_eq!(DocKind::parse("folder"), None);
        assert!(DocKind::Page.containers().contains(&"ink_author"));
        assert!(
            !DocKind::Page.containers().contains(&"marks"),
            "marks are private"
        );
    }

    #[test]
    fn a_page_survives_a_snapshot() {
        let course = DocId(Id::v7(1_797_400_000_000, [7; 10]));
        let page = new_page(course).unwrap();
        let bytes = page.export(ExportMode::Snapshot).unwrap();
        let copy = LoroDoc::from_snapshot(&bytes).unwrap();
        assert_eq!(
            header(&copy).unwrap(),
            Header {
                kind: DocKind::Page,
                schema: SCHEMA_PAGE
            }
        );
        let notebook = copy.get_map(key::META).get(key::NOTEBOOK);
        assert!(matches!(
            notebook,
            Some(ValueOrContainer::Value(LoroValue::String(s))) if s.as_ref() as &str == course.to_string()
        ));
    }

    #[test]
    fn every_replica_gets_its_own_peer() {
        let a = new_doc(DocKind::Library).unwrap();
        let b = new_doc(DocKind::Library).unwrap();
        assert_ne!(a.peer_id(), b.peer_id());
    }

    #[test]
    fn newer_schemas_open_read_only() {
        let doc = new_doc(DocKind::Notebook).unwrap();
        doc.get_map(key::META)
            .insert(key::SCHEMA, i64::from(SCHEMA_NOTEBOOK) + 1)
            .unwrap();
        doc.commit();
        assert_eq!(header(&doc).unwrap().access(), Access::ReadOnly);
        let current = new_doc(DocKind::Notebook).unwrap();
        assert_eq!(header(&current).unwrap().access(), Access::ReadWrite);
    }

    #[test]
    fn missing_or_wrong_meta_is_an_error() {
        let empty = LoroDoc::new();
        assert!(matches!(header(&empty), Err(DocError::Meta("kind"))));
        let doc = LoroDoc::new();
        doc.get_map(key::META).insert(key::KIND, "folder").unwrap();
        assert!(matches!(header(&doc), Err(DocError::UnknownKind(k)) if k == "folder"));
    }
}
