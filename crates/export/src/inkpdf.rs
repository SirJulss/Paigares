//! The handwriting PDF (Handschrift-PDF; plan, "Export": "Tinte auf Papier", krilla): the ink of
//! the chosen pages on their paper, with slides underneath, as the screen shows it in the light
//! set. A port of 0.3's `static/js/inkpdf.js` (plan, "Übernahme aus 0.3") to krilla:
//!
//! - **Ink** as vectors with the screen's outline: the polygon of `paigares_ink::pipeline`,
//!   closed and smoothed by the one rule of `PathBuf::closed_smooth`, filled (0.3 stroked the
//!   centre line; the outline is what the screen fills since the rebuild).
//! - **Highlighters under the ink**, multiplied at their theme opacity; pencil at its profile's
//!   opacity; the light set of inks (plan, "Exporte nutzen den hellen Satz").
//! - **Paper**: the pattern of the course in the light set ([`crate::sheet::marks`]).
//! - **Page size from the page**: an A4 page is one A4 page of the PDF (as tall as its slide when
//!   that is taller), an endless page is cut into A4 heights, a stroke drawn on every sheet it
//!   touches.
//! - **Slides** as the 200 dpi pictures the UI rendered with pdf.js (plan, 20.12.2026: no PDF
//!   parser in the core or the export); a slide without its picture is a labelled frame.
//!
//! 1 page unit is `595.2756 / 1000` pt, so a page is A4 wide.

use std::collections::BTreeMap;

use krilla::Document;
use krilla::blend::BlendMode;
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Rect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, Stroke};
use krilla::surface::Surface;
use paigares_ink::geom::P2;
use paigares_model::ops::{PageBackground, PageRect};
use paigares_model::{CancelToken, Hash};

use crate::ExportError;
use crate::bundle::Bundle;
use crate::ink::{self, InkLine};
use crate::label::{Seg, label};
use crate::picture;
use crate::sheet::{self, DOT_RADIUS, InkPage, PAGE_WIDTH, RULE_WIDTH, Rgb, light};

/// A4 in points.
pub const A4_W_PT: f32 = 595.2756;
/// A4 in points.
pub const A4_H_PT: f32 = 841.8898;
/// Points per page unit.
pub const PT_PER_UNIT: f32 = A4_W_PT / PAGE_WIDTH;

/// Lets go of what krilla memoized. It keeps the compressed content of every page in comemo's
/// global cache, so without this each handwriting PDF stayed in memory for as long as the app ran.
/// After a cancel, a few pages still being compressed on krilla's threads may land there once
/// more; they go with the next export.
struct Forget;

impl Drop for Forget {
    fn drop(&mut self) {
        typst::comemo::evict(0);
    }
}

/// The handwriting PDF of the pages in `bundle`, one sheet after the other. `progress` hears the
/// number of pages done after each page; a cancel stops between sheets.
pub fn ink_pdf(
    bundle: &Bundle,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u32),
) -> Result<Vec<u8>, ExportError> {
    // Dropped after the document, on every way out.
    let _forget = Forget;
    let format = bundle.paper.format;
    let mut doc = Document::new();
    let mut meta = Metadata::new().creator("Paigares".to_owned());
    if let Some(title) = &bundle.title {
        meta = meta.title(title.clone());
    }
    doc.set_metadata(meta);
    let mut images = Images::new(&bundle.slides);
    let sheets = sheet::sheets(format, &bundle.pages);
    let mut done = 0u32;
    let mut outlines: Option<(usize, f32, Vec<Shape>)> = None;
    for (n, s) in sheets.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        let page = &bundle.pages[s.page];
        // The height and the outlines of a page once, for all of its sheets.
        if outlines.as_ref().is_none_or(|(i, ..)| *i != s.page) {
            outlines = Some((s.page, page.height(format), shapes(page)));
        }
        let (height, shapes) = outlines
            .as_ref()
            .map_or((s.height, &[][..]), |(_, h, v)| (*h, v.as_slice()));
        let mut pdf_page = doc.start_page_with(
            PageSettings::from_wh(A4_W_PT, s.height * PT_PER_UNIT)
                .expect("a sheet has a valid page size"),
        );
        let mut surface = pdf_page.surface();
        surface.push_transform(&Transform::from_row(
            PT_PER_UNIT,
            0.0,
            0.0,
            PT_PER_UNIT,
            0.0,
            -s.top * PT_PER_UNIT,
        ));
        draw_sheet(
            &mut surface,
            bundle,
            page,
            height,
            s.rect(),
            shapes,
            &mut images,
        );
        surface.pop();
        surface.finish();
        pdf_page.finish();
        // A page is done with its last sheet.
        if sheets.get(n + 1).is_none_or(|next| next.page != s.page) {
            done += 1;
            progress(done);
        }
    }
    if sheets.is_empty() {
        // A PDF has at least one page.
        doc.start_page_with(PageSettings::from_wh(A4_W_PT, A4_H_PT).expect("A4"))
            .finish();
    }
    doc.finish().map_err(|e| ExportError::Pdf(format!("{e:?}")))
}

