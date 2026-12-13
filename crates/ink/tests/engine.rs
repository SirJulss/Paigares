//! Property tests for the ink engine: the outline, the eraser, the lasso and the page index.

use std::collections::BTreeSet;

use paigares_ink::erase::{CUT_TOLERANCE, hits, split};
use paigares_ink::geom::{Affine, Capsule, P2, Rect, point_in_polygon};
use paigares_ink::path::{Command, PathBuf, commands};
use paigares_ink::pipeline::{LiveStroke, centre_line, ink_bounds, outline, outline_path};
use paigares_ink::quant::from_width;
use paigares_ink::scene::Scene;
use paigares_ink::{
    Channels, Colour, HighlighterId, InkId, InputKind, Point, Stroke, Tool, decode, encode,
};
use proptest::prelude::*;

/// A pen-like stroke on an A4 page: a random walk with pressure and uneven times.
fn stroke() -> impl Strategy<Value = Stroke> {
    let step = (-150i32..150, -150i32..150, 0u16..=1023, 0u32..40);
    (
        prop::sample::select(Tool::ALL.to_vec()),
        30u16..3000,
        any::<(bool, bool)>(),
        (0i32..20_000, 0i32..28_000),
        prop::collection::vec(step, 0..120),
    )
        .prop_map(|(tool, width, (pressure, time), (x0, y0), steps)| {
            let colour = if tool == Tool::Highlighter {
                Colour::Highlighter(HighlighterId::Yellow)
            } else {
                Colour::Ink(InkId::Ink)
            };
            let mut s = Stroke::new(tool, colour, width);
            s.channels = Channels {
                pressure,
                tilt: false,
                time,
            };
            s.input = InputKind::Synthetic;
            let (mut x, mut y, mut t) = (x0, y0, 0u32);
            s.points.push(Point {
                x,
                y,
                pressure: if pressure { 400 } else { 0 },
                ..Point::default()
            });
            for (dx, dy, p, dt) in steps {
                x += dx;
                y += dy;
                t += dt;
                s.points.push(Point {
                    x,
                    y,
                    pressure: if pressure { p } else { 0 },
                    t: if time { t } else { 0 },
                    ..Point::default()
                });
            }
            s.dur = if time { t.div_ceil(2) } else { 0 };
            s
        })
}

/// Identity, a move, a uniform scale, or a general matrix; all exact in `f32`.
fn transform() -> impl Strategy<Value = Option<Affine>> {
    let sixteenth = |r: std::ops::Range<i32>| r.prop_map(|v| v as f32 / 16.0);
    prop_oneof![
        3 => Just(None),
        1 => (sixteenth(-4000..4000), sixteenth(-4000..4000))
            .prop_map(|(e, f)| Affine::from_f32([1.0, 0.0, 0.0, 1.0, e, f])),
        1 => (sixteenth(4..64), sixteenth(-2000..2000), sixteenth(-2000..2000))
            .prop_map(|(s, e, f)| Affine::from_f32([s, 0.0, 0.0, s, e, f])),
        1 => (
            sixteenth(8..32),
            sixteenth(-6..6),
            sixteenth(-6..6),
            sixteenth(8..32),
            sixteenth(-2000..2000),
            sixteenth(-2000..2000)
        )
            .prop_map(|(a, b, c, d, e, f)| Affine::from_f32([a, b, c, d, e, f])),
    ]
}

/// An eraser sweep somewhere on or near the page.
fn eraser() -> impl Strategy<Value = Capsule> {
    let unit = |r: std::ops::Range<i32>| r.prop_map(|v| f64::from(v) / 16.0);
    (
        unit(-800..17_000),
        unit(-800..23_000),
        unit(-1600..1600),
        unit(-1600..1600),
        unit(8..640),
        any::<bool>(),
    )
        .prop_map(|(x, y, dx, dy, r, still)| {
            let a = P2::new(x, y);
            let b = if still { a } else { P2::new(x + dx, y + dy) };
            Capsule { a, b, r }
        })
}

