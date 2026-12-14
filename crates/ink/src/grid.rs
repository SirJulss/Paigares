//! A uniform grid over a page: which strokes come near a place. The eraser and the lasso ask
//! it for candidates and then test those exactly.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::geom::{P2, Rect};

/// Edge of a grid cell in page units: about 13 mm, a few words of handwriting.
pub const CELL: f64 = 64.0;

/// A cell by column and row.
pub type CellId = (i32, i32);

fn cell_of(v: f64) -> i32 {
    // Saturates far outside any page instead of wrapping.
    libm::floor(v / CELL).clamp(-1.0e9, 1.0e9) as i32
}

/// Calls `f` for every cell a rectangle touches.
fn cells_of(r: &Rect, mut f: impl FnMut(CellId)) {
    if r.is_empty()
        || !(r.x0.is_finite() && r.y0.is_finite() && r.x1.is_finite() && r.y1.is_finite())
    {
        return;
    }
    for cy in cell_of(r.y0)..=cell_of(r.y1) {
        for cx in cell_of(r.x0)..=cell_of(r.x1) {
            f((cx, cy));
        }
    }
}

/// The cells a centre line with ink reaching `reach` to each side touches: the cells of every
/// segment's box. Sorted, each cell once.
pub fn cells_of_line(line: &[P2], reach: f64) -> Vec<CellId> {
    let mut out = Vec::new();
    let mut add = |a: P2, b: P2| {
        let mut r = Rect::EMPTY;
        r.include(a);
        r.include(b);
        cells_of(&r.inflate(reach), |c| {
            if out.last() != Some(&c) {
                out.push(c);
            }
        });
    };
    match line {
        [] => {}
        [only] => add(*only, *only),
        _ => {
            for s in line.windows(2) {
                add(s[0], s[1]);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The grid: cell → the handles of the strokes that touch it.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    cells: BTreeMap<CellId, Vec<u32>>,
}

impl Grid {
    /// An empty grid.
    pub fn new() -> Grid {
        Grid::default()
    }

    /// Adds a stroke to the given cells (from [`cells_of_line`]).
    pub fn insert(&mut self, handle: u32, cells: &[CellId]) {
        for &c in cells {
            self.cells.entry(c).or_default().push(handle);
        }
    }

    /// Removes a stroke from the cells it was added to.
    pub fn remove(&mut self, handle: u32, cells: &[CellId]) {
        for c in cells {
            if let Some(list) = self.cells.get_mut(c) {
                list.retain(|&h| h != handle);
                if list.is_empty() {
                    self.cells.remove(c);
                }
            }
        }
    }

    /// The handles of every stroke in a cell the rectangle touches, sorted, each once. A
    /// superset of the strokes whose ink meets the rectangle.
    pub fn query(&self, r: &Rect) -> Vec<u32> {
        let mut out = Vec::new();
        cells_of(r, |c| {
            if let Some(list) = self.cells.get(&c) {
                out.extend_from_slice(list);
            }
        });
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The number of cells in use.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Whether no stroke is in the grid.
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_is_found_near_its_ink_only() {
        let mut g = Grid::new();
        let line = [P2::new(10.0, 10.0), P2::new(300.0, 10.0)];
        let cells = cells_of_line(&line, 1.0);
        assert_eq!(cells, [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);
        g.insert(7, &cells);
        let near = Rect {
            x0: 200.0,
            y0: 5.0,
            x1: 210.0,
            y1: 20.0,
        };
        assert_eq!(g.query(&near), [7]);
        let far = Rect {
            x0: 200.0,
            y0: 500.0,
            x1: 210.0,
            y1: 520.0,
        };
        assert!(g.query(&far).is_empty());
        g.remove(7, &cells);
        assert!(g.is_empty());
        assert!(g.query(&near).is_empty());
    }

    #[test]
    fn negative_coordinates_and_dots() {
        let cells = cells_of_line(&[P2::new(-1.0, -1.0)], 0.5);
        assert_eq!(cells, [(-1, -1)]);
        // A dot on a cell border belongs to both sides.
        let cells = cells_of_line(&[P2::new(64.0, 10.0)], 1.0);
        assert_eq!(cells, [(0, 0), (1, 0)]);
        assert!(cells_of_line(&[], 1.0).is_empty());
    }

    #[test]
    fn broken_rectangles_find_nothing() {
        let mut g = Grid::new();
        g.insert(1, &[(0, 0)]);
        assert!(g.query(&Rect::EMPTY).is_empty());
        let nan = Rect {
            x0: f64::NAN,
            y0: 0.0,
            x1: 1.0,
            y1: 1.0,
        };
        assert!(g.query(&nan).is_empty());
    }
}
