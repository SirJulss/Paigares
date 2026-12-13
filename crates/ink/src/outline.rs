//! The stroke outline: a port of perfect-freehand 1.2.3 (`getStrokePoints` and
//! `getStrokeOutlinePoints`), rewritten as a streaming state machine.
//!
//! perfect-freehand is MIT licensed, Copyright (c) 2021 Stephen Ruiz Ltd; the licence text is in
//! `crates/ink/LICENSE-perfect-freehand`. <https://github.com/steveruizok/perfect-freehand>
//!
//! # What differs from the original
//!
//! The live layer draws a stroke while it grows and the finished stroke must not change its
//! look when the pen lifts. So every rule here is causal: a point's outline depends on the
//! points before it and on one point after it, never on the end of the stroke.
//!
//! - No streamline pass over the raw points by default; the 1€ filter in front does that job
//!   (the profile keeps a `streamline` value for later profiles).
//! - No simulated pressure: without a pressure channel the width is constant.
//! - No taper, and no skipping of the points within 3 px of the end: both need the total
//!   length.
//! - The starting pressure is the first point's, not the average of the first ten.
//! - Round caps are half discs with 12 steps. The original end cap sweeps one and a half turns.
//! - Flat caps repeat their two corners instead of adding points 1 % away; a repeated corner
//!   stays sharp under [`PathBuf::closed_smooth`].
//! - The radius has a floor (`min_radius × width`) instead of 0.01 px.
//! - The cap at a sharp corner is square to the direction in which the pen arrives at that
//!   point (the original uses the direction one point earlier), and the outline leaves the cap
//!   square to the direction of departure. The original pinches the piece between two sharp
//!   corners in a row to nothing in its middle, which shows in strokes with few points.
//!
//! The corner test, the miter-free offset (`lrp(nextVector, vector, dot)`), the minimum
//! distance between outline points and the sharp-corner caps with 13 steps are the original's.
//!
//! # Shape of the result
//!
//! The outline is one closed polygon. Seen from the pen's direction of travel it runs along the
//! left side from the middle of the start cap to the end, around the end cap, and back along
//! the right side. [`Outliner`] keeps it as two chains that both start at the middle of the
//! start cap, so that the committed part of a growing stroke is cut by a chord across it.

use alloc::vec::Vec;

use crate::geom::P2;
use crate::path::PathBuf;
use crate::profile::{Cap, ToolParams};

/// π plus a hair, as in the original: caps then overlap their neighbours instead of leaving a
/// gap.
const FIXED_PI: f64 = core::f64::consts::PI + 0.0001;
/// Steps of the cap at a sharp corner (14 points per side).
const CORNER_STEPS: u32 = 13;
/// Steps of a round start or end cap.
const CAP_STEPS: u32 = 12;
/// Corners of the disc drawn for a stroke with one point.
const DOT_STEPS: u32 = 16;

/// What the outline needs to know about a stroke's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineParams {
    /// The width at pressure 0.5, in page units.
    pub size: f64,
    /// See [`ToolParams::thinning`].
    pub thinning: f64,
    /// See [`ToolParams::smoothing`].
    pub smoothing: f64,
    /// See [`ToolParams::streamline`].
    pub streamline: f64,
    /// Both ends.
    pub cap: Cap,
    /// The smallest radius in page units.
    pub min_radius: f64,
}

impl OutlineParams {
    /// The parameters of a tool at a width in page units.
    pub fn new(tool: &ToolParams, size: f64) -> OutlineParams {
        OutlineParams {
            size,
            thinning: tool.thinning,
            smoothing: tool.smoothing,
            streamline: tool.streamline,
            cap: tool.cap,
            min_radius: tool.min_radius * size,
        }
    }

    /// The radius at a pressure (0 to 1).
    pub fn radius(&self, pressure: f64) -> f64 {
        let r = if self.thinning != 0.0 {
            self.size * (0.5 - self.thinning * (0.5 - pressure))
        } else {
            self.size / 2.0
        };
        r.max(self.min_radius)
    }
}

/// A point of the centre line with what the outline needs (`StrokePoint` in the original).
#[derive(Clone, Copy, Debug)]
struct StrokePoint {
    point: P2,
    pressure: f64,
    /// Unit vector from this point back to the previous one.
    vector: P2,
}

