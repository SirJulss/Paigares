//! Bounding boxes of strokes in page units: for a page's `ink_bottom` and for the place undo
//! scrolls to. The box spans the sample points, without the pen width.

use paigares_ink::quant::from_quanta;
use paigares_model::ops::{Matrix, PageRect};

/// An axis-aligned box in page units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Bounds {
    /// The box of a stroke's points, `None` when the bytes are not a stroke v1.
    pub fn of_stroke(bytes: &[u8]) -> Option<Bounds> {
        let stroke = paigares_ink::decode(bytes).ok()?;
        let first = stroke.points.first()?;
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (first.x, first.x, first.y, first.y);
        for p in &stroke.points[1..] {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Some(Bounds {
            min_x: from_quanta(min_x) as f32,
            min_y: from_quanta(min_y) as f32,
            max_x: from_quanta(max_x) as f32,
            max_y: from_quanta(max_y) as f32,
        })
    }

    /// The box around this one after `xf`.
    pub fn transformed(self, xf: Option<Matrix>) -> Bounds {
        let Some(Matrix([a, b, c, d, e, f])) = xf else {
            return self;
        };
        let corners = [
            (self.min_x, self.min_y),
            (self.max_x, self.min_y),
            (self.min_x, self.max_y),
            (self.max_x, self.max_y),
        ]
        .map(|(x, y)| (a * x + c * y + e, b * x + d * y + f));
        let mut out = Bounds {
            min_x: corners[0].0,
            min_y: corners[0].1,
            max_x: corners[0].0,
            max_y: corners[0].1,
        };
        for (x, y) in &corners[1..] {
            out.min_x = out.min_x.min(*x);
            out.max_x = out.max_x.max(*x);
            out.min_y = out.min_y.min(*y);
            out.max_y = out.max_y.max(*y);
        }
        out
    }

    pub fn union(self, other: Bounds) -> Bounds {
        Bounds {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    pub fn rect(self) -> PageRect {
        PageRect {
            x: self.min_x,
            y: self.min_y,
            w: self.max_x - self.min_x,
            h: self.max_y - self.min_y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, InkId, Point, Stroke, Tool};

    #[test]
    fn bounds_follow_the_points_and_the_transform() {
        let mut s = Stroke::new(Tool::Ballpoint, Colour::Ink(InkId::Ink), 160);
        // Quanta: 20 per page unit.
        s.points = vec![
            Point {
                x: 200,
                y: 400,
                ..Point::default()
            },
            Point {
                x: 600,
                y: 300,
                ..Point::default()
            },
        ];
        let b = Bounds::of_stroke(&paigares_ink::encode(&s).unwrap()).unwrap();
        assert_eq!(
            b.rect(),
            PageRect {
                x: 10.0,
                y: 15.0,
                w: 20.0,
                h: 5.0
            }
        );
        let moved = b.transformed(Some(Matrix([2.0, 0.0, 0.0, 2.0, 100.0, 0.0])));
        assert_eq!(
            moved.rect(),
            PageRect {
                x: 120.0,
                y: 30.0,
                w: 40.0,
                h: 10.0
            }
        );
        assert_eq!(b.transformed(None), b);
        assert_eq!(b.union(moved).max_x, 160.0);
        assert!(Bounds::of_stroke(&[1, 2, 3]).is_none());
    }
}
