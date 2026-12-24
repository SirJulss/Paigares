//! Handwriting samples for measuring the reader ([`Core::samples`]): the crops the model sees,
//! what it read and what the person made of it, as one zip in the format of the test sets
//! (`crates/recognize/examples/record_replies.rs`). Nothing is sent anywhere; the person decides
//! who gets the file.

use std::collections::{HashMap, HashSet};

use paigares_export::zip::Archive;
use paigares_model::ast::BlockStatus;
use paigares_model::{ApiError, ErrorCode, RegionKind, StrokeId};
use paigares_recognize::Rows;
use paigares_recognize::crop::{CropStroke, crop};
use serde_json::json;

use crate::Core;
use crate::engine::typeset::SamplePage;
use crate::engine::{fail, internal};

/// What the package says about itself, to whoever opens it.
const ABOUT: &str = "\
Schriftproben aus Paigares
==========================

crops/          deine Zeilen als Bilder, so wie das Modell sie sieht
strokes/        dieselben Zeilen als Linienzüge (nur Punkte, ohne Zeit und Druck)
pages/          ganze Seiten als Linienzüge, nur bei der Ausgabe eines ganzen Kurses
manifest.json   zu jeder Zeile: was das Modell gelesen hat und was du bestätigt oder
                korrigiert hast

Namen von Kursen und Vorlesungen stehen nicht darin, wohl aber alles, was du geschrieben hast.
Paigares hat die Datei nirgendwohin geschickt. Gib sie nur weiter, wenn du das willst.
";

/// What a package holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampleCounts {
    /// Lines and formulas.
    pub items: usize,
    /// Those of them a person confirmed or corrected.
    pub checked: usize,
    /// Pages they come from.
    pub pages: usize,
}

impl Core {
    /// The zip with handwriting samples. With `course` (its title, upper and lower case alike)
    /// it holds every line of that course and its pages' strokes, for a course written only for
    /// this. Without, it holds the lines of all courses the person confirmed or corrected and
    /// nothing else. Times, pressure and the titles of courses and lectures stay out.
    pub fn samples(&self, course: Option<&str>) -> Result<(Vec<u8>, SampleCounts), ApiError> {
        let pages = self.engine().sample_pages(course)?;
        let mut archive = Archive::default();
        archive
            .add("LIESMICH.txt", ABOUT.as_bytes())
            .map_err(internal)?;
        let mut items = Vec::new();
        let mut counts = SampleCounts::default();
        for page in &pages {
            let before = items.len();
            let number = counts.pages + 1;
            for block in &page.blocks {
                let checked =
                    block.correction.is_some() && block.block.status == BlockStatus::Confirmed;
                if !checked && course.is_none() {
                    continue;
                }
                let id = format!("S{:04}", items.len() + 1);
                let Some(item) = sample(&mut archive, page, block, &id, number, checked)? else {
                    continue;
                };
                items.push(item);
                counts.checked += usize::from(checked);
            }
            if items.len() == before {
                continue;
            }
            counts.pages = number;
            if course.is_some() {
                let all: Vec<StrokeId> = page.ink.iter().map(|s| s.id).collect();
                put_json(
                    &mut archive,
                    &format!("pages/{number:03}.json"),
                    &strokes(page, &all),
                )?;
            }
        }
        counts.items = items.len();
        let manifest = json!({
            "format": 1,
            "kernel": paigares_geom::KERNEL,
            "whole_course": course.is_some(),
            "items": items,
        });
        put_json(&mut archive, "manifest.json", &manifest)?;
        Ok((archive.finish().map_err(internal)?, counts))
    }
}

fn put_json(archive: &mut Archive, name: &str, value: &serde_json::Value) -> Result<(), ApiError> {
    archive
        .add(name, value.to_string().as_bytes())
        .map_err(internal)
}

/// The centre lines of `ids`, in page units.
fn strokes(page: &SamplePage, ids: &[StrokeId]) -> serde_json::Value {
    let two = |v: f64| (v * 100.0).round() / 100.0;
    let ids: HashSet<StrokeId> = ids.iter().copied().collect();
    let lines: Vec<_> = page
        .ink
        .iter()
        .filter(|s| ids.contains(&s.id))
        .map(|s| {
            let pts: Vec<_> = s.line.iter().map(|p| json!([two(p.x), two(p.y)])).collect();
            json!({"pts": pts, "tool": s.tool})
        })
        .collect();
    json!({ "strokes": lines })
}

/// Adds one block's crop and strokes; its line for the manifest. `None` when it is nothing the
/// reader reads (a drawing, a slide, pencil only).
fn sample(
    archive: &mut Archive,
    page: &SamplePage,
    block: &paigares_export::assemble::Assembled,
    id: &str,
    number: usize,
    checked: bool,
) -> Result<Option<serde_json::Value>, ApiError> {
    let b = &block.block;
    let raw: HashMap<StrokeId, _> = page.strokes.iter().map(|s| (s.id, s)).collect();
    let ink: HashMap<StrokeId, _> = page.ink.iter().map(|s| (s.id, s)).collect();
    let decoded: Vec<_> = b
        .strokes
        .iter()
        .filter_map(|s| Some((*s, paigares_ink::decode(raw.get(s)?.bytes()).ok()?)))
        .collect();
    let members: Vec<CropStroke<'_>> = decoded
        .iter()
        .map(|(s, stroke)| CropStroke {
            id: *s,
            stroke,
            xf: ink.get(s).and_then(|i| i.xf.as_ref()),
            width: raw.get(s).and_then(|r| r.width),
        })
        .collect();
    let lang = paigares_export::assemble::DEFAULT_LANG;
    let Some(job) = crop(b.block_type, &members, lang, "", 0) else {
        return Ok(None);
    };
    let kind = match job.kind {
        RegionKind::Math => "formula",
        RegionKind::Code => "code",
        RegionKind::Label => "label",
        _ => "text",
    };
    let reading = page
        .readings
        .iter()
        .filter(|(region, _)| Some(*region) == b.region)
        .map(|(_, r)| r)
        .max_by_key(|r| r.at);
    let rows = match Rows::from(block.signs) {
        Rows::None => None,
        Rows::Brackets => Some("rows"),
        Rows::Bars => Some("bars"),
        Rows::Ruled => Some("ruled"),
    };
    let (crop_name, strokes_name) = (format!("crops/{id}.png"), format!("strokes/{id}.json"));
    archive.add(&crop_name, &job.png).map_err(internal)?;
    put_json(archive, &strokes_name, &strokes(page, &b.strokes))?;
    Ok(Some(json!({
        "id": id,
        "kind": kind,
        "lang": lang,
        "gt": if checked { b.content.source() } else { String::new() },
        "checked": checked,
        "read": block.machine,
        "conf": reading.map(|r| r.conf),
        "model": reading.map(|r| r.model.as_str()),
        "prompt": reading.map(|r| r.prompt),
        "status": b.status,
        "rows": rows,
        "crop": crop_name,
        "strokes": strokes_name,
        "course": page.course,
        "page": number,
        "page_number": page.number,
        "bbox": b.bbox,
    })))
}

/// No course has the title.
pub(crate) fn course_missing() -> ApiError {
    fail(ErrorCode::NotFound, "error.course_not_found")
}
