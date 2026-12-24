//! Exporting a lecture (`docs/screens/export.md`; plan "Export"; architecture §9).
//!
//! The surface asks `export.info` for the pages and the count of unchecked readings, the
//! person picks a format ([`ExportFormat`]) and pages, and then:
//!
//! 1. `export.choose` asks where the file goes. In the desktop app the native side opens the
//!    system save dialog and grants the chosen file as a single-use token; the UI never names a
//!    path (ADR-0017). In a browser the export stays in memory and the UI downloads it.
//! 2. `export.run` starts the job and answers at once with its [`JobId`]. The export runs off
//!    the core's queue, so the person keeps writing.
//! 3. Events on the topic `exports` report it: `export_progress` per page, then `export_done`
//!    or `export_failed`. `export.cancel` stops it and removes the half-written file.
//! 4. For a target in memory, `export.read` hands the bytes out in ranges; the core keeps the
//!    newest finished export until the next one starts.
//!
//! Blocks whose reading is unchecked export as vector ink in every format
//! ([`crate::ast::BlockStatus::exports_typeset`]).

use serde::{Deserialize, Serialize};

use crate::Hash;
use crate::enums::ExportFormat;
use crate::id::{DocId, JobId, SectionId};
use crate::ops::{PageSummary, Paper, SectionRef};
use crate::pdf::FileToken;

/// Most pages of one export: as many as a lecture of imported slides can hold.
pub const EXPORT_PAGES_MAX: usize = 2000;

/// Longest suggested file name in characters, without its extension.
pub const EXPORT_NAME_MAX: usize = 200;

/// Asks what a section offers for export.
///
/// Errors: `not_found` `error.course_not_found` or `error.section_not_found`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportInfo {
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
}

/// What a section offers for export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportOverview {
    /// The course's name, for the file name ("Theoretische Informatik, Vorlesung 8").
    pub course_title: String,
    /// The section with kind and number.
    pub section: SectionRef,
    /// The course's paper; the thumbnails draw it.
    pub paper: Paper,
    /// The pages not in the trash, in order, as `page.list` answers them. The section is empty
    /// for the surface when no page has strokes or a background.
    pub pages: Vec<PageSummary>,
    /// Blocks of the section whose reading is unchecked and would appear as handwriting in a
    /// typeset format ("3 Lesarten sind ungeprüft und erscheinen als Handschrift.").
    pub unchecked: u32,
}

/// Where an export goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ExportTarget {
    /// A file the person chose in the system save dialog; the grant is single-use.
    File {
        /// The grant from `export.choose`.
        token: FileToken,
    },
    /// The core keeps the file; the UI reads it with `export.read` and hands it to the
    /// browser's download.
    Memory {
        /// The file's name with extension, as `export.choose` answered it.
        name: String,
    },
}

/// Asks where the file of an export goes, before the export runs. The desktop app opens the
/// system save dialog with the suggested name and the folder used last for exports (else the
/// downloads folder); this call answers when the person closed it. Where there is no dialog
/// (web UI), it answers a target in memory at once.
///
/// The core appends the extension ([`ExportFormat::file_extension`]) and turns characters a
/// file system forbids into hyphens. Errors: `bad_request` `error.export_name` for an empty
/// name or one above [`EXPORT_NAME_MAX`] characters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportChoose {
    /// The format.
    pub format: ExportFormat,
    /// How many pages are selected: several PNG pages are one zip.
    pub pages: u32,
    /// The suggested file name without extension, in the UI language ("Theoretische
    /// Informatik, Vorlesung 8, Handschrift").
    pub name: String,
}

/// What the person chose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ExportChosen {
    /// The person closed the dialog without choosing: nothing happens, focus returns to the
    /// button.
    Cancelled,
    /// Where the export goes.
    Target {
        /// The target for `export.run`.
        target: ExportTarget,
        /// The file's name with extension, without the folder: the toast names it.
        name: String,
    },
}

/// Starts an export of pages of one section. Answers at once; the job runs off the core's
/// queue and reports through events. Not part of the undo journal: it changes no notes.
///
/// - `pages` are pages of the section, not in the trash: 1 to [`EXPORT_PAGES_MAX`], no
///   repeats. They are exported in the section's order, whatever order they come in.
/// - One export runs at a time; another one meanwhile is `conflict` `error.export_running`.
/// - Errors: `bad_request` `error.export_no_pages` for none; `not_found`
///   `error.page_not_found` for a page that is not in the section; `not_found`
///   `error.file_token` for an unknown or used grant; `not_implemented`
///   `error.export_format` for a format this build does not write yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportRun {
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
    /// The pages to export.
    pub pages: Vec<DocId>,
    /// The format.
    pub format: ExportFormat,
    /// Where the file goes.
    pub target: ExportTarget,
}

/// A started export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportStarted {
    /// The job: events and `export.cancel` name it.
    pub job: JobId,
}

/// Stops a running export (Abbrechen) and removes the half-written file. The job ends with
/// `export_failed` and the reason `cancelled`. A job that is unknown or already over changes
/// nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportCancel {
    /// The job.
    pub job: JobId,
}

