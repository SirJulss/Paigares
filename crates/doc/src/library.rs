//! The library document: a person's courses.
//!
//! ```text
//! meta     kind, schema, created, owner
//! courses  DocId → {created}
//! trash    DocId → {at}
//! imported DocId → {at}   courses the 0.3 import made; kept when the course is gone
//! ```
//!
//! The trash flag of a course lives here and not in the course's own document: with shared
//! courses, one person moving a course to their trash must not take it from the others.

use loro::LoroDoc;
use paigares_model::{DocId, UserId};
use serde::{Deserialize, Serialize};

use crate::notebook::TrashEntry;
use crate::value::{from_value, id_key, map_entries, map_get, parse_id_key};
use crate::{DocError, DocKind, key, new_doc};

/// Root map: the courses.
pub const COURSES: &str = "courses";
/// Root map: courses in the trash.
pub const TRASH: &str = "trash";
/// Root map: the courses the 0.3 import (`import.legacy`) made. A notebook is imported once:
/// the entry is written in the same change as the course and stays after the course is
/// deleted for good, so a later import does not bring it back.
pub const IMPORTED: &str = "imported";
/// `meta.owner`: the person the library belongs to.
pub const OWNER: &str = "owner";

/// A course in the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseEntry {
    /// Created, in ms since the Unix epoch.
    pub created: u64,
}

/// A course the 0.3 import made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedEntry {
    /// When, in ms since the Unix epoch.
    pub at: u64,
}

/// Whether the 0.3 import made the course `id`, and when.
pub fn imported(doc: &LoroDoc, id: DocId) -> Option<ImportedEntry> {
    map_get(doc, IMPORTED, &id_key(id.0)).and_then(|v| from_value(&v))
}

/// A new, empty library of `owner`.
pub fn new_library(owner: UserId, created: u64) -> Result<LoroDoc, DocError> {
    let doc = new_doc(DocKind::Library)?;
    let meta = doc.get_map(key::META);
    meta.insert(key::CREATED, created as i64)?;
    meta.insert(OWNER, owner.to_string())?;
    doc.commit();
    Ok(doc)
}

/// One course.
pub fn course(doc: &LoroDoc, id: DocId) -> Option<CourseEntry> {
    map_get(doc, COURSES, &id_key(id.0)).and_then(|v| from_value(&v))
}

/// Every course, sorted by id (UUIDv7: oldest first).
pub fn courses(doc: &LoroDoc) -> Vec<(DocId, CourseEntry)> {
    let mut out: Vec<(DocId, CourseEntry)> = map_entries(doc, COURSES)
        .into_iter()
        .filter_map(|(k, v)| Some((DocId(parse_id_key(&k)?), from_value(&v)?)))
        .collect();
    out.sort_unstable_by_key(|(id, _)| *id);
    out
}

/// The trash entry of a course, if it is in the trash.
pub fn trashed(doc: &LoroDoc, id: DocId) -> Option<TrashEntry> {
    map_get(doc, TRASH, &id_key(id.0)).and_then(|v| from_value(&v))
}
