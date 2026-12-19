//! The 0.3 data mapped to the 1.0 model, ready for the core to write.
//!
//! - A notebook becomes a course with one lecture ("Vorlesung 1") that holds its pages in 0.3's
//!   order; removed pages follow in the trash, and a notebook of the 0.3 trash becomes a course
//!   in the trash.
//! - The course's last change is 0.3's `modified`, made strictly decreasing along 0.3's list,
//!   so the library shows the courses in 0.3's order (it sorts by last change).
//! - Paper and format come from the notebook's settings; v1 has paper per course, so a page
//!   with other paper is noted.
//! - A PDF background is stored as a blob under its BLAKE3 hash and drawn over the page's full
//!   width, keeping the PDF page's aspect ratio, as 0.3 drew it. One whose rectangle a page
//!   would reject on load (`paigares_doc::page::background_valid`) is left out and reported.
//! - Every title is one `course.rename` accepts: 0.3's title cleaned, else the folder name
//!   cleaned, else [`FALLBACK_TITLE`].

use std::path::PathBuf;

use paigares_model::import::{Deviation, DeviationKind};
use paigares_model::ops::{PageBackground, PageRect, Paper, TITLE_MAX, check_title};
use paigares_model::{DocId, PaperFormat, PaperPattern, SectionId, StrokeId};

use crate::source::{Notebook, Page, Root};
use crate::{convert_stroke, ids};

/// Everything to import.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// The notebooks that could be read, in the report's order.
    pub notebooks: Vec<PlannedNotebook>,
    /// What the mapping changed and what the 0.3 data lacks (severities info and source).
    pub deviations: Vec<Deviation>,
}

/// A notebook as a course.
#[derive(Clone, Debug)]
pub struct PlannedNotebook {
    /// Its index in the report.
    pub index: u32,
    /// The course.
    pub course: DocId,
    /// Its one lecture.
    pub section: SectionId,
    /// The title, valid for a course.
    pub title: String,
    /// The course's paper.
    pub paper: Paper,
    /// In the trash.
    pub trashed: bool,
    /// Created, in ms since the Unix epoch.
    pub created: u64,
    /// Last change, in ms since the Unix epoch.
    pub updated: u64,
    /// The pages, live ones first, each with its index in the report.
    pub pages: Vec<PlannedPage>,
}

/// A page.
#[derive(Clone, Debug)]
pub struct PlannedPage {
    /// Its index in the report.
    pub index: u32,
    /// The page document.
    pub id: DocId,
    /// Its place in the lecture, from 1.
    pub order: u32,
    /// A removed page: it goes to the trash.
    pub removed: bool,
    /// The PDF and its background.
    pub background: Option<(PathBuf, PageBackground)>,
    /// The text lines of the PDF page, for search (0.3's `bgIndex`).
    pub bg_text: Vec<(String, [i32; 4])>,
    /// The v1 strokes in drawing order.
    pub strokes: Vec<PlannedStroke>,
}

/// One v1 stroke.
#[derive(Clone, Debug)]
pub struct PlannedStroke {
    /// Its index in the 0.3 page.
    pub source: u32,
    /// Its id.
    pub id: StrokeId,
    /// Format v1.
    pub bytes: Vec<u8>,
}

/// The course paper of a notebook.
pub fn paper(paper: &str, format: &str) -> Paper {
    Paper {
        pattern: match paper {
            "lined" => PaperPattern::Lined,
            "dotted" => PaperPattern::Dotted,
            "blank" => PaperPattern::Blank,
            _ => PaperPattern::Grid,
        },
        format: if format == "endless" {
            PaperFormat::Endless
        } else {
            PaperFormat::A4
        },
    }
}

/// The title of a notebook when neither its title nor its folder name makes one.
pub const FALLBACK_TITLE: &str = "Paigares 0.3";

/// A valid course title from a 0.3 title: control characters become spaces, the rest is
/// trimmed and cut at [`TITLE_MAX`] characters; an empty one becomes the folder name, cleaned
/// the same way, and an empty folder name [`FALLBACK_TITLE`]. The answer always passes
/// [`check_title`].
pub fn clean_title(title: &str, folder: &str) -> String {
    let clean = |t: &str| {
        let spaced: String = t
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let cut: String = spaced.trim().chars().take(TITLE_MAX).collect();
        let cut = cut.trim().to_owned();
        (check_title(&cut) == Ok(cut.as_str())).then_some(cut)
    };
    clean(title)
        .or_else(|| clean(folder))
        .unwrap_or_else(|| FALLBACK_TITLE.to_owned())
}

/// The folder name of a notebook key (`slug` or `.trash/<name>`).
pub fn folder(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// The background of a page, when its rectangle is one a page accepts on load.
pub fn background_of(bg: &crate::source::Background) -> Option<PageBackground> {
    let planned = PageBackground {
        blob: bg.hash,
        page: bg.page,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: bg.height() as f32,
        },
    };
    paigares_doc::page::background_valid(&planned).then_some(planned)
}

