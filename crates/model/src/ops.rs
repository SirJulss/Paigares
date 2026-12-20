//! The commands, queries and events of Test 1: the contract between the Svelte UI and the core.
//!
//! `docs/api/test1.md` describes every operation with its errors and its undo behaviour; this
//! module holds the types and the [`api!`] list they come from. `cargo xtask codegen` turns the
//! list into `packages/api/src/generated/`, so the TypeScript `Api` map always matches it.
//!
//! - A **command** changes data. Every command names the editing session it comes from; the
//!   commands marked `undo` join that session's journal.
//! - A **query** reads. Queries never change data and need no session.
//! - Operations marked `_bin` carry bytes: a `command_bin` takes an ink batch
//!   ([`crate::wire::InkBatch`]) next to its JSON arguments, a `query_bin` answers with one.
//! - An [`Event`] reaches every subscriber of its [`Topic`]. A session gets the result of its own
//!   commands in the response, so it ignores ink events that carry its own session id.
//!
//! Names follow the plan's glossary: a course (Kurs) holds sections (Termine; in Test 1 only
//! lectures, Vorlesungen), a section holds pages, a page holds strokes.

use serde::{Deserialize, Serialize};

use crate::Hash;
use crate::api::ApiError;
use crate::ast::{Doc, TypesetGet};
use crate::enums::{
    ExportFormat, HighlighterId, InkId, PaperFormat, PaperPattern, ReadingRoute, SectionKind, Tool,
    TypesetView,
};
use crate::export::{
    ExportCancel, ExportChoose, ExportChosen, ExportFailure, ExportInfo, ExportOverview,
    ExportRead, ExportRun, ExportStarted,
};
use crate::id::{DocId, Id, ItemId, JobId, SectionId, SessionId, StrokeId, UserId};
use crate::image::{ImageChoose, ImageInsert, ImageInserted, ItemList, PageImage, PageItems};
use crate::import::{ImportReport, ImportV03};
use crate::pdf::{
    BlobRead, PdfChoose, PdfChosen, PdfFile, PdfFileInfo, PdfImport, PdfImported, PdfRead,
};
use crate::reading::{
    ReaderDownload, ReaderStatus, ReaderStatusGet, ReadingAccept, ReadingCorrect,
    ReadingCorrectSame, ReadingCorrected, ReadingCorrectedSame, ReadingRetry, ReadingSetType,
};
use crate::search::{SearchFind, SearchRebuild, SearchRebuilt, SearchResults, SearchSetPdfText};
use crate::server::{
    PairCodeShown, PairedDevices, ServerCheck, ServerConnect, ServerDeviceRevoke, ServerDevices,
    ServerIdentity, ServerPairCode, ServerRetry, ServerStatus, ServerStatusGet,
};
use crate::wire::Binary;

// ---------------------------------------------------------------------------------------------
// Shared pieces
// ---------------------------------------------------------------------------------------------

/// The paper of a course: every page of the course uses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Paper {
    /// Kariert 5 mm (the default), Liniert, Punkte or Blanko.
    pub pattern: PaperPattern,
    /// A4 pages, or endless: the pages of a section drawn as one continuous strip in page order,
    /// where new ink goes to the last page and that page grows with its ink.
    pub format: PaperFormat,
}

/// The undo state of a session, for the Rückgängig and Wiederholen buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UndoState {
    /// The journal holds a step to undo.
    pub can_undo: bool,
    /// The journal holds an undone step to redo.
    pub can_redo: bool,
}

/// A page's change counter after a command: it rises with every change of the page and is
/// comparable only for the same page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageRev {
    /// The page.
    pub page: DocId,
    /// Its change counter after the command.
    pub rev: u64,
}

/// What a command changed, as far as the session needs to know. A command resolves only after
/// its change is committed to the database (`docs/api/test1.md`, "Durability"), so an `Applied`
/// answer means the change survives a crash.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Applied {
    /// The session's undo state after the command.
    pub undo: UndoState,
    /// The pages whose ink changed, with their new change counters. Empty for commands that
    /// change no ink.
    pub pages: Vec<PageRev>,
    /// The ink went to a page that is in the trash, or whose section or course is (`ink.add`
    /// and `ink.erase` only: the pen never loses ink). The page stays in the trash; the UI
    /// offers "Wiederherstellen".
    pub in_trash: bool,
}

/// A rectangle on a page in page units (an A4 page is 1000 units wide).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// A page's PDF background (plan, page `meta.bg?{blob, page, rect}`): page `page` of the PDF
/// stored as blob `blob`, drawn into `rect` in page units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageBackground {
    /// The PDF's BLAKE3 hash.
    pub blob: Hash,
    /// The PDF page, from 1.
    pub page: u32,
    /// Where it is drawn on the page.
    pub rect: PageRect,
}

/// A 2×3 affine matrix in page units, `[a, b, c, d, e, f]` as in `DOMMatrix`:
/// `x' = a·x + c·y + e`, `y' = b·x + d·y + f`. Identity is `[1, 0, 0, 1, 0, 0]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Matrix(pub [f32; 6]);

impl Matrix {
    /// The identity.
    pub const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// `self` after `first`: the matrix that applies `first`, then `self`.
    pub fn after(self, first: Matrix) -> Matrix {
        let [a, b, c, d, e, f] = self.0;
        let [a1, b1, c1, d1, e1, f1] = first.0;
        Matrix([
            a * a1 + c * b1,
            b * a1 + d * b1,
            a * c1 + c * d1,
            b * c1 + d * d1,
            a * e1 + c * f1 + e,
            b * e1 + d * f1 + f,
        ])
    }

    /// Whether every entry is finite, the absolute values stay within 1e6 and the matrix is
    /// invertible (|det| ≥ 1e-6). The core rejects other matrices with `bad_request`.
    pub fn is_valid(self) -> bool {
        let [a, b, c, d, _, _] = self.0;
        self.0.iter().all(|v| v.is_finite() && v.abs() <= 1e6) && (a * d - b * c).abs() >= 1e-6
    }
}

/// A pen colour: one of the inks or one of the highlighter colours.
/// JSON: `{"ink": "blue"}` or `{"highlighter": "yellow"}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PenColour {
    /// An ink (Tinte).
    Ink(InkId),
    /// A highlighter colour (Marker).
    Highlighter(HighlighterId),
}

/// A section of a course, as other answers name it: "Vorlesung 3".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionRef {
    /// The section.
    pub id: SectionId,
    /// Its kind; in Test 1 always `lecture`.
    pub kind: SectionKind,
    /// Its number within the course and kind, from 1.
    pub number: u16,
}

/// Where a change happened, so the UI can go there (undo and redo scroll to the change).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Location {
    /// The library (a course was created, renamed or moved to the trash).
    Library,
    /// A course's list of lectures (paper, a section created or trashed).
    Course {
        /// The course.
        course: DocId,
    },
    /// A page in the editor; `rect` is the changed ink in page units, when there is ink.
    Page {
        /// The course.
        course: DocId,
        /// The section.
        section: SectionId,
        /// The page.
        page: DocId,
        /// The bounding box of the changed strokes after the change.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rect: Option<PageRect>,
    },
}

/// The ink of one page that changed outside the session's own last command: undo, redo, or
/// another window. The UI fetches `upserted` with `ink.strokes` and drops `removed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkDelta {
    /// The page.
    pub page: DocId,
    /// The page's change counter after the change.
    pub rev: u64,
    /// Strokes that are new or whose transform or style changed.
    pub upserted: Vec<StrokeId>,
    /// Strokes that are gone.
    pub removed: Vec<StrokeId>,
    /// Items (images) that came, changed or went: reload the page's `item.list`.
    #[serde(default)]
    pub items: Vec<ItemId>,
}

// ---------------------------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------------------------

/// Opens an editing session for a window. Each session is its own Loro peer with its own undo
/// journal; the app closes a window's sessions when the window closes or reloads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SessionOpen {}

/// A new session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SessionOpened {
    /// The session; every command of this window names it.
    pub session: SessionId,
    /// The person writing on this device; the author of new strokes.
    pub user: UserId,
    /// Steps the journal keeps (200).
    pub undo_limit: u16,
}

/// Closes a session and drops its undo journal. Nothing that was saved is lost.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SessionClose {
    /// The session.
    pub session: SessionId,
}

