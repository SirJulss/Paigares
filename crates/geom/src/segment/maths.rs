//! What makes a line of writing a formula without a fraction bar or a matrix in it: the signs only
//! formulas have, and the words only text has.

use super::analysis::{Feat, arrowhead_tip, trim_hooks};
use super::board::is_flat;
use super::geo::{B, bbox, cen, h, ov_x, ov_y, w};

/// From which width on, in writing sizes, a run of letters is a word: a joined-up word is one
/// stroke.
const WORD_WIDTH: f64 = 3.5;
/// From how many small letters on a run is a word. Capitals and digits make none: a number, a
/// product of matrices.
const WORD_LETTERS: usize = 4;
/// A letter lower than this, in writing sizes, is a small one; digits are often lower than capitals.
const SMALL: f64 = 0.75;
/// Letters of one word stand closer together than this, in writing sizes.
const LETTER_GAP: f64 = 0.4;

/// A tall stroke that runs from top to bottom without a loop: a bracket, a brace, a bar. A tall
/// letter of a looped hand turns back on itself.
fn bracket(f: &Feat, s: f64) -> bool {
    f.h >= 1.2 * s && f.w <= 0.5 * f.h && f.len <= 1.5 * f.h
}

/// Whether the line holds a word: a run of letters next to each other with nothing of a formula
/// between them. `glyphs` are the line's, `signs` the strokes that are no letters. Names of
/// functions are too short for one (ker, rang).
pub fn has_word(glyphs: &[B], signs: &[B], base: Option<f64>, s: f64) -> bool {
    let mut line: Vec<B> = glyphs.to_vec();
    line.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[2].total_cmp(&b[2])));
    let (mut n, mut small, mut from, mut to) = (0, 0, 0.0, f64::MIN);
    for (i, &g) in line.iter().enumerate() {
        // The bar of a t crosses its stem; a minus stands free.
        let free = || {
            !line
                .iter()
                .enumerate()
                .any(|(j, &k)| j != i && ov_x(g, k) > 0.0 && ov_y(g, k) > 0.0)
        };
        if signs.contains(&g) || (is_flat(g) && free()) {
            n = 0;
            continue;
        }
        // A dot, an accent, the arm of an r.
        if is_flat(g) || h(g) < 0.35 * s {
            continue;
        }
        // An index or an exponent ends the run of letters.
        let off = |y: f64| g[3] > y + 0.35 * s || g[3] < y - 0.5 * s;
        if h(g) < SMALL * s && base.is_some_and(off) {
            n = 0;
            continue;
        }
        if n == 0 || g[0] - to > LETTER_GAP * s {
            (n, small, from, to) = (0, 0, g[0], g[2]);
        }
        n += 1;
        small += usize::from(h(g) < SMALL * s);
        to = to.max(g[2]);
        if small >= WORD_LETTERS || to - from >= WORD_WIDTH * s {
            return true;
        }
    }
    false
}

/// The strokes of the line that are brackets, braces or bars.
pub fn brackets(line: &[&Feat], s: f64) -> Vec<B> {
    line.iter()
        .filter(|f| bracket(f, s))
        .map(|f| f.bx)
        .collect()
}

/// Signs that stand in formulas only, beside the equals sign: ≤, ≥, ⊆ and the like (a flat stroke
/// right under a glyph), <, >, ∧, arrows, a plus, a dot at half height. `base` is the line the
/// letters stand on. An ∨ is a v, and ∈, ∪, ∩ are too close to letters.
pub fn relations(line: &[&Feat], base: f64, s: f64) -> usize {
    line.iter()
        .filter(|f| {
            under_glyph(f, line, base, s)
                || arrow(f, line, s)
                || plus(f, line, s)
                || wedge(f, line, s)
                || dot(f, line, base, s)
        })
        .count()
}

