//! The images export (Bild, PNG; `docs/screens/export.md`; plan, 19.12.2026: "PNG, 200 dpi,
//! eine Datei pro Seite, mehrere als ZIP"): each chosen page as the handwriting PDF draws it, at
//! 200 dpi, an A4 page 1654 × 2339 pixels. One page is one PNG; several are one zip with
//! "Seite 01.png", "Seite 02.png" and so on.
//!
//! The ink goes through `paigares_geom::raster` with the screen's outline in the print palette;
//! paper, slide and frame are drawn here from the same numbers as the PDF ([`crate::sheet`]). An
//! endless page is one image as tall as its sheets together, so a page stays one file; it is
//! drawn and encoded in bands of one A4 height, so a long page never needs its whole picture in
//! memory.

use paigares_geom::raster::tiny_skia::{
    self, Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};
use paigares_geom::raster::{self, Inked, Palette, View};
use paigares_ink::geom::Affine;
use paigares_model::CancelToken;
use paigares_model::ops::{Matrix, PageBackground};

use crate::ExportError;
use crate::bundle::Bundle;
use crate::label::{Seg, label};
use crate::picture::{self, Picture};
use crate::sheet::{self, A4_HEIGHT, DOT_RADIUS, InkPage, PAGE_WIDTH, Rgb, light};
use crate::zip;

/// The resolution of every image (plan, 19.12.2026).
pub const DPI: f32 = 200.0;

/// The images of the pages in `bundle`: one PNG for one page, a zip of PNGs for several.
/// `progress` hears the pages done; a cancel stops between bands.
pub fn png_export(
    bundle: &Bundle,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u32),
) -> Result<Vec<u8>, ExportError> {
    if let [page] = bundle.pages.as_slice() {
        let png = page_png(bundle, page, cancel)?;
        progress(1);
        return Ok(png);
    }
    let digits = bundle
        .pages
        .iter()
        .map(|p| p.number)
        .max()
        .unwrap_or(1)
        .to_string()
        .len()
        .max(2);
    // Each page goes into the archive before the next is drawn: one page in memory at a time.
    let full = |e: zip::ZipError| ExportError::Image(e.to_string());
    let mut archive = zip::Archive::default();
    for (i, page) in bundle.pages.iter().enumerate() {
        let name = format!("{} {:0digits$}.png", bundle.words.page(), page.number);
        archive
            .add(&name, &page_png(bundle, page, cancel)?)
            .map_err(full)?;
        progress(i as u32 + 1);
    }
    archive.finish().map_err(full)
}

/// One page as a PNG.
pub fn page_png(
    bundle: &Bundle,
    page: &InkPage,
    cancel: &CancelToken,
) -> Result<Vec<u8>, ExportError> {
    let format = bundle.paper.format;
    let height = page.height(format);
    let scale = sheet::px_per_unit(DPI);
    let (w, h) = sheet::pixels(PAGE_WIDTH, height, DPI);
    let band = sheet::pixels(PAGE_WIDTH, A4_HEIGHT, DPI).1.max(1);
    let strokes = Strokes::of(page);
    let slide = page.background.map(|bg| {
        (
            bg,
            bundle
                .slides
                .get(&(bg.blob, bg.page))
                .and_then(|bytes| picture::decode(bytes))
                .and_then(pixmap_of),
        )
    });
    let word = bundle.words.slide();

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let io = |e: png::EncodingError| ExportError::Image(e.to_string());
        let mut writer = encoder.write_header().map_err(io)?;
        let mut stream = writer.stream_writer().map_err(io)?;
        let mut row0 = 0u32;
        while row0 < h {
            if cancel.is_cancelled() {
                return Err(ExportError::Cancelled);
            }
            let rows = band.min(h - row0);
            let view = View {
                x: 0.0,
                y: f64::from(row0) / f64::from(scale),
                scale: f64::from(scale),
                width: w,
                height: rows,
            };
            let mut pm = Pixmap::new(w, rows)
                .ok_or_else(|| ExportError::Image("an image band of no size".into()))?;
            draw_band(&mut pm, bundle, height, &view, slide.as_ref(), word);
            let inked = strokes.within(view.y as f32, view.y as f32 + rows as f32 / scale);
            raster::draw(&mut pm.as_mut(), &inked, &view, Palette::Print);
            // The paper is opaque, so premultiplied and straight colours are the same.
            let rgb: Vec<u8> = pm
                .data()
                .chunks_exact(4)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            std::io::Write::write_all(&mut stream, &rgb)?;
            row0 += rows;
        }
        stream.finish().map_err(io)?;
    }
    Ok(out)
}

/// A page's strokes with the band of the page each reaches, so a band of a long page draws only
/// the strokes in it.
struct Strokes<'a> {
    list: Vec<(Inked<'a>, f32, f32)>,
}

impl<'a> Strokes<'a> {
    fn of(page: &'a InkPage) -> Self {
        let list = page
            .lines
            .iter()
            .map(|l| {
                let xf = l.xf.and_then(|Matrix(m)| Affine::from_f32(m));
                let centre = paigares_ink::pipeline::centre_line(&l.stroke, xf);
                let (top, bottom) = centre
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(t, b), p| (t.min(p.y), b.max(p.y)));
                // The outline reaches past the centre line by at most the pen's width (in 0.01
                // units, scaled by the transform), with room to spare.
                let width = f64::from(l.width.unwrap_or(l.stroke.width)) / 100.0;
                let stretch = xf.map_or(1.0, |a| a.scale()).max(1.0);
                let pad = width * stretch * 4.0 + 8.0;
                (
                    Inked {
                        stroke: &l.stroke,
                        xf,
                        colour: Some(l.colour),
                        width: l.width,
                    },
                    (top - pad) as f32,
                    (bottom + pad) as f32,
                )
            })
            .collect();
        Strokes { list }
    }

    fn within(&self, top: f32, bottom: f32) -> Vec<Inked<'a>> {
        self.list
            .iter()
            .filter(|(_, t, b)| *b >= top && *t <= bottom)
            .map(|(i, _, _)| *i)
            .collect()
    }
}