/// `getStrokePoints`: drops repeated points and the first few points until the pen has moved
/// by the stroke's width.
#[derive(Clone, Copy, Debug)]
struct Tracer {
    /// Weight of the new point against the previous one (1 without streamline).
    t: f64,
    size: f64,
    prev: Option<P2>,
    running: f64,
    reached_min_length: bool,
    /// The newest input point while it is held back by the minimum length. The original lets
    /// the last point of a finished stroke through; [`Tracer::flush`] does that.
    held: Option<StrokePoint>,
}

impl Tracer {
    fn new(par: &OutlineParams) -> Tracer {
        Tracer {
            t: 0.15 + (1.0 - par.streamline) * 0.85,
            size: par.size,
            prev: None,
            running: 0.0,
            reached_min_length: false,
            held: None,
        }
    }

    fn push(&mut self, p: P2, pressure: f64) -> Option<StrokePoint> {
        let Some(prev) = self.prev else {
            self.prev = Some(p);
            return Some(StrokePoint {
                point: p,
                pressure,
                vector: P2::new(1.0, 1.0),
            });
        };
        let point = prev.lerp(p, self.t);
        if point == prev {
            self.held = None;
            return None;
        }
        let sp = StrokePoint {
            point,
            pressure,
            vector: prev.minus(point).uni(),
        };
        self.running += point.dist(prev);
        if !self.reached_min_length {
            if self.running < self.size {
                self.held = Some(sp);
                return None;
            }
            self.reached_min_length = true;
        }
        self.held = None;
        self.prev = Some(point);
        Some(sp)
    }

    /// The point held back by the minimum length, if the stroke ends on it.
    fn flush(&mut self) -> Option<StrokePoint> {
        let sp = self.held.take()?;
        self.prev = Some(sp.point);
        Some(sp)
    }
}

/// The running state of `getStrokeOutlinePoints`.
#[derive(Clone, Copy, Debug)]
struct Core {
    /// Index of the next stroke point.
    idx: usize,
    prev_vector: P2,
    /// The last point pushed to the left and right side.
    pl: P2,
    pr: P2,
    prev_sharp: bool,
    /// The radius of the last processed point.
    radius: f64,
}

/// Processes one stroke point: appends its outline points to `left` and `right`. `next` is the
/// vector of the following stroke point, `None` for the last point of the stroke.
fn step(
    core: &mut Core,
    par: &OutlineParams,
    sp: &StrokePoint,
    vector: P2,
    next: Option<P2>,
    left: &mut Vec<P2>,
    right: &mut Vec<P2>,
) {
    let point = sp.point;
    let radius = par.radius(sp.pressure);
    core.radius = radius;
    let idx = core.idx;
    core.idx += 1;

    let is_last = next.is_none();
    let next_vector = next.unwrap_or(vector);
    let next_dpr = if is_last {
        1.0
    } else {
        vector.dot(next_vector)
    };
    let prev_dpr = vector.dot(core.prev_vector);
    let sharp = prev_dpr < 0.0 && !core.prev_sharp;
    let next_sharp = next_dpr < 0.0;

    if sharp || next_sharp {
        // A sharp corner gets a round cap on both sides. The cap is square to the direction of
        // arrival: this point's own when the turn is here, the earlier one when it was missed.
        let arrive = if next_sharp { vector } else { core.prev_vector };
        let offset = arrive.per().times(radius);
        for k in 0..=CORNER_STEPS {
            let t = f64::from(k) / f64::from(CORNER_STEPS);
            let tl = point.minus(offset).rot_around(point, FIXED_PI * t);
            left.push(tl);
            core.pl = tl;
            let tr = point.plus(offset).rot_around(point, -FIXED_PI * t);
            right.push(tr);
            core.pr = tr;
        }
        if next_sharp {
            // Leave the cap square to the direction of departure, so the piece up to the next
            // point has its full width even when that point is a sharp corner too.
            let leave = next_vector.per().times(radius);
            core.pl = point.minus(leave);
            left.push(core.pl);
            core.pr = point.plus(leave);
            right.push(core.pr);
            core.prev_sharp = true;
        }
        return;
    }
    core.prev_sharp = false;

    if is_last {
        let offset = vector.per().times(radius);
        left.push(point.minus(offset));
        right.push(point.plus(offset));
        return;
    }

    // The offset between the two neighbouring directions, shortened at bends.
    let offset = next_vector.lerp(vector, next_dpr).per().times(radius);
    let min_distance = (par.size * par.smoothing) * (par.size * par.smoothing);
    let tl = point.minus(offset);
    if idx <= 1 || core.pl.dist2(tl) > min_distance {
        left.push(tl);
        core.pl = tl;
    }
    let tr = point.plus(offset);
    if idx <= 1 || core.pr.dist2(tr) > min_distance {
        right.push(tr);
        core.pr = tr;
    }
    core.prev_vector = vector;
}

