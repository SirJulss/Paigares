//! Hit tests for the stroke eraser and the exact split of the precise eraser.
//!
//! The eraser between two samples is a [`Capsule`] in page units. The precise eraser cuts a
//! stroke where its centre line crosses the capsule and keeps what lies outside as new
//! strokes. A cut is a new sample on the segment it cuts, with every channel interpolated,
//! so the remaining ink ends where the eraser's edge was and not at the nearest old sample.
//!
//! Strokes with a transform are cut in page space, but the pieces are stored in the stroke's
//! own coordinates: a point on a segment keeps its position along the segment under any affine
//! map, so the cut parameters found in page space apply to the stored samples unchanged.

use alloc::vec::Vec;

use crate::geom::{Capsule, P2};
use crate::stroke::{MAX_DUR_MS, Point, Stroke};

/// The tolerance of [`split`] for a stroke without a transform, in page units: two quanta.
/// Multiply it by the transform's scale ([`crate::geom::Affine::scale`]).
pub const CUT_TOLERANCE: f64 = 0.1;

/// Whether the centre line `line` (page units) touches the capsule. A stroke with one point is
/// hit when that point is inside.
pub fn hits(line: &[P2], eraser: &Capsule) -> bool {
    match line {
        [] => false,
        [only] => eraser.contains(*only),
        _ => line
            .windows(2)
            .any(|s| eraser.clip_segment(s[0], s[1]).is_some()),
    }
}

/// A sample between `a` and `b` at `t` (0 to 1), every channel rounded to its stored unit.
fn between(a: &Point, b: &Point, t: f64) -> Point {
    let mix = |from: f64, to: f64| libm::round(from + (to - from) * t);
    Point {
        x: mix(f64::from(a.x), f64::from(b.x)) as i32,
        y: mix(f64::from(a.y), f64::from(b.y)) as i32,
        pressure: mix(f64::from(a.pressure), f64::from(b.pressure)) as u16,
        tilt_x: mix(f64::from(a.tilt_x), f64::from(b.tilt_x)) as i8,
        tilt_y: mix(f64::from(a.tilt_y), f64::from(b.tilt_y)) as i8,
        t: mix(f64::from(a.t), f64::from(b.t)) as u32,
    }
}

/// The eraser shrunk by the tolerance: only ink deeper inside than this is cut.
fn core_of(eraser: &Capsule, tol: f64) -> Capsule {
    Capsule {
        r: (eraser.r - tol).max(eraser.r * 0.5),
        ..*eraser
    }
}