// ---------------------------------------------------------------------------------------------
// Library and courses
// ---------------------------------------------------------------------------------------------

/// Lists the courses that are not in the trash.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LibraryList {}

/// The library: courses, most recently changed first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Library {
    /// The courses.
    pub courses: Vec<CourseSummary>,
}

/// One row of the library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseSummary {
    /// The course (its notebook document).
    pub id: DocId,
    /// The name the person gave it.
    pub title: String,
    /// The course's paper.
    pub paper: Paper,
    /// Lectures not in the trash.
    pub lectures: u32,
    /// The lecture with the highest number, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_lecture: Option<SectionRef>,
    /// Created, in ms since the Unix epoch.
    pub created_at: u64,
    /// Last change to the course or its ink, in ms since the Unix epoch.
    pub updated_at: u64,
}

/// Creates a course with the name only. It comes with Vorlesung 1 and that lecture's first page
/// ([`first_page_id`]) and the default paper (Kariert 5 mm, A4). The UI generates both ids
/// (UUIDv7); they are the idempotency key: repeating the call with the same ids and title
/// returns the original answer and adds no undo step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseCreate {
    /// The session.
    pub session: SessionId,
    /// The new course's id.
    pub id: DocId,
    /// The id of its Vorlesung 1.
    pub section: SectionId,
    /// The name: trimmed, 1 to [`TITLE_MAX`] characters.
    pub title: String,
}

/// The new course, its Vorlesung 1 and that lecture's first page: the UI opens the page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseCreated {
    /// The course.
    pub course: DocId,
    /// Vorlesung 1.
    pub section: SectionId,
    /// Its first page.
    pub page: DocId,
    /// The session's undo state.
    pub undo: UndoState,
}

/// Reads a course with its sections.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseGet {
    /// The course.
    pub course: DocId,
}

/// A course with its sections (not in the trash), ordered by kind, then number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Course {
    /// The course.
    pub id: DocId,
    /// Its name.
    pub title: String,
    /// Its paper.
    pub paper: Paper,
    /// Created, in ms since the Unix epoch.
    pub created_at: u64,
    /// Last change, in ms since the Unix epoch.
    pub updated_at: u64,
    /// The sections.
    pub sections: Vec<SectionSummary>,
}

/// One section in a course's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionSummary {
    /// The section.
    pub id: SectionId,
    /// Its kind; in Test 1 always `lecture`.
    pub kind: SectionKind,
    /// Its number, from 1.
    pub number: u16,
    /// Created, in ms since the Unix epoch; the UI shows its date.
    pub created_at: u64,
    /// Last change, in ms since the Unix epoch.
    pub updated_at: u64,
    /// Pages not in the trash.
    pub pages: u32,
    /// The first page not in the trash, to open the section; absent when every page is in the
    /// trash (the UI then shows the next page, which comes into being with its first stroke).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_page: Option<DocId>,
}

/// Renames a course.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseRename {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The new name: trimmed, 1 to [`TITLE_MAX`] characters.
    pub title: String,
}

/// Sets the paper of a course. Every page of the course follows; no ink moves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseSetPaper {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The new paper.
    pub paper: Paper,
}

/// Moves a course with everything in it to the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CourseTrash {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
}

// ---------------------------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------------------------

/// Creates the next lecture of a course: number = highest lecture number of the course + 1,
/// counting lectures in the trash too, with its first page ([`first_page_id`]). The UI
/// generates the id (UUIDv7); repeating the call with the same id and course returns the
/// original answer and adds no undo step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionCreate {
    /// The session.
    pub session: SessionId,
    /// The new section's id.
    pub id: SectionId,
    /// The course.
    pub course: DocId,
}

/// The new section and its first page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionCreated {
    /// The section with kind and number.
    pub section: SectionRef,
    /// Its first page.
    pub page: DocId,
    /// The session's undo state.
    pub undo: UndoState,
}

/// Moves a section with its pages to the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SectionTrash {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
}

// ---------------------------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------------------------

/// Lists the pages of a section in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageList {
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
}

/// The pages of a section (not in the trash), in order. The UI shows one more, empty page after
/// the last; it comes into being with its first stroke (`ink.add` with `new_page`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pages {
    /// The course.
    pub course: DocId,
    /// The section, with kind and number.
    pub section: SectionRef,
    /// The course's paper.
    pub paper: Paper,
    /// The pages.
    pub pages: Vec<PageSummary>,
}

/// One page in a section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageSummary {
    /// The page (its document).
    pub id: DocId,
    /// Its position among the section's pages not in the trash, from 1 ("Seite 4").
    pub number: u32,
    /// Its change counter.
    pub rev: u64,
    /// Strokes on it.
    pub strokes: u32,
    /// The lowest point of its ink in page units after transforms, 0 without ink; endless paper
    /// grows to it.
    pub ink_bottom: f32,
    /// Its PDF background (a slide), absent without one. The UI draws page `page` of the PDF
    /// `blob` (read with `blob.read`) into `rect`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<PageBackground>,
}

/// Moves a page to the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PageTrash {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
}

// ---------------------------------------------------------------------------------------------
// Ink
// ---------------------------------------------------------------------------------------------

/// Reads all ink of a page. The answer is an ink batch (`docs/api/test1.md`, "Ink batch v1").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkPage {
    /// The page.
    pub page: DocId,
}

/// Reads some strokes of a page, after an [`InkDelta`]. Ids that are not on the page are
/// left out of the answer, an ink batch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkStrokes {
    /// The page.
    pub page: DocId,
    /// The strokes, at most [`IDS_MAX`].
    pub ids: Vec<StrokeId>,
}

/// The page a first stroke creates: appended after the last page of the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NewPage {
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
}

/// Adds strokes to a page: the ink batch next to the arguments holds them, with ids the session
/// generated (UUIDv7). With `new_page`, the page (its id from the UI as well) comes into being
/// in the same undo step. Adding a stroke id that is already on the page with the same bytes
/// changes nothing, so a repeated call is harmless: a call that changes nothing adds no undo
/// step and keeps redo. A page in the trash takes the ink and stays there
/// ([`Applied::in_trash`]); only a page that is gone (purged, or its creation undone) is
/// `not_found`, and `new_page` makes that one again.
///
/// `images` adds images in the same step (a paste of a selection with images): each with a new
/// id and a blob the store already holds (`error.blob_not_found` otherwise), placed as
/// `image.insert` places one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkAdd {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// Create the page first, at the end of this section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_page: Option<NewPage>,
    /// Images to add with the strokes, at most [`IDS_MAX`].
    #[serde(default)]
    pub images: Vec<PageImage>,
}

/// Erases: removes strokes and adds the pieces a precise erase cut from them (the ink batch next
/// to the arguments; for whole strokes and lasso delete a batch with count 0, 36 bytes). One
/// undo step. A piece carries no transform, style or author: the core copies all three from
/// its parent, so a piece always belongs to the person who wrote the stroke it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkErase {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The strokes to remove, at most [`IDS_MAX`].
    pub remove: Vec<StrokeId>,
    /// The parent of each piece, parallel to the batch's records: a stroke in `remove`.
    #[serde(default)]
    pub parents: Vec<StrokeId>,
    /// Items (images) to remove in the same step (a lasso delete); the eraser never names any.
    #[serde(default)]
    pub items: Vec<ItemId>,
}

/// Transforms strokes (lasso move and scale): the new transform of each stroke is `matrix`
/// after its current one. Items move with them: an item's rectangle goes through `matrix`
/// (a move and a uniform scale; any rotation or shear is refused with `error.matrix_invalid`
/// when items are named), and a rectangle `image.insert` would refuse is `error.image_rect`.
///
/// With `join`, the step joins the session's last step when that step changed every named
/// item and nothing came between: the placement of an image (`image.insert` and every move
/// until it ends) is one undo step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkTransform {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The strokes, at most [`IDS_MAX`].
    pub ids: Vec<StrokeId>,
    /// Applied after each stroke's current transform.
    pub matrix: Matrix,
    /// Items (images) moved with the strokes, at most [`IDS_MAX`].
    #[serde(default)]
    pub items: Vec<ItemId>,
    /// Join the last step (the placement of an image).
    #[serde(default)]
    pub join: bool,
}

