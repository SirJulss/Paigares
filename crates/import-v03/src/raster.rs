//! A small rasteriser for comparing a 0.3 page with its import: both sides are drawn the same
//! way, one pixel per page unit, every segment a capsule as wide as 0.3 drew the pen at that
//! pressure (`static/js/ink.js`, `widthAt`). It is a check, not the renderer: it needs no
//! smoothing, colours or anti-aliasing, only "is there ink at this pixel".
//!
//! Two images differ when one has ink at a pixel where the other has none within one pixel.
//! The quantisation (0.05 units, so at most 0.025 units off) can only flip pixels next to an
//! edge, never one a pixel away, so an imported page passes exactly when no stroke is missing,
//! added or moved by a pixel or more.
//!
//! Only the region the strokes can ink is drawn, and the work is capped per page
//! ([`MAX_PAGE_WORK`]), so no page, however its strokes zigzag, takes long.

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

/// Most work one page's image comparison may take, in pixels allocated, tested and scanned:
/// 400 million, about a second. A page beyond it is reported as not compared
/// (`ImageSkipped`); every other check still runs.
pub const MAX_PAGE_WORK: u64 = 400_000_000;

/// A black-and-white image of the region `x0..x0 + width`, `y0..y0 + height` of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    x0: isize,
    y0: isize,
    width: usize,
    height: usize,
    px: Vec<bool>,
    /// Pixel tests still allowed; drawing stops when they run out.
    left: u64,
}

impl Mask {
    /// The region `lines` can ink, within a page 1000 units wide and [`MAX_HEIGHT`] tall, or
    /// `None` when allocating and scanning it alone would take more than `budget`.
    fn around(lines: &[Line], budget: u64) -> Option<Mask> {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for l in lines {
            let reach = l.width * 2.0 + 2.0;
            for p in l
                .points
                .iter()
                .filter(|p| p[0].is_finite() && p[1].is_finite())
            {
                lo = [lo[0].min(p[0] - reach), lo[1].min(p[1] - reach)];
                hi = [hi[0].max(p[0] + reach), hi[1].max(p[1] + reach)];
            }
        }
        if !(lo[0] <= hi[0] && lo[1] <= hi[1] && lo.iter().chain(&hi).all(|v| v.is_finite())) {
            return Some(Mask::empty());
        }
        let x0 = lo[0].floor().clamp(0.0, 1000.0) as isize;
        let x1 = hi[0].ceil().clamp(0.0, 1000.0) as isize;
        let y0 = lo[1].floor().clamp(0.0, MAX_HEIGHT as f64) as isize;
        let y1 = hi[1].ceil().clamp(0.0, MAX_HEIGHT as f64) as isize;
        let (width, height) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let area = (width * height) as u64;
        if area.saturating_mul(2) > budget {
            return None;
        }
        Some(Mask {
            x0,
            y0,
            width,
            height,
            px: vec![false; width * height],
            left: budget - area * 2,
        })
    }

    fn empty() -> Mask {
        Mask {
            x0: 0,
            y0: 0,
            width: 0,
            height: 0,
            px: Vec::new(),
            left: 0,
        }
    }

    /// Pixels with ink.
    pub fn count(&self) -> usize {
        self.px.iter().filter(|p| **p).count()
    }

    /// Whether the page pixel `(x, y)` has ink.
    fn get(&self, x: isize, y: isize) -> bool {
        let (x, y) = (x - self.x0, y - self.y0);
        x >= 0
            && y >= 0
            && (x as usize) < self.width
            && (y as usize) < self.height
            && self.px[y as usize * self.width + x as usize]
    }

