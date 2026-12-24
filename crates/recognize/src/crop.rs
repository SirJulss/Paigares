//! Crops: a block drawn for the reader (plan "Erkennung, Satz und Export" step 2, architecture
//! §8; port of 0.3 `static/js/raster.js`).
//!
//! A crop is the block's strokes drawn black on white with the screen's outline
//! ([`paigares_geom::raster`], recognition palette: pencil and highlighter left out), scaled so the
//! writing lands where the models read best, and never at 1,024 image tokens (7.4 times slower,
//! measured). One image token is 32 × 32 pixels.
//!
//! | Kind | Scale | Margin | Size |
//! | --- | --- | --- | --- |
//! | line, code | x-height 36 px (32–40) | 0.75 x-height | at most 512 tokens |
//! | math | glyphs 80 px | 0.25 glyph | 64 to 256 tokens |
//! | label | glyphs 48 px | 0.25 glyph | 64 tokens |
//!
//! The x-height of a line is its height over 2.6 (ascenders to descenders), kept between 0.6 and
//! 1.25 writing sizes: in joined-up writing a stroke is a word, and the writing size alone comes out
//! too big. A crop too large for its kind is scaled down, one too small is padded with white.
//!
//! The crop's region hash is the block's, computed as the typeset document computes it
//! ([`paigares_geom::block_region`]): kind, language, [`paigares_geom::CROP_POLICY`] and each
//! stroke's id, transform and tool.

use paigares_geom::raster::{Inked, Palette, View, png, render};
use paigares_geom::segment::block_size;
use paigares_geom::{Lang, RegionKind, RegionMember, block_region, region_kind, stored_transform};
use paigares_ink::Stroke;
use paigares_ink::geom::Rect;
use paigares_ink::pipeline::centre_line;
use paigares_model::{BlockType, StrokeId};

use crate::{CropJob, Rows};

/// Pixels per image token: 32 × 32.
pub const TOKEN_PX: u32 = 32 * 32;

/// One stroke of a block, as the page stores it.
#[derive(Clone, Copy, Debug)]
pub struct CropStroke<'a> {
    /// The stroke's id.
    pub id: StrokeId,
    /// The stroke.
    pub stroke: &'a Stroke,
    /// Its stored transform (`ink_xf`: version byte and six f32), if it has one.
    pub xf: Option<&'a [u8; 25]>,
    /// The width of its style override (`ink_style`), in 0.01 page units, if any.
    pub width: Option<u16>,
}

/// How a kind of region is scaled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// The size the writing lands at, in pixels: the x-height of text, the glyph height of math
    /// and labels.
    pub symbol: f64,
    /// White around the ink, in symbols.
    pub margin: f64,
    /// The smallest image, in pixels.
    pub min_area: f64,
    /// The largest image, in pixels.
    pub max_area: f64,
}

/// The target of a kind of region.
pub const fn target(kind: RegionKind) -> Target {
    let tokens = TOKEN_PX as f64;
    match kind {
        RegionKind::Line | RegionKind::Code => Target {
            symbol: 36.0,
            margin: 0.75,
            min_area: 0.0,
            max_area: 512.0 * tokens,
        },
        RegionKind::Math => Target {
            symbol: 80.0,
            margin: 0.25,
            min_area: 64.0 * tokens,
            max_area: 256.0 * tokens,
        },
        RegionKind::Label => Target {
            symbol: 48.0,
            margin: 0.25,
            min_area: 64.0 * tokens,
            max_area: 64.0 * tokens,
        },
    }
}

/// The size the writing of a block is scaled by: its writing size, and for text its line height
/// over 2.6, kept between 0.6 and 1.25 writing sizes.
pub fn symbol_size(kind: RegionKind, ink: Rect, size: f64) -> f64 {
    match kind {
        RegionKind::Line | RegionKind::Code => {
            ((ink.y1 - ink.y0) / 2.6).clamp(0.6 * size, 1.25 * size)
        }
        RegionKind::Math | RegionKind::Label => size,
    }
}

