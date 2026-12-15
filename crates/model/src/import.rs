//! The 0.3 import (`import.legacy`): the command and its report.
//!
//! The report names every deviation by position only: the notebook's index in the import order
//! (live notebooks as 0.3 listed them, newest change first, then the 0.3 trash by folder name),
//! the page's index in its notebook (pages in 0.3's order, then the removed pages of
//! `pages/.deleted` by file name) and the stroke's index in the page's 0.3 stroke list. It never
//! holds note content: no titles, folder names, file names or coordinates.

use serde::{Deserialize, Serialize};

use crate::id::SessionId;

/// Imports the Paigares 0.3 notes under `root` (a `~/Paigares` folder or the data folder of a
/// 0.3 hub) and checks the result against them. 0.3 is only read. Each notebook is imported
/// once: the library notes it in the same change that writes its course, so running the import
/// again skips it (whatever the user has removed since stays removed) and imports only new
/// notebooks. Ids are derived from the 0.3 data (ADR-0029). Not part of the undo journal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImportV03 {
    /// The session.
    pub session: SessionId,
    /// The 0.3 folder: notebooks in `<slug>/`, deleted notebooks in `.trash/`.
    pub root: String,
}

/// What the import did and how the result compares with the 0.3 data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImportReport {
    /// True when no deviation has the severity `error`: nothing was lost, moved or changed
    /// beyond the documented mapping.
    pub ok: bool,
    /// The counts.
    pub counts: ImportCounts,
    /// Every deviation, in the order of notebook, page and stroke.
    pub deviations: Vec<Deviation>,
}

/// Counts of the import. "Source" counts what 0.3 holds and could be read; the others what the
/// result holds or what this run created.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ImportCounts {
    /// Notebooks read (live and trashed) and imported by this run; the counts below cover only
    /// these.
    pub notebooks: u32,
    /// Notebooks read but skipped: an earlier run imported them.
    pub notebooks_skipped: u32,
    /// Of these, notebooks in the 0.3 trash; they become courses in the trash.
    pub notebooks_trashed: u32,
    /// Pages read (live and removed).
    pub pages: u32,
    /// Of these, removed pages (`pages/.deleted`); they become pages in the trash.
    pub pages_removed: u32,
    /// 0.3 strokes read.
    pub strokes: u32,
    /// Points of those strokes.
    pub points: u64,
    /// Strokes in format v1 the result holds for them (a split stroke counts once per part).
    pub strokes_v1: u32,
    /// Pages with a PDF background.
    pub backgrounds: u32,
    /// Courses this run created; 0 when the import ran before.
    pub created_courses: u32,
    /// Pages this run created.
    pub created_pages: u32,
    /// Strokes this run wrote.
    pub created_strokes: u32,
    /// Blobs this run stored.
    pub created_blobs: u32,
}

/// How much a deviation matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Severity {
    /// The documented mapping from 0.3 to v1 changed something on purpose (a colour to the
    /// nearest ink, per-page paper, a long stroke split).
    Info,
    /// The 0.3 data itself is broken here; there was nothing to import.
    Source,
    /// The result differs from the 0.3 data: something was lost, moved or changed.
    Error,
}

/// What differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DeviationKind {
    // The 0.3 data (severity source).
    /// `notebook.json` is missing, not a regular file or not a JSON object.
    NotebookUnreadable,
    /// A page file is not a regular file or not a JSON object.
    PageUnreadable,
    /// The page order names a page without a file.
    PageFileMissing,
    /// A stroke has no points.
    StrokeEmpty,
    /// A stroke has a point that is not a number within the page range.
    StrokeCoordinate,
    /// A page's background names a PDF that is not in `files/`.
    BackgroundFileMissing,
    /// A page's background is not `{file, page, w, h}` with a size that makes a valid page
    /// rectangle.
    BackgroundInvalid,

    // The mapping (severity info).
    /// The title was not a valid course title (empty, too long, control characters) and was
    /// cleaned.
    TitleChanged,
    /// A stroke longer than 65,535 points became several v1 strokes.
    StrokeSplit,
    /// The stroke's colour is not one of 0.3's own; it became the nearest ink or highlighter.
    ColourApproximated,
    /// The stroke's width was not a valid number; it got the tool's default.
    WidthDefault,
    /// The page's paper or format differs from its notebook's; v1 has paper per course.
    PaperDiffers,
    /// An earlier run imported the notebook; this one skipped it and did not compare it.
    NotebookSkipped,
    /// The page is too large to draw for the image comparison; every other check ran.
    ImageSkipped,

    // Left out by the importer's own rules (severity error): the notebook is neither written
    // nor marked as imported, so a later run can take it.
    /// The notebook's folder, or a folder inside it (`pages/`, the removed pages, `files/`), is
    /// a link; the importer follows none below the 0.3 folder. A linked trash folder is one
    /// such deviation for all its notebooks.
    NotebookLinked,
    /// A file of the notebook (at `page`, if it is a page or its PDF) is larger than the
    /// importer reads (`paigares_import_v03::source`), or the run reached its total.
    FileTooLarge,

    // The result (severity error).
    /// The course of a notebook is not in the library (or not in the trash when it should be).
    CourseLost,
    /// Courses are not in 0.3's order.
    CourseOrder,
    /// The course's title differs.
    TitleDiffers,
    /// A page is not in its course (or not in the trash when it should be).
    PageLost,
    /// Pages are not in 0.3's order.
    PageOrder,
    /// A stroke is missing from its page.
    StrokeLost,
    /// The page holds a stroke 0.3 does not have.
    StrokeExtra,
    /// Strokes are not in 0.3's order.
    StrokeOrder,
    /// A point is further from 0.3's than the quantisation allows, or points are missing.
    PointMoved,
    /// A point's pressure differs by more than the quantisation allows.
    PressureChanged,
    /// The tool differs from the mapping.
    ToolChanged,
    /// The colour differs from the mapping.
    ColourChanged,
    /// The width differs from the mapping.
    WidthChanged,
    /// The page's PDF background is missing, or its blob is not stored.
    BackgroundLost,
    /// The page rendered from the result differs from the page rendered from 0.3.
    ImageDiffers,
}