/// Reads bytes of a finished export whose target is memory, like `blob.read`: at most `len`
/// and at most [`crate::pdf::BLOB_READ_MAX`], fewer at the end, none past it. The core keeps
/// the newest finished export in memory, until the next one starts.
///
/// Errors: `not_found` `error.export_not_found` for an unknown job, one that is not done, or
/// one that went to a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportRead {
    /// The job.
    pub job: JobId,
    /// The first byte.
    pub offset: u64,
    /// How many bytes.
    pub len: u32,
}

/// The widest slide picture an export asks for, in pixels: a slide over the full page width
/// (210 mm) at 200 dpi (plan, 20.12.2026: "Folien kommen als Bild mit 200 dpi").
pub const SLIDE_WIDTH_MAX: u32 = 1654;

/// How long a job waits for the next slide picture, in milliseconds. After that, or once its
/// window no longer listens to `exports`, every slide still missing is drawn as a labelled frame.
/// Long, because the window draws no slide while the pen is down, however long it rests.
pub const SLIDE_WAIT_MS: u64 = 120_000;

/// A slide picture an export needs (`export_slides`). The core has no PDF parser (plan,
/// 19.12.2026), so the UI renders page `page` of the PDF `blob` with pdf.js, as the editor
/// shows it (crop box and rotation), `width` pixels wide, and hands it over with
/// `export.slide`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SlideWanted {
    /// The PDF, read with `blob.read`.
    pub blob: Hash,
    /// The page, from 1.
    pub page: u32,
    /// The picture's width in pixels, at most [`SLIDE_WIDTH_MAX`]: the slide's width on the
    /// page at 200 dpi.
    pub width: u32,
    /// The height that goes with it, from the slide's shape on the page. A picture whose shape
    /// differs by more than 2 % is refused.
    pub height: u32,
}

/// Hands an export the picture of a slide it asked for in `export_slides`: a PNG or a JPEG as the
/// payload, at most `width` pixels wide (narrower when it would not fit the 4 MiB of a payload)
/// and of the slide's shape. A JPEG has 8 bits, grey or YCbCr, baseline in one scan or
/// progressive, and no Exif orientation but upright: the PDFs and the LaTeX project get its bytes
/// as they are.
///
/// An empty payload says the slide cannot be drawn (pdf.js failed, or there is no renderer): its
/// frame is drawn at once instead of after the wait.
///
/// Only the window that started the job may answer, once per slide. Errors: `not_found`
/// `error.export_not_found` for a job that is not running, not the caller's or no longer
/// waiting for slides (the window stops rendering then); `bad_request` `error.export_slide`
/// (param `reason`: `not_wanted`, `format`, `size`) for a slide the job did not ask for or
/// already has, or a picture it cannot use; that slide is then drawn as its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ExportSlide {
    /// The job of the `export_slides` event.
    pub job: JobId,
    /// The PDF.
    pub blob: Hash,
    /// The page, from 1.
    pub page: u32,
}

/// Why an export ended without its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ExportFailure {
    /// The person cancelled it: no message.
    Cancelled,
    /// Writing the file failed (disk full, no permission): "Die Datei ließ sich nicht
    /// speichern." with Erneut versuchen.
    Write,
    /// Typesetting failed as a whole (Typst error, the 30 s limit): "Das Lern-PDF ließ sich
    /// nicht erstellen." with Als Handschrift-PDF exportieren.
    Typeset,
    /// Anything else.
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::Id;
    use serde_json::json;

    #[test]
    fn wire_shapes() {
        let run = ExportRun {
            course: DocId(Id::from_u128(1)),
            section: SectionId(Id::from_u128(2)),
            pages: vec![DocId(Id::from_u128(3))],
            format: ExportFormat::Png,
            target: ExportTarget::Memory {
                name: "Analysis, Vorlesung 2, Seite 1.png".to_owned(),
            },
        };
        let v = serde_json::to_value(&run).unwrap();
        assert_eq!(v["format"], "png");
        assert_eq!(
            v["target"],
            json!({"kind": "memory", "name": "Analysis, Vorlesung 2, Seite 1.png"})
        );
        assert_eq!(serde_json::from_value::<ExportRun>(v).unwrap(), run);

        assert_eq!(
            serde_json::to_value(ExportTarget::File {
                token: "ab".repeat(16)
            })
            .unwrap(),
            json!({"kind": "file", "token": "ab".repeat(16)})
        );
        assert_eq!(
            serde_json::to_value(ExportChosen::Cancelled).unwrap(),
            json!({"choice": "cancelled"})
        );
        assert_eq!(
            serde_json::to_value(ExportChosen::Target {
                target: ExportTarget::Memory {
                    name: "Analysis, Vorlesung 2.pdf".to_owned(),
                },
                name: "Analysis, Vorlesung 2.pdf".to_owned(),
            })
            .unwrap(),
            json!({
                "choice": "target",
                "target": {"kind": "memory", "name": "Analysis, Vorlesung 2.pdf"},
                "name": "Analysis, Vorlesung 2.pdf"
            })
        );
        assert_eq!(
            serde_json::to_value(ExportFailure::Typeset).unwrap(),
            json!("typeset")
        );
    }
}
