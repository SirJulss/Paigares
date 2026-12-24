//! The notebook document: one course.
//!
//! ```text
//! meta        kind, schema, created, title, paper {pattern, format}
//! sections    SectionId → {kind, number, created}
//! page_index  PageDocId → {section, order, created}
//! trash       SectionId | PageDocId → {at, n?}     n: the page's number when it was trashed
//! backgrounds PageDocId → {blob, page, rect}       a copy of the page's `meta.bg`, for lists
//! ```
//!
//! An entry of `sections` and `page_index` is written once and then only removed (undo of its
//! creation, or purge). What can change later has its own key: `meta.title`, `meta.paper` and
//! the `trash` entry, so a rename, a paper change and a trip to the trash never overwrite one
//! another. `backgrounds` repeats a page's PDF background, written in the same change as the
//! page's own `meta.bg`, so `page.list` shows slides without loading every page document.

use loro::LoroDoc;
use paigares_model::ops::Paper;
use paigares_model::{DocId, Id, SectionId, SectionKind};
use serde::{Deserialize, Serialize};

use crate::value::{from_value, id_key, map_entries, map_get, parse_id_key, to_value};
use crate::{DocError, DocKind, key, new_doc_as};

/// Root map: the sections of the course.
pub const SECTIONS: &str = "sections";
/// Root map: the pages of the course and where they belong.
pub const PAGE_INDEX: &str = "page_index";
/// Root map: sections and pages in the trash.
pub const TRASH: &str = "trash";
/// Root map: a copy of each slide page's `meta.bg`, for the page list.
pub const BACKGROUNDS: &str = "backgrounds";
/// `meta.title`: the course's name.
pub const TITLE: &str = "title";
/// `meta.paper`: the course's paper.
pub const PAPER: &str = "paper";

/// A section of a course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionEntry {
    /// Lecture, tutorial, sheet or exam.
    pub kind: SectionKind,
    /// Its number within the course and kind, from 1.
    pub number: u16,
    /// Created, in ms since the Unix epoch.
    pub created: u64,
}

/// A page of a course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageEntry {
    /// The section it belongs to.
    pub section: SectionId,
    /// Its place in the section; ties are broken by the page id.
    pub order: u32,
    /// Created, in ms since the Unix epoch.
    pub created: u64,
}

/// Something in the trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashEntry {
    /// Moved to the trash, in ms since the Unix epoch.
    pub at: u64,
    /// For a page: its number in the section when it was trashed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
}

/// A new course document with its title and paper, written by `peer` (see
/// [`crate::new_doc_as`]).
pub fn new_notebook(
    title: &str,
    paper: Paper,
    created: u64,
    peer: Option<u64>,
) -> Result<LoroDoc, DocError> {
    let doc = new_doc_as(DocKind::Notebook, peer)?;
    let meta = doc.get_map(key::META);
    meta.insert(key::CREATED, created as i64)?;
    meta.insert(TITLE, title)?;
    meta.insert(PAPER, to_value(&paper)?)?;
    doc.commit();
    Ok(doc)
}

/// The course's name; empty when none is stored.
pub fn title(doc: &LoroDoc) -> String {
    map_get(doc, key::META, TITLE)
        .and_then(|v| from_value(&v))
        .unwrap_or_default()
}

/// The course's paper; the default (Kariert 5 mm, A4) when none is stored.
pub fn paper(doc: &LoroDoc) -> Paper {
    map_get(doc, key::META, PAPER)
        .and_then(|v| from_value(&v))
        .unwrap_or_default()
}

/// One section.
pub fn section(doc: &LoroDoc, id: SectionId) -> Option<SectionEntry> {
    map_get(doc, SECTIONS, &id_key(id.0)).and_then(|v| from_value(&v))
}

/// Every section, sorted by kind, number and id.
pub fn sections(doc: &LoroDoc) -> Vec<(SectionId, SectionEntry)> {
    let mut out: Vec<(SectionId, SectionEntry)> = map_entries(doc, SECTIONS)
        .into_iter()
        .filter_map(|(k, v)| Some((SectionId(parse_id_key(&k)?), from_value(&v)?)))
        .collect();
    out.sort_unstable_by_key(|(id, e)| (e.kind, e.number, *id));
    out
}