impl DeviationKind {
    /// How much this kind of deviation matters.
    pub const fn severity(self) -> Severity {
        use DeviationKind::*;
        match self {
            NotebookUnreadable
            | PageUnreadable
            | PageFileMissing
            | StrokeEmpty
            | StrokeCoordinate
            | BackgroundFileMissing
            | BackgroundInvalid => Severity::Source,
            TitleChanged | StrokeSplit | ColourApproximated | WidthDefault | PaperDiffers
            | NotebookSkipped | ImageSkipped => Severity::Info,
            NotebookLinked | FileTooLarge | CourseLost | CourseOrder | TitleDiffers | PageLost
            | PageOrder | StrokeLost | StrokeExtra | StrokeOrder | PointMoved | PressureChanged
            | ToolChanged | ColourChanged | WidthChanged | BackgroundLost | ImageDiffers => {
                Severity::Error
            }
        }
    }

    /// The wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            DeviationKind::NotebookUnreadable => "notebook_unreadable",
            DeviationKind::PageUnreadable => "page_unreadable",
            DeviationKind::PageFileMissing => "page_file_missing",
            DeviationKind::StrokeEmpty => "stroke_empty",
            DeviationKind::StrokeCoordinate => "stroke_coordinate",
            DeviationKind::BackgroundFileMissing => "background_file_missing",
            DeviationKind::BackgroundInvalid => "background_invalid",
            DeviationKind::TitleChanged => "title_changed",
            DeviationKind::StrokeSplit => "stroke_split",
            DeviationKind::ColourApproximated => "colour_approximated",
            DeviationKind::WidthDefault => "width_default",
            DeviationKind::PaperDiffers => "paper_differs",
            DeviationKind::NotebookSkipped => "notebook_skipped",
            DeviationKind::ImageSkipped => "image_skipped",
            DeviationKind::NotebookLinked => "notebook_linked",
            DeviationKind::FileTooLarge => "file_too_large",
            DeviationKind::CourseLost => "course_lost",
            DeviationKind::CourseOrder => "course_order",
            DeviationKind::TitleDiffers => "title_differs",
            DeviationKind::PageLost => "page_lost",
            DeviationKind::PageOrder => "page_order",
            DeviationKind::StrokeLost => "stroke_lost",
            DeviationKind::StrokeExtra => "stroke_extra",
            DeviationKind::StrokeOrder => "stroke_order",
            DeviationKind::PointMoved => "point_moved",
            DeviationKind::PressureChanged => "pressure_changed",
            DeviationKind::ToolChanged => "tool_changed",
            DeviationKind::ColourChanged => "colour_changed",
            DeviationKind::WidthChanged => "width_changed",
            DeviationKind::BackgroundLost => "background_lost",
            DeviationKind::ImageDiffers => "image_differs",
        }
    }
}

/// One deviation, named by position only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Deviation {
    /// The notebook's index in the import order, from 0.
    pub notebook: u32,
    /// The page's index in its notebook, from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// The stroke's index in the page's 0.3 stroke list, from 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<u32>,
    /// What differs.
    pub kind: DeviationKind,
    /// How much it matters.
    pub severity: Severity,
}

impl Deviation {
    /// A deviation of `kind` at the given place; the severity follows from the kind.
    pub fn new(
        kind: DeviationKind,
        notebook: u32,
        page: Option<u32>,
        stroke: Option<u32>,
    ) -> Deviation {
        Deviation {
            notebook,
            page,
            stroke,
            kind,
            severity: kind.severity(),
        }
    }
}

impl ImportReport {
    /// Sorts the deviations by place and sets `ok`.
    pub fn finish(&mut self) {
        self.deviations
            .sort_unstable_by_key(|d| (d.notebook, d.page, d.stroke, d.kind));
        self.deviations.dedup();
        self.ok = !self
            .deviations
            .iter()
            .any(|d| d.severity == Severity::Error);
    }

    /// A short text for people: the counts and one line per deviation, positions counted from 1.
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let c = &self.counts;
        let mut out = String::new();
        let _ = writeln!(
            out,
            "Paigares 0.3 import: {}",
            if self.ok { "ok" } else { "DEVIATIONS" }
        );
        let _ = writeln!(
            out,
            "notebooks {} (trashed {}), pages {} (removed {}), strokes {} ({} in v1), points {}, PDF backgrounds {}",
            c.notebooks,
            c.notebooks_trashed,
            c.pages,
            c.pages_removed,
            c.strokes,
            c.strokes_v1,
            c.points,
            c.backgrounds
        );
        let _ = writeln!(
            out,
            "created this run: courses {}, pages {}, strokes {}, blobs {}; skipped notebooks {}",
            c.created_courses,
            c.created_pages,
            c.created_strokes,
            c.created_blobs,
            c.notebooks_skipped
        );
        for d in &self.deviations {
            let _ = write!(
                out,
                "{:?} {}: notebook {}",
                d.severity,
                d.kind.as_str(),
                d.notebook + 1
            );
            if let Some(p) = d.page {
                let _ = write!(out, ", page {}", p + 1);
            }
            if let Some(s) = d.stroke {
                let _ = write!(out, ", stroke {}", s + 1);
            }
            out.push('\n');
        }
        out
    }
}