/// The flat stroke of ≤, ≥, ⊆ or ±: about as wide as the glyph right over it, on the baseline and
/// clear of the glyph (the foot of an E or a Z touches its letter).
fn under_glyph(f: &Feat, line: &[&Feat], base: f64, s: f64) -> bool {
    let b = f.bx;
    if !is_flat(b) || !(0.4 * s..=1.6 * s).contains(&w(b)) || cen(b)[1] > base + 0.3 * s {
        return false;
    }
    line.iter().any(|g| {
        let k = g.bx;
        let gap = b[1] - k[3];
        g.id != f.id
            && !is_flat(k)
            && (0.35 * s..=1.3 * s).contains(&h(k))
            && w(k) >= 0.4 * s
            && (0.04 * s..=0.5 * s).contains(&gap)
            && ov_x(b, k) >= 0.6 * w(b).max(w(k))
    })
}

/// An arrow along the line, in one stroke or with a separate head.
fn arrow(f: &Feat, line: &[&Feat], s: f64) -> bool {
    if f.w < 0.6 * s || f.w > 4.0 * s {
        return false;
    }
    if is_flat(f.bx) {
        return line.iter().any(|g| {
            g.id != f.id
                && arrowhead_tip(g, s).is_some_and(|[x, y]| {
                    (x - f.bx[2]).abs().min((x - f.bx[0]).abs()) <= 0.3 * s
                        && (y - cen(f.bx)[1]).abs() <= 0.25 * s
                })
        });
    }
    if f.h > 0.9 * s {
        return false;
    }
    let shaft = trim_hooks(&f.pts, s);
    (shaft.end_hook || shaft.start_hook) && {
        let b = bbox(&shaft.pts);
        is_flat(b) && w(b) >= 0.6 * s
    }
}

/// A <, > or ∧: one stroke with a single sharp corner, in the middle of its left, right or upper
/// side, and nothing across it (the bar of an A). The corner of a 7 or an L is at an end, that of
/// a v at the foot. The head of an arrow has its shaft across it.
fn wedge(f: &Feat, line: &[&Feat], s: f64) -> bool {
    let b = f.bx;
    if !(0.35 * s..=1.4 * s).contains(&f.w) || !(0.3 * s..=1.0 * s).contains(&f.h) {
        return false;
    }
    let Some([x, y]) = arrowhead_tip(f, s) else {
        return false;
    };
    let middle = cen(b);
    let sideways = (y - middle[1]).abs() <= 0.2 * f.h
        && (x - b[0]).min(b[2] - x) <= 0.1 * f.w
        && (f.pts[0][0] - f.pts[f.pts.len() - 1][0]).abs() <= 0.35 * f.w;
    let up = (x - middle[0]).abs() <= 0.2 * f.w
        && y - b[1] <= 0.1 * f.h
        && (f.pts[0][1] - f.pts[f.pts.len() - 1][1]).abs() <= 0.35 * f.h;
    (sideways || up)
        && !line
            .iter()
            .any(|g| g.id != f.id && ov_x(g.bx, b) > 0.2 * f.w && ov_y(g.bx, b) > 0.0)
}

/// A plus: a flat and an upright stroke that cross in the middle of both (the bar of a t crosses
/// it above its middle).
fn plus(f: &Feat, line: &[&Feat], s: f64) -> bool {
    let b = f.bx;
    if !is_flat(b) || !(0.4 * s..=1.6 * s).contains(&w(b)) {
        return false;
    }
    line.iter().any(|g| {
        let k = g.bx;
        g.id != f.id
            && (0.4 * s..=1.6 * s).contains(&h(k))
            && w(k) <= 0.35 * h(k)
            && (cen(k)[0] - cen(b)[0]).abs() <= 0.15 * w(b)
            && (cen(k)[1] - cen(b)[1]).abs() <= 0.12 * h(k)
    })
}

/// A dot at half the height of a letter with nothing over or under it: a product.
fn dot(f: &Feat, line: &[&Feat], base: f64, s: f64) -> bool {
    let c = cen(f.bx);
    f.w.max(f.h) < 0.3 * s
        && (base - 0.85 * s..=base - 0.3 * s).contains(&c[1])
        && !line
            .iter()
            .any(|g| g.id != f.id && g.bx[0] - 0.1 * s <= c[0] && g.bx[2] + 0.1 * s >= c[0])
}
