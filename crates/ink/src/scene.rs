//! The ink of one page, ready for the tools: strokes by handle with their transform, a grid
//! index, the stroke eraser's hit test, the precise eraser and the lasso.
//!
//! A handle is a `u32` the caller chooses; the ink engine maps stroke ids to handles. All
//! results come in ascending handle order, so they are the same on every platform.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::codec::encode;
use crate::erase::{CUT_TOLERANCE, hits, split};
use crate::geom::{Affine, Capsule, P2, Rect, point_in_polygon};
use crate::grid::{CellId, Grid, cells_of_line};
use crate::pipeline::{Look, centre_line, ink_bounds};
use crate::stroke::Stroke;

/// A stroke on the page.
#[derive(Clone, Debug)]
struct Entry {
    stroke: Stroke,
    xf: Option<Affine>,
    width: Option<u16>,
    /// The centre line in page units.
    line: Vec<P2>,
    /// Half the width in page units after the transform.
    half: f64,
    bounds: Rect,
    cells: Vec<CellId>,
}

/// A piece the precise eraser left over.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// Its handle in the scene.
    pub handle: u32,
    /// The piece in stroke format v1.
    pub bytes: Vec<u8>,
    /// The box around its ink in page units.
    pub bounds: Rect,
}

/// What the precise eraser did to one stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The stroke that was cut; it is no longer in the scene.
    pub parent: u32,
    /// What remains of it, in the order of the old samples. Empty when nothing remains.
    pub pieces: Vec<Piece>,
}

/// The ink of one page.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    strokes: BTreeMap<u32, Entry>,
    grid: Grid,
}

impl Scene {
    /// An empty page.
    pub fn new() -> Scene {
        Scene::default()
    }

    /// The number of strokes.
    pub fn len(&self) -> usize {
        self.strokes.len()
    }

    /// Whether the page has no stroke.
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Adds a stroke, or replaces the one with this handle. `width` overrides the stored width
    /// (`ink_style`). Returns the box around its ink.
    pub fn put(
        &mut self,
        handle: u32,
        stroke: Stroke,
        xf: Option<Affine>,
        width: Option<u16>,
    ) -> Rect {
        self.remove(handle);
        let line = centre_line(&stroke, xf);
        let half = Look::of(&stroke, xf, width).size() / 2.0;
        let bounds = ink_bounds(&stroke, xf, width);
        let cells = cells_of_line(&line, half);
        self.grid.insert(handle, &cells);
        self.strokes.insert(
            handle,
            Entry {
                stroke,
                xf,
                width,
                line,
                half,
                bounds,
                cells,
            },
        );
        bounds
    }

    /// Removes a stroke. Returns whether it was there.
    pub fn remove(&mut self, handle: u32) -> bool {
        match self.strokes.remove(&handle) {
            Some(e) => {
                self.grid.remove(handle, &e.cells);
                true
            }
            None => false,
        }
    }

    /// Sets a stroke's transform. Returns the new box around its ink, or `None` for an unknown
    /// handle.
    pub fn set_transform(&mut self, handle: u32, xf: Option<Affine>) -> Option<Rect> {
        let e = self.strokes.get(&handle)?;
        let (stroke, width) = (e.stroke.clone(), e.width);
        Some(self.put(handle, stroke, xf, width))
    }

    /// The box around a stroke's ink in page units.
    pub fn bounds(&self, handle: u32) -> Option<Rect> {
        self.strokes.get(&handle).map(|e| e.bounds)
    }

    /// The box around the ink of the given strokes, or of the whole page for `None`. Empty
    /// ([`Rect::is_empty`]) when none of them exists.
    pub fn bounds_of(&self, handles: Option<&[u32]>) -> Rect {
        let mut r = Rect::EMPTY;
        match handles {
            Some(handles) => {
                for h in handles {
                    if let Some(e) = self.strokes.get(h) {
                        r = r.union(&e.bounds);
                    }
                }
            }
            None => {
                for e in self.strokes.values() {
                    r = r.union(&e.bounds);
                }
            }
        }
        r
    }

    /// The eraser grown by a stroke's half width: where its centre line has to pass for the
    /// eraser's edge to touch its ink.
    fn reach(eraser: &Capsule, e: &Entry) -> Capsule {
        Capsule {
            r: eraser.r + e.half,
            ..*eraser
        }
    }

    /// The largest half width on the page; the grid query grows by it.
    fn max_half(&self) -> f64 {
        self.strokes.values().fold(0.0, |m, e| m.max(e.half))
    }

    /// The strokes whose ink the eraser touches (stroke eraser).
    pub fn hit(&self, eraser: &Capsule) -> Vec<u32> {
        let area = eraser.bounds().inflate(self.max_half());
        self.grid
            .query(&area)
            .into_iter()
            .filter(|h| {
                self.strokes
                    .get(h)
                    .is_some_and(|e| hits(&e.line, &Scene::reach(eraser, e)))
            })
            .collect()
    }