/// Processes a stroke point, the first one included: the first point also brings the start
/// cap, split in the middle between the two chains.
fn advance(
    core: &mut Core,
    par: &OutlineParams,
    sp: &StrokePoint,
    next: Option<&StrokePoint>,
    left: &mut Vec<P2>,
    right: &mut Vec<P2>,
) {
    if core.idx > 0 {
        step(
            core,
            par,
            sp,
            sp.vector,
            next.map(|n| n.vector),
            left,
            right,
        );
        return;
    }
    // The first point takes the direction of the second (`points[0].vector = points[1].vector`).
    let Some(next) = next else {
        return;
    };
    let vector = next.vector;
    core.prev_vector = vector;
    let mut l = Vec::new();
    let mut r = Vec::new();
    step(core, par, sp, vector, Some(vector), &mut l, &mut r);
    let (Some(&l0), Some(&r0)) = (l.first(), r.first()) else {
        return;
    };
    let first = sp.point;
    match par.cap {
        Cap::Round => {
            // From the right side around the back to the left side.
            let cap = |k: u32| r0.rot_around(first, FIXED_PI * f64::from(k) / f64::from(CAP_STEPS));
            let mid = CAP_STEPS / 2;
            left.extend((mid..CAP_STEPS).map(cap));
            right.extend((1..=mid).rev().map(cap));
        }
        Cap::Flat => {
            left.extend([first, l0]);
            right.extend([first, r0]);
        }
    }
    left.append(&mut l);
    right.append(&mut r);
}

/// The cap after the last point: from the left side around the front to the right side.
fn end_cap(par: &OutlineParams, last: &StrokePoint, radius: f64, out: &mut Vec<P2>) {
    let direction = last.vector.flipped().per();
    let start = last.point.plus(direction.times(radius));
    match par.cap {
        Cap::Round => {
            out.extend((1..CAP_STEPS).map(|k| {
                start.rot_around(last.point, FIXED_PI * f64::from(k) / f64::from(CAP_STEPS))
            }));
        }
        Cap::Flat => {
            out.extend([start, last.point.minus(direction.times(radius))]);
        }
    }
}

/// The disc of a stroke with a single point.
fn dot(par: &OutlineParams, sp: &StrokePoint, out: &mut Vec<P2>) {
    let start = sp.point.plus(P2::new(par.radius(sp.pressure), 0.0));
    out.extend((0..DOT_STEPS).map(|k| {
        start.rot_around(
            sp.point,
            core::f64::consts::TAU * f64::from(k) / f64::from(DOT_STEPS),
        )
    }));
}

/// Builds the outline of one stroke point by point.
///
/// Feed the centre line with [`Outliner::push`], then either call [`Outliner::finish`] and read
/// [`Outliner::polygon`] (a finished stroke), or call [`Outliner::commit`] and
/// [`Outliner::tip`] after every batch of points (the live layer):
///
/// - `commit` returns the part of the shape that can no longer change, as a path that overlaps
///   what was committed before only inside the stroke. Drawing every committed path once gives
///   the finished shape without painting any edge twice.
/// - `tip` returns the rest, up to the pen and through any predicted points. It is redrawn
///   from scratch after every batch.
#[derive(Clone, Debug)]
pub struct Outliner {
    par: OutlineParams,
    tracer: Tracer,
    core: Core,
    /// The newest stroke point; it is processed when the next one arrives or the stroke ends.
    pending: Option<StrokePoint>,
    /// The left and right chain, both starting at the middle of the start cap.
    left: Vec<P2>,
    right: Vec<P2>,
    /// The end cap, set by [`Outliner::finish`].
    cap: Vec<P2>,
    /// The disc of a one-point stroke, set by [`Outliner::finish`].
    dot: Vec<P2>,
    /// Committed up to the curves whose control points are `left[cut.0]` and `right[cut.1]`.
    cut: Option<(usize, usize)>,
    /// Midpoint of the chord at the cut, and of the chord before it.
    chord_mid: P2,
    chord_mid_prev: P2,
    finished: bool,
}