/// One page.
pub fn page(doc: &LoroDoc, id: DocId) -> Option<PageEntry> {
    map_get(doc, PAGE_INDEX, &id_key(id.0)).and_then(|v| from_value(&v))
}

/// Every page of the course, sorted by section, order and id.
pub fn pages(doc: &LoroDoc) -> Vec<(DocId, PageEntry)> {
    let mut out: Vec<(DocId, PageEntry)> = map_entries(doc, PAGE_INDEX)
        .into_iter()
        .filter_map(|(k, v)| Some((DocId(parse_id_key(&k)?), from_value(&v)?)))
        .collect();
    out.sort_unstable_by_key(|(id, e)| (e.section, e.order, *id));
    out
}

/// The pages of one section in order, those in the trash included.
pub fn pages_of(doc: &LoroDoc, section: SectionId) -> Vec<(DocId, PageEntry)> {
    let mut out = pages(doc);
    out.retain(|(_, e)| e.section == section);
    out
}

/// The listed background of a page (the copy in `backgrounds`), if it has a valid one.
pub fn background(doc: &LoroDoc, page: DocId) -> Option<paigares_model::ops::PageBackground> {
    map_get(doc, BACKGROUNDS, &id_key(page.0))
        .and_then(|v| from_value::<paigares_model::ops::PageBackground>(&v))
        .filter(crate::page::background_valid)
}

/// Every blob the course's pages show as their background, each once: the files a replica of
/// this course needs. Pages in the trash count, because their entry stays until they are
/// deleted for good.
pub fn background_blobs(doc: &LoroDoc) -> Vec<paigares_model::Hash> {
    let mut out: Vec<paigares_model::Hash> = map_entries(doc, BACKGROUNDS)
        .into_iter()
        .filter_map(|(_, v)| from_value::<paigares_model::ops::PageBackground>(&v))
        .filter(crate::page::background_valid)
        .map(|bg| bg.blob)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The trash entry of a section or page, if it is in the trash.
pub fn trashed(doc: &LoroDoc, id: Id) -> Option<TrashEntry> {
    map_get(doc, TRASH, &id_key(id)).and_then(|v| from_value(&v))
}

/// Every trash entry of the course.
pub fn trash(doc: &LoroDoc) -> Vec<(Id, TrashEntry)> {
    map_entries(doc, TRASH)
        .into_iter()
        .filter_map(|(k, v)| Some((parse_id_key(&k)?, from_value(&v)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::map_set;
    use paigares_model::{PaperFormat, PaperPattern};

    #[test]
    fn a_course_keeps_its_fields() {
        let paper = Paper {
            pattern: PaperPattern::Lined,
            format: PaperFormat::Endless,
        };
        let doc = new_notebook(
            "Theoretische Informatik",
            paper,
            1_797_400_000_000,
            Some(77),
        )
        .unwrap();
        assert_eq!(doc.peer_id(), 77);
        assert_eq!(crate::value::last_editor(&doc, key::META, TITLE), Some(77));
        assert_eq!(title(&doc), "Theoretische Informatik");
        assert_eq!(super::paper(&doc), paper);

        let s = SectionId(Id::from_u128(7));
        let entry = SectionEntry {
            kind: SectionKind::Lecture,
            number: 3,
            created: 5,
        };
        map_set(
            &doc,
            SECTIONS,
            &id_key(s.0),
            Some(&to_value(&entry).unwrap()),
        )
        .unwrap();
        let p = DocId(Id::from_u128(9));
        let page_entry = PageEntry {
            section: s,
            order: 1,
            created: 6,
        };
        map_set(
            &doc,
            PAGE_INDEX,
            &id_key(p.0),
            Some(&to_value(&page_entry).unwrap()),
        )
        .unwrap();
        map_set(
            &doc,
            TRASH,
            &id_key(p.0),
            Some(&to_value(&TrashEntry { at: 9, n: Some(1) }).unwrap()),
        )
        .unwrap();
        doc.commit();
        assert_eq!(sections(&doc), vec![(s, entry)]);
        assert_eq!(pages_of(&doc, s), vec![(p, page_entry)]);
        assert_eq!(trashed(&doc, p.0), Some(TrashEntry { at: 9, n: Some(1) }));
        assert_eq!(trashed(&doc, s.0), None);
    }
}