/// Changes the colour of strokes (lasso colour). The stroke bytes never change; the colour goes
/// into the stroke's style override.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkRestyle {
    /// The session.
    pub session: SessionId,
    /// The page.
    pub page: DocId,
    /// The strokes, at most [`IDS_MAX`].
    pub ids: Vec<StrokeId>,
    /// The new colour.
    pub colour: PenColour,
}

/// Moves strokes to another page of the same course ("Auf Seite verschieben…"), keeping their
/// ids, styles and authors: one undo step over both pages. Undo goes to `from`, redo to `to`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct InkMoveToPage {
    /// The session.
    pub session: SessionId,
    /// The page the strokes are on.
    pub from: DocId,
    /// The page they go to.
    pub to: DocId,
    /// The strokes, at most [`IDS_MAX`].
    pub ids: Vec<StrokeId>,
    /// Applied after each stroke's current transform, into the coordinates of `to`.
    pub matrix: Matrix,
    /// Items (images) that go along, keeping their ids; their rectangles go through `matrix`.
    #[serde(default)]
    pub items: Vec<ItemId>,
    /// Join the last step, as for `ink.transform`.
    #[serde(default)]
    pub join: bool,
}

// ---------------------------------------------------------------------------------------------
// Undo and redo
// ---------------------------------------------------------------------------------------------

/// Undoes the session's last step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Undo {
    /// The session.
    pub session: SessionId,
}

/// Redoes the session's last undone step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Redo {
    /// The session.
    pub session: SessionId,
}

/// What undo or redo did. A step changes a key (a stroke's presence, transform or style; a
/// course's title, paper or trash flag; a section's or page's trash flag) only while the key
/// still holds the value the step wrote; keys another window changed since stay as they are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UndoResult {
    /// False when there was nothing to undo or redo; then nothing changed.
    pub applied: bool,
    /// Where the step happened; the UI goes there and scrolls the change into view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// The ink that changed; the session applies it like an event from elsewhere.
    pub ink: Vec<InkDelta>,
    /// The undo state after the step.
    pub undo: UndoState,
}

// ---------------------------------------------------------------------------------------------
// Preferences
// ---------------------------------------------------------------------------------------------

/// Light, dark, or as the system says. The names are those of the private document's `prefs`
/// (architecture §4.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Appearance {
    /// Follow the system ("System" in the UI).
    #[default]
    Auto,
    /// Hell.
    Light,
    /// Dunkel.
    Dark,
}

/// The UI language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Language {
    /// The system language when it is German, otherwise English.
    #[default]
    System,
    /// Deutsch.
    De,
    /// English.
    En,
}

/// A stroke style: tool, colour and width. The ink engine draws with it, and Test 1 stored its
/// four saved pens in this form (the private document's `prefs.presets`, read once more for
/// [`pens_from_presets`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PenPreset {
    /// Füller, Kugelschreiber, Bleistift or Textmarker.
    pub tool: Tool,
    /// Its colour: an ink, or a highlighter colour for the Textmarker.
    pub colour: PenColour,
    /// Width in 0.01 page units (an A4 page is 1000 units wide).
    pub width: u16,
}

/// The kind of the Stift. The highlighter is not one of them: it is the Textmarker, a tool of its
/// own (owner decision of 19 December 2026, plan "Stift und Textmarker").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PenKind {
    /// Füller: its width follows the pen's pressure.
    #[default]
    Fountain,
    /// Kugelschreiber.
    Ballpoint,
    /// Bleistift: notes to self, never typeset.
    Pencil,
}

impl PenKind {
    /// The stroke tool of this kind.
    pub const fn tool(self) -> Tool {
        match self {
            PenKind::Fountain => Tool::Fountain,
            PenKind::Ballpoint => Tool::Ballpoint,
            PenKind::Pencil => Tool::Pencil,
        }
    }

    /// The kind of a stroke tool; `None` for the highlighter.
    pub const fn of(tool: Tool) -> Option<PenKind> {
        match tool {
            Tool::Fountain => Some(PenKind::Fountain),
            Tool::Ballpoint => Some(PenKind::Ballpoint),
            Tool::Pencil => Some(PenKind::Pencil),
            Tool::Highlighter => None,
        }
    }
}

/// The Stift: kind, ink and width. One tap in the bar, key 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pen {
    /// Füller, Kugelschreiber or Bleistift.
    pub kind: PenKind,
    /// One of the inks.
    pub ink: InkId,
    /// Width in 0.01 page units (an A4 page is 1000 units wide).
    pub width: u16,
}

impl Default for Pen {
    /// Füller in Tinte, 0.5 mm.
    fn default() -> Pen {
        Pen {
            kind: PenKind::Fountain,
            ink: InkId::Ink,
            width: 240,
        }
    }
}

impl Pen {
    /// The stroke style the ink engine draws with.
    pub const fn style(self) -> PenPreset {
        PenPreset {
            tool: self.kind.tool(),
            colour: PenColour::Ink(self.ink),
            width: self.width,
        }
    }
}

/// The Textmarker: colour and width. One tap in the bar, key 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Highlighter {
    /// One of the five highlighter colours.
    pub colour: HighlighterId,
    /// Width in 0.01 page units (an A4 page is 1000 units wide).
    pub width: u16,
}

impl Default for Highlighter {
    /// Gelb, 5 mm.
    fn default() -> Highlighter {
        Highlighter {
            colour: HighlighterId::Yellow,
            width: 2400,
        }
    }
}

impl Highlighter {
    /// The stroke style the ink engine draws with.
    pub const fn style(self) -> PenPreset {
        PenPreset {
            tool: Tool::Highlighter,
            colour: PenColour::Highlighter(self.colour),
            width: self.width,
        }
    }
}

/// What the eraser takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum EraserMode {
    /// Whole strokes.
    #[default]
    Stroke,
    /// Cuts precisely; the rest of a stroke stays as pieces.
    Precise,
}

/// The eraser's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum EraserSize {
    /// Small.
    Small,
    /// Medium.
    #[default]
    Medium,
    /// Large.
    Large,
}

/// The eraser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EraserPrefs {
    /// Whole strokes or precise.
    pub mode: EraserMode,
    /// One of three sizes.
    pub size: EraserSize,
}

/// Gestures; each has a visible button too and can be switched off. The keys are those of the
/// private document's `prefs.gestures` (architecture §4.2); `scribble_erase` and `hold_snap`
/// join when their features do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Gestures {
    /// Two-finger tap undoes, three-finger tap redoes.
    pub two_finger_undo: bool,
    /// The pen's eraser end and barrel button erase.
    pub barrel_erase: bool,
}

impl Default for Gestures {
    fn default() -> Gestures {
        Gestures {
            two_finger_undo: true,
            barrel_erase: true,
        }
    }
}

/// The writing hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Handedness {
    /// Right-handed.
    #[default]
    Right,
    /// Left-handed.
    Left,
}

/// Whether a finger writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FingerMode {
    /// A finger writes until the device has seen a pen; from then on fingers scroll and zoom.
    #[default]
    Auto,
    /// Fingermodus: a finger always writes, two fingers scroll.
    On,
}

/// The Linux pen helper (GTK), which delivers pressure, tilt and the eraser end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PenHelper {
    /// Use it when it reports a pen; otherwise Pointer Events.
    #[default]
    Auto,
    /// Pointer Events only.
    Off,
}

/// The preferences. The person's own ones (appearance, themes, Stift and Textmarker, eraser,
/// gestures, handedness) live in the private document and sync later; the device's ones (language, finger mode, pen
/// helper, pen seen, who reads the handwriting, the Reinschrift panel, the export format) stay
/// on this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Prefs {
    /// System, Hell or Dunkel.
    pub appearance: Appearance,
    /// The theme variant for light appearance, an id from `themes.json` (`paigares-light`).
    pub theme_light: String,
    /// The theme variant for dark appearance (`paigares-dark`).
    pub theme_dark: String,
    /// The UI language (device).
    pub language: Language,
    /// The Stift.
    pub pen: Pen,
    /// The Textmarker.
    pub highlighter: Highlighter,
    /// The eraser.
    pub eraser: EraserPrefs,
    /// Gestures.
    pub gestures: Gestures,
    /// The writing hand.
    pub handedness: Handedness,
    /// Whether a finger writes (device).
    pub finger_mode: FingerMode,
    /// The Linux pen helper (device; the UI shows it only on Linux).
    pub pen_helper: PenHelper,
    /// This device has reported a pen (device). The UI notes the first pen in memory and sets
    /// this after that first stroke ends (pen-up) or at the first pen hover, never while the
    /// pen is down.
    pub pen_seen: bool,
    /// "Handschrift lesen" (device): who reads this device's handwriting. `reader.status` says
    /// what comes of it.
    pub reader: ReadingRoute,
    /// The Reinschrift panel of the editor (device): closed, open or Vollbild.
    pub typeset_view: TypesetView,
    /// The export format used last (device); the export surface preselects it.
    pub export_format: ExportFormat,
}