impl Outliner {
    /// An outliner for one stroke.
    pub fn new(par: OutlineParams) -> Outliner {
        Outliner {
            par,
            tracer: Tracer::new(&par),
            core: Core {
                idx: 0,
                prev_vector: P2::new(1.0, 1.0),
                pl: P2::new(0.0, 0.0),
                pr: P2::new(0.0, 0.0),
                prev_sharp: false,
                radius: par.radius(0.5),
            },
            pending: None,
            left: Vec::new(),
            right: Vec::new(),
            cap: Vec::new(),
            dot: Vec::new(),
            cut: None,
            chord_mid: P2::new(0.0, 0.0),
            chord_mid_prev: P2::new(0.0, 0.0),
            finished: false,
        }
    }

    /// Adds a point of the centre line with its pressure (0 to 1, after the pressure curve).
    /// Ignored after [`Outliner::finish`].
    pub fn push(&mut self, p: P2, pressure: f64) {
        if self.finished {
            return;
        }
        if let Some(sp) = self.tracer.push(p, pressure) {
            self.accept(sp);
        }
    }

    fn accept(&mut self, sp: StrokePoint) {
        if let Some(prev) = self.pending {
            advance(
                &mut self.core,
                &self.par,
                &prev,
                Some(&sp),
                &mut self.left,
                &mut self.right,
            );
        }
        self.pending = Some(sp);
    }

    /// Ends the stroke: the last point gets its outline and the end cap.
    pub fn finish(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        if let Some(sp) = self.tracer.flush() {
            self.accept(sp);
        }
        let Some(last) = self.pending.take() else {
            return;
        };
        if self.core.idx == 0 {
            dot(&self.par, &last, &mut self.dot);
            return;
        }
        advance(
            &mut self.core,
            &self.par,
            &last,
            None,
            &mut self.left,
            &mut self.right,
        );
        end_cap(&self.par, &last, self.core.radius, &mut self.cap);
    }

    /// The outline polygon of the finished stroke: empty before [`Outliner::finish`] and for a
    /// stroke without points.
    pub fn polygon(&self) -> Vec<P2> {
        if !self.finished {
            return Vec::new();
        }
        if !self.dot.is_empty() {
            return self.dot.clone();
        }
        let mut out = Vec::with_capacity(self.left.len() + self.cap.len() + self.right.len());
        out.extend_from_slice(&self.left);
        out.extend_from_slice(&self.cap);
        out.extend(self.right.iter().skip(1).rev());
        out
    }

    fn mid_left(&self, k: usize) -> P2 {
        self.left[k].mid(self.left[k + 1])
    }

    fn mid_right(&self, k: usize) -> P2 {
        self.right[k].mid(self.right[k + 1])
    }

    /// A point inside the committed part, behind the chord at the cut. Paths that continue from
    /// the cut start here, so they overlap the committed part instead of leaving a seam.
    fn wedge(&self) -> P2 {
        self.chord_mid.lerp(self.chord_mid_prev, 0.5)
    }

    /// Appends to `out` the part of the shape that became final since the last call. Nothing
    /// is appended when nothing became final.
    pub fn commit(&mut self, out: &mut PathBuf) {
        if self.finished || self.left.len() < 2 || self.right.len() < 2 {
            return;
        }
        let new_cut = (self.left.len() - 2, self.right.len() - 2);
        match self.cut {
            None => {
                // The first piece starts on the right side and runs around the start cap.
                out.move_to(self.mid_right(0));
                for k in 0..=new_cut.0 {
                    out.quad_to(self.left[k], self.mid_left(k));
                }
                out.line_to(self.mid_right(new_cut.1));
                for k in (1..=new_cut.1).rev() {
                    out.quad_to(self.right[k], self.mid_right(k - 1));
                }
                out.close();
                self.chord_mid_prev = self.left[0];
            }
            Some(cut) => {
                if cut == new_cut {
                    return;
                }
                out.move_to(self.wedge());
                out.line_to(self.mid_left(cut.0));
                for k in cut.0 + 1..=new_cut.0 {
                    out.quad_to(self.left[k], self.mid_left(k));
                }
                out.line_to(self.mid_right(new_cut.1));
                for k in (cut.1 + 1..=new_cut.1).rev() {
                    out.quad_to(self.right[k], self.mid_right(k - 1));
                }
                out.close();
                self.chord_mid_prev = self.chord_mid;
            }
        }
        self.cut = Some(new_cut);
        self.chord_mid = self.mid_left(new_cut.0).mid(self.mid_right(new_cut.1));
    }

