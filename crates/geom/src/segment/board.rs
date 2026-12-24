//! The board geometry of Mathboard: the writing size, which group a stroke joins (size-relative
//! reach, the fraction-bar rule, the new-line guard and scripts). Ported from 0.3
//! `static/js/vendor/mathboard-geom.js`; only the parts the segmentation uses (no input profiles,
//! scratch-out or lasso tests).
//!
//! Mathboard (https://github.com/mrcal17/mathboard), MIT License, Copyright (c) 2026 mrcal17. The
//! licence text is in `crates/geom/LICENSE-mathboard`.
//!
//! Boxes are `[x0, y0, x1, y1]` in page units.

use super::geo::{B, area, inter_area, median, overlaps, union};

/// Sideways reach from a group's box, in writing sizes.
const REACH_X: f64 = 0.9;
/// Vertical reach (small, so separate lines stay separate).
const REACH_Y: f64 = 0.35;
/// A fraction bar is at least 1.3 S wide ...
const BAR_MIN_W: f64 = 1.3;
/// ... and 4 times wider than tall (an = sign is about 1 S wide).
const BAR_ASPECT: f64 = 4.0;
/// A bar gathers what sits within 1.2 S above and below it ...
const BAR_REACH: f64 = 1.2;
/// ... over its own width plus 15 % on each side.
const BAR_SIDE: f64 = 0.15;
/// A small stroke just right of a group (an exponent, a subscript) may float this far above or
/// below it ...
const SCRIPT_Y: f64 = 0.6;
/// ... if it is at most 0.8 S tall.
const SCRIPT_H: f64 = 0.8;
/// Below this many glyphs the fallback size is used.
const MIN_GLYPHS: usize = 3;
/// The writing size stays within these bounds, in page units.
const SIZE_MIN: f64 = 20.0;
const SIZE_MAX: f64 = 180.0;
/// A stroke that starts left of a group (or within 0.3 S of its left edge) and lies entirely
/// below it starts a new line.
const NEWLINE_X: f64 = 0.3;

fn grow(r: B, dx: f64, dy: f64) -> B {
    [r[0] - dx, r[1] - dy, r[2] + dx, r[3] + dy]
}

fn in_rect(x: f64, y: f64, r: B) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}

fn centre(r: B) -> [f64; 2] {
    [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]
}

/// Strokes in writing order become glyphs: a stroke that overlaps the previous glyph by a quarter
/// of the smaller box joins it (the two strokes of an x or a 4), otherwise it starts a new one.
pub fn glyph_boxes(boxes: &[B]) -> Vec<B> {
    let mut out: Vec<B> = Vec::new();
    for &b in boxes {
        match out.last_mut() {
            Some(g) if inter_area(*g, b) >= 0.25 * area(*g).min(area(b)).max(1.0) => {
                *g = union(*g, b);
            }
            _ => out.push(b),
        }
    }
    out
}

fn is_dot(g: B, dot: f64) -> bool {
    (g[2] - g[0]).max(g[3] - g[1]) < dot
}

/// Bars, minus signs, the strokes of =.
pub fn is_flat(g: B) -> bool {
    g[2] - g[0] > BAR_ASPECT * (g[3] - g[1]).max(1.0)
}

/// The median height of the glyphs, skipping dots and bars; `fallback` below three glyphs.
/// Mathboard takes the last 30 glyphs of a board; a page takes all of them, so its size does not
/// depend on what was written last.
pub fn writing_size(boxes: &[B], fallback: f64, dot: f64) -> f64 {
    let hs: Vec<f64> = glyph_boxes(boxes)
        .into_iter()
        .filter(|&g| !is_dot(g, dot) && !is_flat(g))
        .map(|g| g[3] - g[1])
        .collect();
    if hs.len() < MIN_GLYPHS {
        return fallback;
    }
    median(&hs).clamp(SIZE_MIN, SIZE_MAX)
}

/// The heights of `glyphs`, sorted, skipping dots and bars; empty below three of them.
fn heights(glyphs: &[B], dot: f64) -> Vec<f64> {
    let mut hs: Vec<f64> = glyphs
        .iter()
        .filter(|&&g| !is_dot(g, dot) && !is_flat(g))
        .map(|g| g[3] - g[1])
        .collect();
    if hs.len() < MIN_GLYPHS {
        hs.clear();
    }
    hs.sort_by(f64::total_cmp);
    hs
}