impl Default for Prefs {
    /// The plan's defaults: the Stift a Füller in Tinte, the Textmarker yellow; Paigares Hell
    /// and Dunkel; everything else on its default.
    fn default() -> Prefs {
        Prefs {
            appearance: Appearance::Auto,
            theme_light: "paigares-light".to_owned(),
            theme_dark: "paigares-dark".to_owned(),
            language: Language::System,
            pen: Pen::default(),
            highlighter: Highlighter::default(),
            eraser: EraserPrefs::default(),
            gestures: Gestures::default(),
            handedness: Handedness::Right,
            finger_mode: FingerMode::Auto,
            pen_helper: PenHelper::Auto,
            pen_seen: false,
            reader: ReadingRoute::Auto,
            typeset_view: TypesetView::Auto,
            export_format: ExportFormat::StudyPdf,
        }
    }
}

/// Test 1's four saved pens as the Stift and the Textmarker (owner decision of 19 December 2026,
/// plan "Stift und Textmarker"): the Stift takes the first saved pen that is not a Marker, the
/// Textmarker the first Marker. A preset whose colour does not fit its tool is skipped, and
/// whichever finds none is `None`, so it keeps its default. The other presets are dropped;
/// strokes keep their own tool and colour, so no ink changes.
pub fn pens_from_presets(presets: &[PenPreset]) -> (Option<Pen>, Option<Highlighter>) {
    let pen = presets
        .iter()
        .find_map(|p| match (PenKind::of(p.tool), p.colour) {
            (Some(kind), PenColour::Ink(ink)) => Some(Pen {
                kind,
                ink,
                width: p.width,
            }),
            _ => None,
        });
    let highlighter = presets.iter().find_map(|p| match (p.tool, p.colour) {
        (Tool::Highlighter, PenColour::Highlighter(colour)) => Some(Highlighter {
            colour,
            width: p.width,
        }),
        _ => None,
    });
    (pen, highlighter)
}

/// Reads the preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefsGet {}

/// Changes some preferences; absent fields stay. Not part of the undo journal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PrefsSet {
    /// System, Hell or Dunkel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Appearance>,
    /// The light theme variant; must exist in `themes.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_light: Option<String>,
    /// The dark theme variant; must exist in `themes.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_dark: Option<String>,
    /// The UI language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// The Stift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pen: Option<Pen>,
    /// The Textmarker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlighter: Option<Highlighter>,
    /// The eraser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eraser: Option<EraserPrefs>,
    /// Gestures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gestures: Option<Gestures>,
    /// The writing hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handedness: Option<Handedness>,
    /// Whether a finger writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finger_mode: Option<FingerMode>,
    /// The Linux pen helper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pen_helper: Option<PenHelper>,
    /// This device has reported a pen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pen_seen: Option<bool>,
    /// Who reads this device's handwriting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reader: Option<ReadingRoute>,
    /// The Reinschrift panel: closed, open or Vollbild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typeset_view: Option<TypesetView>,
    /// The export format used last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_format: Option<ExportFormat>,
}

impl PrefsSet {
    /// Applies the set fields to `prefs`.
    pub fn apply(&self, prefs: &mut Prefs) {
        let p = self.clone();
        macro_rules! set {
            ($($field:ident),*) => { $( if let Some(v) = p.$field { prefs.$field = v; } )* };
        }
        set!(
            appearance,
            theme_light,
            theme_dark,
            language,
            pen,
            highlighter,
            eraser,
            gestures,
            handedness,
            finger_mode,
            pen_helper,
            pen_seen,
            reader,
            typeset_view,
            export_format
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Reading position
// ---------------------------------------------------------------------------------------------

/// Records where the window is reading, so the app can reopen the last page after a restart
/// (plan, "Start": less than 2 h after closing). Sent on a page change and debounced at the end
/// of a scroll, never while the pen is down. Not part of the undo journal; the latest call wins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PositionSet {
    /// The session.
    pub session: SessionId,
    /// The course.
    pub course: DocId,
    /// The page at the top of the view.
    pub page: DocId,
    /// The top of the view on that page, in page units.
    pub y: f32,
}

/// Reads the last recorded reading position.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PositionLast {}

/// A reading position.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Position {
    /// The course.
    pub course: DocId,
    /// The page's section.
    pub section: SectionId,
    /// The page.
    pub page: DocId,
    /// The top of the view on the page, in page units.
    pub y: f32,
    /// When it was recorded, in ms since the Unix epoch; the UI reopens it when this is less
    /// than 2 h ago.
    pub at: u64,
}

/// The last reading position, absent when none was recorded or its page is in the trash or gone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LastPosition {
    /// The position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
}

// ---------------------------------------------------------------------------------------------
// Trash
// ---------------------------------------------------------------------------------------------

/// Something in the trash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TrashRef {
    /// A course with everything in it.
    Course {
        /// The course.
        course: DocId,
    },
    /// A section with its pages.
    Section {
        /// The course.
        course: DocId,
        /// The section.
        section: SectionId,
    },
    /// A page.
    Page {
        /// The page.
        page: DocId,
    },
}

/// Lists the trash.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrashList {}

/// The trash, most recently trashed first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Trash {
    /// The items.
    pub items: Vec<TrashItem>,
}

/// One row of the trash, with what the UI needs to name it ("Seite 4, Vorlesung 3").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrashItem {
    /// What it is.
    pub target: TrashRef,
    /// The course it belongs to (for a course: itself).
    pub course: DocId,
    /// The course's name.
    pub course_title: String,
    /// The section, for sections and pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<SectionRef>,
    /// The page's position in its section when it was trashed, for pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number: Option<u32>,
    /// Moved to the trash, in ms since the Unix epoch.
    pub trashed_at: u64,
    /// When it will be deleted for good, in ms since the Unix epoch (30 days later).
    pub purge_at: u64,
}

/// Restores an item from the trash, together with any trashed course or section above it, so
/// it is reachable again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrashRestore {
    /// The session.
    pub session: SessionId,
    /// The item.
    pub target: TrashRef,
}

/// Where the restored item is now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Restored {
    /// Where to find it.
    pub location: Location,
    /// The session's undo state.
    pub undo: UndoState,
}

/// Deletes items from the trash for good ("Endgültig löschen"). Cannot be undone; journal steps
/// of every session that touch these items are dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrashPurge {
    /// The session.
    pub session: SessionId,
    /// The items, each one in the trash.
    pub targets: Vec<TrashRef>,
}

/// Empties the trash for good ("Papierkorb leeren"). Cannot be undone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TrashEmpty {
    /// The session.
    pub session: SessionId,
}

/// How many items were deleted for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Purged {
    /// Items deleted, counted as listed in the trash.
    pub items: u32,
}

// ---------------------------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------------------------

/// What a subscription listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "topic", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Topic {
    /// The list of courses.
    Library,
    /// One course: its title, paper, sections and pages.
    Course {
        /// The course.
        course: DocId,
    },
    /// The ink of one page.
    Page {
        /// The page.
        page: DocId,
    },
    /// One session's undo state.
    Session {
        /// The session.
        session: SessionId,
    },
    /// The preferences.
    Prefs,
    /// The trash.
    Trash,
    /// Saving: failures the UI must show.
    Status,
    /// Files dropped on the app's windows.
    Files,
    /// Who reads the handwriting: the reader's state.
    Reader,
    /// Running exports: progress and their end.
    Exports,
    /// The home server: pairing and the state of the connection.
    Server,
}

