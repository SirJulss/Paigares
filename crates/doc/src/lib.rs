//! # paigares-doc
//!
//! The four kinds of Loro document and everything that guards their shape (plan "Datenmodell und
//! Speicher"; `docs/core/data-model.md` lists every field this build writes):
//!
//! ```text
//! LIBRARY   one per person: courses, trash                          [`library`]
//! NOTEBOOK  one per course, shared: meta (title, paper), sections,
//!           page_index, trash                                       [`notebook`]
//! PAGE      belongs to one course for life: meta (notebook), ink,
//!           ink_author, ink_xf, ink_style, readings, corrections    [`page`]
//! PRIVATE   one per person, never shared: prefs, positions          [`private`]
//! all       meta {kind, schema, created}, peers (peer -> {user, device})
//! ```
//!
//! - **Fields are plain values in root maps** ([`value`]): last-writer-wins by Lamport clock, and
//!   two replicas that create the same key offline converge on one value.
//! - **Validators** ([`validate`]): [`validate::check_doc`] for a whole document and
//!   [`validate::check_update`] for an update on a fork (sizes, schema, decodable strokes,
//!   authors, no private data in shared documents).
//! - **Schema rules:** additive fields do not change the version; a breaking change bumps it and
//!   ships a pure, idempotent migration; a document with a newer schema than this build knows
//!   opens read-only. Loro is pinned to `=1.20.0`, and every upgrade passes the doc-zoo test
//!   first.
//!
//! Loro peers are random 64-bit values per replica and process start and are never stored, which
//! is what [`LoroDoc::new`] does.

pub mod library;
pub mod notebook;
pub mod page;
pub mod private;
pub mod validate;
pub mod value;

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
    /// `meta.created`: when the document was created, in ms since the Unix epoch.
    pub const CREATED: &str = "created";
    /// `peers[peer].user`: the person behind a peer.
    pub const USER: &str = "user";
    /// `peers[peer].device`: the device behind a peer.
    pub const DEVICE: &str = "device";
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
            DocKind::Library => &["courses", "trash", "inbox", "imported"],
            DocKind::Notebook => &[
                "sections",
                "page_index",
                "trash",
                "backgrounds",
                "tray",
                "cards",
            ],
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
                "positions",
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
    /// A value could not be turned into a Loro value.
    #[error("encode: {0}")]
    Encode(String),
}

/// A new, empty document of `kind` with `meta.kind` and `meta.schema` set and committed.
/// Pages get their course with [`new_page`].
pub fn new_doc(kind: DocKind) -> Result<LoroDoc, DocError> {
    new_doc_as(kind, None)
}

/// Like [`new_doc`], written by the given Loro peer: a session that creates a document writes
/// all of it, the header included, under its own peer, so every operation of the document
/// belongs to a peer the `peers` map names.
pub fn new_doc_as(kind: DocKind, peer: Option<u64>) -> Result<LoroDoc, DocError> {
    let doc = LoroDoc::new();
    if let Some(peer) = peer {
        doc.set_peer_id(peer)?;
    }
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

/// A new page of the course `notebook`, created at `created` (ms since the Unix epoch) and
/// written by `peer` (see [`new_doc_as`]).
pub fn new_page_at(notebook: DocId, created: u64, peer: Option<u64>) -> Result<LoroDoc, DocError> {
    let doc = new_doc_as(DocKind::Page, peer)?;
    let meta = doc.get_map(key::META);
    meta.insert(key::NOTEBOOK, notebook.to_string())?;
    meta.insert(key::CREATED, created as i64)?;
    doc.commit();
    Ok(doc)
}

/// Records who is behind this replica's peer, once: `peers[peer] = {user, device}`. Returns
/// whether it wrote; the caller commits. "Who wrote this" is then the last editor of a key,
/// looked up here.
pub fn ensure_peer(
    doc: &LoroDoc,
    user: paigares_model::UserId,
    device: paigares_model::Id,
) -> Result<bool, DocError> {
    let peers = doc.get_map(key::PEERS);
    let me = doc.peer_id().to_string();
    if peers.get(&me).is_some() {
        return Ok(false);
    }
    let entry: std::collections::HashMap<String, LoroValue> = [
        (key::USER.to_owned(), LoroValue::from(user.to_string())),
        (key::DEVICE.to_owned(), LoroValue::from(device.to_string())),
    ]
    .into();
    peers.insert(&me, LoroValue::from(entry))?;
    Ok(true)
}

/// `meta.created` of a document, 0 when it is missing.
pub fn created(doc: &LoroDoc) -> u64 {
    match doc.get_map(key::META).get(key::CREATED) {
        Some(ValueOrContainer::Value(LoroValue::I64(v))) => u64::try_from(v).unwrap_or(0),
        _ => 0,
    }
}

/// The course a page belongs to.
pub fn page_notebook(doc: &LoroDoc) -> Option<DocId> {
    match doc.get_map(key::META).get(key::NOTEBOOK) {
        Some(ValueOrContainer::Value(LoroValue::String(s))) => {
            value::parse_id_key(s.as_ref()).map(DocId)
        }
        _ => None,
    }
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
    fn root_maps_name_what_a_document_has() {
        let doc = library::new_library(paigares_model::UserId(Id::from_u128(1)), 1_797_400_000_000)
            .unwrap();
        value::map_set(&doc, library::COURSES, "a", Some(&true.into())).unwrap();
        // A map of a newer version, which this build does not know.
        value::map_set(&doc, "later", "b", Some(&1.into())).unwrap();
        doc.commit();
        assert_eq!(value::root_maps(&doc), ["courses", "later", "meta"]);
        let copy = LoroDoc::new();
        copy.import(&doc.export(ExportMode::Snapshot).unwrap())
            .unwrap();
        assert_eq!(value::root_maps(&copy), ["courses", "later", "meta"]);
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
