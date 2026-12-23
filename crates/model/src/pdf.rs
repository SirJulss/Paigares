//! PDF slides: a PDF becomes pages of a lecture, each with one PDF page as its background
//! (`meta.bg`), and the user writes on them (plan, "PDF-Folien mit Schreibplatz darunter").
//!
//! The core never parses a PDF (ADR-0041). pdf.js in the UI has to load the file anyway to
//! show it; it reports the page count and sizes, and the core only checks them against fixed
//! limits. So no PDF, whatever it holds, can run a decoder inside the core.
//!
//! - A file comes in only through the app's native side: a drop on the window, or the file
//!   dialog `pdf.choose` opens from Rust (ADR-0049). The core grants it a single-use
//!   [`FileToken`] and tells the UI ([`crate::ops::Event::FileDropped`], or the answer of
//!   `pdf.choose`); the UI never names a path (ADR-0017: "Rust reads picked files itself").
//! - `pdf.file` and `pdf.read` let pdf.js load the granted file in ranges.
//! - `pdf.store` copies the file into the blob store off the core's queue; `pdf.import` then
//!   writes the pages in one short step (and copies the file itself when it was not stored).
//! - `pdf.remove` takes the slides of a PDF out of a lecture again without taking the
//!   person's own pages or ink with them.
//! - `blob.read` gives the UI a stored PDF in ranges.
//!
//! Text of PDF pages: pdf.js extracts it in the UI (architecture §5.3); the search defines the
//! command that takes it, keyed by the page documents `page.list` names with their background.

use serde::{Deserialize, Serialize};

use crate::hash::Hash;
use crate::id::{DocId, Id, SectionId, SessionId};
use crate::ops::{PageBackground, PageRect, UndoState};

/// Most bytes of an imported PDF: 256 MiB, as for the PDFs of the 0.3 import (plan, "0.3-Importer,
/// Lesen").
pub const PDF_BYTES_MAX: u64 = 256 * 1024 * 1024;

/// Most pages of an imported PDF (architecture §8, `pdf_pages_max`).
pub const PDF_PAGES_MAX: u32 = 2000;

/// Most bytes one `blob.read` or `pdf.read` answers: the payload limit of a call frame (4 MiB).
pub const BLOB_READ_MAX: u32 = 4 * 1024 * 1024;

/// Smallest and largest side of a PDF page in points (PDF 1.7 §C.2: user space is at most
/// 14,400 units).
pub const PDF_SIDE_MIN: f32 = 1.0;
/// See [`PDF_SIDE_MIN`].
pub const PDF_SIDE_MAX: f32 = 14_400.0;

/// Most height per width of a slide page (and least: its inverse). A background is 1000 units
/// wide, so it is 125 to 8,000 units tall: at most eight screens of a landscape slide, and
/// within the 32,767-pixel canvas limit of the webviews at a zoom of 2 on a 2x display.
pub const PDF_ASPECT_MAX: f32 = 8.0;

/// Most files granted and not yet imported; a further drop drops the oldest grant.
pub const FILE_GRANTS_MAX: usize = 16;

/// A single-use grant of a file the person dropped on the window: 32 hex digits, random, valid
/// in this process until `pdf.import` uses it or [`FILE_GRANTS_MAX`] later grants push it out.
/// It is the only way the UI can name a file.
pub type FileToken = String;

/// The size of one PDF page as pdf.js shows it (its view box after rotation), in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfPageSize {
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// Opens the system file dialog for a PDF ("Datei wählen"; ADR-0049) on the calling window and
/// grants the chosen file to that window, exactly as a drop does, but tells only the caller: the
/// answer carries the grant, and no `file_dropped` follows. The page never sees a path
/// (ADR-0017). The app's native side opens the file once, when it was chosen; a file that is
/// not a regular file, is a link, is larger than [`PDF_BYTES_MAX`] or has no `%PDF-` header is
/// still granted, and `pdf.file`, `pdf.read` and `pdf.import` refuse it as for a drop.
///
/// - Where there is no system dialog (a browser, a test): `error.not_implemented`
///   (`not_implemented`).
/// - One dialog at a time per app: another `pdf.choose` meanwhile gets `error.dialog_open`
///   (`conflict`) at once.
/// - It waits while the dialog is open and runs beside the core's queue, so other calls and
///   every window go on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfChoose {}

/// What `pdf.choose` gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "chosen", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PdfChosen {
    /// The person closed the dialog without choosing a file.
    Cancelled,
    /// A file was chosen and granted to the calling window.
    File {
        /// The single-use grant, as of a drop.
        token: FileToken,
        /// The file name, without the folder.
        name: String,
    },
}

