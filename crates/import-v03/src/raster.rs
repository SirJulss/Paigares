//! A small rasteriser for comparing a 0.3 page with its import: both sides are drawn the same
//! way, one pixel per page unit, every segment a capsule as wide as 0.3 drew the pen at that
//! pressure (`static/js/ink.js`, `widthAt`). It is a check, not the renderer: it needs no
//! smoothing, colours or anti-aliasing, only "is there ink at this pixel".
//!
//! Two images differ when one has ink at a pixel where the other has none within one pixel.
//! The quantisation (0.05 units, so at most 0.025 units off) can only flip pixels next to an
//! edge, never one a pixel away, so an imported page passes exactly when no stroke is missing,
//! added or moved by a pixel or more.

use paigares_ink::Tool;

/// The tallest image drawn, in pixels; endless pages are cut there.
pub const MAX_HEIGHT: usize = 40_000;

/// One stroke to draw: its tool, base width in page units and points `[x, y, pressure]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The tool, for 0.3's pressure response.
    pub tool: Tool,
    /// The base width in page units.
    pub width: f64,
    /// The points in page units, pressure 0 to 1.
    pub points: Vec<[f64; 3]>,
}

/// 0.3's `base` and `gain` per tool: the pen is `width · (base + gain · pressure)` wide.
fn response(tool: Tool) -> (f64, f64) {
    match tool {
        Tool::Fountain | Tool::Pencil => (0.45, 0.9),
        Tool::Ballpoint => (0.85, 0.3),
        Tool::Highlighter => (1.0, 0.0),
    }
}

/// A black-and-white image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    width: usize,
    height: usize,
    px: Vec<bool>,
}

impl Mask {
    /// An empty image.
    pub fn new(width: usize, height: usize) -> Mask {
        let height = height.min(MAX_HEIGHT);
        Mask {
            width,
            height,
            px: vec![false; width * height],
        }
    }

    /// An image of a page 1000 units wide, tall enough for `lines` (at least A4).
    pub fn page(lines: &[Line]) -> Mask {
        let bottom = lines
            .iter()
            .flat_map(|l| l.points.iter().map(move |p| p[1] + l.width * 2.0))
            .filter(|y| y.is_finite())
            .fold(paigares_ink::quant::A4_HEIGHT, f64::max);
        Mask::new(1000, bottom.ceil() as usize + 2)
    }

    /// Pixels with ink.
    pub fn count(&self) -> usize {
        self.px.iter().filter(|p| **p).count()
    }

    fn get(&self, x: isize, y: isize) -> bool {
        x >= 0
            && y >= 0
            && (x as usize) < self.width
            && (y as usize) < self.height
            && self.px[y as usize * self.width + x as usize]
    }

    /// Draws a stroke.
    pub fn draw(&mut self, line: &Line) {
        let (base, gain) = response(line.tool);
        let radius = |p: f64| (line.width * (base + gain * p.clamp(0.0, 1.0)) / 2.0).max(0.75);
        let pts = &line.points;
        if pts.len() == 1 {
            let [x, y, p] = pts[0];
            self.capsule([x, y], [x, y], radius(p));
        }
        for w in pts.windows(2) {
            let r = radius(w[0][2]).max(radius(w[1][2]));
            self.capsule([w[0][0], w[0][1]], [w[1][0], w[1][1]], r);
        }
    }

    /// Sets every pixel whose centre is within `r` of the segment `a`–`b`.
    fn capsule(&mut self, a: [f64; 2], b: [f64; 2], r: f64) {
        if !(a.iter().chain(&b).all(|v| v.is_finite()) && r.is_finite()) {
            return;
        }
        let x0 = (a[0].min(b[0]) - r).floor().max(0.0);
        let x1 = (a[0].max(b[0]) + r).ceil().min(self.width as f64 - 1.0);
        let y0 = (a[1].min(b[1]) - r).floor().max(0.0);
        let y1 = (a[1].max(b[1]) + r).ceil().min(self.height as f64 - 1.0);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        for y in y0 as usize..=y1 as usize {
            for x in x0 as usize..=x1 as usize {
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                let t = if len2 > 0.0 {
                    (((cx - a[0]) * dx + (cy - a[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (px, py) = (a[0] + t * dx - cx, a[1] + t * dy - cy);
                if px * px + py * py <= r * r {
                    self.px[y * self.width + x] = true;
                }
            }
        }
    }

    /// Pixels with ink here and none within one pixel in `other`.
    pub fn missing_in(&self, other: &Mask) -> usize {
        let mut n = 0;
        for y in 0..self.height {
            for x in 0..self.width {
                if !self.px[y * self.width + x] {
                    continue;
                }
                let (x, y) = (x as isize, y as isize);
                let near = (-1..=1).any(|dy| (-1..=1).any(|dx| other.get(x + dx, y + dy)));
                if !near {
                    n += 1;
                }
            }
        }
        n
    }
}

/// The pixels by which two drawings differ (see the module documentation); 0 means the same
/// image.
pub fn difference(a: &[Line], b: &[Line]) -> usize {
    let mut all: Vec<Line> = a.to_vec();
    all.extend_from_slice(b);
    let mut ma = Mask::page(&all);
    let mut mb = ma.clone();
    for l in a {
        ma.draw(l);
    }
    for l in b {
        mb.draw(l);
    }
    ma.missing_in(&mb) + mb.missing_in(&ma)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(dx: f64) -> Line {
        Line {
            tool: Tool::Fountain,
            width: 2.3,
            points: vec![[100.0 + dx, 100.0, 0.5], [300.0 + dx, 140.0, 0.7]],
        }
    }

    #[test]
    fn same_strokes_are_the_same_image() {
        assert_eq!(difference(&[line(0.0)], &[line(0.0)]), 0);
        // Within the quantisation.
        assert_eq!(difference(&[line(0.0)], &[line(0.025)]), 0);
    }

    #[test]
    fn moved_or_missing_strokes_differ() {
        assert!(difference(&[line(0.0)], &[line(3.0)]) > 0);
        assert!(difference(&[line(0.0), line(50.0)], &[line(0.0)]) > 0);
        assert!(difference(&[], &[line(0.0)]) > 0);
        let dot = Line {
            tool: Tool::Pencil,
            width: 1.0,
            points: vec![[500.0, 500.0, 0.0]],
        };
        assert!(difference(&[dot], &[]) > 0, "a single dot still counts");
    }
}