    /// Appends to `out` everything that is not committed, as if the stroke ended now: after
    /// the points pushed so far and after `predicted` (centre-line points that are drawn but
    /// not kept). After [`Outliner::finish`] this is the final piece of the shape.
    pub fn tip(&self, predicted: &[(P2, f64)], out: &mut PathBuf) {
        let mut tl = Vec::new();
        let mut tr = Vec::new();
        let mut cap = Vec::new();
        if self.finished {
            if !self.dot.is_empty() {
                out.closed_smooth(&self.dot);
                return;
            }
            cap.extend_from_slice(&self.cap);
        } else {
            let mut tracer = self.tracer;
            let mut core = self.core;
            let mut pending = self.pending;
            let par = &self.par;
            let mut feed = |sp: StrokePoint, core: &mut Core, pending: &mut Option<StrokePoint>| {
                if let Some(prev) = *pending {
                    advance(core, par, &prev, Some(&sp), &mut tl, &mut tr);
                }
                *pending = Some(sp);
            };
            for &(p, pressure) in predicted {
                if let Some(sp) = tracer.push(p, pressure) {
                    feed(sp, &mut core, &mut pending);
                }
            }
            if let Some(sp) = tracer.flush() {
                feed(sp, &mut core, &mut pending);
            }
            let Some(last) = pending else {
                return;
            };
            if core.idx == 0 {
                let mut disc = Vec::new();
                dot(par, &last, &mut disc);
                out.closed_smooth(&disc);
                return;
            }
            advance(&mut core, par, &last, None, &mut tl, &mut tr);
            end_cap(par, &last, core.radius, &mut cap);
        }

        match self.cut {
            None => {
                let mut poly = Vec::new();
                poly.extend_from_slice(&self.left);
                poly.extend_from_slice(&tl);
                poly.extend_from_slice(&cap);
                poly.extend(tr.iter().rev());
                poly.extend(self.right.iter().skip(1).rev());
                // Without committed points the right chain's first point is in `tr`.
                if self.right.is_empty() {
                    poly.pop();
                }
                out.closed_smooth(&poly);
            }
            Some(cut) => {
                let mut rest = Vec::new();
                rest.extend_from_slice(&self.left[cut.0 + 1..]);
                rest.extend_from_slice(&tl);
                rest.extend_from_slice(&cap);
                rest.extend(tr.iter().rev());
                rest.extend(self.right[cut.1 + 1..].iter().rev());
                out.move_to(self.wedge());
                out.line_to(self.mid_left(cut.0));
                for pair in rest.windows(2) {
                    out.quad_to(pair[0], pair[0].mid(pair[1]));
                }
                if let Some(&last) = rest.last() {
                    out.quad_to(last, self.mid_right(cut.1));
                }
                out.close();
            }
        }
    }
}

