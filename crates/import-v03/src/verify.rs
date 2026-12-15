//! Compares the result of an import with the 0.3 data it came from.
//!
//! The rules are fixed and independent of how the import wrote the data:
//! - every readable notebook is a course (in the trash exactly when it was in 0.3's), with the
//!   mapped title, and the live ones are in 0.3's order in the library;
//! - every readable page is in its course's lecture, in 0.3's order, in the trash exactly when
//!   0.3 had removed it;
//! - every stroke that 0.3 could draw is on its page (split strokes as their parts), in 0.3's
//!   order, nothing else is; tool, colour and width are the mapped ones; every point is within
//!   the quantisation (0.025 units, pressure 1/2046) of 0.3's;
//! - every PDF background is on its page with the PDF's hash, and the blob is stored;
//! - every page drawn from the result is the same image as drawn from 0.3 ([`raster`]); a page
//!   too large to draw within [`raster::MAX_PAGE_WORK`] is reported as not compared.
//!
//! Notebooks an earlier run imported ([`ResultView::skipped`]) are not compared: the user may
//! have changed them since. They are reported as skipped.
//!
//! Strokes are matched by their identity ([`ids::identity`]), so a stroke at the wrong place is
//! reported as out of order, not as lost and extra.

use std::collections::{HashMap, HashSet};

use paigares_ink::quant::{from_pressure, from_quanta};
use paigares_ink::{MAX_POINTS, Stroke};
use paigares_model::import::{Deviation, DeviationKind, ImportCounts};
use paigares_model::ops::PageBackground;
use paigares_model::{DocId, StrokeId};

use crate::raster::{self, Line};
use crate::source::{self, Root};
use crate::{colour, convert_stroke, ids, plan};

/// Largest distance of a point from 0.3's after quantisation, in page units, with room for
/// floating point.
pub const POINT_TOLERANCE: f64 = 0.025 + 1e-9;
/// Largest pressure difference after quantisation to 10 bits.
pub const PRESSURE_TOLERANCE: f64 = 0.5 / 1023.0 + 1e-9;

/// What the core holds after the import, as its queries answer it.
#[derive(Clone, Debug, Default)]
pub struct ResultView {
    /// The courses of the library that are not in the trash, in the library's order.
    pub library: Vec<DocId>,
    /// Every course of this run, in the trash or not.
    pub courses: HashMap<DocId, ResultCourse>,
    /// The courses of notebooks an earlier run imported; this run skipped them.
    pub skipped: HashSet<DocId>,
}

/// A course in the result.
#[derive(Clone, Debug, Default)]
pub struct ResultCourse {
    /// Its title.
    pub title: String,
    /// In the trash.
    pub trashed: bool,
    /// The pages of the import's lecture in order, those in the trash included.
    pub pages: Vec<ResultPage>,
}

/// A page in the result.
#[derive(Clone, Debug, Default)]
pub struct ResultPage {
    /// The page.
    pub id: DocId,
    /// In the trash.
    pub trashed: bool,
    /// Its background.
    pub background: Option<PageBackground>,
    /// Whether the background's blob is stored.
    pub blob_stored: bool,
    /// Its strokes in drawing order (format v1).
    pub strokes: Vec<(StrokeId, Vec<u8>)>,
}

/// The counts of the 0.3 data and of the result.
pub fn counts(root: &Root, view: &ResultView) -> ImportCounts {
    let mut c = ImportCounts::default();
    for nb in root.notebooks.iter().filter(|n| !n.unreadable) {
        if view.skipped.contains(&ids::notebook(&nb.key)) {
            c.notebooks_skipped += 1;
            continue;
        }
        c.notebooks += 1;
        c.notebooks_trashed += u32::from(nb.trashed);
        let course = view.courses.get(&ids::notebook(&nb.key));
        for page in nb.pages.iter().filter(|p| p.problem.is_none()) {
            c.pages += 1;
            c.pages_removed += u32::from(page.removed);
            c.backgrounds += u32::from(page.bg.is_some());
            c.strokes += page.strokes.len() as u32;
            c.points += page.strokes.iter().map(|s| s.pts.len() as u64).sum::<u64>();
            let id = ids::page(&nb.key, &page.key);
            if let Some(p) = course.and_then(|c| c.pages.iter().find(|p| p.id == id)) {
                c.strokes_v1 += p.strokes.len() as u32;
            }
        }
    }
    c
}

