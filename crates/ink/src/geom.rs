//! Small 2D geometry in page units: points, rectangles and the affine transform of `ink_xf`.
//!
//! Everything is `f64` and uses only `+ - * /`, `sqrt` and the `libm` functions, so native and
//! wasm32 builds give the same bits.

/// A point or vector in page units.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct P2 {
    /// Horizontal, growing to the right.
    pub x: f64,
    /// Vertical, growing downwards.
    pub y: f64,
}

impl P2 {
    /// A point from its coordinates.
    pub const fn new(x: f64, y: f64) -> P2 {
        P2 { x, y }
    }

    /// `self + o`.
    pub fn plus(self, o: P2) -> P2 {
        P2::new(self.x + o.x, self.y + o.y)
    }

    /// `self - o`.
    pub fn minus(self, o: P2) -> P2 {
        P2::new(self.x - o.x, self.y - o.y)
    }

    /// `self * k`.
    pub fn times(self, k: f64) -> P2 {
        P2::new(self.x * k, self.y * k)
    }

    /// The negated vector.
    pub fn flipped(self) -> P2 {
        P2::new(-self.x, -self.y)
    }

    /// The vector turned by a quarter: `(y, -x)`.
    pub fn per(self) -> P2 {
        P2::new(self.y, -self.x)
    }