/// A stroke ready to draw: its outline path, box, colour, opacity and layer.
struct Shape {
    path: Path,
    top: f32,
    bottom: f32,
    rgb: Rgb,
    alpha: f32,
    under: bool,
}

/// The shapes of a page's strokes, highlighters first, each in the order written.
fn shapes(page: &InkPage) -> Vec<Shape> {
    let mut out: Vec<Shape> = page.lines.iter().filter_map(shape).collect();
    out.sort_by_key(|s| !s.under);
    out
}

fn shape(line: &InkLine) -> Option<Shape> {
    let poly = ink::polygon(line);
    if poly.is_empty() || poly.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return None;
    }
    let points: Vec<P2> = poly.iter().map(|&(x, y)| P2 { x, y }).collect();
    let mut b = PathBuilder::new();
    smooth(&mut b, &points);
    let path = b.finish()?;
    let (top, bottom) = poly.iter().fold((f32::MAX, f32::MIN), |(t, b), (_, y)| {
        (t.min(*y as f32), b.max(*y as f32))
    });
    let (rgb, alpha) = ink::paint(line);
    Some(Shape {
        path,
        top,
        bottom,
        rgb,
        alpha,
        under: ink::under(line),
    })
}

/// The closed, smoothed path through an outline polygon, by the rule of
/// `paigares_ink::path::PathBuf::closed_smooth`: every corner is the control point of a
/// quadratic curve between the midpoints of its two edges. In steps of 0.01 units (2 µm on
/// paper): a PDF writes every digit of a number, and the ones below that were most of the file.
pub(crate) fn smooth(b: &mut PathBuilder, polygon: &[P2]) {
    let n = polygon.len();
    let step = |v: f64| ((v * 100.0).round() / 100.0) as f32;
    let at = |p: P2| (step(p.x), step(p.y));
    match n {
        0 => {}
        1 | 2 => {
            let (x, y) = at(polygon[0]);
            b.move_to(x, y);
            for &p in &polygon[1..] {
                let (x, y) = at(p);
                b.line_to(x, y);
            }
            if n == 1 {
                // A single point is still a (tiny) shape.
                b.line_to(x + 0.01, y);
            }
            b.close();
        }
        _ => {
            let (x, y) = at(polygon[n - 1].mid(polygon[0]));
            b.move_to(x, y);
            for i in 0..n {
                let (cx, cy) = at(polygon[i]);
                let (x, y) = at(polygon[i].mid(polygon[(i + 1) % n]));
                b.quad_to(cx, cy, x, y);
            }
            b.close();
        }
    }
}

fn fill(rgb: Rgb, alpha: f32) -> Fill {
    Fill {
        paint: rgb::Color::new(rgb[0], rgb[1], rgb[2]).into(),
        opacity: NormalizedF32::new(alpha.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE),
        rule: FillRule::NonZero,
    }
}

/// The slide pictures of an export, decoded once each.
struct Images<'a> {
    slides: &'a BTreeMap<(Hash, u32), Vec<u8>>,
    made: BTreeMap<(Hash, u32), Option<Image>>,
}

