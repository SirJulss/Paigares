//! Path commands: the form in which outlines leave this crate.
//!
//! A path is a flat list of `f32`: a command code followed by its coordinates in page units.
//! The canvas replays it into a `Path2D`, the PDF exporter into a content stream. Paths are
//! filled with the nonzero rule, because a stroke outline may cross itself.

use alloc::vec::Vec;

use crate::geom::{P2, Rect};

/// `moveTo(x, y)`: code 0, then 2 values.
pub const MOVE: f32 = 0.0;
/// `lineTo(x, y)`: code 1, then 2 values.
pub const LINE: f32 = 1.0;
/// `quadraticCurveTo(cx, cy, x, y)`: code 2, then 4 values.
pub const QUAD: f32 = 2.0;
/// `closePath()`: code 3, no values.
pub const CLOSE: f32 = 3.0;

/// A growing list of path commands with the bounding box of every point and control point.
#[derive(Clone, Debug, Default)]
pub struct PathBuf {
    /// The commands.
    pub cmds: Vec<f32>,
    bounds: Option<Rect>,
}

impl PathBuf {
    /// An empty path.
    pub fn new() -> PathBuf {
        PathBuf::default()
    }

    /// Removes every command and keeps the allocation.
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.bounds = None;
    }

    /// Whether the path has no command.
    pub fn is_empty(&self) -> bool {
        self.cmds.is_empty()
    }

    /// The box around every point and control point, or `None` for an empty path. The curve
    /// itself never leaves it.
    pub fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    fn grow(&mut self, p: P2) {
        let mut r = self.bounds.unwrap_or(Rect::EMPTY);
        r.include(p);
        self.bounds = Some(r);
    }

    /// Starts a new subpath at `p`.
    pub fn move_to(&mut self, p: P2) {
        self.grow(p);
        self.cmds.extend_from_slice(&[MOVE, p.x as f32, p.y as f32]);
    }

    /// A straight line to `p`.
    pub fn line_to(&mut self, p: P2) {
        self.grow(p);
        self.cmds.extend_from_slice(&[LINE, p.x as f32, p.y as f32]);
    }

    /// A quadratic curve to `p` with control point `c`.
    pub fn quad_to(&mut self, c: P2, p: P2) {
        self.grow(c);
        self.grow(p);
        self.cmds
            .extend_from_slice(&[QUAD, c.x as f32, c.y as f32, p.x as f32, p.y as f32]);
    }

    /// Closes the current subpath.
    pub fn close(&mut self) {
        self.cmds.push(CLOSE);
    }

    /// The closed, smoothed path through a polygon: every corner is the control point of a
    /// quadratic curve between the midpoints of its two edges. A corner listed twice stays
    /// sharp. This is the one rule by which an outline polygon becomes a shape, on screen and
    /// in exports.
    pub fn closed_smooth(&mut self, polygon: &[P2]) {
        let n = polygon.len();
        match n {
            0 => {}
            1 | 2 => {
                self.move_to(polygon[0]);
                for &p in &polygon[1..] {
                    self.line_to(p);
                }
                self.close();
            }
            _ => {
                self.move_to(polygon[n - 1].mid(polygon[0]));
                for i in 0..n {
                    self.quad_to(polygon[i], polygon[i].mid(polygon[(i + 1) % n]));
                }
                self.close();
            }
        }
    }
}

/// One decoded command, for tests and for consumers that do not replay the raw list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// `moveTo`.
    Move([f32; 2]),
    /// `lineTo`.
    Line([f32; 2]),
    /// `quadraticCurveTo`: control point, then end point.
    Quad([f32; 2], [f32; 2]),
    /// `closePath`.
    Close,
}

/// Decodes a command list. `None` when the list is malformed.
pub fn commands(cmds: &[f32]) -> Option<Vec<Command>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cmds.len() {
        let code = cmds[i];
        let need = if code == MOVE || code == LINE {
            2
        } else if code == QUAD {
            4
        } else if code == CLOSE {
            0
        } else {
            return None;
        };
        let args = cmds.get(i + 1..i + 1 + need)?;
        out.push(if code == MOVE {
            Command::Move([args[0], args[1]])
        } else if code == LINE {
            Command::Line([args[0], args[1]])
        } else if code == QUAD {
            Command::Quad([args[0], args[1]], [args[2], args[3]])
        } else {
            Command::Close
        });
        i += 1 + need;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_path_of_a_square() {
        let mut p = PathBuf::new();
        p.closed_smooth(&[
            P2::new(0.0, 0.0),
            P2::new(2.0, 0.0),
            P2::new(2.0, 2.0),
            P2::new(0.0, 2.0),
        ]);
        let c = commands(&p.cmds).unwrap();
        assert_eq!(c.len(), 6);
        assert_eq!(c[0], Command::Move([0.0, 1.0]));
        assert_eq!(c[1], Command::Quad([0.0, 0.0], [1.0, 0.0]));
        assert_eq!(c[4], Command::Quad([0.0, 2.0], [0.0, 1.0]));
        assert_eq!(c[5], Command::Close);
        let b = p.bounds().unwrap();
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (0.0, 0.0, 2.0, 2.0));
    }

    #[test]
    fn malformed_lists_are_rejected() {
        assert!(commands(&[MOVE, 1.0]).is_none());
        assert!(commands(&[7.0]).is_none());
        assert_eq!(commands(&[]).unwrap(), alloc::vec![]);
    }
}