/// Every deviation of the result from the 0.3 data (severity error), and the notebooks and
/// pages not compared (info).
pub fn verify(root: &Root, view: &ResultView) -> Vec<Deviation> {
    let mut out = Vec::new();
    let mut expected_order: Vec<(u32, DocId)> = Vec::new();
    for (i, nb) in root.notebooks.iter().enumerate() {
        let index = i as u32;
        if nb.unreadable {
            continue;
        }
        let id = ids::notebook(&nb.key);
        if view.skipped.contains(&id) {
            out.push(Deviation::new(
                DeviationKind::NotebookSkipped,
                index,
                None,
                None,
            ));
            continue;
        }
        let Some(course) = view.courses.get(&id).filter(|c| c.trashed == nb.trashed) else {
            out.push(Deviation::new(DeviationKind::CourseLost, index, None, None));
            continue;
        };
        if !nb.trashed {
            expected_order.push((index, id));
        }
        if course.title != plan::clean_title(&nb.title, plan::folder(&nb.key)) {
            out.push(Deviation::new(
                DeviationKind::TitleDiffers,
                index,
                None,
                None,
            ));
        }
        verify_pages(nb, index, course, &mut out);
    }
    // The live courses in the library's order, only those of this import.
    let mut position: HashMap<DocId, usize> = HashMap::new();
    for (i, id) in view.library.iter().enumerate() {
        position.insert(*id, i);
    }
    let mut last = None;
    for (index, id) in expected_order {
        match position.get(&id) {
            None => out.push(Deviation::new(DeviationKind::CourseLost, index, None, None)),
            Some(&p) => {
                if last.is_some_and(|l| p < l) {
                    out.push(Deviation::new(
                        DeviationKind::CourseOrder,
                        index,
                        None,
                        None,
                    ));
                }
                last = Some(p);
            }
        }
    }
    out
}

fn verify_pages(
    nb: &source::Notebook,
    notebook: u32,
    course: &ResultCourse,
    out: &mut Vec<Deviation>,
) {
    let mut last = None;
    for (p, page) in nb.pages.iter().enumerate() {
        if page.problem.is_some() {
            continue;
        }
        let at = Some(p as u32);
        let id = ids::page(&nb.key, &page.key);
        let Some((pos, result)) = course
            .pages
            .iter()
            .enumerate()
            .find(|(_, r)| r.id == id)
            .filter(|(_, r)| r.trashed == page.removed)
        else {
            out.push(Deviation::new(DeviationKind::PageLost, notebook, at, None));
            continue;
        };
        if last.is_some_and(|l| pos < l) {
            out.push(Deviation::new(DeviationKind::PageOrder, notebook, at, None));
        }
        last = Some(pos);
        verify_background(page, result, notebook, p as u32, out);
        verify_strokes(nb, page, result, notebook, p as u32, out);
    }
}

fn verify_background(
    page: &source::Page,
    result: &ResultPage,
    notebook: u32,
    index: u32,
    out: &mut Vec<Deviation>,
) {
    // A background the plan left out was reported there.
    let Some(expected) = page.bg.as_ref().and_then(plan::background_of) else {
        return;
    };
    let ok = result.background == Some(expected) && result.blob_stored;
    if !ok {
        out.push(Deviation::new(
            DeviationKind::BackgroundLost,
            notebook,
            Some(index),
            None,
        ));
    }
}

/// The line 0.3 drew for a stroke, with the width the mapping gives it.
fn source_line(s: &source::Stroke, pts: &[[f64; 3]]) -> Line {
    let tool = colour::tool(s.tool.as_deref());
    let width = match s.width {
        Some(w) if paigares_ink::quant::to_width(w).is_some() => w,
        _ => f64::from(colour::default_width(tool)) / 100.0,
    };
    Line {
        tool,
        width,
        points: pts
            .iter()
            .map(|&[x, y, p]| [x, y, p.clamp(0.0, 1.0)])
            .collect(),
    }
}

fn result_line(s: &Stroke) -> Line {
    Line {
        tool: s.tool,
        width: f64::from(s.width) / 100.0,
        points: s
            .points
            .iter()
            .map(|p| {
                [
                    from_quanta(p.x),
                    from_quanta(p.y),
                    from_pressure(p.pressure),
                ]
            })
            .collect(),
    }
}