/// An event of the core. TypeScript calls it `ApiEvent`, so it never shadows the DOM's `Event`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "ApiEvent"))]
pub enum Event {
    /// The list of courses changed: reload `library.list`. Topic `library`.
    LibraryChanged,
    /// A course, its sections or its page list changed: reload `course.get` or `page.list`.
    /// Topic `course`.
    CourseChanged {
        /// The course.
        course: DocId,
        /// The session whose command changed it; absent when no session did (the purge of
        /// what was 30 days in the trash; later: sync). The editor of that session skips the
        /// event: the answer to its command already told it what changed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<SessionId>,
    },
    /// Ink of a page changed. Topic `page`.
    InkChanged {
        /// The session whose command changed it; absent when no session did (later: sync).
        /// A session ignores its own: the response already told it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<SessionId>,
        /// What changed.
        delta: InkDelta,
    },
    /// A session's undo state changed. Topic `session`.
    UndoChanged {
        /// The session.
        session: SessionId,
        /// Its undo state.
        undo: UndoState,
    },
    /// The preferences changed (in this or another window). Topic `prefs`.
    PrefsChanged {
        /// All preferences.
        prefs: Prefs,
    },
    /// The trash changed: reload `trash.list`. Topic `trash`.
    TrashChanged,
    /// Saving failed (disk full, I/O error); the change stays in memory and the core retries.
    /// Topic `status`.
    SaveFailed {
        /// What went wrong.
        error: ApiError,
    },
    /// Saving works again after a [`Event::SaveFailed`]. Topic `status`.
    Saved,
    /// A file was dropped on a window: the app's native side granted it. Import it with
    /// `pdf.import`, using the token (`crate::pdf`). Topic `files`.
    FileDropped {
        /// The single-use grant.
        token: crate::pdf::FileToken,
        /// The file name, without the folder.
        name: String,
        /// The window it was dropped on (its label).
        window: String,
    },
    /// Files are dragged over a window (`over`), or the drag ended there: the window shows or
    /// hides its drop hint. `dropped` counts the files of a drop that ended it (0 while they are
    /// over the window, or when they left it). A drop of more than one file grants none, one
    /// file at a time (`docs/screens/pdf-import.md`). Told only to that window. Topic `files`.
    FileHover {
        /// The window (its label).
        window: String,
        /// Over the window now.
        over: bool,
        /// Files dropped, when a drop ended the drag.
        dropped: u32,
    },
    /// Readings or corrections of a page changed, or the reader started or ended work on one
    /// of its blocks: reload `typeset.get` (never while the pen is down). Topic `course`, so
    /// one subscription covers every page of the lecture in the editor.
    ReadingsChanged {
        /// The course.
        course: DocId,
        /// The section of the page.
        section: SectionId,
        /// The page.
        page: DocId,
        /// The session whose command changed it; absent for the reader and for sync.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<SessionId>,
    },
    /// The reader's state changed. Topic `reader`.
    ReaderChanged {
        /// The new state, as `reader.status` answers it.
        status: ReaderStatus,
    },
    /// An export got on. Topic `exports`.
    ExportProgress {
        /// The job.
        job: JobId,
        /// Pages done.
        done: u32,
        /// Pages in total.
        total: u32,
    },
    /// An export wrote its file. Topic `exports`.
    ExportDone {
        /// The job.
        job: JobId,
        /// The format.
        format: ExportFormat,
        /// The file's name with extension, without the folder.
        name: String,
        /// Pages exported.
        pages: u32,
        /// Page numbers (from 1, as in the section) that could not be drawn and are missing
        /// from the file ("Seite 7 ließ sich nicht zeichnen."); usually empty.
        skipped: Vec<u32>,
        /// The file's size in bytes; a target in memory is read with `export.read`.
        size: u64,
    },
    /// An export ended without its file; nothing is left behind and the notes are unchanged.
    /// Topic `exports`.
    ExportFailed {
        /// The job.
        job: JobId,
        /// The format.
        format: ExportFormat,
        /// Why; the UI picks its message by this.
        reason: ExportFailure,
        /// The details, for the log.
        error: ApiError,
    },
    /// The device's standing with its home server changed: paired, connected, offline,
    /// removed. Not sent while the connection merely exchanges documents. Topic `server`.
    ServerChanged {
        /// The new status.
        status: ServerStatus,
    },
}

impl Event {
    /// The topic the event is delivered on.
    pub fn topic(&self) -> Topic {
        match self {
            Event::LibraryChanged => Topic::Library,
            Event::CourseChanged { course, .. } => Topic::Course { course: *course },
            Event::InkChanged { delta, .. } => Topic::Page { page: delta.page },
            Event::UndoChanged { session, .. } => Topic::Session { session: *session },
            Event::PrefsChanged { .. } => Topic::Prefs,
            Event::TrashChanged => Topic::Trash,
            Event::SaveFailed { .. } | Event::Saved => Topic::Status,
            Event::FileDropped { .. } | Event::FileHover { .. } => Topic::Files,
            Event::ReadingsChanged { course, .. } => Topic::Course { course: *course },
            Event::ReaderChanged { .. } => Topic::Reader,
            Event::ExportProgress { .. }
            | Event::ExportDone { .. }
            | Event::ExportFailed { .. } => Topic::Exports,
            Event::ServerChanged { .. } => Topic::Server,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Limits and derived ids
// ---------------------------------------------------------------------------------------------

/// Longest course title in characters (Unicode scalar values) after trimming.
pub const TITLE_MAX: usize = 120;

/// Most stroke ids in one request.
pub const IDS_MAX: usize = 10_000;

/// Steps an undo journal keeps.
pub const UNDO_LIMIT: u16 = 200;

/// Days an item stays in the trash.
pub const TRASH_DAYS: u64 = 30;

/// Key-derivation context of a section's first page.
pub const FIRST_PAGE_CONTEXT: &str = "paigares v1 first page of section";

/// The first page of a section: BLAKE3(section ‖ 1) as a UUIDv8 (plan, "IDs"), so two devices
/// that open the same new section offline end up with one page. Every further page gets a
/// UUIDv7 from the session that writes its first stroke.
pub fn first_page_id(section: SectionId) -> DocId {
    DocId(Id::derive(
        FIRST_PAGE_CONTEXT,
        &[section.0.as_bytes(), &1u32.to_le_bytes()],
    ))
}

/// Checks a course title: trimmed, 1 to [`TITLE_MAX`] characters, no control characters.
/// Returns the trimmed title or the message key of the error.
pub fn check_title(title: &str) -> Result<&str, &'static str> {
    let t = title.trim();
    if t.is_empty() {
        Err("error.title_empty")
    } else if t.chars().count() > TITLE_MAX {
        Err("error.title_too_long")
    } else if t.chars().any(char::is_control) {
        Err("error.title_invalid")
    } else {
        Ok(t)
    }
}

// ---------------------------------------------------------------------------------------------
// The list
// ---------------------------------------------------------------------------------------------

/// Whether an operation reads or writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    /// Changes data; names its session.
    Command,
    /// Reads.
    Query,
}

/// One entry of the [`api!`] list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpInfo {
    /// The wire name, `noun.verb`.
    pub name: &'static str,
    /// Command or query.
    pub kind: OpKind,
    /// The request carries an ink batch next to its JSON arguments.
    pub bytes_in: bool,
    /// The response is an ink batch instead of JSON.
    pub bytes_out: bool,
    /// The command joins the session's undo journal.
    pub undo: bool,
}

/// A request type of the [`api!`] list.
pub trait Operation: Serialize + for<'de> Deserialize<'de> {
    /// The wire name.
    const NAME: &'static str;
    /// Its entry in [`OPS`].
    const INFO: OpInfo;
    /// What the core answers ([`Binary`] for an ink batch).
    type Response;
}

/// Why a call could not be decoded.
#[derive(Debug)]
pub enum CallError {
    /// No operation has this name.
    Unknown,
    /// The arguments do not fit the operation's request type.
    Args(String),
}

impl CallError {
    /// The API error for the UI: `not_implemented` for an unknown name, else `bad_request`.
    pub fn into_api_error(self, name: &str) -> ApiError {
        use crate::api::ErrorCode;
        match self {
            CallError::Unknown => ApiError::new(ErrorCode::NotImplemented)
                .with_key("error.unknown_command")
                .with_param("command", name),
            CallError::Args(reason) => ApiError::new(ErrorCode::BadRequest)
                .with_key("error.bad_arguments")
                .with_param("command", name)
                .with_param("reason", reason),
        }
    }
}

macro_rules! kind_of {
    (command) => {
        OpKind::Command
    };
    (command_bin) => {
        OpKind::Command
    };
    (query) => {
        OpKind::Query
    };
    (query_bin) => {
        OpKind::Query
    };
}