impl<'a> Images<'a> {
    fn new(slides: &'a BTreeMap<(Hash, u32), Vec<u8>>) -> Self {
        Images {
            slides,
            made: BTreeMap::new(),
        }
    }

    fn get(&mut self, bg: &PageBackground) -> Option<Image> {
        let key = (bg.blob, bg.page);
        self.made
            .entry(key)
            .or_insert_with(|| {
                let bytes = self.slides.get(&key)?;
                let data = bytes.clone().into();
                // A JPEG goes into the file as it is.
                if picture::is_jpeg(bytes) {
                    Image::from_jpeg(data, true).ok()
                } else {
                    Image::from_png(data, true).ok()
                }
            })
            .clone()
    }
}

/// Paper, slide and ink of one sheet, in page units; `band` is the part of the page it shows.
fn draw_sheet(
    surface: &mut Surface<'_>,
    bundle: &Bundle,
    page: &InkPage,
    height: f32,
    band: PageRect,
    shapes: &[Shape],
    images: &mut Images<'_>,
) {
    let bottom = band.y + band.h;
    // Paper.
    if let Some(rect) = Rect::from_xywh(0.0, band.y, PAGE_WIDTH, band.h) {
        let mut b = PathBuilder::new();
        b.push_rect(rect);
        if let Some(path) = b.finish() {
            surface.set_fill(Some(fill(light::PAPER, 1.0)));
            surface.draw_path(&path);
        }
    }
    let marks = sheet::marks(
        bundle.paper.pattern,
        bundle.paper.format,
        height,
        band.y,
        bottom,
    );
    let mut rules: BTreeMap<Rgb, PathBuilder> = BTreeMap::new();
    for (y, colour) in &marks.rows {
        if let Some(r) = Rect::from_xywh(0.0, y - RULE_WIDTH / 2.0, PAGE_WIDTH, RULE_WIDTH) {
            rules.entry(*colour).or_default().push_rect(r);
        }
    }
    for (x, colour) in &marks.columns {
        if let Some(r) = Rect::from_xywh(x - RULE_WIDTH / 2.0, band.y, RULE_WIDTH, band.h) {
            rules.entry(*colour).or_default().push_rect(r);
        }
    }
    if !marks.dots.is_empty() {
        let b = rules.entry(light::RULE_DOT).or_default();
        for &(x, y) in &marks.dots {
            circle(b, x, y, DOT_RADIUS);
        }
    }
    for (colour, b) in rules {
        if let Some(path) = b.finish() {
            surface.set_fill(Some(fill(colour, 1.0)));
            surface.draw_path(&path);
        }
    }
    // The slide, or its frame.
    if let Some(bg) = &page.background
        && bg.rect.y < bottom
        && bg.rect.y + bg.rect.h > band.y
    {
        match (images.get(bg), Size::from_wh(bg.rect.w, bg.rect.h)) {
            (Some(image), Some(size)) => {
                surface.push_transform(&Transform::from_translate(bg.rect.x, bg.rect.y));
                surface.draw_image(image, size);
                surface.pop();
            }
            _ => frame(surface, bg, bundle.words.slide()),
        }
    }
    // Highlighters, multiplied under the ink; then the ink.
    let mut multiplied = false;
    for s in shapes {
        if s.bottom < band.y || s.top > bottom {
            continue;
        }
        if s.under && !multiplied {
            surface.push_blend_mode(BlendMode::Multiply);
            multiplied = true;
        } else if !s.under && multiplied {
            surface.pop();
            multiplied = false;
        }
        surface.set_fill(Some(fill(s.rgb, s.alpha)));
        surface.draw_path(&s.path);
    }
    if multiplied {
        surface.pop();
    }
}

/// A circle as four cubic curves.
fn circle(b: &mut PathBuilder, x: f32, y: f32, r: f32) {
    const K: f32 = 0.552_284_8;
    let c = K * r;
    b.move_to(x + r, y);
    b.cubic_to(x + r, y + c, x + c, y + r, x, y + r);
    b.cubic_to(x - c, y + r, x - r, y + c, x - r, y);
    b.cubic_to(x - r, y - c, x - c, y - r, x, y - r);
    b.cubic_to(x + c, y - r, x + r, y - c, x + r, y);
    b.close();
}