fn verify_strokes(
    nb: &source::Notebook,
    page: &source::Page,
    result: &ResultPage,
    notebook: u32,
    index: u32,
    out: &mut Vec<Deviation>,
) {
    let at = Some(index);
    let by_identity: HashMap<[u8; 10], usize> = result
        .strokes
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (ids::identity(*id), i))
        .collect();
    let mut matched = vec![false; result.strokes.len()];
    let mut last = None;
    let mut seen: HashMap<i64, u32> = HashMap::new();
    let (mut src_lines, mut res_lines) = (Vec::new(), Vec::new());
    let mut pairs: Vec<(u32, Line, Vec<Line>)> = Vec::new();
    for (s, stroke) in page.strokes.iter().enumerate() {
        let here = Some(s as u32);
        let occurrence = {
            let n = seen.entry(stroke.id).or_default();
            *n += 1;
            *n - 1
        };
        // What 0.3 could not draw was reported by the import as a source problem.
        let Ok(converted) = convert_stroke(stroke) else {
            continue;
        };
        let src = source_line(stroke, &stroke.pts);
        let mut got = Vec::new();
        for (part, chunk) in stroke.pts.chunks(MAX_POINTS).enumerate() {
            let identity = ids::identity(ids::stroke(
                &nb.key,
                &page.key,
                stroke.id,
                occurrence,
                part as u32,
                0,
            ));
            let Some(&i) = by_identity.get(&identity) else {
                out.push(Deviation::new(
                    DeviationKind::StrokeLost,
                    notebook,
                    at,
                    here,
                ));
                continue;
            };
            matched[i] = true;
            if last.is_some_and(|l| i < l) {
                out.push(Deviation::new(
                    DeviationKind::StrokeOrder,
                    notebook,
                    at,
                    here,
                ));
            }
            last = Some(i);
            let Ok(v1) = paigares_ink::decode(&result.strokes[i].1) else {
                out.push(Deviation::new(
                    DeviationKind::StrokeLost,
                    notebook,
                    at,
                    here,
                ));
                continue;
            };
            let expect = &converted.parts[part.min(converted.parts.len() - 1)];
            if v1.tool != expect.tool {
                out.push(Deviation::new(
                    DeviationKind::ToolChanged,
                    notebook,
                    at,
                    here,
                ));
            }
            if v1.colour != expect.colour {
                out.push(Deviation::new(
                    DeviationKind::ColourChanged,
                    notebook,
                    at,
                    here,
                ));
            }
            if v1.width != expect.width {
                out.push(Deviation::new(
                    DeviationKind::WidthChanged,
                    notebook,
                    at,
                    here,
                ));
            }
            let moved = v1.points.len() != chunk.len()
                || v1.points.iter().zip(chunk).any(|(q, &[x, y, _])| {
                    (from_quanta(q.x) - x).abs() > POINT_TOLERANCE
                        || (from_quanta(q.y) - y).abs() > POINT_TOLERANCE
                });
            if moved {
                out.push(Deviation::new(
                    DeviationKind::PointMoved,
                    notebook,
                    at,
                    here,
                ));
            }
            let pressed = v1.points.iter().zip(chunk).any(|(q, &[_, _, p])| {
                (from_pressure(q.pressure) - p.clamp(0.0, 1.0)).abs() > PRESSURE_TOLERANCE
            });
            if pressed {
                out.push(Deviation::new(
                    DeviationKind::PressureChanged,
                    notebook,
                    at,
                    here,
                ));
            }
            got.push(result_line(&v1));
        }
        src_lines.push(src.clone());
        res_lines.extend(got.iter().cloned());
        pairs.push((s as u32, src, got));
    }
    if matched.iter().any(|m| !m) {
        out.push(Deviation::new(
            DeviationKind::StrokeExtra,
            notebook,
            at,
            None,
        ));
        for (i, m) in matched.iter().enumerate() {
            if !m && let Ok(v1) = paigares_ink::decode(&result.strokes[i].1) {
                res_lines.push(result_line(&v1));
            }
        }
    }
    let mut budget = raster::MAX_PAGE_WORK;
    let skipped = Deviation::new(DeviationKind::ImageSkipped, notebook, at, None);
    match raster::difference_within(&src_lines, &res_lines, &mut budget) {
        None => out.push(skipped),
        Some(0) => {}
        Some(_) => {
            out.push(Deviation::new(
                DeviationKind::ImageDiffers,
                notebook,
                at,
                None,
            ));
            // Name the strokes that differ, as far as the budget goes.
            for (s, src, got) in &pairs {
                match raster::difference_within(std::slice::from_ref(src), got, &mut budget) {
                    None => {
                        out.push(skipped);
                        break;
                    }
                    Some(0) => {}
                    Some(_) => out.push(Deviation::new(
                        DeviationKind::ImageDiffers,
                        notebook,
                        at,
                        Some(*s),
                    )),
                }
            }
        }
    }
}