    /// Cuts every stroke the eraser touches (precise eraser). The cut strokes leave the scene
    /// and their pieces join it with the handles `next_handle`, `next_handle + 1`, … in the
    /// order of the result; a piece keeps its parent's transform and width override.
    pub fn erase(&mut self, eraser: &Capsule, next_handle: u32) -> Vec<Cut> {
        let area = eraser.bounds().inflate(self.max_half());
        let mut next = next_handle;
        let mut cuts = Vec::new();
        for parent in self.grid.query(&area) {
            let Some(e) = self.strokes.get(&parent) else {
                continue;
            };
            let tol = CUT_TOLERANCE * e.xf.map_or(1.0, |xf| xf.scale());
            let Some(parts) = split(&e.stroke, &e.line, &Scene::reach(eraser, e), tol) else {
                continue;
            };
            let (xf, width) = (e.xf, e.width);
            self.remove(parent);
            let mut pieces = Vec::new();
            for part in parts {
                // A piece of a valid stroke is valid; one that is not is dropped, not kept
                // unsaveable.
                let Ok(bytes) = encode(&part) else {
                    continue;
                };
                let bounds = self.put(next, part, xf, width);
                pieces.push(Piece {
                    handle: next,
                    bytes,
                    bounds,
                });
                next = next.wrapping_add(1);
            }
            cuts.push(Cut { parent, pieces });
        }
        cuts
    }

    /// The strokes the lasso selects: those with more than half of their samples inside the
    /// polygon (page units, closed by the engine, nonzero winding).
    pub fn lasso(&self, polygon: &[P2]) -> Vec<u32> {
        let mut area = Rect::EMPTY;
        for p in polygon {
            area.include(*p);
        }
        self.grid
            .query(&area)
            .into_iter()
            .filter(|h| {
                self.strokes.get(h).is_some_and(|e| {
                    let inside = e
                        .line
                        .iter()
                        .filter(|p| area.contains(**p) && point_in_polygon(**p, polygon))
                        .count();
                    2 * inside > e.line.len()
                })
            })
            .collect()
    }

    /// The stroke nearest to `p` among those whose ink is within `slack` of it: what a tap
    /// selects.
    pub fn pick(&self, p: P2, slack: f64) -> Option<u32> {
        let probe = Capsule {
            a: p,
            b: p,
            r: slack,
        };
        let mut best: Option<(f64, u32)> = None;
        for h in self.hit(&probe) {
            let Some(e) = self.strokes.get(&h) else {
                continue;
            };
            let d = distance(&e.line, p) - e.half;
            // On a tie the newer stroke (higher handle) wins: it is drawn on top.
            if best.is_none_or(|(bd, _)| d <= bd) {
                best = Some((d, h));
            }
        }
        best.map(|(_, h)| h)
    }
}

