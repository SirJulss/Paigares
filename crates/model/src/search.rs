//! Search (plan "Suche"): the query, its hits, the hook that hands over the text of PDF pages,
//! and a rebuild of the index from the documents.
//!
//! In Test 2 search finds course titles, lectures by kind and number ("Vorlesung 3", "VL 3",
//! "Lecture 3") and the text of PDF pages line by line; readings come with Test 3 (plan, "PDF und
//! Suche in Test 2"). Matching follows 0.3: umlauts typed as they are, without dots or spelled
//! out, ß as ss, the start of a word, a word inside a compound, and a typo or two in longer
//! words. Every word of a query must be in the same title or PDF line.

use serde::{Deserialize, Serialize};

use crate::Hash;
use crate::id::{DocId, SessionId};
use crate::ops::SectionRef;

/// Hits per page of an answer: lists paginate above 50 rows.
pub const SEARCH_PAGE: u32 = 50;
/// Longest query in characters; the core searches with the start of a longer one.
pub const QUERY_MAX: usize = 200;
/// Letters or digits the longest word of a query needs: a query without such a word ("a",
/// "a.", "a b") finds nothing, as the UI does not search one character (docs/screens/search.md).
pub const QUERY_MIN: usize = 2;
/// Most pages of one PDF whose text `search.set_pdf_text` takes.
pub const PDF_PAGES_MAX: usize = 5_000;
/// Most bytes of text for one PDF.
pub const PDF_TEXT_MAX: usize = 8 * 1024 * 1024;

/// Searches titles, lectures and PDF text, best hits first: by how well they match, then by
/// course (as the library lists them), lecture and page. Courses, lectures and pages in the
/// trash are left out. A page is one hit, with its best line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchFind {
    /// What the person typed; only the first [`QUERY_MAX`] characters and twelve words count.
    /// A query without a word of [`QUERY_MIN`] letters or digits finds nothing.
    /// Words are matched in any order; every word must match.
    pub text: String,
    /// Only this course.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course: Option<DocId>,
    /// The `next` of the previous answer, for the following page; absent for the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<u32>,
}

/// One page of hits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchResults {
    /// At most [`SEARCH_PAGE`] hits.
    pub hits: Vec<SearchHit>,
    /// All hits of the query, on every page.
    pub total: u32,
    /// The cursor of the next page, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<u32>,
    /// Documents the index has not caught up with yet (a database from before the index, PDF
    /// text that just arrived); their hits come once it has. 0 when the index is complete.
    pub pending: u32,
}

/// What a hit found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum HitKind {
    /// A course's title.
    Course,
    /// A lecture or other section, by its kind and number ("Vorlesung 3").
    Section,
    /// A line of the PDF page behind a page.
    Pdf,
}

/// A part of a snippet that matched, `[start, end)` in UTF-16 code units (JavaScript string
/// offsets).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TextRange {
    /// First code unit.
    pub start: u32,
    /// One past the last.
    pub end: u32,
}

/// A hit, with where to open it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchHit {
    /// What it found.
    pub kind: HitKind,
    /// The course.
    pub course: DocId,
    /// The course's name.
    pub course_title: String,
    /// The lecture: the one found, or the page's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<SectionRef>,
    /// The page: the one found, or the first page of the lecture found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<DocId>,
    /// The page's position among its lecture's pages, from 1 ("Seite 4").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number: Option<u32>,
    /// About 120 characters around the first match, "…" where cut.
    pub snippet: String,
    /// The words of the snippet that matched.
    pub matches: Vec<TextRange>,
    /// Where the PDF line is on its page, as [`PdfLine::rect`] gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[i32; 4]>,
}

/// A line of text on a PDF page, as pdf.js gives it (0.3's `bgIndex`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfLine {
    /// The text.
    pub text: String,
    /// Where it is: x0, y0, x1, y1 in points of the PDF page as shown (rotation applied), from
    /// its top left, rounded.
    pub rect: [i32; 4],
}

/// Hands over the text of a PDF's pages line by line, page 1 first, from whoever extracted it.
/// Every page that shows the PDF is searchable by it once the index caught up (at the next quiet
/// moments; `pending` of [`SearchResults`] counts it meanwhile), also pages added later. New
/// text for the same PDF replaces the old. The text goes when the last page that showed the PDF
/// goes; text no page has shown yet stays while the PDF's blob is stored.
/// Not part of the undo journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchSetPdfText {
    /// The session.
    pub session: SessionId,
    /// The PDF's BLAKE3 hash, as in a page's background.
    pub pdf: Hash,
    /// The lines of each page, at most [`PDF_PAGES_MAX`] pages and [`PDF_TEXT_MAX`] bytes.
    pub pages: Vec<Vec<PdfLine>>,
}

/// Indexes every document again, in the background like a database from before the index.
/// For repairs; not part of the undo journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchRebuild {
    /// The session.
    pub session: SessionId,
}

/// What the rebuild queued.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SearchRebuilt {
    /// Documents that wait to be indexed: every course and page.
    pub documents: u32,
}