macro_rules! bytes_in {
    (command_bin) => {
        true
    };
    ($other:ident) => {
        false
    };
}

macro_rules! bytes_out {
    (query_bin) => {
        true
    };
    ($other:ident) => {
        false
    };
}

macro_rules! undo_flag {
    (undo) => {
        true
    };
    (no_undo) => {
        false
    };
}

/// The list of operations. Each line: kind, wire name, request type, response type, and whether
/// the command joins the undo journal. Doc comments go into the generated TypeScript.
macro_rules! api {
    ($( $(#[doc = $doc:literal])* $kind:ident $name:literal $req:ident => $res:ty, $undo:ident; )*) => {
        $(
            impl Operation for $req {
                const NAME: &'static str = $name;
                const INFO: OpInfo = OpInfo {
                    name: $name,
                    kind: kind_of!($kind),
                    bytes_in: bytes_in!($kind),
                    bytes_out: bytes_out!($kind),
                    undo: undo_flag!($undo),
                };
                type Response = $res;
            }
        )*

        /// Every operation of the contract, in the order of the list.
        pub const OPS: &[OpInfo] = &[$(<$req as Operation>::INFO),*];

        /// A decoded call: the request of one operation.
        #[derive(Clone, Debug, PartialEq)]
        #[allow(clippy::large_enum_variant)]
        pub enum Call {
            $(
                $(#[doc = $doc])*
                $req($req),
            )*
        }

        impl Call {
            /// Decodes the JSON arguments of the operation `name` (any serde deserializer, for
            /// example a `serde_json::Value`).
            pub fn decode<'de, D: serde::Deserializer<'de>>(
                name: &str,
                args: D,
            ) -> Result<Call, CallError> {
                match name {
                    $($name => $req::deserialize(args)
                        .map(Call::$req)
                        .map_err(|e| CallError::Args(e.to_string())),)*
                    _ => Err(CallError::Unknown),
                }
            }

            /// The wire name.
            pub fn name(&self) -> &'static str {
                match self {
                    $(Call::$req(_) => $name,)*
                }
            }

            /// The operation's entry in [`OPS`].
            pub fn info(&self) -> OpInfo {
                match self {
                    $(Call::$req(_) => <$req as Operation>::INFO,)*
                }
            }
        }

        /// The list for the TypeScript generator: entry, doc text, request and response types.
        #[cfg(feature = "ts")]
        pub(crate) fn ts_entries(cfg: &ts_rs::Config) -> Vec<crate::codegen::Entry> {
            use ts_rs::TS;
            vec![$(crate::codegen::Entry {
                info: <$req as Operation>::INFO,
                doc: concat!($($doc, "\n",)*),
                req: <$req as TS>::name(cfg),
                res: <$res as TS>::name(cfg),
            }),*]
        }

        /// Visits every request and response type for the TypeScript generator.
        #[cfg(feature = "ts")]
        pub(crate) fn ts_visit(v: &mut impl ts_rs::TypeVisitor) {
            $( v.visit::<$req>(); v.visit::<$res>(); )*
        }
    };
}

api! {
    /// Opens an editing session for a window.
    command "session.open" SessionOpen => SessionOpened, no_undo;
    /// Closes a session and drops its journal.
    command "session.close" SessionClose => (), no_undo;

    /// Lists the courses.
    query "library.list" LibraryList => Library, no_undo;
    /// Creates a course with Vorlesung 1 and its first page.
    command "course.create" CourseCreate => CourseCreated, undo;
    /// Reads a course with its sections.
    query "course.get" CourseGet => Course, no_undo;
    /// Renames a course.
    command "course.rename" CourseRename => Applied, undo;
    /// Sets a course's paper.
    command "course.set_paper" CourseSetPaper => Applied, undo;
    /// Moves a course to the trash.
    command "course.trash" CourseTrash => Applied, undo;

    /// Creates the next lecture with its first page.
    command "section.create" SectionCreate => SectionCreated, undo;
    /// Moves a section to the trash.
    command "section.trash" SectionTrash => Applied, undo;

    /// Lists a section's pages in order.
    query "page.list" PageList => Pages, no_undo;
    /// Moves a page to the trash.
    command "page.trash" PageTrash => Applied, undo;

    /// Reads all ink of a page as an ink batch.
    query_bin "ink.page" InkPage => Binary, no_undo;
    /// Reads some strokes of a page as an ink batch.
    query_bin "ink.strokes" InkStrokes => Binary, no_undo;
    /// Adds strokes (ink batch), optionally creating the page.
    command_bin "ink.add" InkAdd => Applied, undo;
    /// Removes strokes and adds the pieces of a precise erase (ink batch).
    command_bin "ink.erase" InkErase => Applied, undo;
    /// Transforms strokes with a matrix.
    command "ink.transform" InkTransform => Applied, undo;
    /// Changes the colour of strokes.
    command "ink.restyle" InkRestyle => Applied, undo;
    /// Moves strokes to another page of the course.
    command "ink.move_to_page" InkMoveToPage => Applied, undo;

    /// Undoes the session's last step.
    command "edit.undo" Undo => UndoResult, no_undo;
    /// Redoes the session's last undone step.
    command "edit.redo" Redo => UndoResult, no_undo;

    /// Reads the preferences.
    query "prefs.get" PrefsGet => Prefs, no_undo;
    /// Changes some preferences.
    command "prefs.set" PrefsSet => Prefs, no_undo;

    /// Records the reading position of a window.
    command "position.set" PositionSet => (), no_undo;
    /// Reads the last reading position.
    query "position.last" PositionLast => LastPosition, no_undo;

    /// Lists the trash.
    query "trash.list" TrashList => Trash, no_undo;
    /// Restores an item from the trash.
    command "trash.restore" TrashRestore => Restored, undo;
    /// Deletes items from the trash for good.
    command "trash.purge" TrashPurge => Purged, no_undo;
    /// Empties the trash for good.
    command "trash.empty" TrashEmpty => Purged, no_undo;

    /// Imports notes of Paigares 0.3 (the version before the rebuild) from a folder and checks
    /// the result.
    command "import.legacy" ImportV03 => ImportReport, no_undo;

    /// Opens the system file dialog for a PDF and grants the chosen file to the caller's window.
    command "pdf.choose" PdfChoose => PdfChosen, no_undo;
    /// Checks a dropped file (by its grant) and answers its name and size.
    query "pdf.file" PdfFile => PdfFileInfo, no_undo;
    /// Reads bytes of a dropped file (by its grant), for pdf.js before the import.
    query_bin "pdf.read" PdfRead => Binary, no_undo;
    /// Imports a dropped PDF as slides: one page per PDF page, in a lecture.
    command "pdf.import" PdfImport => PdfImported, undo;
    /// Reads bytes of a stored blob (a PDF for pdf.js, an image).
    query_bin "blob.read" BlobRead => Binary, no_undo;
    /// Opens the system file dialog for an image and grants the chosen file to the caller's
    /// window.
    command "image.choose" ImageChoose => PdfChosen, no_undo;
    /// Adds a dropped or chosen image to a page.
    command "image.insert" ImageInsert => ImageInserted, undo;
    /// Lists the items (images) of a page.
    query "item.list" ItemList => PageItems, no_undo;
    /// Searches titles and PDF text.
    query "search.find" SearchFind => SearchResults, no_undo;
    /// Hands over the text of a PDF's pages for search.
    command "search.set_pdf_text" SearchSetPdfText => (), no_undo;
    /// Builds the search index again from the documents.
    command "search.rebuild" SearchRebuild => SearchRebuilt, no_undo;

    /// Reads the typeset document of a section: the Reinschrift panel.
    query "typeset.get" TypesetGet => Doc, no_undo;
    /// Confirms the reading a block shows (Übernehmen).
    command "reading.accept" ReadingAccept => Applied, undo;
    /// Corrects the reading of a block.
    command "reading.correct" ReadingCorrect => ReadingCorrected, undo;
    /// Applies a block's correction to the same wrong readings in the course.
    command "reading.correct_same" ReadingCorrectSame => ReadingCorrectedSame, undo;
    /// Sets the type a block is read as ("Lesen als…").
    command "reading.set_type" ReadingSetType => Applied, undo;
    /// Reads unreadable blocks again.
    command "reading.retry" ReadingRetry => (), no_undo;

    /// Asks who reads this device's handwriting right now.
    query "reader.status" ReaderStatusGet => ReaderStatus, no_undo;
    /// Downloads the model this device reads with.
    command "reader.download" ReaderDownload => (), no_undo;

    /// Asks what a section offers for export: its pages and the unchecked readings.
    query "export.info" ExportInfo => ExportOverview, no_undo;
    /// Asks where the file of an export goes (the system save dialog).
    command "export.choose" ExportChoose => ExportChosen, no_undo;
    /// Starts an export; events report its progress and end.
    command "export.run" ExportRun => ExportStarted, no_undo;
    /// Stops a running export.
    command "export.cancel" ExportCancel => (), no_undo;
    /// Reads bytes of a finished export kept in memory.
    query_bin "export.read" ExportRead => Binary, no_undo;

    /// Reads the device's home server and the state of the connection.
    query "server.status" ServerStatusGet => ServerStatus, no_undo;
    /// Asks the home server at an address who it is, before pairing.
    query "server.check" ServerCheck => ServerIdentity, no_undo;
    /// Pairs this device with a home server and starts to sync.
    command "server.connect" ServerConnect => ServerStatus, no_undo;
    /// Connects to the home server now instead of at the next try.
    command "server.retry" ServerRetry => ServerStatus, no_undo;
    /// Asks the home server for a pairing code to show.
    command "server.pair_code" ServerPairCode => PairCodeShown, no_undo;
    /// Lists the devices paired with the home server.
    query "server.devices" ServerDevices => PairedDevices, no_undo;
    /// Removes a device from the home server.
    command "server.revoke_device" ServerDeviceRevoke => PairedDevices, no_undo;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sid() -> SessionId {
        SessionId(Id::from_u128(7))
    }

    fn doc(n: u128) -> DocId {
        DocId(Id::from_u128(n))
    }

    #[test]
    fn names_are_unique_and_follow_noun_verb() {
        let mut names: Vec<_> = OPS.iter().map(|o| o.name).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n, "duplicate names");
        for op in OPS {
            let (noun, verb) = op.name.split_once('.').expect("noun.verb");
            assert!(!noun.is_empty() && !verb.is_empty());
            assert!(
                op.name
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c == b'.' || c == b'_')
            );
            // Bytes in only for commands, bytes out only for queries; queries never undo.
            assert!(!op.bytes_in || op.kind == OpKind::Command, "{}", op.name);
            assert!(!op.bytes_out || op.kind == OpKind::Query, "{}", op.name);
            assert!(!op.undo || op.kind == OpKind::Command, "{}", op.name);
        }
    }

    #[test]
    fn decode_by_name() {
        let call = Call::decode(
            "ink.transform",
            json!({"session": sid(), "page": doc(1), "ids": [], "matrix": [2, 0, 0, 2, 10, 0]}),
        )
        .unwrap();
        assert_eq!(call.name(), "ink.transform");
        assert!(call.info().undo);
        let Call::InkTransform(t) = call else {
            panic!("wrong variant")
        };
        assert_eq!(t.matrix, Matrix([2.0, 0.0, 0.0, 2.0, 10.0, 0.0]));

        assert!(matches!(
            Call::decode("ink.frobnicate", json!({})),
            Err(CallError::Unknown)
        ));
        let err = Call::decode("course.create", json!({"title": 3})).unwrap_err();
        let api = err.into_api_error("course.create");
        assert_eq!(api.code, crate::ErrorCode::BadRequest);
        assert_eq!(api.msg_key, "error.bad_arguments");
        let empty = Call::decode("library.list", json!({})).unwrap();
        assert_eq!(empty, Call::LibraryList(LibraryList {}));
    }

    #[test]
    fn wire_shapes() {
        let add = InkAdd {
            session: sid(),
            page: doc(2),
            new_page: None,
        };
        let v = serde_json::to_value(&add).unwrap();
        assert!(v.get("new_page").is_none());
        // Whole-stroke erase may leave out `parents`.
        let erase: InkErase =
            serde_json::from_value(json!({"session": sid(), "page": doc(2), "remove": []}))
                .unwrap();
        assert!(erase.parents.is_empty());
        assert_eq!(
            serde_json::to_value(LastPosition::default()).unwrap(),
            json!({})
        );

        assert_eq!(
            serde_json::to_value(PenColour::Highlighter(HighlighterId::Yellow)).unwrap(),
            json!({"highlighter": "yellow"})
        );
        assert_eq!(
            serde_json::to_value(Topic::Page { page: doc(3) }).unwrap(),
            json!({"topic": "page", "page": doc(3)})
        );
        assert_eq!(
            serde_json::to_value(TrashRef::Page { page: doc(3) }).unwrap(),
            json!({"kind": "page", "page": doc(3)})
        );
        assert_eq!(
            serde_json::to_value(Location::Library).unwrap(),
            json!({"at": "library"})
        );
        let ev = Event::InkChanged {
            session: Some(sid()),
            delta: InkDelta {
                page: doc(3),
                rev: 9,
                upserted: vec![StrokeId(Id::from_u128(5))],
                removed: vec![],
            },
        };
        let v = serde_json::to_value(&ev).unwrap();
        assert_eq!(v["type"], "ink_changed");
        assert_eq!(v["delta"]["rev"], 9);
        assert_eq!(ev.topic(), Topic::Page { page: doc(3) });
        assert_eq!(
            serde_json::to_value(Event::LibraryChanged).unwrap(),
            json!({"type": "library_changed"})
        );
        let back: Event = serde_json::from_value(v).unwrap();
        assert_eq!(back, ev);
        // A course change names the session that caused it, or nobody.
        let own = Event::CourseChanged {
            course: doc(3),
            session: Some(sid()),
        };
        let v = serde_json::to_value(&own).unwrap();
        assert_eq!(v["type"], "course_changed");
        assert_eq!(v["session"], serde_json::to_value(sid()).unwrap());
        assert_eq!(own.topic(), Topic::Course { course: doc(3) });
        assert_eq!(serde_json::from_value::<Event>(v).unwrap(), own);
        let nobody = Event::CourseChanged {
            course: doc(3),
            session: None,
        };
        let v = serde_json::to_value(&nobody).unwrap();
        assert!(v.get("session").is_none());
        assert_eq!(serde_json::from_value::<Event>(v).unwrap(), nobody);
    }

    #[test]
    fn prefs_defaults_and_patch() {
        let mut prefs = Prefs::default();
        assert_eq!(prefs.pen.style().tool, Tool::Fountain);
        assert_eq!(prefs.highlighter.style().tool, Tool::Highlighter);
        let patch: PrefsSet =
            serde_json::from_value(json!({"handedness": "left", "language": "en"})).unwrap();
        patch.apply(&mut prefs);
        assert_eq!(prefs.handedness, Handedness::Left);
        assert_eq!(prefs.language, Language::En);
        assert_eq!(prefs.appearance, Appearance::Auto);
        assert_eq!(prefs.reader, ReadingRoute::Auto);
        assert_eq!(prefs.typeset_view, TypesetView::Auto);
        assert_eq!(prefs.export_format, ExportFormat::StudyPdf);
        let patch: PrefsSet = serde_json::from_value(
            json!({"reader": "off", "typeset_view": "full", "export_format": "png"}),
        )
        .unwrap();
        patch.apply(&mut prefs);
        assert_eq!(prefs.reader, ReadingRoute::Off);
        assert_eq!(prefs.typeset_view, TypesetView::Full);
        assert_eq!(prefs.export_format, ExportFormat::Png);
        assert_eq!(prefs.handedness, Handedness::Left, "absent fields stay");
        let v = serde_json::to_value(&prefs).unwrap();
        assert_eq!(v["appearance"], "auto");
        assert_eq!(
            v["gestures"],
            json!({"two_finger_undo": true, "barrel_erase": true})
        );
        let round: Prefs = serde_json::from_value(serde_json::to_value(&prefs).unwrap()).unwrap();
        assert_eq!(round, prefs);
    }

    #[test]
    fn the_four_saved_pens_become_the_stift_and_the_textmarker() {
        let preset = |tool, colour, width| PenPreset {
            tool,
            colour,
            width,
        };
        let ink = |i| PenColour::Ink(i);
        let hl = |h| PenColour::Highlighter(h);
        // Test 1's defaults: Füller Tinte, gelber Marker, blauer Füller, roter Kugelschreiber.
        let defaults = [
            preset(Tool::Fountain, ink(InkId::Ink), 240),
            preset(Tool::Highlighter, hl(HighlighterId::Yellow), 2400),
            preset(Tool::Fountain, ink(InkId::Blue), 240),
            preset(Tool::Ballpoint, ink(InkId::Red), 160),
        ];
        assert_eq!(
            pens_from_presets(&defaults),
            (Some(Pen::default()), Some(Highlighter::default()))
        );
        // The first that is not a Marker, the first Marker; a preset whose colour does not fit
        // its tool is skipped.
        let changed = [
            preset(Tool::Highlighter, hl(HighlighterId::Pink), 3000),
            preset(Tool::Pencil, hl(HighlighterId::Green), 200),
            preset(Tool::Pencil, ink(InkId::Grey), 300),
            preset(Tool::Highlighter, hl(HighlighterId::Blue), 1200),
        ];
        assert_eq!(
            pens_from_presets(&changed),
            (
                Some(Pen {
                    kind: PenKind::Pencil,
                    ink: InkId::Grey,
                    width: 300,
                }),
                Some(Highlighter {
                    colour: HighlighterId::Pink,
                    width: 3000,
                })
            )
        );
        // No Marker among them: the Textmarker keeps its default; no pen at all: the Stift does.
        let no_marker = [preset(Tool::Ballpoint, ink(InkId::Red), 160); 4];
        assert_eq!(
            pens_from_presets(&no_marker).1,
            None,
            "the Textmarker stays yellow"
        );
        let only_markers = [preset(Tool::Highlighter, hl(HighlighterId::Orange), 2000); 4];
        assert_eq!(pens_from_presets(&only_markers).0, None);
    }

    #[test]
    fn the_stift_and_the_textmarker_as_json_and_as_strokes() {
        let prefs = Prefs::default();
        let v = serde_json::to_value(&prefs).unwrap();
        assert_eq!(
            v["pen"],
            json!({"kind": "fountain", "ink": "ink", "width": 240})
        );
        assert_eq!(v["highlighter"], json!({"colour": "yellow", "width": 2400}));
        assert!(v.get("pens").is_none());
        let pencil = Pen {
            kind: PenKind::Pencil,
            ink: InkId::Violet,
            width: 200,
        };
        assert_eq!(
            pencil.style(),
            PenPreset {
                tool: Tool::Pencil,
                colour: PenColour::Ink(InkId::Violet),
                width: 200,
            }
        );
        assert_eq!(
            Highlighter::default().style().colour,
            PenColour::Highlighter(HighlighterId::Yellow)
        );
        for tool in Tool::ALL {
            match PenKind::of(tool) {
                Some(kind) => assert_eq!(kind.tool(), tool),
                None => assert_eq!(tool, Tool::Highlighter),
            }
        }
        // A Marker is no Stift kind: the core never receives one as the Stift.
        let marker: Result<PrefsSet, _> = serde_json::from_value(
            json!({"pen": {"kind": "highlighter", "ink": "ink", "width": 1}}),
        );
        assert!(marker.is_err());
    }

    #[test]
    fn test3_operations_and_events() {
        let by_name = |name: &str| OPS.iter().find(|o| o.name == name).copied().unwrap();
        for name in [
            "reading.accept",
            "reading.correct",
            "reading.correct_same",
            "reading.set_type",
        ] {
            let op = by_name(name);
            assert!(op.undo && op.kind == OpKind::Command, "{name}");
        }
        for name in [
            "reading.retry",
            "reader.download",
            "export.choose",
            "export.run",
            "export.cancel",
        ] {
            let op = by_name(name);
            assert!(!op.undo && op.kind == OpKind::Command, "{name}");
        }
        for name in ["typeset.get", "reader.status", "export.info", "export.read"] {
            assert_eq!(by_name(name).kind, OpKind::Query, "{name}");
        }
        assert!(by_name("export.read").bytes_out);

        let call = Call::decode(
            "reading.correct",
            json!({"session": sid(), "page": doc(1), "anchor": StrokeId(Id::from_u128(5)), "text": "x^2"}),
        )
        .unwrap();
        assert!(matches!(call, Call::ReadingCorrect(ref c) if c.text == "x^2"));
        assert!(matches!(
            Call::decode("reading.correct", json!({"session": sid(), "page": doc(1)})),
            Err(CallError::Args(_))
        ));
        assert_eq!(
            Call::decode("reader.status", json!({})).unwrap(),
            Call::ReaderStatusGet(ReaderStatusGet {})
        );

        let section = SectionId(Id::from_u128(4));
        let ev = Event::ReadingsChanged {
            course: doc(1),
            section,
            page: doc(2),
            session: None,
        };
        let v = serde_json::to_value(&ev).unwrap();
        assert_eq!(v["type"], "readings_changed");
        assert!(v.get("session").is_none());
        assert_eq!(ev.topic(), Topic::Course { course: doc(1) });
        assert_eq!(serde_json::from_value::<Event>(v).unwrap(), ev);

        let ev = Event::ReaderChanged {
            status: ReaderStatus::Starting,
        };
        assert_eq!(
            serde_json::to_value(&ev).unwrap(),
            json!({"type": "reader_changed", "status": {"state": "starting"}})
        );
        assert_eq!(ev.topic(), Topic::Reader);
        assert_eq!(
            serde_json::to_value(Topic::Reader).unwrap(),
            json!({"topic": "reader"})
        );

        let job = JobId(Id::from_u128(8));
        let ev = Event::ExportProgress {
            job,
            done: 4,
            total: 12,
        };
        assert_eq!(
            serde_json::to_value(&ev).unwrap(),
            json!({"type": "export_progress", "job": job, "done": 4, "total": 12})
        );
        assert_eq!(ev.topic(), Topic::Exports);
        let ev = Event::ExportFailed {
            job,
            format: ExportFormat::StudyPdf,
            reason: ExportFailure::Typeset,
            error: ApiError::new(crate::ErrorCode::Internal),
        };
        let v = serde_json::to_value(&ev).unwrap();
        assert_eq!(v["reason"], "typeset");
        assert_eq!(ev.topic(), Topic::Exports);
        assert_eq!(serde_json::from_value::<Event>(v).unwrap(), ev);
        let ev = Event::ExportDone {
            job,
            format: ExportFormat::Png,
            name: "Analysis, Vorlesung 2, Seiten.zip".to_owned(),
            pages: 3,
            skipped: vec![],
            size: 912_344,
        };
        assert_eq!(serde_json::to_value(&ev).unwrap()["type"], "export_done");
        assert_eq!(ev.topic(), Topic::Exports);
    }

    #[test]
    fn matrix_composition() {
        let scale = Matrix([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
        let shift = Matrix([1.0, 0.0, 0.0, 1.0, 10.0, 5.0]);
        // Scale first, then shift: (1, 1) -> (2, 2) -> (12, 7).
        let m = shift.after(scale);
        let [a, b, c, d, e, f] = m.0;
        assert_eq!((a * 1.0 + c * 1.0 + e, b * 1.0 + d * 1.0 + f), (12.0, 7.0));
        assert_eq!(Matrix::IDENTITY.after(m), m);
        assert!(m.is_valid());
        assert!(!Matrix([0.0; 6]).is_valid());
        assert!(!Matrix([f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0]).is_valid());
    }

    #[test]
    fn first_page_is_derived() {
        let section = SectionId(Id::v7(1_797_400_000_000, [3; 10]));
        let a = first_page_id(section);
        assert_eq!(a, first_page_id(section));
        assert_eq!(a.0.version(), 8);
        assert_ne!(
            a,
            first_page_id(SectionId(Id::v7(1_797_400_000_000, [4; 10])))
        );
    }

    #[test]
    fn titles() {
        assert_eq!(
            check_title("  Theoretische Informatik "),
            Ok("Theoretische Informatik")
        );
        assert_eq!(check_title("   "), Err("error.title_empty"));
        assert_eq!(check_title(&"x".repeat(121)), Err("error.title_too_long"));
        assert_eq!(check_title(&"ä".repeat(120)), Ok("ä".repeat(120).as_str()));
        assert_eq!(check_title("a\u{7}b"), Err("error.title_invalid"));
    }
}
