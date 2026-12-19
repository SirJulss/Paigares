//! PDF slides: a PDF becomes pages of a lecture, each with one PDF page as its background
//! (`meta.bg`), and the user writes on them (plan, "PDF-Folien mit Schreibplatz darunter").
//!
//! - `pdf.import` reads the PDF the user picked or dropped, checks it (size, page count, page
//!   sizes; ADR-0041), stores it as a blob and appends one page per PDF page to a lecture.
//! - `blob.read` gives the UI the bytes of a stored blob in ranges, for pdf.js (ADR-0017: no
//!   HTTP server in the apps).
//!
//! Text of PDF pages: the core's PDF parser (hayro-syntax) reads structure, not text; text needs the
//! fonts' encodings. As architecture §5.3 says, pdf.js extracts it in the UI and sends it per
//! page; the search builds the command that takes it, keyed by the page document that
//! `page.list` names with its background.

use serde::{Deserialize, Serialize};

use crate::hash::Hash;
use crate::id::{DocId, Id, SectionId, SessionId};
use crate::ops::UndoState;

/// Most bytes of an imported PDF: 256 MiB, as for the PDFs of the 0.3 import (plan, "0.3-Importer,
/// Lesen"). A larger file is refused with `payload_too_large` before it is parsed.
pub const PDF_BYTES_MAX: u64 = 256 * 1024 * 1024;

/// Most pages of an imported PDF (architecture §8, `pdf_pages_max`).
pub const PDF_PAGES_MAX: u32 = 2000;

/// Most bytes one `blob.read` answers: the payload limit of a call frame (4 MiB).
pub const BLOB_READ_MAX: u32 = 4 * 1024 * 1024;

/// Imports a PDF as slides: page after page at the end of a lecture, each with its PDF page as
/// the background over the full page width, in the PDF page's aspect ratio (rotation included).
///
/// - The core reads `path` itself (ADR-0017: "Rust reads picked files itself"): a regular file
///   the user picked with "Datei wählen" or dropped into the window, at most
///   [`PDF_BYTES_MAX`] bytes with at most [`PDF_PAGES_MAX`] pages. A file that is not a PDF,
///   is encrypted with a password, or has a page no page could show is refused; nothing is
///   stored then.
/// - The PDF is stored as a blob under its BLAKE3 hash before any page names it.
/// - When the lecture has only its first page and nothing is on it, the first slide goes onto
///   that page; every other slide gets a new page.
/// - Importing a PDF into a lecture that already shows it (any of its pages, in the trash or
///   not) changes nothing and answers with those pages: a retry or a second drop does not
///   double the slides. Into another lecture it imports again, with the same blob.
/// - Where a drop lands (owner's decision of 19 December 2026): in the editor append to its
///   lecture (`new_lecture: false`); in Kurs a new lecture (`new_lecture: true`); in the library
///   the caller first lets the person choose the course, then imports as in Kurs.
/// - A portrait page sits like a landscape one: the full page width, as tall as its aspect ratio
///   needs (A4 portrait about 1414 units); ink goes below it on endless paper as usual.
/// - Encrypted (`error.pdf_encrypted`), not a PDF or broken (`error.pdf_invalid`) and not
///   readable from disk (`error.pdf_unreadable`) are separate errors.
/// - One undo step (`edit.undo` takes the pages, and a new lecture, back).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfImport {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The lecture (or other section) the slides go into. With `new_lecture`, the id of the
    /// lecture to create (a fresh UUIDv7 from the UI, as for `section.create`).
    pub section: SectionId,
    /// Create `section` as the course's next lecture, in the same undo step; its first page
    /// takes the first slide. When the course already has `section` (a retry), the slides go
    /// there as without this flag.
    #[serde(default)]
    pub new_lecture: bool,
    /// The PDF file, as the file dialog or the drop event named it.
    pub path: String,
}

/// What `pdf.import` did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfImported {
    /// The PDF's blob.
    pub blob: Hash,
    /// Pages of the PDF.
    pub pdf_pages: u32,
    /// The lecture's pages that show the PDF, in the PDF's page order.
    pub pages: Vec<DocId>,
    /// Pages this call created; 0 when the lecture already showed the PDF.
    pub created: u32,
    /// The session's undo state after the command.
    pub undo: UndoState,
}

/// Reads bytes of a stored blob (a PDF for pdf.js, which loads ranges). The answer is the raw
/// bytes, at most `len` and at most [`BLOB_READ_MAX`]; fewer at the end of the blob, none past
/// it. A blob that is not stored is `not_found`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BlobRead {
    /// The blob.
    pub blob: Hash,
    /// The first byte.
    pub offset: u64,
    /// How many bytes.
    pub len: u32,
}

/// Key-derivation context of [`pdf_page_id`].
pub const PDF_PAGE_CONTEXT: &str = "paigares v1 pdf slide page";

/// The page of a new slide: BLAKE3(section ‖ blob ‖ PDF page) as a UUIDv8, so two devices that
/// import the same PDF into the same lecture offline write the same page.
pub fn pdf_page_id(section: SectionId, blob: &Hash, page: u32) -> DocId {
    DocId(Id::derive(
        PDF_PAGE_CONTEXT,
        &[section.0.as_bytes(), blob.as_bytes(), &page.to_le_bytes()],
    ))
}