    /// Dot product.
    pub fn dot(self, o: P2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// Squared length.
    pub fn len2(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    /// Length.
    pub fn len(self) -> f64 {
        libm::sqrt(self.len2())
    }

    /// Squared distance to `o`.
    pub fn dist2(self, o: P2) -> f64 {
        self.minus(o).len2()
    }

    /// Distance to `o`.
    pub fn dist(self, o: P2) -> f64 {
        libm::sqrt(self.dist2(o))
    }

    /// The unit vector, or zero for a zero vector (never NaN).
    pub fn uni(self) -> P2 {
        let l = self.len();
        if l > 0.0 {
            P2::new(self.x / l, self.y / l)
        } else {
            P2::new(0.0, 0.0)
        }
    }

    /// `self + (o - self) * t`.
    pub fn lerp(self, o: P2, t: f64) -> P2 {
        P2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    /// The midpoint of `self` and `o`.
    pub fn mid(self, o: P2) -> P2 {
        P2::new((self.x + o.x) * 0.5, (self.y + o.y) * 0.5)
    }

    /// `self` turned around `c` by `angle` radians (towards +y for a positive angle).
    pub fn rot_around(self, c: P2, angle: f64) -> P2 {
        let s = libm::sin(angle);
        let k = libm::cos(angle);
        let px = self.x - c.x;
        let py = self.y - c.y;
        P2::new(px * k - py * s + c.x, px * s + py * k + c.y)
    }
}

/// An axis-aligned rectangle given by its corners. Empty when `x1 < x0` or `y1 < y0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x0: f64,
    /// Top edge.
    pub y0: f64,
    /// Right edge.
    pub x1: f64,
    /// Bottom edge.
    pub y1: f64,
}

impl Rect {
    /// The empty rectangle: the neutral element of [`Rect::include`] and [`Rect::union`].
    pub const EMPTY: Rect = Rect {
        x0: f64::INFINITY,
        y0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
    };

    /// Whether the rectangle holds no point.
    pub fn is_empty(&self) -> bool {
        self.x1 < self.x0 || self.y1 < self.y0
    }

    /// Grows the rectangle to hold `p`.
    pub fn include(&mut self, p: P2) {
        self.x0 = self.x0.min(p.x);
        self.y0 = self.y0.min(p.y);
        self.x1 = self.x1.max(p.x);
        self.y1 = self.y1.max(p.y);
    }

    /// The smallest rectangle holding both.
    pub fn union(&self, o: &Rect) -> Rect {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    /// The rectangle grown by `d` on every side. An empty rectangle stays empty.
    pub fn inflate(&self, d: f64) -> Rect {
        if self.is_empty() {
            return *self;
        }
        Rect {
            x0: self.x0 - d,
            y0: self.y0 - d,
            x1: self.x1 + d,
            y1: self.y1 + d,
        }
    }

    /// Whether the two rectangles share a point.
    pub fn intersects(&self, o: &Rect) -> bool {
        !self.is_empty()
            && !o.is_empty()
            && self.x0 <= o.x1
            && o.x0 <= self.x1
            && self.y0 <= o.y1
            && o.y0 <= self.y1
    }

    /// Whether `p` lies inside or on the edge.
    pub fn contains(&self, p: P2) -> bool {
        p.x >= self.x0 && p.x <= self.x1 && p.y >= self.y0 && p.y <= self.y1
    }
}

/// The affine transform of a stroke (`ink_xf`): `x' = a·x + c·y + e`, `y' = b·x + d·y + f`,
/// like `DOMMatrix`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// x scale.
    pub a: f64,
    /// y skew.
    pub b: f64,
    /// x skew.
    pub c: f64,
    /// y scale.
    pub d: f64,
    /// x translation in page units.
    pub e: f64,
    /// y translation in page units.
    pub f: f64,
}

impl Affine {
    /// The identity.
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// A transform from the six `f32` values stored in `ink_xf`. `None` unless every entry is
    /// finite with |v| ≤ 10⁶ and |ad − bc| ≥ 10⁻⁶ (the rule of the ink batch format).
    pub fn from_f32(m: [f32; 6]) -> Option<Affine> {
        if m.iter().any(|v| !v.is_finite() || v.abs() > 1.0e6) {
            return None;
        }
        let xf = Affine {
            a: f64::from(m[0]),
            b: f64::from(m[1]),
            c: f64::from(m[2]),
            d: f64::from(m[3]),
            e: f64::from(m[4]),
            f: f64::from(m[5]),
        };
        if xf.det().abs() < 1.0e-6 {
            return None;
        }
        Some(xf)
    }

    /// A translation.
    pub fn translate(dx: f64, dy: f64) -> Affine {
        Affine {
            e: dx,
            f: dy,
            ..Affine::IDENTITY
        }
    }

    /// A uniform scale by `s` around `centre`.
    pub fn scale_around(s: f64, centre: P2) -> Affine {
        Affine {
            a: s,
            b: 0.0,
            c: 0.0,
            d: s,
            e: centre.x - s * centre.x,
            f: centre.y - s * centre.y,
        }
    }

    /// The determinant `ad − bc`.
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// The factor by which lengths grow on average: `sqrt(|det|)`. Stroke widths scale by it.
    pub fn scale(&self) -> f64 {
        libm::sqrt(self.det().abs())
    }

    /// The transformed point.
    pub fn apply(&self, p: P2) -> P2 {
        P2::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// `self` applied after `first`: `(self ∘ first)(p) = self(first(p))`.
    pub fn after(&self, first: &Affine) -> Affine {
        Affine {
            a: self.a * first.a + self.c * first.b,
            b: self.b * first.a + self.d * first.b,
            c: self.a * first.c + self.c * first.d,
            d: self.b * first.c + self.d * first.d,
            e: self.a * first.e + self.c * first.f + self.e,
            f: self.b * first.e + self.d * first.f + self.f,
        }
    }

    /// The inverse, or `None` when the determinant is 0 or not finite.
    pub fn inverse(&self) -> Option<Affine> {
        let det = self.det();
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let a = self.d / det;
        let b = -self.b / det;
        let c = -self.c / det;
        let d = self.a / det;
        Some(Affine {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }

    /// The six values as stored (`f32`).
    pub fn to_f32(self) -> [f32; 6] {
        [
            self.a as f32,
            self.b as f32,
            self.c as f32,
            self.d as f32,
            self.e as f32,
            self.f as f32,
        ]
    }
}

/// A segment swept by a disc: the eraser between two samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    /// Start of the axis.
    pub a: P2,
    /// End of the axis; equal to `a` for a disc.
    pub b: P2,
    /// Radius, at least 0.
    pub r: f64,
}

impl Capsule {
    /// The bounding box.
    pub fn bounds(&self) -> Rect {
        let mut r = Rect::EMPTY;
        r.include(self.a);
        r.include(self.b);
        r.inflate(self.r)
    }

    /// Distance from `p` to the axis.
    pub fn axis_dist(&self, p: P2) -> f64 {
        let ab = self.b.minus(self.a);
        let l2 = ab.len2();
        if l2 <= 0.0 {
            return p.dist(self.a);
        }
        let t = (p.minus(self.a).dot(ab) / l2).clamp(0.0, 1.0);
        p.dist(self.a.plus(ab.times(t)))
    }

    /// Whether `p` is inside or on the edge.
    pub fn contains(&self, p: P2) -> bool {
        self.axis_dist(p) <= self.r
    }

    /// The part of the segment `p → q` inside the capsule, as parameters `0 ≤ t0 ≤ t1 ≤ 1`, or
    /// `None` when the segment stays outside. A capsule is convex, so the part is one interval.
    pub fn clip_segment(&self, p: P2, q: P2) -> Option<(f64, f64)> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut take = |iv: Option<(f64, f64)>| {
            if let Some((t0, t1)) = iv {
                lo = lo.min(t0);
                hi = hi.max(t1);
            }
        };
        take(clip_disc(p, q, self.a, self.r));
        let axis = self.b.minus(self.a);
        let len = axis.len();
        if len > 0.0 {
            take(clip_disc(p, q, self.b, self.r));
            take(clip_box(p, q, self.a, axis.times(1.0 / len), len, self.r));
        }
        if lo <= hi { Some((lo, hi)) } else { None }
    }
}

/// The part of `p → q` inside the disc around `c`.
fn clip_disc(p: P2, q: P2, c: P2, r: f64) -> Option<(f64, f64)> {
    let d = q.minus(p);
    let m = p.minus(c);
    let qa = d.len2();
    let qc = m.len2() - r * r;
    if qa <= 0.0 {
        return if qc <= 0.0 { Some((0.0, 1.0)) } else { None };
    }
    let half_b = m.dot(d);
    let disc = half_b * half_b - qa * qc;
    if disc < 0.0 {
        return None;
    }
    let s = libm::sqrt(disc);
    let t0 = ((-half_b - s) / qa).max(0.0);
    let t1 = ((-half_b + s) / qa).min(1.0);
    if t0 <= t1 { Some((t0, t1)) } else { None }
}

/// The part of `p → q` inside the box that starts at `a`, runs `len` along the unit vector `u`
/// and reaches `r` to both sides.
fn clip_box(p: P2, q: P2, a: P2, u: P2, len: f64, r: f64) -> Option<(f64, f64)> {
    let v = u.per();
    let m = p.minus(a);
    let d = q.minus(p);
    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;
    // Two slabs: 0 ≤ along ≤ len and -r ≤ across ≤ r.
    for (start, step, min, max) in [(m.dot(u), d.dot(u), 0.0, len), (m.dot(v), d.dot(v), -r, r)] {
        if step == 0.0 {
            if start < min || start > max {
                return None;
            }
            continue;
        }
        let ta = (min - start) / step;
        let tb = (max - start) / step;
        let (near, far) = if ta <= tb { (ta, tb) } else { (tb, ta) };
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, t1))
}

/// Whether `p` lies inside the closed polygon, by the nonzero winding rule (a lasso may cross
/// itself). Fewer than 3 corners hold nothing.
pub fn point_in_polygon(p: P2, polygon: &[P2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut winding = 0i32;
    let mut a = polygon[polygon.len() - 1];
    for &b in polygon {
        let side = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y {
            if b.y > p.y && side > 0.0 {
                winding += 1;
            }
        } else if b.y <= p.y && side < 0.0 {
            winding -= 1;
        }
        a = b;
    }
    winding != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_composes_and_inverts() {
        let m = Affine {
            a: 2.0,
            b: 0.5,
            c: -0.25,
            d: 1.5,
            e: 10.0,
            f: -4.0,
        };
        let inv = m.inverse().unwrap();
        let p = P2::new(3.0, 7.0);
        let back = inv.apply(m.apply(p));
        assert!(back.dist(p) < 1e-12);
        let t = Affine::translate(5.0, 6.0);
        assert_eq!(t.after(&m).apply(p), m.apply(p).plus(P2::new(5.0, 6.0)));
        assert_eq!(Affine::IDENTITY.after(&m), m);
        let s = Affine::scale_around(2.0, P2::new(1.0, 1.0));
        assert_eq!(s.apply(P2::new(1.0, 1.0)), P2::new(1.0, 1.0));
        assert_eq!(s.apply(P2::new(2.0, 1.0)), P2::new(3.0, 1.0));
        assert_eq!(s.scale(), 2.0);
    }

    #[test]
    fn affine_rejects_what_the_batch_format_rejects() {
        assert!(Affine::from_f32([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).is_some());
        assert!(Affine::from_f32([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]).is_none());
        assert!(Affine::from_f32([f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0]).is_none());
        assert!(Affine::from_f32([1.0, 0.0, 0.0, 1.0, 2.0e6, 0.0]).is_none());
    }

    #[test]
    fn capsule_clips_a_crossing_segment() {
        let c = Capsule {
            a: P2::new(0.0, 0.0),
            b: P2::new(10.0, 0.0),
            r: 1.0,
        };
        let (t0, t1) = c
            .clip_segment(P2::new(5.0, -4.0), P2::new(5.0, 4.0))
            .unwrap();
        assert!((t0 - 0.375).abs() < 1e-12 && (t1 - 0.625).abs() < 1e-12);
        assert!(
            c.clip_segment(P2::new(-5.0, 3.0), P2::new(15.0, 3.0))
                .is_none()
        );
        // Through the round end.
        let (t0, t1) = c
            .clip_segment(P2::new(10.5, -4.0), P2::new(10.5, 4.0))
            .unwrap();
        let half = libm::sqrt(0.75) / 8.0;
        assert!((t0 - (0.5 - half)).abs() < 1e-12 && (t1 - (0.5 + half)).abs() < 1e-12);
        // A disc.
        let d = Capsule {
            a: P2::new(0.0, 0.0),
            b: P2::new(0.0, 0.0),
            r: 2.0,
        };
        assert_eq!(
            d.clip_segment(P2::new(-4.0, 0.0), P2::new(4.0, 0.0)),
            Some((0.25, 0.75))
        );
        assert!(d.contains(P2::new(2.0, 0.0)));
        assert!(!d.contains(P2::new(2.0, 0.1)));
    }

    #[test]
    fn polygon_winding() {
        let square = [
            P2::new(0.0, 0.0),
            P2::new(10.0, 0.0),
            P2::new(10.0, 10.0),
            P2::new(0.0, 10.0),
        ];
        assert!(point_in_polygon(P2::new(5.0, 5.0), &square));
        assert!(!point_in_polygon(P2::new(15.0, 5.0), &square));
        assert!(!point_in_polygon(P2::new(5.0, -1.0), &square));
        assert!(!point_in_polygon(P2::new(5.0, 5.0), &square[..2]));
        // A figure of eight: both lobes count with the nonzero rule.
        let eight = [
            P2::new(0.0, 0.0),
            P2::new(10.0, 10.0),
            P2::new(10.0, 0.0),
            P2::new(0.0, 10.0),
        ];
        assert!(point_in_polygon(P2::new(2.0, 5.0), &eight));
        assert!(point_in_polygon(P2::new(8.0, 5.0), &eight));
        assert!(!point_in_polygon(P2::new(5.0, 1.0), &eight));
    }
}