/// The median glyph height, not clamped; `None` below three glyphs. It falls among the small or
/// among the tall letters, depending on how many of each the text has.
pub fn median_glyph(boxes: &[B], dot: f64) -> Option<f64> {
    let hs = heights(&glyph_boxes(boxes), dot);
    (!hs.is_empty()).then(|| median(&hs))
}

/// The height of the small letters (the x-height) among sorted heights: the lowest cluster
/// (within a quarter of each other) of at least `need` of them, and of that cluster the median.
/// Marks do not count (what is under 0.3 of the median: dots, commas, accents).
fn lowest_cluster(mut hs: Vec<f64>, need: usize) -> Option<f64> {
    if hs.is_empty() {
        return None;
    }
    let mid = median(&hs);
    hs.retain(|&v| v >= 0.3 * mid);
    let n = hs.len();
    for i in 0..n {
        let end = hs.partition_point(|&v| v <= 1.25 * hs[i]);
        if end - i >= need {
            return Some(hs[(i + end) / 2]);
        }
    }
    Some(hs[n / 4])
}

/// A capital or a digit is at least this many times as tall as the small letters: about 1.6 in
/// an upright hand.
pub const CAPITAL_PER_SMALL: f64 = 1.6;
/// In a hand with small round letters it is up to this many times as tall.
const CAPITAL_PER_SMALL_MAX: f64 = 2.2;
/// From this many glyphs on, the small letters of a piece of writing form a cluster.
const CLUSTER_MIN: usize = 20;

/// The heights of a capital or a digit and of a small letter of the writing in `boxes`. The
/// lowest cluster of glyph heights (within a quarter of each other) that holds a fifth of the
/// glyphs is the small letters, and their median is their height. The upper quartile of the
/// wider glyphs over it is the capitals, kept between [`CAPITAL_PER_SMALL`] and
/// [`CAPITAL_PER_SMALL_MAX`] times a small letter. Unlike the median glyph this hardly depends
/// on how many tall letters a text has. Writing with hardly a letter above that cluster is
/// capitals and digits alone (a page of formulas), and the cluster's upper end is their height;
/// brackets and other narrow strokes over it are no letters. Marks do not count (what is under
/// 0.3 of the median: dots, commas, accents). Under [`CLUSTER_MIN`] glyphs (the first line on a
/// page) there are no clusters to speak of, and the upper quartile stands for the capitals.
/// Without a cluster of small letters theirs is the height an upright hand with such capitals
/// has. `None` below three glyphs. Not clamped.
pub fn letter_heights(boxes: &[B], dot: f64) -> Option<(f64, f64)> {
    let upright = |capital: f64| (capital, capital / CAPITAL_PER_SMALL);
    let mut gs: Vec<B> = glyph_boxes(boxes)
        .into_iter()
        .filter(|&g| !is_dot(g, dot) && !is_flat(g))
        .collect();
    if gs.len() < MIN_GLYPHS {
        return None;
    }
    let height = |g: &B| g[3] - g[1];
    gs.sort_by(|a, b| height(a).total_cmp(&height(b)));
    let mid = height(&gs[gs.len() / 2]);
    gs.retain(|g| height(g) >= 0.3 * mid);
    let n = gs.len();
    if n < CLUSTER_MIN {
        return Some(upright(height(&gs[n * 3 / 4])));
    }
    let wide = |g: &&B| g[2] - g[0] >= 0.4 * height(g);
    let need = MIN_GLYPHS.max(n.div_ceil(5));
    let (mut lo, mut hi) = (n / 4, n / 4 + 1);
    for i in 0..n {
        let end = gs.partition_point(|g| height(g) <= 1.25 * height(&gs[i]));
        if end - i >= need {
            (lo, hi) = (i, end);
            break;
        }
    }
    let over: Vec<f64> = gs[hi..].iter().filter(wide).map(height).collect();
    Some(if over.len() >= 2.max(n.div_ceil(10)) {
        let small = height(&gs[(lo + hi) / 2]);
        let capital = over[over.len() * 3 / 4];
        let most = CAPITAL_PER_SMALL_MAX * small;
        (capital.clamp(CAPITAL_PER_SMALL * small, most), small)
    } else {
        upright(height(&gs[hi - 1 - (hi - 1 - lo) / 10]))
    })
}