/// Maps the folder. `now` stands in for a missing `modified`.
pub fn plan(root: &Root, now: u64) -> Plan {
    let mut out = Plan::default();
    let mut last_updated: Option<u64> = None;
    for (i, nb) in root.notebooks.iter().enumerate() {
        let index = i as u32;
        if nb.unreadable {
            out.deviations.push(Deviation::new(
                DeviationKind::NotebookUnreadable,
                index,
                None,
                None,
            ));
            continue;
        }
        let mut updated = nb.modified.unwrap_or(now);
        if !nb.trashed {
            // Strictly decreasing along 0.3's list, so the library keeps its order.
            if let Some(prev) = last_updated {
                updated = updated.min(prev.saturating_sub(1));
            }
            last_updated = Some(updated);
        }
        // Skipped and left-out notebooks keep their place in the order above, so the others get
        // the same last change on every run.
        if nb.skipped {
            out.deviations.push(Deviation::new(
                DeviationKind::NotebookSkipped,
                index,
                None,
                None,
            ));
            continue;
        }
        if let Some((kind, page)) = nb.left_out {
            out.deviations.push(Deviation::new(kind, index, page, None));
            continue;
        }
        let created = nb.created.unwrap_or(updated).min(updated);
        out.notebooks.push(plan_notebook(
            nb,
            index,
            created,
            updated,
            &mut out.deviations,
        ));
    }
    out
}

fn plan_notebook(
    nb: &Notebook,
    index: u32,
    created: u64,
    updated: u64,
    deviations: &mut Vec<Deviation>,
) -> PlannedNotebook {
    let title = clean_title(&nb.title, folder(&nb.key));
    if title != nb.title {
        deviations.push(Deviation::new(
            DeviationKind::TitleChanged,
            index,
            None,
            None,
        ));
    }
    let mut pages = Vec::new();
    let mut order = 0u32;
    for (p, page) in nb.pages.iter().enumerate() {
        let at = Some(p as u32);
        if let Some(problem) = page.problem {
            deviations.push(Deviation::new(problem, index, at, None));
            continue;
        }
        order += 1;
        pages.push(plan_page(nb, page, index, p as u32, order, deviations));
    }
    PlannedNotebook {
        index,
        course: ids::notebook(&nb.key),
        section: ids::section(&nb.key),
        title,
        paper: paper(&nb.paper, &nb.format),
        trashed: nb.trashed,
        created,
        updated,
        pages,
    }
}

fn plan_page(
    nb: &Notebook,
    page: &Page,
    notebook: u32,
    index: u32,
    order: u32,
    deviations: &mut Vec<Deviation>,
) -> PlannedPage {
    let at = Some(index);
    if let Some(problem) = page.bg_problem {
        deviations.push(Deviation::new(problem, notebook, at, None));
    }
    // A PDF page has no paper of its own (0.3 drew none under it).
    if page.bg.is_none() && (page.paper != nb.paper || page.format != nb.format) {
        deviations.push(Deviation::new(
            DeviationKind::PaperDiffers,
            notebook,
            at,
            None,
        ));
    }
    let background = page.bg.as_ref().and_then(|bg| match background_of(bg) {
        Some(planned) => Some((bg.file.clone(), planned)),
        None => {
            deviations.push(Deviation::new(
                DeviationKind::BackgroundInvalid,
                notebook,
                at,
                None,
            ));
            None
        }
    });
    let mut strokes = Vec::new();
    let mut seen: std::collections::HashMap<i64, u32> = std::collections::HashMap::new();
    for (s, stroke) in page.strokes.iter().enumerate() {
        let here = Some(s as u32);
        let occurrence = {
            let n = seen.entry(stroke.id).or_default();
            *n += 1;
            *n - 1
        };
        match convert_stroke(stroke) {
            Err(kind) => deviations.push(Deviation::new(kind, notebook, at, here)),
            Ok(converted) => {
                for kind in converted.notes {
                    deviations.push(Deviation::new(kind, notebook, at, here));
                }
                for (part, v1) in converted.parts.iter().enumerate() {
                    // Strokes that convert always encode: the converter keeps every field in
                    // range. One that did not would be a bug, and the verification reports it
                    // as lost.
                    let Ok(bytes) = paigares_ink::encode(v1) else {
                        continue;
                    };
                    let id = ids::stroke(
                        &nb.key,
                        &page.key,
                        stroke.id,
                        occurrence,
                        part as u32,
                        strokes.len() as u64,
                    );
                    strokes.push(PlannedStroke {
                        source: s as u32,
                        id,
                        bytes,
                    });
                }
            }
        }
    }
    PlannedPage {
        index,
        id: ids::page(&nb.key, &page.key),
        order,
        removed: page.removed,
        bg_text: if background.is_some() {
            page.bg_text.clone()
        } else {
            Vec::new()
        },
        background,
        strokes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_cleaned() {
        assert_eq!(clean_title("  Algo\u{7}rithmen ", "x"), "Algo rithmen");
        assert_eq!(clean_title("   ", "algo"), "algo");
        assert_eq!(clean_title("   ", " \u{7} "), FALLBACK_TITLE);
        assert_eq!(
            clean_title(&"ä".repeat(200), "x").chars().count(),
            TITLE_MAX
        );
    }

    #[test]
    fn papers() {
        assert_eq!(paper("lined", "endless").pattern, PaperPattern::Lined);
        assert_eq!(paper("grid", "endless").format, PaperFormat::Endless);
        assert_eq!(paper("anything", "a4"), Paper::default());
    }
}