/// Describes a granted file: its name and size, after checking that it is a regular file of
/// at most [`PDF_BYTES_MAX`] bytes that starts like a PDF (`%PDF-` within the first KiB).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfFile {
    /// The grant.
    pub token: FileToken,
}

/// A granted file that looks like a PDF.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfFileInfo {
    /// Its file name, without the folder.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
}

/// Reads bytes of a granted file, for pdf.js before the import. Like `blob.read`: at most
/// `len` and at most [`BLOB_READ_MAX`], fewer at the end, none past it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfRead {
    /// The grant.
    pub token: FileToken,
    /// The first byte.
    pub offset: u64,
    /// How many bytes.
    pub len: u32,
}

/// Copies a granted PDF into the blob store (BLAKE3), before `pdf.import`: the slow part of an
/// import, on a worker and without anything a stroke waits for. The grant stays and remembers
/// the blob, so the `pdf.import` that follows only writes the pages. Nothing in the library
/// changes: a caller that never imports leaves an unused blob, as a crash between the copy and
/// the write does.
///
/// - Counts as an import under way: another `pdf.store` or `pdf.import` meanwhile gets
///   `error.pdf_import_running`, one of the same file `error.file_busy` (both `conflict`).
/// - Errors as `pdf.file`, and `error.storage_full` when the copy cannot be written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfStore {
    /// The grant.
    pub token: FileToken,
}

/// What `pdf.store` stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfStored {
    /// The PDF's blob.
    pub blob: Hash,
}

/// Takes the slides of the PDF `blob` out of a lecture again, where `edit.undo` cannot (newer
/// steps joined the journal since the import). In one undo step:
///
/// - a page the import made (its id is derived from the lecture, the PDF and the PDF page)
///   that holds no ink goes to the trash;
/// - every other page that shows the PDF only loses the slide behind it: a page that was there
///   before the import, and any page with ink on it. No ink changes.
/// - With `lecture` (the import made the lecture too): when every page of the lecture is an
///   empty page or an empty slide page, the lecture goes to the trash instead, as one entry.
///
/// Pages in the trash are left alone, and so is a page whose document this device does not
/// have yet (it may hold ink from another device): it keeps its slide, and a lecture with such
/// a page never goes as a whole. A lecture that shows nothing of the PDF answers with two
/// empty lists and changes nothing. Errors as `section.trash`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfRemove {
    /// The session whose journal takes the step.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The lecture.
    pub section: SectionId,
    /// The PDF whose slides go.
    pub blob: Hash,
    /// The import made the lecture: it goes to the trash when nothing else is in it.
    #[serde(default)]
    pub lecture: bool,
}

/// What `pdf.remove` did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PdfRemoved {
    /// Pages that went to the trash (with `lecture_trashed`: none, the lecture holds them).
    pub trashed: Vec<DocId>,
    /// Pages that stay and lost the slide behind them.
    pub kept: Vec<DocId>,
    /// The lecture went to the trash as a whole.
    pub lecture_trashed: bool,
    /// The session's undo state after the command.
    pub undo: UndoState,
}

