//! Small geometry on page units for the segmentation: boxes `[x0, y0, x1, y1]` and points
//! `[x, y]`. Only `+ - * /`, `sqrt` and `libm`, so native and wasm32 builds give the same bits.

/// A box: left, top, right, bottom.
pub type B = [f64; 4];
/// A point.
pub type Pt = [f64; 2];

/// Degrees per radian.
pub const DEG: f64 = 180.0 / core::f64::consts::PI;

/// The box of a point list (inverted infinities for an empty one).
pub fn bbox(pts: &[Pt]) -> B {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in pts {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    b
}

pub fn grow(b: B, d: f64) -> B {
    [b[0] - d, b[1] - d, b[2] + d, b[3] + d]
}

pub fn union(a: B, b: B) -> B {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// The union of many boxes (inverted infinities for none).
pub fn union_all(bs: impl IntoIterator<Item = B>) -> B {
    bs.into_iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        union,
    )
}

pub fn ov_x(a: B, b: B) -> f64 {
    a[2].min(b[2]) - a[0].max(b[0])
}

pub fn ov_y(a: B, b: B) -> f64 {
    a[3].min(b[3]) - a[1].max(b[1])
}

pub fn hits(a: B, b: B) -> bool {
    ov_x(a, b) >= 0.0 && ov_y(a, b) >= 0.0
}

pub fn overlaps(a: B, b: B) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

pub fn cen(b: B) -> Pt {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

pub fn in_box(p: Pt, b: B) -> bool {
    p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3]
}

pub fn w(b: B) -> f64 {
    b[2] - b[0]
}

pub fn h(b: B) -> f64 {
    b[3] - b[1]
}

pub fn area(r: B) -> f64 {
    (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0)
}

pub fn inter_area(a: B, b: B) -> f64 {
    (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0)
}

pub fn hypot(x: f64, y: f64) -> f64 {
    libm::hypot(x, y)
}

pub fn dist(a: Pt, b: Pt) -> f64 {
    hypot(a[0] - b[0], a[1] - b[1])
}

/// The median; NaN for none.
pub fn median(v: &[f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let m = s.len() / 2;
    if s.len() % 2 == 1 {
        s[m]
    } else {
        (s[m - 1] + s[m]) / 2.0
    }
}

pub fn dist_pt_seg(p: Pt, a: Pt, b: Pt) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy)
}

pub fn dist_pt_path(p: Pt, pts: &[Pt]) -> f64 {
    if pts.len() == 1 {
        return dist(p, pts[0]);
    }
    pts.windows(2)
        .map(|s| dist_pt_seg(p, s[0], s[1]))
        .fold(f64::INFINITY, f64::min)
}

pub fn path_len(pts: &[Pt]) -> f64 {
    pts.windows(2).map(|s| dist(s[0], s[1])).sum()
}

/// `n` points evenly spaced along the path.
pub fn resample(pts: &[Pt], n: usize) -> Vec<Pt> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let step = path_len(pts) / (n as f64 - 1.0);
    let mut out = vec![pts[0]];
    let mut acc = 0.0;
    let mut i = 1;
    let mut prev = pts[0];
    while out.len() < n - 1 && i < pts.len() {
        let d = dist(prev, pts[i]);
        if acc + d >= step && d > 0.0 {
            let t = (step - acc) / d;
            prev = [
                prev[0] + t * (pts[i][0] - prev[0]),
                prev[1] + t * (pts[i][1] - prev[1]),
            ];
            out.push(prev);
            acc = 0.0;
        } else {
            acc += d;
            prev = pts[i];
            i += 1;
        }
    }
    let last = pts[pts.len() - 1];
    while out.len() < n {
        out.push(last);
    }
    out
}

/// Ramer-Douglas-Peucker: the indices of the kept points, in order.
pub fn rdp(pts: &[Pt], eps: f64) -> Vec<usize> {
    if pts.len() < 3 {
        return (0..pts.len()).collect();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut md = -1.0;
        let mut mi = 0;
        for i in a + 1..b {
            let d = dist_pt_seg(pts[i], pts[a], pts[b]);
            if d > md {
                md = d;
                mi = i;
            }
        }
        if md > eps {
            keep[mi] = true;
            stack.push((a, mi));
            stack.push((mi, b));
        }
    }
    (0..pts.len()).filter(|&i| keep[i]).collect()
}

/// The angle at `b` between `b → a` and `b → c`, in degrees (180 = straight on).
pub fn angle_at(a: Pt, b: Pt, c: Pt) -> f64 {
    let u = [a[0] - b[0], a[1] - b[1]];
    let v = [c[0] - b[0], c[1] - b[1]];
    let nu = hypot(u[0], u[1]);
    let nv = hypot(v[0], v[1]);
    if nu == 0.0 || nv == 0.0 {
        return 180.0;
    }
    libm::acos(((u[0] * v[0] + u[1] * v[1]) / (nu * nv)).clamp(-1.0, 1.0)) * DEG
}

/// Intervals `[a, b]` that overlap or come within `gap` merged, sorted.
pub fn merge_intervals(iv: &[[f64; 2]], gap: f64) -> Vec<[f64; 2]> {
    let mut s: Vec<[f64; 2]> = iv.iter().copied().filter(|x| x[1] >= x[0]).collect();
    s.sort_by(|p, q| p[0].total_cmp(&q[0]));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for x in s {
        match out.last_mut() {
            Some(last) if x[0] <= last[1] + gap => last[1] = last[1].max(x[1]),
            _ => out.push(x),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdp_keeps_the_corner() {
        let pts = [[0.0, 0.0], [5.0, 0.1], [10.0, 0.0], [10.0, 10.0]];
        assert_eq!(rdp(&pts, 1.0), vec![0, 2, 3]);
    }

    #[test]
    fn resample_spaces_evenly() {
        let r = resample(&[[0.0, 0.0], [10.0, 0.0]], 6);
        assert_eq!(r.len(), 6);
        assert!((r[1][0] - 2.0).abs() < 1e-9 && r[5] == [10.0, 0.0]);
    }

    #[test]
    fn angles_and_medians() {
        assert!((angle_at([1.0, 0.0], [0.0, 0.0], [0.0, 1.0]) - 90.0).abs() < 1e-9);
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(
            merge_intervals(&[[5.0, 6.0], [0.0, 2.0], [1.5, 3.0]], 0.0),
            vec![[0.0, 3.0], [5.0, 6.0]]
        );
    }
}