/// The distance from `p` to a centre line.
fn distance(line: &[P2], p: P2) -> f64 {
    match line {
        [] => f64::INFINITY,
        [only] => only.dist(p),
        _ => line
            .windows(2)
            .map(|s| {
                Capsule {
                    a: s[0],
                    b: s[1],
                    r: 0.0,
                }
                .axis_dist(p)
            })
            .fold(f64::INFINITY, f64::min),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::decode;
    use crate::stroke::{Colour, Point, Tool};

    /// A horizontal stroke of width 2 from (x, y) to (x + len, y), a sample every 5 units.
    fn stroke(x: f64, y: f64, len: f64) -> Stroke {
        let mut s = Stroke::new(Tool::Ballpoint, Colour::default(), 200);
        let n = (len / 5.0) as i32;
        s.points = (0..=n)
            .map(|i| Point {
                x: ((x + f64::from(i) * 5.0) * 20.0) as i32,
                y: (y * 20.0) as i32,
                ..Point::default()
            })
            .collect();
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
    fn the_stroke_eraser_touches_ink_not_centre_lines() {
        let mut scene = Scene::new();
        scene.put(1, stroke(100.0, 100.0, 50.0), None, None);
        scene.put(2, stroke(100.0, 120.0, 50.0), None, None);
        // 1.5 above stroke 1: the eraser's edge (radius 1) reaches the ink (half width 1).
        assert_eq!(scene.hit(&disc(120.0, 98.5, 1.0)), [1]);
        assert!(scene.hit(&disc(120.0, 97.5, 1.0)).is_empty());
        // A sweep across both.
        let sweep = Capsule {
            a: P2::new(125.0, 90.0),
            b: P2::new(125.0, 130.0),
            r: 1.0,
        };
        assert_eq!(scene.hit(&sweep), [1, 2]);
    }

    #[test]
    fn the_precise_eraser_replaces_a_stroke_by_its_pieces() {
        let mut scene = Scene::new();
        scene.put(1, stroke(100.0, 100.0, 50.0), None, None);
        scene.put(2, stroke(100.0, 300.0, 50.0), None, None);
        let cuts = scene.erase(&disc(125.0, 100.0, 3.0), 10);
        assert_eq!(cuts.len(), 1);
        assert_eq!(cuts[0].parent, 1);
        assert_eq!(cuts[0].pieces.len(), 2);
        assert_eq!(cuts[0].pieces[0].handle, 10);
        assert_eq!(cuts[0].pieces[1].handle, 11);
        assert_eq!(scene.len(), 3);
        assert!(scene.bounds(1).is_none());
        // The ink ends 4 units from the eraser's centre: radius 3 plus half the width.
        let left = decode(&cuts[0].pieces[0].bytes).unwrap();
        assert_eq!(left.points.last().unwrap().x, 121 * 20);
        let right = decode(&cuts[0].pieces[1].bytes).unwrap();
        assert_eq!(right.points[0].x, 129 * 20);
        // Erasing again where the gap is does nothing.
        assert!(scene.erase(&disc(125.0, 100.0, 3.0), 20).is_empty());
        // The pieces can be cut again.
        let again = scene.erase(&disc(110.0, 100.0, 1.0), 20);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].parent, 10);
    }

    #[test]
    fn a_transformed_stroke_is_cut_where_it_is_drawn() {
        let mut scene = Scene::new();
        let xf = Affine::scale_around(2.0, P2::new(0.0, 0.0));
        // Drawn from (200, 200) to (300, 200) with width 4.
        scene.put(1, stroke(100.0, 100.0, 50.0), Some(xf), None);
        assert!(scene.hit(&disc(250.0, 100.0, 5.0)).is_empty());
        let cuts = scene.erase(&disc(250.0, 200.0, 4.0), 5);
        assert_eq!(cuts[0].pieces.len(), 2);
        // Radius 4 plus half width 2 on the page are 3 units in the stroke's own space.
        let left = decode(&cuts[0].pieces[0].bytes).unwrap();
        assert_eq!(left.points.last().unwrap().x, 122 * 20);
        // The pieces keep the transform.
        let b = scene.bounds(5).unwrap();
        assert!((b.x0 - (200.0 - 2.0 * 1.15)).abs() < 1e-9, "{b:?}");
    }

    #[test]
    fn the_lasso_takes_strokes_that_are_mostly_inside() {
        let mut scene = Scene::new();
        scene.put(1, stroke(100.0, 100.0, 50.0), None, None);
        scene.put(2, stroke(100.0, 120.0, 200.0), None, None);
        scene.put(3, stroke(500.0, 500.0, 50.0), None, None);
        let around = [
            P2::new(90.0, 90.0),
            P2::new(160.0, 90.0),
            P2::new(160.0, 130.0),
            P2::new(90.0, 130.0),
        ];
        // Stroke 2 is mostly outside.
        assert_eq!(scene.lasso(&around), [1]);
        assert!(scene.lasso(&around[..2]).is_empty());
        assert!(scene.lasso(&[]).is_empty());
    }

    #[test]
    fn a_tap_picks_the_nearest_stroke() {
        let mut scene = Scene::new();
        scene.put(1, stroke(100.0, 100.0, 50.0), None, None);
        scene.put(2, stroke(100.0, 106.0, 50.0), None, None);
        assert_eq!(scene.pick(P2::new(120.0, 102.0), 4.0), Some(1));
        assert_eq!(scene.pick(P2::new(120.0, 104.5), 4.0), Some(2));
        assert_eq!(scene.pick(P2::new(120.0, 103.0), 4.0), Some(2));
        assert_eq!(scene.pick(P2::new(120.0, 200.0), 4.0), None);
    }

    #[test]
    fn moving_a_stroke_moves_it_in_the_index() {
        let mut scene = Scene::new();
        scene.put(1, stroke(100.0, 100.0, 50.0), None, None);
        let moved = scene
            .set_transform(1, Some(Affine::translate(0.0, 500.0)))
            .unwrap();
        assert!((moved.y0 - (600.0 - 1.15)).abs() < 1e-9);
        assert!(scene.hit(&disc(120.0, 100.0, 2.0)).is_empty());
        assert_eq!(scene.hit(&disc(120.0, 600.0, 2.0)), [1]);
        assert!(scene.set_transform(9, None).is_none());
        let all = scene.bounds_of(None);
        assert_eq!(all, scene.bounds_of(Some(&[1, 9])));
        assert!(scene.bounds_of(Some(&[9])).is_empty());
    }
}
