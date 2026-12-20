//! The label in the frame of a slide whose picture did not come ("Folie 3"), as glyph outlines
//! of Libertinus Serif. The handwriting PDF fills them as paths and the PNG rasterizes the same
//! paths, so neither embeds a font nor needs a text shaper for two words. The outlines come
//! from skrifa, the font reader krilla uses.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, MetadataProvider};

/// Libertinus Serif Regular (OFL, `fonts/README.md`): the text face of the study PDF, shared
/// with it so the binary carries it once.
pub static TEXT_FONT: &[u8] = include_bytes!("../fonts/LibertinusSerif-Regular.otf");

/// One piece of a glyph outline, in em units of the label: x to the right, y downwards from the
/// baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// Starts a contour.
    Move(f32, f32),
    /// A straight line.
    Line(f32, f32),
    /// A quadratic curve: control point, end.
    Quad(f32, f32, f32, f32),
    /// A cubic curve: two control points, end.
    Cubic(f32, f32, f32, f32, f32, f32),
    /// Closes the contour.
    Close,
}

/// A line of text as outlines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    /// The outlines of every glyph, in em units, the baseline at y = 0.
    pub segs: Vec<Seg>,
    /// The advance of the whole line in em.
    pub width: f32,
    /// The height of capitals above the baseline, in em, to centre the line.
    pub cap: f32,
}

/// Collects the outline of one glyph, moved to its place on the line.
struct Pen<'a> {
    out: &'a mut Vec<Seg>,
    x: f32,
    scale: f32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, -y * self.scale)
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.out.push(Seg::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.out.push(Seg::Line(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.p(x1, y1);
        let (x, y) = self.p(x, y);
        self.out.push(Seg::Quad(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.p(x1, y1);
        let (x2, y2) = self.p(x2, y2);
        let (x, y) = self.p(x, y);
        self.out.push(Seg::Cubic(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.out.push(Seg::Close);
    }
}

/// The outlines of `text` set in Libertinus Serif at 1 em, without kerning. A character the
/// font lacks takes the width of a space and draws nothing.
pub fn label(text: &str) -> Label {
    let Ok(font) = FontRef::new(TEXT_FONT) else {
        return Label::default();
    };
    let location = LocationRef::default();
    let metrics = font.metrics(Size::unscaled(), location);
    let scale = 1.0 / f32::from(metrics.units_per_em.max(1));
    let mut out = Label {
        cap: metrics.cap_height.map_or(0.66, |h| h * scale),
        ..Label::default()
    };
    let charmap = font.charmap();
    let advances = font.glyph_metrics(Size::unscaled(), location);
    let outlines = font.outline_glyphs();
    let advance = |c: char| {
        charmap
            .map(c)
            .and_then(|g| advances.advance_width(g))
            .map(|a| a * scale)
    };
    let space = advance(' ').unwrap_or(0.25);
    for c in text.chars() {
        let Some(glyph) = charmap.map(c) else {
            out.width += space;
            continue;
        };
        if let Some(outline) = outlines.get(glyph) {
            let mut pen = Pen {
                out: &mut out.segs,
                x: out.width,
                scale,
            };
            let _ = outline.draw(DrawSettings::unhinted(Size::unscaled(), location), &mut pen);
        }
        out.width += advance(c).unwrap_or(space);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_has_outlines_and_a_width() {
        let l = label("Folie 3");
        assert!(l.segs.len() > 20);
        assert!(l.width > 2.0 && l.width < 4.0, "{}", l.width);
        assert!(l.cap > 0.5 && l.cap < 0.8, "{}", l.cap);
        // Above the baseline means negative y.
        assert!(
            l.segs
                .iter()
                .any(|s| matches!(s, Seg::Move(_, y) if *y < -0.3))
        );
        assert_eq!(label("").segs, Vec::new());
    }
}