/// A decoded slide as a premultiplied pixmap.
fn pixmap_of(p: Picture) -> Option<Pixmap> {
    let mut data = p.rgba;
    for px in data.chunks_exact_mut(4) {
        let a = u16::from(px[3]);
        for c in &mut px[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(p.width, p.height)?)
}

fn colour(rgb: Rgb) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255)
}

fn paint(rgb: Rgb, anti_alias: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(colour(rgb));
    p.anti_alias = anti_alias;
    p
}

/// Paper, slide or frame of one band; the band shows the page from `view.y` down.
fn draw_band(
    pm: &mut Pixmap,
    bundle: &Bundle,
    height: f32,
    view: &View,
    slide: Option<&(PageBackground, Option<Pixmap>)>,
    word: &str,
) {
    let s = view.scale as f32;
    let top = view.y as f32;
    let bottom = top + view.height as f32 / s;
    pm.fill(colour(light::PAPER));
    let marks = sheet::marks(
        bundle.paper.pattern,
        bundle.paper.format,
        height,
        top,
        bottom,
    );
    // Rules are one pixel on whole pixels, as the screen draws them.
    for (y, rgb) in &marks.rows {
        let py = ((y - top) * s - 0.5).round();
        if let Some(r) = Rect::from_xywh(0.0, py, view.width as f32, 1.0) {
            pm.fill_rect(r, &paint(*rgb, false), Transform::identity(), None);
        }
    }
    for (x, rgb) in &marks.columns {
        let px = (x * s - 0.5).round();
        if let Some(r) = Rect::from_xywh(px, 0.0, 1.0, view.height as f32) {
            pm.fill_rect(r, &paint(*rgb, false), Transform::identity(), None);
        }
    }
    if !marks.dots.is_empty() {
        let mut pb = PathBuilder::new();
        for &(x, y) in &marks.dots {
            pb.push_circle(x * s, (y - top) * s, DOT_RADIUS * s);
        }
        if let Some(path) = pb.finish() {
            pm.fill_path(
                &path,
                &paint(light::RULE_DOT, true),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    let Some((bg, picture)) = slide else {
        return;
    };
    let r = bg.rect;
    if r.y > bottom || r.y + r.h < top {
        return;
    }
    match picture {
        Some(img) => {
            // On whole pixels, as the editor draws it: a picture made for this resolution goes in
            // pixel by pixel, without blur and without a half covered edge.
            let row0 = (view.y * view.scale).round() as f32;
            let (x0, x1) = ((r.x * s).round(), ((r.x + r.w) * s).round());
            let (y0, y1) = ((r.y * s).round() - row0, ((r.y + r.h) * s).round() - row0);
            let t = Transform::from_row(
                (x1 - x0) / img.width() as f32,
                0.0,
                0.0,
                (y1 - y0) / img.height() as f32,
                x0,
                y0,
            );
            pm.draw_pixmap(
                0,
                0,
                img.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bicubic,
                    ..PixmapPaint::default()
                },
                t,
                None,
            );
        }
        None => frame(pm, bg, word, s, top),
    }
}

/// The frame of a slide without its picture, as the PDF draws it.
fn frame(pm: &mut Pixmap, bg: &PageBackground, word: &str, s: f32, top: f32) {
    let r = bg.rect;
    let Some(rect) = Rect::from_xywh(r.x * s, (r.y - top) * s, r.w.max(1.0) * s, r.h.max(1.0) * s)
    else {
        return;
    };
    pm.fill_rect(
        rect,
        &paint(light::PAPER, false),
        Transform::identity(),
        None,
    );
    let path = PathBuilder::from_rect(rect);
    let stroke = Stroke {
        width: crate::inkpdf::FRAME_WIDTH * s,
        ..Stroke::default()
    };
    pm.stroke_path(
        &path,
        &paint(light::FRAME, true),
        &stroke,
        Transform::identity(),
        None,
    );
    let text = label(&format!("{word} {}", bg.page));
    let (scale, ox, oy) = crate::inkpdf::label_place(r, text.width, text.cap);
    let p = |x: f32, y: f32| ((ox + x * scale) * s, (oy + y * scale - top) * s);
    let mut pb = PathBuilder::new();
    for seg in &text.segs {
        match *seg {
            Seg::Move(x, y) => {
                let (x, y) = p(x, y);
                pb.move_to(x, y);
            }
            Seg::Line(x, y) => {
                let (x, y) = p(x, y);
                pb.line_to(x, y);
            }
            Seg::Quad(x1, y1, x, y) => {
                let (x1, y1) = p(x1, y1);
                let (x, y) = p(x, y);
                pb.quad_to(x1, y1, x, y);
            }
            Seg::Cubic(x1, y1, x2, y2, x, y) => {
                let (x1, y1) = p(x1, y1);
                let (x2, y2) = p(x2, y2);
                let (x, y) = p(x, y);
                pb.cubic_to(x1, y1, x2, y2, x, y);
            }
            Seg::Close => pb.close(),
        }
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(
            &path,
            &paint(light::FRAME_LABEL, true),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}