/// An eraser that starts on the stroke, so most cases cut something.
fn eraser_on(line: Vec<P2>) -> impl Strategy<Value = Capsule> {
    let n = line.len();
    (0..n, -320i32..320, -320i32..320, 8i32..320, any::<bool>()).prop_map(
        move |(i, dx, dy, r, still)| {
            let a = line[i];
            let b = if still {
                a
            } else {
                P2::new(a.x + f64::from(dx) / 16.0, a.y + f64::from(dy) / 16.0)
            };
            Capsule {
                a,
                b,
                r: f64::from(r) / 16.0,
            }
        },
    )
}

type Curve = ([u32; 2], [u32; 2]);

fn curves(cmds: &[f32]) -> BTreeSet<Curve> {
    commands(cmds)
        .expect("a well-formed path")
        .into_iter()
        .filter_map(|c| match c {
            Command::Quad(a, b) => Some((a.map(f32::to_bits), b.map(f32::to_bits))),
            _ => None,
        })
        .collect()
}

proptest! {
    /// The outline of any stroke is finite, closed and inside the box the tiles cull by.
    #[test]
    fn outline_is_finite_and_inside_its_bounds(s in stroke(), xf in transform(), width in prop::option::of(30u16..3000)) {
        let mut path = PathBuf::new();
        outline_path(&s, xf, width, &mut path);
        prop_assert!(path.cmds.iter().all(|v| v.is_finite()));
        let cmds = commands(&path.cmds).expect("a well-formed path");
        prop_assert!(matches!(cmds.first(), Some(Command::Move(_))));
        prop_assert_eq!(cmds.last(), Some(&Command::Close));
        prop_assert!(outline(&s, xf, width).len() >= 4);

        let limit = ink_bounds(&s, xf, width).inflate(1e-6);
        let b = path.bounds().expect("a path has bounds");
        prop_assert!(b.x0 >= limit.x0 && b.y0 >= limit.y0 && b.x1 <= limit.x1 && b.y1 <= limit.y1,
            "{:?} leaves {:?}", b, limit);
    }

    /// What the live layer draws while the pen is down is the shape of the stored stroke: the
    /// committed pieces and the last piece hold exactly the curves of the finished outline,
    /// whatever the batches were.
    #[test]
    fn live_pieces_are_the_stored_outline(s in stroke(), batch in 1usize..9, predict in any::<bool>()) {
        let mut live = LiveStroke::begin(
            s.tool, s.colour, s.width, InputKind::Pen, s.channels.pressure, false, 1_765_000_000_000,
        ).expect("a valid look");
        let mut committed = PathBuf::new();
        let mut last_tip = PathBuf::new();
        for chunk in s.points.chunks(batch) {
            prop_assert_eq!(live.push(chunk), chunk.len());
            live.commit(&mut committed);
            let mut tip = PathBuf::new();
            let ahead = if predict { &chunk[chunk.len() - 1..] } else { &[] };
            live.tip(ahead, &mut tip);
            prop_assert!(!tip.is_empty());
            prop_assert!(tip.cmds.iter().all(|v| v.is_finite()));
            // The tip without a prediction is what remains to be drawn.
            last_tip.clear();
            live.tip(&[], &mut last_tip);
        }
        let (stored, bytes) = live.finish().expect("a stroke with samples");
        prop_assert_eq!(&decode(&bytes).expect("decodes"), &stored);

        let mut whole = PathBuf::new();
        outline_path(&stored, None, None, &mut whole);
        let mut drawn = curves(&committed.cmds);
        drawn.extend(curves(&last_tip.cmds));
        prop_assert_eq!(drawn, curves(&whole.cmds));
    }

    /// The precise eraser keeps every sample outside the eraser, in order and once; no piece
    /// reaches deeper into the eraser than the tolerance; pieces are valid strokes; and the
    /// same eraser finds nothing more to cut.
    #[test]
    fn precise_eraser_keeps_what_is_outside(
        (s, xf, e) in (stroke(), transform()).prop_flat_map(|(s, xf)| {
            let line = centre_line(&s, xf);
            (Just(s), Just(xf), prop_oneof![eraser(), eraser_on(line)])
        })
    ) {
        let line = centre_line(&s, xf);
        let scale = xf.map_or(1.0, |xf| xf.scale());
        let tol = CUT_TOLERANCE * scale;
        let Some(pieces) = split(&s, &line, &e, tol) else {
            // Untouched: nothing of the stroke is deeper inside than the tolerance.
            for p in &line {
                prop_assert!(e.axis_dist(*p) > e.r - tol - 1e-9);
            }
            return Ok(());
        };
        prop_assert!(hits(&line, &e));

        // Every sample outside is kept, in order, exactly once.
        let outside: Vec<Point> = s.points.iter().zip(&line)
            .filter(|(_, at)| e.axis_dist(**at) > e.r)
            .map(|(p, _)| *p)
            .collect();
        let rebase = |piece: &Stroke| -> Vec<Point> {
            // Undo the time shift of a piece to compare with the parent's samples.
            let shift = if s.channels.time { ((piece.t0 - s.t0) * 2) as u32 } else { 0 };
            piece.points.iter().map(|p| Point { t: p.t + shift, ..*p }).collect()
        };
        let kept: Vec<Point> = pieces.iter().flat_map(rebase).collect();
        let mut at = 0;
        for want in &outside {
            let found = kept[at..].iter().position(|p| {
                (p.x, p.y, p.pressure) == (want.x, want.y, want.pressure) && p.t.abs_diff(want.t) <= 1
            });
            prop_assert!(found.is_some(), "a sample outside the eraser was lost: {:?}", want);
            at += found.unwrap_or(0) + 1;
        }

        // No sample of a piece lies deeper inside than the tolerance plus the rounding of a cut
        // (half a quantum per axis, stretched by the transform).
        let stretch = xf.map_or(1.0, |m| (m.a.abs() + m.c.abs()).max(m.b.abs() + m.d.abs()));
        let slack = tol + 0.036 * stretch + 1e-9;
        let mut total = 0;
        for piece in &pieces {
            prop_assert!(!piece.points.is_empty());
            prop_assert_eq!(&decode(&encode(piece).expect("a valid piece")).expect("decodes"), piece);
            prop_assert_eq!((piece.tool, piece.colour, piece.width, piece.channels),
                (s.tool, s.colour, s.width, s.channels));
            let piece_line = centre_line(piece, xf);
            for p in &piece_line {
                prop_assert!(e.axis_dist(*p) > e.r - slack, "a piece reaches {} into the eraser",
                    e.r - e.axis_dist(*p));
            }
            // Cutting again with the same eraser changes nothing.
            prop_assert!(split(piece, &piece_line, &e, tol).is_none());
            total += piece.points.len();
        }
        // A cut adds at most two samples per piece.
        prop_assert!(total <= s.points.len() + 2 * pieces.len());
    }

    /// The winding test agrees with a rectangle test for rectangles, in both directions.
    #[test]
    fn polygon_test_agrees_with_a_rectangle(
        x0 in -100i32..100, y0 in -100i32..100, w in 1i32..200, h in 1i32..200,
        px in -150i32..350, py in -150i32..350, clockwise in any::<bool>(),
    ) {
        let (x0, y0, x1, y1) = (f64::from(x0), f64::from(y0), f64::from(x0 + w), f64::from(y0 + h));
        let mut poly = vec![P2::new(x0, y0), P2::new(x1, y0), P2::new(x1, y1), P2::new(x0, y1)];
        if !clockwise {
            poly.reverse();
        }
        // Points on the edge are left to either side.
        let p = P2::new(f64::from(px) + 0.5, f64::from(py) + 0.5);
        let inside = p.x > x0 && p.x < x1 && p.y > y0 && p.y < y1;
        prop_assert_eq!(point_in_polygon(p, &poly), inside);
    }

    /// The page index answers like a search through every stroke: the grid loses no hit.
    #[test]
    fn index_agrees_with_brute_force(
        strokes in prop::collection::vec((stroke(), transform()), 1..12),
        erasers in prop::collection::vec(eraser(), 1..6),
        lasso in prop::collection::vec((-50i32..1100, -50i32..1500), 3..9),
    ) {
        let mut scene = Scene::new();
        for (i, (s, xf)) in strokes.iter().enumerate() {
            scene.put(i as u32, s.clone(), *xf, None);
        }
        for e in &erasers {
            let brute: Vec<u32> = strokes.iter().enumerate().filter(|(_, (s, xf))| {
                let half = from_width(s.width) * xf.map_or(1.0, |m| m.scale()) / 2.0;
                hits(&centre_line(s, *xf), &Capsule { r: e.r + half, ..*e })
            }).map(|(i, _)| i as u32).collect();
            prop_assert_eq!(scene.hit(e), brute);
        }
        let polygon: Vec<P2> = lasso.iter().map(|(x, y)| P2::new(f64::from(*x), f64::from(*y))).collect();
        let brute: Vec<u32> = strokes.iter().enumerate().filter(|(_, (s, xf))| {
            let line = centre_line(s, *xf);
            2 * line.iter().filter(|p| point_in_polygon(**p, &polygon)).count() > line.len()
        }).map(|(i, _)| i as u32).collect();
        prop_assert_eq!(scene.lasso(&polygon), brute);

        // A lasso around everything selects everything; one far away selects nothing.
        let all = scene.bounds_of(None).inflate(10.0);
        let around = [P2::new(all.x0, all.y0), P2::new(all.x1, all.y0), P2::new(all.x1, all.y1), P2::new(all.x0, all.y1)];
        prop_assert_eq!(scene.lasso(&around).len(), strokes.len());
        let away: Vec<P2> = around.iter().map(|p| P2::new(p.x + (all.x1 - all.x0) + 50.0, p.y)).collect();
        prop_assert!(scene.lasso(&away).is_empty());
    }

    /// Erasing through the index: cut strokes leave, their pieces join, untouched strokes stay,
    /// and a second pass with the same eraser finds nothing.
    #[test]
    fn index_erase_replaces_strokes_by_pieces(
        strokes in prop::collection::vec((stroke(), transform()), 1..10),
        e in eraser(),
    ) {
        let mut scene = Scene::new();
        let mut bounds = Rect::EMPTY;
        for (i, (s, xf)) in strokes.iter().enumerate() {
            bounds = bounds.union(&scene.put(i as u32, s.clone(), *xf, None));
        }
        let before = scene.len();
        let cuts = scene.erase(&e, 1000);
        let removed = cuts.len();
        let added: usize = cuts.iter().map(|c| c.pieces.len()).sum();
        prop_assert_eq!(scene.len(), before - removed + added);
        let mut next = 1000;
        for cut in &cuts {
            prop_assert!(scene.bounds(cut.parent).is_none());
            for piece in &cut.pieces {
                prop_assert_eq!(piece.handle, next);
                next += 1;
                prop_assert!(decode(&piece.bytes).is_ok());
                prop_assert_eq!(scene.bounds(piece.handle), Some(piece.bounds));
            }
        }
        // Pieces never reach outside the ink they came from.
        let after = scene.bounds_of(None);
        if !after.is_empty() {
            let limit = bounds.inflate(1e-6);
            prop_assert!(after.x0 >= limit.x0 && after.y0 >= limit.y0 && after.x1 <= limit.x1 && after.y1 <= limit.y1);
        }
        prop_assert!(scene.erase(&e, next).is_empty());
    }
}
