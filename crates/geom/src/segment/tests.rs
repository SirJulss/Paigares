//! Shape fitting and arrow rules (the `shapes` and `arrows` cases of 0.3
//! `tests/analysis.test.mjs`), on generated strokes.

use super::analysis::{Feat, ShapeKind, arrowhead_tip, fit_shape, trim_hooks};
use super::geo::Pt;

fn dense(corners: &[Pt], n: usize) -> Vec<Pt> {
    let mut out = vec![corners[0]];
    for w in corners.windows(2) {
        for k in 1..=n {
            let t = k as f64 / n as f64;
            out.push([
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ]);
        }
    }
    out
}

fn kind(pts: Vec<Pt>) -> Option<ShapeKind> {
    fit_shape(&Feat::new(0, pts)).map(|s| s.kind)
}

#[test]
fn shapes_circle_rectangle_diamond() {
    let circle: Vec<Pt> = (0..=70)
        .map(|k| {
            let a = -2.2 + 2.0 * core::f64::consts::PI * f64::from(k) / 63.0;
            [100.0 + 40.0 * libm::cos(a), 100.0 + 40.0 * libm::sin(a)]
        })
        .collect();
    assert_eq!(kind(circle), Some(ShapeKind::Circle));
    let rect = dense(
        &[
            [200.0, 60.0],
            [320.0, 60.0],
            [320.0, 140.0],
            [200.0, 140.0],
            [200.0, 62.0],
        ],
        10,
    );
    assert_eq!(kind(rect), Some(ShapeKind::Rect));
    let diamond = dense(
        &[
            [400.0, 60.0],
            [460.0, 100.0],
            [400.0, 140.0],
            [340.0, 100.0],
            [400.0, 61.0],
        ],
        10,
    );
    assert_eq!(kind(diamond), Some(ShapeKind::Diamond));
}

#[test]
fn arrows_a_hook_in_the_stroke_and_a_separate_head() {
    // A shaft to (200, 0) and back up for the head.
    let mut hooked: Vec<Pt> = (0..=50).map(|k| [f64::from(k) * 4.0, 0.0]).collect();
    hooked.extend((1..=4).map(|k| [200.0 - 3.0 * f64::from(k), -1.8 * f64::from(k)]));
    let t = trim_hooks(&hooked, 30.0);
    assert!(t.end_hook && !t.start_hook);
    assert!(
        (t.pts[t.pts.len() - 1][0] - 200.0).abs() < 6.0,
        "the path ends at the tip"
    );

    let head = dense(&[[188.0, 93.0], [200.0, 100.0], [188.0, 107.0]], 5);
    let tip = arrowhead_tip(&Feat::new(0, head), 30.0).expect("a head");
    assert!((tip[0] - 200.0).abs() < 3.0);
    let straight = dense(&[[0.0, 0.0], [20.0, 0.0]], 5);
    assert!(arrowhead_tip(&Feat::new(0, straight), 30.0).is_none());
}

/// Regression (review of the kernel): the separate crossbar of a printed t sits at x-height right
/// after a glyph on the baseline and counted as an exponent.
#[test]
fn the_crossbar_of_a_t_is_no_exponent() {
    let s = 20.0;
    // "st": an s on the baseline, the stem of the t, its crossbar.
    let st = [
        [0.0, 10.0, 8.0, 22.0],
        [14.0, 2.0, 15.0, 22.0],
        [10.0, 9.0, 19.0, 10.0],
    ];
    assert_eq!(super::scripts(&st, s, false), 0);
    // A real exponent after an x: x², with a second glyph for the baseline.
    let x2 = [
        [0.0, 10.0, 10.0, 22.0],
        [11.0, 2.0, 17.0, 11.0],
        [24.0, 10.0, 34.0, 22.0],
    ];
    assert_eq!(super::scripts(&x2, s, false), 1);
}