/// Imports a granted PDF as slides: page after page at the end of a lecture, each with its PDF
/// page as the background over the full page width, in the page's aspect ratio.
///
/// - `pages` are the sizes pdf.js reported for the file, in page order: 1 to
///   [`PDF_PAGES_MAX`] of them, each side [`PDF_SIDE_MIN`] to [`PDF_SIDE_MAX`] points, height
///   per width within 1/[`PDF_ASPECT_MAX`] to [`PDF_ASPECT_MAX`]; otherwise
///   `error.pdf_empty`, `error.pdf_pages` or `error.pdf_page_size`, and nothing is stored.
/// - One import runs at a time: another one meanwhile gets `error.pdf_import_running`, and one
///   of a file whose import runs `error.file_busy` (both `conflict`), at once.
/// - A file `pdf.store` stored is not copied again: the call only writes the pages, in one
///   step. Otherwise the core copies the file into the blob store (BLAKE3) first, on a worker,
///   not on its queue, and only after the arguments passed. The grant is used up when the
///   pages are written.
/// - Which page is the blank first page is decided when the pages are written, not before
///   the copy: a stroke that reached the core meanwhile keeps its page without a slide.
/// - When the lecture has only its first page and nothing is on it, the first slide goes onto
///   that page; every other slide gets a new page.
/// - Importing a PDF into a lecture that already shows it (any of its pages, in the trash or
///   not) changes nothing and answers with those pages. Into another lecture it imports again,
///   with the same blob.
/// - Where a drop lands (owner's decision of 19 December 2026): in the editor append to its
///   lecture (`new_lecture: false`); in Kurs a new lecture (`new_lecture: true`); in the library
///   the caller first lets the person choose the course, then imports as in Kurs.
/// - A portrait page sits like a landscape one: the full page width, as tall as its aspect ratio
///   needs (A4 portrait about 1414 units).
/// - Errors: `error.file_token` (unknown or used grant, or one of another window; says nothing
///   about any path),
///   `error.pdf_unreadable` (the granted file cannot be read now), `error.pdf_invalid` (not a
///   regular file, a link, or no `%PDF-` header), `error.pdf_too_large`, `error.pdf_empty`,
///   `error.pdf_pages`,
///   `error.pdf_page_size`. An encrypted or broken PDF is pdf.js's to report
///   (`PasswordException`, `InvalidPDFException`); the UI never sends its pages.
/// - One undo step (`edit.undo` takes the pages, and a new lecture, back).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// The grant of the dropped file.
    pub token: FileToken,
    /// The page sizes pdf.js reported for it.
    pub pages: Vec<PdfPageSize>,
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
    /// Pages this call created; 0 when the lecture already showed the PDF, and for a PDF of
    /// one page that went onto the lecture's blank first page.
    pub created: u32,
    /// The lecture already showed the PDF: this call changed nothing and made no undo step.
    #[serde(default)]
    pub already: bool,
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

/// The backgrounds of the slides for the page sizes pdf.js reported: the full width of 1000
/// units, as tall as each page's aspect ratio needs. Checks the limits of `pdf.import` and
/// answers the message key of the first that fails.
pub fn slide_backgrounds(
    blob: Hash,
    pages: &[PdfPageSize],
) -> Result<Vec<PageBackground>, &'static str> {
    if pages.is_empty() {
        return Err("error.pdf_empty");
    }
    if pages.len() > PDF_PAGES_MAX as usize {
        return Err("error.pdf_pages");
    }
    pages
        .iter()
        .zip(1u32..)
        .map(|(p, n)| {
            let side = |v: f32| v.is_finite() && (PDF_SIDE_MIN..=PDF_SIDE_MAX).contains(&v);
            if !side(p.w) || !side(p.h) {
                return Err("error.pdf_page_size");
            }
            let ratio = p.h / p.w;
            if !(1.0 / PDF_ASPECT_MAX..=PDF_ASPECT_MAX).contains(&ratio) {
                return Err("error.pdf_page_size");
            }
            Ok(PageBackground {
                blob,
                page: n,
                rect: PageRect {
                    x: 0.0,
                    y: 0.0,
                    w: 1000.0,
                    h: 1000.0 * ratio,
                },
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(w: f32, h: f32) -> PdfPageSize {
        PdfPageSize { w, h }
    }

    #[test]
    fn slide_sizes_are_capped() {
        let blob = Hash::of(b"pdf");
        let ok = slide_backgrounds(blob, &[size(595.0, 842.0), size(960.0, 540.0)]).unwrap();
        assert!((ok[0].rect.h - 1415.126).abs() < 0.01);
        assert_eq!(ok[1].rect.h, 562.5);
        assert_eq!((ok[0].page, ok[1].page), (1, 2));
        // The extreme reviewer case: 1 × 1000 pt would be 1000 × 1,000,000 units.
        for bad in [
            size(1.0, 1000.0),
            size(1000.0, 1.0),
            size(0.5, 0.5),
            size(20_000.0, 20_000.0),
            size(f32::NAN, 100.0),
            size(100.0, f32::INFINITY),
            size(-100.0, -100.0),
        ] {
            assert_eq!(
                slide_backgrounds(blob, &[bad]),
                Err("error.pdf_page_size"),
                "{bad:?}"
            );
        }
        assert!(slide_backgrounds(blob, &[size(100.0, 800.0), size(800.0, 100.0)]).is_ok());
        assert_eq!(slide_backgrounds(blob, &[]), Err("error.pdf_empty"));
        let many = vec![size(100.0, 100.0); PDF_PAGES_MAX as usize + 1];
        assert_eq!(slide_backgrounds(blob, &many), Err("error.pdf_pages"));
        let most = vec![size(100.0, 100.0); PDF_PAGES_MAX as usize];
        assert_eq!(
            slide_backgrounds(blob, &most).unwrap().len(),
            PDF_PAGES_MAX as usize
        );
    }
}