    /// Draws a stroke; false when the budget ran out (the image is then incomplete).
    pub fn draw(&mut self, line: &Line) -> bool {
        let (base, gain) = response(line.tool);
        let radius = |p: f64| (line.width * (base + gain * p.clamp(0.0, 1.0)) / 2.0).max(0.75);
        let pts = &line.points;
        if pts.len() == 1 {
            let [x, y, p] = pts[0];
            if !self.capsule([x, y], [x, y], radius(p)) {
                return false;
            }
        }
        for w in pts.windows(2) {
            let r = radius(w[0][2]).max(radius(w[1][2]));
            if !self.capsule([w[0][0], w[0][1]], [w[1][0], w[1][1]], r) {
                return false;
            }
        }
        true
    }

    /// Sets every pixel whose centre is within `r` of the segment `a`–`b`. Row by row, it tests
    /// only the pixels of the row that can be that close, so the work grows with the segment's
    /// length times its width, not with its bounding box. False when the budget ran out.
    fn capsule(&mut self, a: [f64; 2], b: [f64; 2], r: f64) -> bool {
        if !(a.iter().chain(&b).all(|v| v.is_finite()) && r.is_finite()) || self.px.is_empty() {
            return true;
        }
        let (fx0, fy0) = (self.x0 as f64, self.y0 as f64);
        let (w, h) = (self.width as f64, self.height as f64);
        // Rows of this image, as page rows.
        let y0 = (a[1].min(b[1]) - r).floor().max(fy0);
        let y1 = (a[1].max(b[1]) + r).ceil().min(fy0 + h - 1.0);
        if y0 > y1 {
            return true;
        }
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        for y in y0 as isize..=y1 as isize {
            let cy = y as f64 + 0.5;
            // The part of the segment within r of the row, as t in 0..=1.
            let (t0, t1) = if dy.abs() < 1e-12 {
                if (a[1] - cy).abs() > r {
                    continue;
                }
                (0.0, 1.0)
            } else {
                let u = (cy - r - a[1]) / dy;
                let v = (cy + r - a[1]) / dy;
                (u.min(v).max(0.0), u.max(v).min(1.0))
            };
            if t0 > t1 {
                continue;
            }
            let (xa, xb) = (a[0] + t0 * dx, a[0] + t1 * dx);
            let xs = (xa.min(xb) - r - 0.5).floor().max(fx0);
            let xe = (xa.max(xb) + r - 0.5).ceil().min(fx0 + w - 1.0);
            if xs > xe {
                continue;
            }
            let n = (xe - xs) as u64 + 1;
            if n > self.left {
                self.left = 0;
                return false;
            }
            self.left -= n;
            let row = (y - self.y0) as usize * self.width;
            for x in xs as isize..=xe as isize {
                let cx = x as f64 + 0.5;
                let t = if len2 > 0.0 {
                    (((cx - a[0]) * dx + (cy - a[1]) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (px, py) = (a[0] + t * dx - cx, a[1] + t * dy - cy);
                if px * px + py * py <= r * r {
                    self.px[row + (x - self.x0) as usize] = true;
                }
            }
        }
        true
    }

    /// Pixels with ink here and none within one pixel in `other` (both of the same region).
    pub fn missing_in(&self, other: &Mask) -> usize {
        let mut n = 0;
        for y in 0..self.height {
            for x in 0..self.width {
                if !self.px[y * self.width + x] {
                    continue;
                }
                let (x, y) = (x as isize + self.x0, y as isize + self.y0);
                let near = (-1..=1).any(|dy| (-1..=1).any(|dx| other.get(x + dx, y + dy)));
                if !near {
                    n += 1;
                }
            }
        }
        n
    }
}

/// The pixels by which two drawings differ (see the module documentation); `Some(0)` means the
/// same image. `None` when the comparison would take more than `budget` (in pixels; see
/// [`MAX_PAGE_WORK`]); what it took is taken from the budget either way.
pub fn difference_within(a: &[Line], b: &[Line], budget: &mut u64) -> Option<usize> {
    let mut all: Vec<Line> = a.to_vec();
    all.extend_from_slice(b);
    // Two images, each allocated and scanned once.
    let Some(mut ma) = Mask::around(&all, *budget / 2) else {
        *budget = 0;
        return None;
    };
    let mut mb = ma.clone();
    let drawn = a.iter().all(|l| ma.draw(l)) && b.iter().all(|l| mb.draw(l));
    *budget = ma.left + mb.left;
    if !drawn {
        *budget = 0;
        return None;
    }
    Some(ma.missing_in(&mb) + mb.missing_in(&ma))
}

/// [`difference_within`] with a page's budget.
pub fn difference(a: &[Line], b: &[Line]) -> Option<usize> {
    let mut budget = MAX_PAGE_WORK;
    difference_within(a, b, &mut budget)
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
        assert_eq!(difference(&[line(0.0)], &[line(0.0)]), Some(0));
        // Within the quantisation.
        assert_eq!(difference(&[line(0.0)], &[line(0.025)]), Some(0));
    }

    #[test]
    fn moved_or_missing_strokes_differ() {
        assert!(difference(&[line(0.0)], &[line(3.0)]) > Some(0));
        assert!(difference(&[line(0.0), line(50.0)], &[line(0.0)]) > Some(0));
        assert!(difference(&[], &[line(0.0)]) > Some(0));
        let dot = Line {
            tool: Tool::Pencil,
            width: 1.0,
            points: vec![[500.0, 500.0, 0.0]],
        };
        assert!(
            difference(&[dot], &[]) > Some(0),
            "a single dot still counts"
        );
    }

    /// The row-by-row drawing sets exactly the pixels a test of every pixel sets.
    #[test]
    fn rows_set_the_same_pixels_as_the_whole_box() {
        let lines = [
            line(0.0),
            Line {
                tool: Tool::Highlighter,
                width: 18.0,
                points: vec![[10.0, 900.0, 0.3], [11.0, 400.0, 0.9], [600.0, 402.5, 0.1]],
            },
            Line {
                tool: Tool::Ballpoint,
                width: 0.5,
                points: vec![[-5.0, 3.0, 0.5], [1005.0, 20.0, 0.5]],
            },
        ];
        let mut m = Mask::around(&lines, MAX_PAGE_WORK).unwrap();
        for l in &lines {
            assert!(m.draw(l));
        }
        let mut brute = 0;
        for y in m.y0..m.y0 + m.height as isize {
            for x in m.x0..m.x0 + m.width as isize {
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                let inked = lines.iter().any(|l| {
                    let (base, gain) = response(l.tool);
                    let radius = |p: f64| (l.width * (base + gain * p) / 2.0).max(0.75);
                    l.points.windows(2).any(|w| {
                        let r = radius(w[0][2]).max(radius(w[1][2]));
                        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                        let t = (((cx - w[0][0]) * dx + (cy - w[0][1]) * dy) / (dx * dx + dy * dy))
                            .clamp(0.0, 1.0);
                        let (px, py) = (w[0][0] + t * dx - cx, w[0][1] + t * dy - cy);
                        px * px + py * py <= r * r
                    })
                });
                assert_eq!(m.get(x, y), inked, "pixel {x}, {y}");
                brute += usize::from(inked);
            }
        }
        assert_eq!(m.count(), brute);
    }

    /// A page beyond the budget is not compared: one too large to allocate, and one whose
    /// strokes take too long to draw.
    #[test]
    fn a_page_beyond_the_budget_is_skipped() {
        let mut small = 1_000;
        assert_eq!(
            difference_within(&[line(0.0)], &[line(0.0)], &mut small),
            None
        );
        assert_eq!(small, 0);
        let scribble = Line {
            tool: Tool::Highlighter,
            width: 100.0,
            points: (0..1000)
                .map(|i| {
                    [
                        100.0 + f64::from(i % 2) * 100.0,
                        100.0 + f64::from(i % 7) * 15.0,
                        1.0,
                    ]
                })
                .collect(),
        };
        let one = std::slice::from_ref(&scribble);
        let mut budget = 10_000_000;
        assert_eq!(difference_within(one, one, &mut budget), None);
        assert_eq!(budget, 0);
        assert_eq!(difference(one, one), Some(0));
    }
}