/// The height of the small letters of one line, from its strokes as they are: in joined-up
/// writing whole runs of letters overlap into one glyph, and a line has too few glyphs for a
/// fifth of them to mean much, so two strokes make the cluster. It errs on the small side (two
/// short parts of letters), never on the large one. `None` below three strokes.
pub fn small_letters_of_line(boxes: &[B], dot: f64) -> Option<f64> {
    lowest_cluster(heights(boxes, dot), 2)
}

/// Whether a stroke's box is a fraction bar.
pub fn is_bar(b: B, s: f64) -> bool {
    let w = b[2] - b[0];
    let h = (b[3] - b[1]).max(1.0);
    w >= BAR_MIN_W * s && w >= BAR_ASPECT * h
}

/// Where a fraction bar gathers its numerator and denominator.
pub fn bar_zone(b: B, s: f64) -> B {
    let side = BAR_SIDE * (b[2] - b[0]);
    let dy = BAR_REACH * s;
    [b[0] - side, b[1] - dy, b[2] + side, b[3] + dy]
}

/// A group sits in a bar's zone when its middle is within the zone's height and at least 30 % of
/// its width is over the zone.
fn group_in_zone(zone: B, g: B) -> bool {
    let cy = (g[1] + g[3]) / 2.0;
    if cy < zone[1] || cy > zone[3] {
        return false;
    }
    let ov = zone[2].min(g[2]) - zone[0].max(g[0]);
    ov >= 0.3 * (g[2] - g[0]).max(1.0)
}

/// A new stroke lands in a bar's zone when its centre does.
pub fn stroke_in_zone(zone: B, s: B) -> bool {
    let [x, y] = centre(s);
    in_rect(x, y, zone)
}

fn new_line(s: B, g: B, size: f64) -> bool {
    s[0] < g[0] + NEWLINE_X * size && s[1] > g[3]
}

fn script_zone(g: B, s: f64) -> B {
    [
        g[2] - 0.5 * s,
        g[1] - SCRIPT_Y * s,
        g[2] + REACH_X * s,
        g[3] + SCRIPT_Y * s,
    ]
}

/// A group of strokes as the joining rules see it.
pub struct Group {
    /// Its box.
    pub bx: B,
    /// The boxes of its fraction bars.
    pub bars: Vec<B>,
}