/// Where the ink lands in the crop (`frame` of `raster.js`): `ink` is the box of the centre lines
/// in page units, `symbol` the size [`symbol_size`] gives, in page units.
pub fn frame(kind: RegionKind, ink: Rect, symbol: f64) -> View {
    let t = target(kind);
    let s = symbol.max(4.0);
    let mut k = t.symbol / s;
    let m = t.margin * s;
    let mut w = (ink.x1 - ink.x0 + 2.0 * m) * k;
    let mut h = (ink.y1 - ink.y0 + 2.0 * m) * k;
    let mut capped = false;
    if w * h > t.max_area {
        let f = (t.max_area / (w * h)).sqrt();
        k *= f;
        w *= f;
        h *= f;
        capped = true;
    }
    let (mut px, mut py) = (0.0, 0.0);
    let mut padded = false;
    if w * h < t.min_area {
        let f = (t.min_area / (w * h)).sqrt();
        px = (w * f - w) / 2.0;
        py = (h * f - h) / 2.0;
        w *= f;
        h *= f;
        padded = true;
    }
    // Whole pixels that keep the area inside the kind's bounds: down when it was capped (up again
    // if that falls below the smallest area, as for labels, whose bounds are one size), up when
    // it was padded.
    let (mut width, mut height) = if padded {
        (w.ceil(), h.ceil())
    } else if capped {
        (w.floor(), h.floor())
    } else {
        ((w + 0.5).floor(), (h + 0.5).floor())
    };
    if width * height < t.min_area {
        (width, height) = (w.ceil(), h.ceil());
    }
    let width = width.max(32.0);
    let height = height.max(32.0);
    px += (width - w) / 2.0;
    py += (height - h) / 2.0;
    View {
        x: ink.x0 - m - px / k,
        y: ink.y0 - m - py / k,
        scale: k,
        width: width as u32,
        height: height as u32,
    }
}

/// Where a block whose strokes' centre lines have these boxes (in writing order) lands in its
/// crop; `None` without a box.
pub fn view_of(kind: RegionKind, boxes: &[Rect]) -> Option<View> {
    let ink = boxes.iter().fold(Rect::EMPTY, |a, b| a.union(b));
    if ink.is_empty() {
        return None;
    }
    Some(frame(kind, ink, symbol_size(kind, ink, block_size(boxes))))
}