/// The outline polygon of a whole centre line.
pub fn outline_polygon(points: impl IntoIterator<Item = (P2, f64)>, par: OutlineParams) -> Vec<P2> {
    let mut o = Outliner::new(par);
    for (p, pressure) in points {
        o.push(p, pressure);
    }
    o.finish();
    o.polygon()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::path::{Command, commands};
    use crate::profile::profile;
    use crate::stroke::Tool;
    use alloc::collections::BTreeSet;

    fn par(tool: Tool, size: f64) -> OutlineParams {
        OutlineParams::new(profile(1).unwrap().tool(tool), size)
    }

    fn line(n: usize) -> Vec<(P2, f64)> {
        (0..n)
            .map(|i| (P2::new(10.0 + i as f64 * 1.5, 20.0), 0.5))
            .collect()
    }

    fn zigzag(n: usize) -> Vec<(P2, f64)> {
        (0..n)
            .map(|i| {
                let x = i as f64 * 1.3;
                let y = if (i / 6) % 2 == 0 {
                    (i % 6) as f64 * 2.0
                } else {
                    10.0 - (i % 6) as f64 * 2.0
                };
                (P2::new(x, y), 0.2 + 0.1 * (i % 7) as f64)
            })
            .collect()
    }

    #[test]
    fn no_points_no_outline() {
        assert!(outline_polygon([], par(Tool::Fountain, 2.0)).is_empty());
    }

    #[test]
    fn one_point_is_a_disc() {
        let poly = outline_polygon([(P2::new(5.0, 5.0), 0.5)], par(Tool::Ballpoint, 2.0));
        assert_eq!(poly.len(), DOT_STEPS as usize);
        for p in &poly {
            assert!((p.dist(P2::new(5.0, 5.0)) - 1.0).abs() < 1e-9);
        }
        // The same point again is still one point.
        let again = outline_polygon(
            [(P2::new(5.0, 5.0), 0.5), (P2::new(5.0, 5.0), 0.5)],
            par(Tool::Ballpoint, 2.0),
        );
        assert_eq!(again, poly);
    }

    #[test]
    fn a_short_stroke_keeps_its_last_point() {
        // Two points closer than the width: the original lets the last point through.
        let poly = outline_polygon(
            [(P2::new(0.0, 0.0), 0.5), (P2::new(0.5, 0.0), 0.5)],
            par(Tool::Ballpoint, 2.0),
        );
        let max_x = poly.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let min_x = poly.iter().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!((max_x - 1.5).abs() < 0.01, "front of the end cap: {max_x}");
        assert!((min_x + 1.0).abs() < 0.01, "back of the start cap: {min_x}");
    }

    #[test]
    fn a_straight_line_has_the_stored_width() {
        let poly = outline_polygon(line(40), par(Tool::Ballpoint, 2.0));
        let (mut top, mut bottom) = (f64::MAX, f64::MIN);
        for p in &poly {
            top = top.min(p.y);
            bottom = bottom.max(p.y);
        }
        assert!((bottom - top - 2.0).abs() < 1e-6, "{top}..{bottom}");
    }

    #[test]
    fn pressure_changes_the_width_of_the_fountain_pen_only() {
        let width = |tool, pressure: f64| {
            let pts: Vec<_> = line(40).into_iter().map(|(p, _)| (p, pressure)).collect();
            let poly = outline_polygon(pts, par(tool, 2.0));
            let top = poly.iter().map(|p| p.y).fold(f64::MAX, f64::min);
            let bottom = poly.iter().map(|p| p.y).fold(f64::MIN, f64::max);
            bottom - top
        };
        assert!(width(Tool::Fountain, 1.0) > 1.5 * width(Tool::Fountain, 0.1));
        assert_eq!(width(Tool::Highlighter, 1.0), width(Tool::Highlighter, 0.1));
        // Never thinner than the floor.
        assert!(width(Tool::Fountain, 0.0) >= 2.0 * 0.05 * 2.0);
    }

    #[test]
    fn a_sparse_zigzag_keeps_its_width_between_sharp_corners() {
        // A "Z" of four points: both inner points are sharp corners.
        let z = [
            (P2::new(0.0, 0.0), 0.5),
            (P2::new(40.0, 0.0), 0.5),
            (P2::new(0.0, 60.0), 0.5),
            (P2::new(40.0, 60.0), 0.5),
        ];
        let poly = outline_polygon(z, par(Tool::Ballpoint, 4.0));
        // Half way along the diagonal the outline's edges are 2 away, not crossing there.
        let mid = P2::new(20.0, 30.0);
        let nearest = (0..poly.len())
            .map(|i| {
                let edge = crate::geom::Capsule {
                    a: poly[i],
                    b: poly[(i + 1) % poly.len()],
                    r: 0.0,
                };
                edge.axis_dist(mid)
            })
            .fold(f64::MAX, f64::min);
        assert!(
            (nearest - 2.0).abs() < 0.05,
            "half width at the middle of the diagonal: {nearest}"
        );
        // And the corner points are covered by their caps.
        for corner in [P2::new(40.0, 0.0), P2::new(0.0, 60.0)] {
            let reach = poly.iter().map(|p| p.dist(corner)).fold(f64::MAX, f64::min);
            assert!((reach - 2.0).abs() < 1e-6, "{reach}");
        }
    }

    #[test]
    fn flat_caps_end_at_the_last_point() {
        let poly = outline_polygon(line(40), par(Tool::Highlighter, 10.0));
        let max_x = poly.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        let min_x = poly.iter().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!((max_x - (10.0 + 39.0 * 1.5)).abs() < 1e-9);
        assert!((min_x - 10.0).abs() < 1e-9);
    }

    #[test]
    fn every_value_is_finite() {
        for tool in Tool::ALL {
            for pts in [line(3), line(100), zigzag(200)] {
                let poly = outline_polygon(pts, par(tool, 2.3));
                assert!(poly.len() >= 4);
                assert!(poly.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
            }
        }
    }

    type Curve = ([u32; 2], [u32; 2]);

    fn curves(cmds: &[f32]) -> BTreeSet<Curve> {
        commands(cmds)
            .unwrap()
            .into_iter()
            .filter_map(|c| match c {
                Command::Quad(a, b) => Some((a.map(f32::to_bits), b.map(f32::to_bits))),
                _ => None,
            })
            .collect()
    }

    /// The curves of the committed pieces and of the last piece, for a commit after every
    /// `every` points.
    fn streamed(points: &[(P2, f64)], par: OutlineParams, every: usize) -> BTreeSet<Curve> {
        let mut o = Outliner::new(par);
        let mut out = PathBuf::new();
        for (i, &(p, pressure)) in points.iter().enumerate() {
            o.push(p, pressure);
            if (i + 1) % every == 0 {
                o.commit(&mut out);
            }
        }
        o.finish();
        o.tip(&[], &mut out);
        curves(&out.cmds)
    }

    #[test]
    fn committed_pieces_add_up_to_the_finished_shape() {
        for tool in Tool::ALL {
            for pts in [line(2), line(3), line(50), zigzag(7), zigzag(120)] {
                let p = par(tool, 2.0);
                let mut whole = PathBuf::new();
                whole.closed_smooth(&outline_polygon(pts.clone(), p));
                let want = curves(&whole.cmds);
                for every in [1, 2, 3, 7, 1000] {
                    assert_eq!(
                        streamed(&pts, p, every),
                        want,
                        "{tool:?}, {} points, commit every {every}",
                        pts.len()
                    );
                }
            }
        }
    }

    #[test]
    fn the_tip_reaches_the_pen_and_the_prediction() {
        let pts = line(20);
        let mut o = Outliner::new(par(Tool::Ballpoint, 2.0));
        let mut sink = PathBuf::new();
        for &(p, pressure) in &pts {
            o.push(p, pressure);
            o.commit(&mut sink);
        }
        let last_x = pts[19].0.x;
        let mut tip = PathBuf::new();
        o.tip(&[], &mut tip);
        let reach = tip.bounds().unwrap().x1;
        assert!((reach - (last_x + 1.0)).abs() < 0.01, "{reach}");

        let mut ahead = PathBuf::new();
        o.tip(&[(P2::new(last_x + 3.0, 20.0), 0.5)], &mut ahead);
        let reach = ahead.bounds().unwrap().x1;
        assert!((reach - (last_x + 4.0)).abs() < 0.01, "{reach}");

        // Asking for the tip changes nothing.
        let mut again = PathBuf::new();
        o.tip(&[], &mut again);
        assert_eq!(again.cmds, tip.cmds);
    }

    #[test]
    fn the_first_point_shows_at_once() {
        let mut o = Outliner::new(par(Tool::Fountain, 2.0));
        o.push(P2::new(3.0, 4.0), 0.5);
        let mut commit = PathBuf::new();
        o.commit(&mut commit);
        assert!(commit.is_empty());
        let mut tip = PathBuf::new();
        o.tip(&[], &mut tip);
        let b = tip.bounds().unwrap();
        assert!(b.contains(P2::new(3.0, 4.0)));
        assert!(b.x1 - b.x0 > 1.0);
    }
}