/// The indices of the groups a stroke with box `sbox` joins, in `groups` order (the first one
/// survives a merge). `bar`: the stroke is a fraction bar although it is shorter than
/// [`is_bar`] asks (the bar of 1/T).
pub fn join_targets(groups: &[Group], sbox: B, s: f64, bar: bool) -> Vec<usize> {
    let rx = REACH_X * s;
    let ry = REACH_Y * s;
    let zone = (bar || is_bar(sbox, s)).then(|| bar_zone(sbox, s));
    let small = sbox[3] - sbox[1] <= SCRIPT_H * s;
    let mut near: Vec<usize> = Vec::new();
    let mut strong: Vec<usize> = Vec::new();
    // Everything below needs the stroke within this reach of the group, or a bar on one side.
    let far = SCRIPT_Y.max(REACH_Y) * s;
    for (i, g) in groups.iter().enumerate() {
        if zone.is_none() && g.bars.is_empty() && !overlaps(grow(g.bx, rx, far), sbox) {
            continue;
        }
        let by_bar = zone.is_some_and(|z| group_in_zone(z, g.bx))
            || g.bars.iter().any(|&b| stroke_in_zone(bar_zone(b, s), sbox));
        if by_bar {
            strong.push(i);
        } else if !new_line(sbox, g.bx, s)
            && (overlaps(grow(g.bx, rx, ry), sbox)
                || (small && overlaps(script_zone(g.bx, s), sbox)))
        {
            near.push(i);
        }
    }
    // The new-line guard again, for the line the stroke is on: a stroke that reaches both a line
    // and a group that started as a new line under it stays with the new one.
    let kept: Vec<usize> = near
        .iter()
        .copied()
        .filter(|&a| {
            !near
                .iter()
                .any(|&o| o != a && new_line(union(groups[o].bx, sbox), groups[a].bx, s))
        })
        .collect();
    (0..groups.len())
        .filter(|i| strong.contains(i) || kept.contains(i))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_strokes_of_an_x_are_one_glyph() {
        let g = glyph_boxes(&[
            [0.0, 0.0, 10.0, 10.0],
            [1.0, 1.0, 9.0, 9.0],
            [20.0, 0.0, 30.0, 10.0],
        ]);
        assert_eq!(g.len(), 2);
    }

    #[test]
    fn writing_size_is_the_median_glyph_height() {
        let boxes: Vec<B> = (0..5)
            .map(|i| {
                let x = f64::from(i) * 40.0;
                [x, 0.0, x + 20.0, 24.0 + f64::from(i)]
            })
            .collect();
        assert_eq!(writing_size(&boxes, 30.0, 4.0), 26.0);
        assert_eq!(writing_size(&boxes[..2], 30.0, 4.0), 30.0, "too few glyphs");
        // A bar does not count.
        let mut with_bar = boxes.clone();
        with_bar.push([300.0, 50.0, 400.0, 52.0]);
        assert_eq!(writing_size(&with_bar, 30.0, 4.0), 26.0);
    }

    /// Letters as boxes on one line: `heights` side by side, each 0.6 of its height wide.
    fn line(heights: &[f64]) -> Vec<B> {
        heights
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x = i as f64 * 40.0;
                [x, 100.0 - v, x + 0.6 * v, 100.0]
            })
            .collect()
    }

    #[test]
    fn a_capital_is_1_6_small_letters_however_many_tall_letters_there_are() {
        // Small letters of 12, tall ones of 19: a third of them, then two thirds. The median
        // glyph is 12 in the first text and 19 in the second.
        let few: Vec<f64> = (0..30)
            .map(|i| if i % 3 == 0 { 19.0 } else { 12.0 })
            .collect();
        let many: Vec<f64> = (0..30)
            .map(|i| if i % 3 == 0 { 12.0 } else { 19.0 })
            .collect();
        for heights in [few, many] {
            let (s, _) = letter_heights(&line(&heights), 4.0).unwrap();
            assert!((s - 19.2).abs() < 0.01, "{s}");
        }
        // Twice the size, twice the height.
        let double: Vec<f64> = (0..30)
            .map(|i| if i % 3 == 0 { 38.0 } else { 24.0 })
            .collect();
        let (s, _) = letter_heights(&line(&double), 4.0).unwrap();
        assert!((s - 38.4).abs() < 0.01, "{s}");
    }

    #[test]
    fn capitals_and_digits_alone_are_their_own_height() {
        // A page of formulas: glyphs of about 20, a few narrow brackets of 34 between them.
        let mut boxes = line(&[20.0, 21.0, 20.0, 19.0, 21.0, 20.0, 22.0, 20.0, 21.0, 20.0]);
        boxes.extend(
            line(&[20.0; 14])
                .iter()
                .map(|b| [b[0] + 200.0, b[1], b[2] + 200.0, b[3]]),
        );
        for k in 0..4 {
            let x = 1000.0 + f64::from(k) * 20.0;
            boxes.push([x, 60.0, x + 6.0, 94.0]);
        }
        let (s, small) = letter_heights(&boxes, 4.0).unwrap();
        assert!((20.0..=22.0).contains(&s), "{s}");
        assert!((s / small - CAPITAL_PER_SMALL).abs() < 0.01, "{small}");
        assert_eq!(letter_heights(&boxes[..2], 4.0), None, "too few glyphs");
    }

    #[test]
    fn a_fraction_bar_pulls_in_the_denominator() {
        let s = 30.0;
        let groups = [Group {
            bx: [0.0, 0.0, 90.0, 4.0],
            bars: vec![[0.0, 0.0, 90.0, 4.0]],
        }];
        // Below the bar, beyond the vertical reach, but in its zone.
        assert_eq!(
            join_targets(&groups, [30.0, 20.0, 50.0, 36.0], s, false),
            vec![0]
        );
        let groups = [Group {
            bx: [0.0, 0.0, 90.0, 30.0],
            bars: vec![],
        }];
        assert!(join_targets(&groups, [30.0, 60.0, 50.0, 80.0], s, false).is_empty());
    }
}