/// Line width of a slide's frame: 0.5 pt, as in the study PDF.
pub const FRAME_WIDTH: f32 = 0.5 / PT_PER_UNIT;

/// The height of the label's capitals relative to the frame's height, and at most this many
/// units (4 mm).
const LABEL_CAP: f32 = 19.0;

/// Where the label of a slide's frame goes: its scale (units per em) and its baseline origin,
/// centred in the frame.
pub(crate) fn label_place(rect: PageRect, width_em: f32, cap_em: f32) -> (f32, f32, f32) {
    let cap = LABEL_CAP.min(rect.h / 4.0).max(1.0);
    let scale = cap / cap_em.max(0.1);
    let scale = scale.min(rect.w * 0.8 / width_em.max(0.1));
    let x = rect.x + (rect.w - width_em * scale) / 2.0;
    let y = rect.y + (rect.h + cap_em * scale) / 2.0;
    (scale, x, y)
}

/// The frame of a slide whose picture did not come: a thin grey rectangle of plain paper with
/// "Folie 3" in its middle.
fn frame(surface: &mut Surface<'_>, bg: &PageBackground, word: &str) {
    let r = bg.rect;
    let Some(rect) = Rect::from_xywh(r.x, r.y, r.w.max(1.0), r.h.max(1.0)) else {
        return;
    };
    let mut b = PathBuilder::new();
    b.push_rect(rect);
    if let Some(path) = b.finish() {
        // Paper inside, as a slide covers the paper's rules on screen.
        surface.set_fill(Some(fill(light::PAPER, 1.0)));
        surface.set_stroke(Some(Stroke {
            paint: rgb::Color::new(light::FRAME[0], light::FRAME[1], light::FRAME[2]).into(),
            width: FRAME_WIDTH,
            ..Stroke::default()
        }));
        surface.draw_path(&path);
        surface.set_stroke(None);
    }
    let text = label(&format!("{word} {}", bg.page));
    let (scale, ox, oy) = label_place(r, text.width, text.cap);
    let mut b = PathBuilder::new();
    let p = |x: f32, y: f32| (ox + x * scale, oy + y * scale);
    for seg in &text.segs {
        match *seg {
            Seg::Move(x, y) => {
                let (x, y) = p(x, y);
                b.move_to(x, y);
            }
            Seg::Line(x, y) => {
                let (x, y) = p(x, y);
                b.line_to(x, y);
            }
            Seg::Quad(x1, y1, x, y) => {
                let (x1, y1) = p(x1, y1);
                let (x, y) = p(x, y);
                b.quad_to(x1, y1, x, y);
            }
            Seg::Cubic(x1, y1, x2, y2, x, y) => {
                let (x1, y1) = p(x1, y1);
                let (x2, y2) = p(x2, y2);
                let (x, y) = p(x, y);
                b.cubic_to(x1, y1, x2, y2, x, y);
            }
            Seg::Close => b.close(),
        }
    }
    if let Some(path) = b.finish() {
        surface.set_fill(Some(fill(light::FRAME_LABEL, 1.0)));
        surface.draw_path(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_sits_in_the_middle_of_its_frame() {
        let rect = PageRect {
            x: 0.0,
            y: 100.0,
            w: 1000.0,
            h: 562.5,
        };
        let (scale, x, y) = label_place(rect, 3.0, 0.66);
        assert!((0.66 * scale - LABEL_CAP).abs() < 1e-3);
        assert!((x + 3.0 * scale / 2.0 - 500.0).abs() < 1e-3);
        assert!((y - 0.66 * scale / 2.0 - (100.0 + 562.5 / 2.0)).abs() < 1e-3);
        // A narrow frame shrinks the label to fit.
        let (scale, ..) = label_place(
            PageRect {
                x: 0.0,
                y: 0.0,
                w: 20.0,
                h: 562.5,
            },
            3.0,
            0.66,
        );
        assert!(3.0 * scale <= 16.0 + 1e-3);
    }
}