/// The runs of samples that survive the eraser. `None` when the eraser does not reach deeper
/// than `tol` into the centre line; an empty list when nothing survives.
fn surviving_runs(
    points: &[Point],
    line: &[P2],
    eraser: &Capsule,
    tol: f64,
) -> Option<Vec<Vec<Point>>> {
    debug_assert_eq!(points.len(), line.len());
    let n = points.len();
    let core = core_of(eraser, tol);
    if n == 0 {
        return None;
    }
    if n == 1 {
        return core.contains(line[0]).then(Vec::new);
    }
    // One decision per sample, so neighbouring segments agree on their shared sample. A sample
    // in the outer band of width `tol` counts as outside: that is where earlier cuts end.
    let inside: Vec<bool> = line.iter().map(|p| core.contains(*p)).collect();
    let mut touched = false;
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut run: Vec<Point> = Vec::new();
    if !inside[0] {
        run.push(points[0]);
    }
    for i in 0..n - 1 {
        let (p, q) = (line[i], line[i + 1]);
        // Where to cut comes from the full eraser, whether to cut from its core.
        let clip = eraser.clip_segment(p, q);
        let cut = match (inside[i], inside[i + 1]) {
            // The capsule is convex: both ends inside means the whole segment is.
            (true, true) => Some((0.0, 1.0)),
            (false, false) => clip.filter(|_| core.clip_segment(p, q).is_some()),
            (true, false) => Some((0.0, clip.map_or(0.0, |c| c.1))),
            (false, true) => Some((clip.map_or(1.0, |c| c.0), 1.0)),
        };
        let Some((t0, t1)) = cut else {
            run.push(points[i + 1]);
            continue;
        };
        touched = true;
        if !inside[i] {
            let end = between(&points[i], &points[i + 1], t0);
            if run.last().is_none_or(|l| (l.x, l.y) != (end.x, end.y)) {
                run.push(end);
            }
        }
        if !run.is_empty() {
            runs.push(core::mem::take(&mut run));
        }
        if !inside[i + 1] {
            let start = between(&points[i], &points[i + 1], t1);
            let next = points[i + 1];
            if (start.x, start.y) != (next.x, next.y) {
                run.push(start);
            }
            run.push(next);
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    touched.then_some(runs)
}

/// A piece of `parent` with the given samples: the same tool, colour, width, profile and
/// channels; its times start at 0 again and its `t0` moves by the first sample's time.
fn piece(parent: &Stroke, mut points: Vec<Point>) -> Stroke {
    let mut out = Stroke {
        points: Vec::new(),
        ..parent.clone()
    };
    if parent.channels.time {
        let first = points.first().map_or(0, |p| p.t);
        for p in &mut points {
            p.t -= first;
        }
        let last = points.last().map_or(0, |p| p.t);
        out.t0 = parent.t0 + u64::from(first / 2);
        out.dur = last.div_ceil(2).min(MAX_DUR_MS);
    }
    out.points = points;
    out
}

/// Cuts `stroke` with the eraser. `line` is the stroke's centre line in page units (see
/// [`crate::pipeline::centre_line`]), one point per sample.
///
/// Returns `None` when the eraser does not reach the stroke, otherwise the pieces that remain
/// (none when the whole stroke is gone). Every sample outside the eraser is in exactly one
/// piece, in its old order, and no piece holds a sample deeper inside the eraser than `tol`.
///
/// `tol` (page units, see [`CUT_TOLERANCE`]) makes erasing repeatable: a cut ends on the
/// eraser's edge, rounded to a quantum, so it may lie a hair inside. Ink that reaches less
/// than `tol` into the eraser is left alone, and the same eraser never cuts the same place
/// twice.
pub fn split(stroke: &Stroke, line: &[P2], eraser: &Capsule, tol: f64) -> Option<Vec<Stroke>> {
    let runs = surviving_runs(&stroke.points, line, eraser, tol)?;
    Some(runs.into_iter().map(|run| piece(stroke, run)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{decode, encode};
    use crate::pipeline::centre_line;
    use crate::stroke::{Channels, Colour, Tool};

    fn horizontal(n: usize) -> Stroke {
        let mut s = Stroke::new(Tool::Fountain, Colour::default(), 200);
        s.channels = Channels {
            pressure: true,
            tilt: false,
            time: true,
        };
        s.t0 = 1000;
        s.points = (0..n)
            .map(|i| Point {
                x: (i as i32) * 200,
                y: 0,
                pressure: 100 + (i as u16) * 10,
                t: (i as u32) * 16,
                ..Point::default()
            })
            .collect();
        s.dur = ((n as u32 - 1) * 16).div_ceil(2);
        s
    }

    fn disc(x: f64, y: f64, r: f64) -> Capsule {
        Capsule {
            a: P2::new(x, y),
            b: P2::new(x, y),
            r,
        }
    }

    #[test]
    fn a_miss_changes_nothing() {
        let s = horizontal(10);
        let line = centre_line(&s, None);
        assert!(split(&s, &line, &disc(45.0, 20.0, 5.0), CUT_TOLERANCE).is_none());
        assert!(!hits(&line, &disc(45.0, 20.0, 5.0)));
        assert!(hits(&line, &disc(45.0, 4.0, 5.0)));
    }

    #[test]
    fn a_cut_in_the_middle_leaves_two_pieces_that_end_at_the_eraser() {
        // Samples every 10 units; the eraser covers 42 to 48, between two samples.
        let s = horizontal(10);
        let line = centre_line(&s, None);
        let pieces = split(&s, &line, &disc(45.0, 0.0, 3.0), CUT_TOLERANCE).unwrap();
        assert_eq!(pieces.len(), 2);
        let (a, b) = (&pieces[0], &pieces[1]);
        assert_eq!(a.points.len(), 6);
        assert_eq!(a.points[5].x, 840);
        assert_eq!(b.points.len(), 6);
        assert_eq!(b.points[0].x, 960);
        // Interpolated channels at the cuts.
        assert_eq!(a.points[5].pressure, 142);
        assert_eq!(a.points[5].t, 67);
        // Times start again at 0 and t0 moves.
        assert_eq!(b.points[0].t, 0);
        assert_eq!(b.t0, 1000 + 38);
        assert_eq!(a.t0, 1000);
        for p in &pieces {
            assert_eq!(decode(&encode(p).unwrap()).unwrap(), *p);
        }
    }

    #[test]
    fn covering_everything_leaves_nothing() {
        let s = horizontal(5);
        let line = centre_line(&s, None);
        let all = Capsule {
            a: P2::new(-10.0, 0.0),
            b: P2::new(60.0, 0.0),
            r: 2.0,
        };
        assert_eq!(split(&s, &line, &all, CUT_TOLERANCE), Some(Vec::new()));
    }

    #[test]
    fn a_dot_is_erased_whole_or_not_at_all() {
        let mut s = horizontal(1);
        s.dur = 0;
        let line = centre_line(&s, None);
        assert_eq!(
            split(&s, &line, &disc(0.5, 0.0, 1.0), CUT_TOLERANCE),
            Some(Vec::new())
        );
        assert!(split(&s, &line, &disc(5.0, 0.0, 1.0), CUT_TOLERANCE).is_none());
    }

    #[test]
    fn cutting_an_end_off_keeps_one_piece() {
        let s = horizontal(10);
        let line = centre_line(&s, None);
        let pieces = split(&s, &line, &disc(0.0, 0.0, 12.0), CUT_TOLERANCE).unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].points[0].x, 240);
        assert_eq!(pieces[0].points.len(), 9);
    }

    #[test]
    fn a_stroke_without_times_keeps_its_times() {
        let mut s = horizontal(10);
        s.channels.time = false;
        for p in &mut s.points {
            p.t = 0;
        }
        s.dur = 7;
        let line = centre_line(&s, None);
        let pieces = split(&s, &line, &disc(45.0, 0.0, 3.0), CUT_TOLERANCE).unwrap();
        assert_eq!(pieces.len(), 2);
        for p in &pieces {
            assert_eq!((p.t0, p.dur), (1000, 7));
            assert!(encode(p).is_ok());
        }
    }
}
