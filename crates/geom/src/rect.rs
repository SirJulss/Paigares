//! Axis-aligned rectangles in quanta.

use paigares_ink::Stroke;

/// An axis-aligned rectangle in quanta, edges included. `min` is never greater than `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rect {
    /// Left edge.
    pub min_x: i32,
    /// Top edge.
    pub min_y: i32,
    /// Right edge.
    pub max_x: i32,
    /// Bottom edge.
    pub max_y: i32,
}

impl Rect {
    /// The rectangle spanned by two corners in any order.
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect {
            min_x: x0.min(x1),
            min_y: y0.min(y1),
            max_x: x0.max(x1),
            max_y: y0.max(y1),
        }
    }

    /// The bounding box of a stroke's sample points (without the pen width), or `None` for a
    /// stroke without points.
    pub fn of_stroke(stroke: &Stroke) -> Option<Rect> {
        let (first, rest) = stroke.points.split_first()?;
        let start = Rect::new(first.x, first.y, first.x, first.y);
        Some(
            rest.iter()
                .fold(start, |r, p| r.union(Rect::new(p.x, p.y, p.x, p.y))),
        )
    }

    /// The smallest rectangle containing both.
    pub fn union(self, other: Rect) -> Rect {
        Rect {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    /// The overlap, if any.
    pub fn intersection(self, other: Rect) -> Option<Rect> {
        let r = Rect {
            min_x: self.min_x.max(other.min_x),
            min_y: self.min_y.max(other.min_y),
            max_x: self.max_x.min(other.max_x),
            max_y: self.max_y.min(other.max_y),
        };
        (r.min_x <= r.max_x && r.min_y <= r.max_y).then_some(r)
    }

    /// Width in quanta.
    pub fn width(self) -> i64 {
        i64::from(self.max_x) - i64::from(self.min_x)
    }

    /// Height in quanta.
    pub fn height(self) -> i64 {
        i64::from(self.max_y) - i64::from(self.min_y)
    }

    /// Area in square quanta. Exact for every rectangle of valid coordinates.
    pub fn area(self) -> i64 {
        self.width() * self.height()
    }

    /// The share of `self` covered by `other`, as a fraction numerator and denominator, so the
    /// "≥ 50 % overlap" rule for re-attaching corrections stays in integers.
    pub fn covered_by(self, other: Rect) -> (i64, i64) {
        let covered = self.intersection(other).map_or(0, Rect::area);
        (covered, self.area())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, Point, Tool};

    #[test]
    fn bbox_of_a_stroke() {
        let mut s = Stroke::new(Tool::Fountain, Colour::default(), 200);
        assert_eq!(Rect::of_stroke(&s), None);
        for (x, y) in [(10, 50), (-4, 70), (30, 20)] {
            s.points.push(Point {
                x,
                y,
                ..Point::default()
            });
        }
        assert_eq!(Rect::of_stroke(&s), Some(Rect::new(-4, 20, 30, 70)));
    }

    #[test]
    fn overlap_rules() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, 0, 150, 100);
        assert_eq!(a.intersection(b), Some(Rect::new(50, 0, 100, 100)));
        assert_eq!(a.covered_by(b), (5_000, 10_000));
        assert_eq!(a.intersection(Rect::new(200, 200, 300, 300)), None);
        assert_eq!(a.union(b), Rect::new(0, 0, 150, 100));
        let huge = Rect::new(-(1 << 24), -(1 << 24), 1 << 24, 1 << 24);
        assert_eq!(huge.area(), 1 << 50);
    }
}