/// A block's crop for `model`, or `None` when the block is not read (diagrams, sketches, rules),
/// has no strokes, or nothing of it is drawn (only pencil and highlighter).
pub fn crop(
    block_type: BlockType,
    strokes: &[CropStroke<'_>],
    lang: Lang,
    model: &str,
    prompt: u16,
) -> Option<CropJob> {
    let kind = region_kind(block_type)?;
    let mut inked: Vec<Inked<'_>> = Vec::with_capacity(strokes.len());
    let mut members: Vec<RegionMember<'_>> = Vec::with_capacity(strokes.len());
    let mut boxes: Vec<Rect> = Vec::new();
    let mut sorted: Vec<&CropStroke<'_>> = strokes.iter().collect();
    sorted.sort_by_key(|s| s.id);
    sorted.dedup_by_key(|s| s.id);
    for s in &sorted {
        members.push(RegionMember {
            id: s.id,
            xf: s.xf,
            tool: s.stroke.tool,
        });
        let xf = s.xf.and_then(stored_transform);
        if s.stroke.tool.is_typeset() {
            let mut r = Rect::EMPTY;
            for p in centre_line(s.stroke, xf) {
                r.include(p);
            }
            if !r.is_empty() && [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) {
                boxes.push(r);
            }
        }
        inked.push(Inked {
            stroke: s.stroke,
            xf,
            colour: None,
            width: s.width,
        });
    }
    let view = view_of(kind, &boxes)?;
    let pixmap = render(&inked, &view, Palette::Recognition)?;
    Some(CropJob {
        region: block_region(block_type, lang, &members),
        kind,
        lang,
        model: model.to_owned(),
        prompt,
        png: png(&pixmap)?,
        rows: Rows::None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::quant::to_quanta;
    use paigares_ink::{Channels, Colour, Point, Tool};
    use paigares_model::Id;

    fn sid(n: u64) -> StrokeId {
        StrokeId(Id::v7(1_797_400_000_000 + n, [n as u8; 10]))
    }

    fn stroke(points: &[(f64, f64)], tool: Tool) -> Stroke {
        let mut s = Stroke::new(tool, Colour::default(), 200);
        s.channels = Channels {
            pressure: false,
            tilt: false,
            time: false,
        };
        for &(x, y) in points {
            s.points.push(Point {
                x: to_quanta(x).unwrap(),
                y: to_quanta(y).unwrap(),
                ..Point::default()
            });
        }
        s
    }

    /// A line of handwriting-like glyphs: `n` zigzags `size` tall, from (x, y).
    fn writing(n: usize, x: f64, y: f64, size: f64, tool: Tool) -> Vec<Stroke> {
        (0..n)
            .map(|i| {
                let x0 = x + i as f64 * size * 0.9;
                stroke(
                    &[
                        (x0, y + size),
                        (x0 + size * 0.2, y),
                        (x0 + size * 0.4, y + size),
                        (x0 + size * 0.6, y + size * 0.3),
                    ],
                    tool,
                )
            })
            .collect()
    }

    fn crop_of(block_type: BlockType, strokes: &[Stroke]) -> Option<CropJob> {
        let cs: Vec<CropStroke<'_>> = strokes
            .iter()
            .enumerate()
            .map(|(i, s)| CropStroke {
                id: sid(i as u64 + 1),
                stroke: s,
                xf: None,
                width: None,
            })
            .collect();
        crop(block_type, &cs, Lang::De, "qwen3.5-2b", 1)
    }

    /// Width and height of a PNG.
    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[1..4], b"PNG");
        let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
        (w, h)
    }

    #[test]
    fn text_lands_at_an_x_height_of_32_to_40_pixels() {
        for size in [14.0, 22.0, 40.0, 90.0] {
            let line = writing(12, 50.0, 300.0, size, Tool::Fountain);
            let job = crop_of(BlockType::Paragraph, &line).unwrap();
            assert_eq!(job.kind, RegionKind::Line);
            let (w, h) = png_size(&job.png);
            let boxes: Vec<Rect> = line
                .iter()
                .map(|st| {
                    let mut r = Rect::EMPTY;
                    for p in centre_line(st, None) {
                        r.include(p);
                    }
                    r
                })
                .collect();
            let ink = boxes.iter().fold(Rect::EMPTY, |a, b| a.union(b));
            let v = view_of(RegionKind::Line, &boxes).unwrap();
            let x_height = symbol_size(RegionKind::Line, ink, block_size(&boxes)) * v.scale;
            assert!((32.0..=40.0).contains(&x_height), "size {size}: {x_height}");
            assert_eq!((w, h), (v.width, v.height));
            assert!(u64::from(w) * u64::from(h) <= 512 * u64::from(TOKEN_PX));
        }
    }

    #[test]
    fn formulas_take_64_to_256_tokens_and_labels_64() {
        for (n, size) in [(1, 20.0), (3, 30.0), (8, 25.0), (30, 60.0), (2, 200.0)] {
            let f = writing(n, 100.0, 100.0, size, Tool::Ballpoint);
            let job = crop_of(BlockType::Math, &f).unwrap();
            let (w, h) = png_size(&job.png);
            let area = u64::from(w) * u64::from(h);
            let token = u64::from(TOKEN_PX);
            assert!(
                (64 * token..=256 * token).contains(&area),
                "{n} glyphs: {w}x{h}"
            );

            let label = crop_of(BlockType::Label, &f).unwrap();
            let (w, h) = png_size(&label.png);
            let area = u64::from(w) * u64::from(h);
            assert!(
                area >= 64 * token && area <= 64 * token + u64::from(w + h),
                "label {w}x{h}"
            );
        }
    }

    /// Regression (review of the kernel): a block of fewer than three glyphs took the fixed size 30,
    /// so a small two-glyph formula landed at about 32 px instead of 80.
    #[test]
    fn a_short_small_formula_lands_at_80_pixels() {
        let f = writing(2, 100.0, 100.0, 12.0, Tool::Ballpoint);
        let boxes: Vec<Rect> = f
            .iter()
            .map(|st| {
                let mut r = Rect::EMPTY;
                for p in centre_line(st, None) {
                    r.include(p);
                }
                r
            })
            .collect();
        let v = view_of(RegionKind::Math, &boxes).unwrap();
        let glyph = 12.0 * v.scale;
        assert!((76.0..=84.0).contains(&glyph), "{glyph}");
        assert!(crop_of(BlockType::Math, &f).is_some());
    }

    #[test]
    fn never_1024_tokens() {
        // A very long line and a huge formula.
        for (kind, n, size) in [
            (BlockType::Paragraph, 120, 30.0),
            (BlockType::Paragraph, 3, 400.0),
            (BlockType::Math, 60, 120.0),
            (BlockType::Code, 200, 20.0),
        ] {
            let s = writing(n, 0.0, 0.0, size, Tool::Fountain);
            let job = crop_of(kind, &s).unwrap();
            let (w, h) = png_size(&job.png);
            assert!(
                u64::from(w) * u64::from(h) < 1024 * u64::from(TOKEN_PX),
                "{kind:?}: {w}x{h}"
            );
            assert!(w >= 32 && h >= 32);
        }
    }

    #[test]
    fn the_region_is_the_blocks_and_the_crop_is_deterministic() {
        let line = writing(5, 50.0, 50.0, 20.0, Tool::Fountain);
        let a = crop_of(BlockType::Paragraph, &line).unwrap();
        let b = crop_of(BlockType::Paragraph, &line).unwrap();
        assert_eq!(a, b);
        let members: Vec<RegionMember<'_>> = line
            .iter()
            .enumerate()
            .map(|(i, s)| RegionMember {
                id: sid(i as u64 + 1),
                xf: None,
                tool: s.tool,
            })
            .collect();
        assert_eq!(
            a.region,
            block_region(BlockType::Paragraph, Lang::De, &members)
        );
        assert_eq!(a.model, "qwen3.5-2b");
        // Read as a formula, the same strokes are another region.
        let m = crop_of(BlockType::Math, &line).unwrap();
        assert_ne!(m.region, a.region);
        assert_eq!(m.kind, RegionKind::Math);
    }

    #[test]
    fn blocks_that_stay_ink_or_have_nothing_to_draw_give_no_crop() {
        let line = writing(5, 50.0, 50.0, 20.0, Tool::Fountain);
        assert!(crop_of(BlockType::Sketch, &line).is_none());
        assert!(crop_of(BlockType::Rule, &line).is_none());
        assert!(crop_of(BlockType::Paragraph, &[]).is_none());
        let pencil = writing(5, 50.0, 50.0, 20.0, Tool::Pencil);
        assert!(crop_of(BlockType::Paragraph, &pencil).is_none());
    }

    #[test]
    fn the_transform_moves_the_ink_into_the_crop() {
        let line = writing(4, 50.0, 50.0, 20.0, Tool::Fountain);
        let mut xf = [0u8; 25];
        xf[0] = 1;
        for (i, v) in [1.0f32, 0.0, 0.0, 1.0, 500.0, 700.0].iter().enumerate() {
            xf[1 + 4 * i..5 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        let cs: Vec<CropStroke<'_>> = line
            .iter()
            .enumerate()
            .map(|(i, s)| CropStroke {
                id: sid(i as u64 + 1),
                stroke: s,
                xf: Some(&xf),
                width: None,
            })
            .collect();
        let moved = crop(BlockType::Paragraph, &cs, Lang::De, "m", 1).unwrap();
        let plain = crop_of(BlockType::Paragraph, &line).unwrap();
        // The same picture, another region (the transform is part of the hash).
        assert_eq!(png_size(&moved.png), png_size(&plain.png));
        assert_ne!(moved.region, plain.region);
    }
}
