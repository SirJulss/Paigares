//! Segmentation: the strokes of a page cut into blocks (plan "Erkennung, Satz und Export" step 1,
//! architecture §4.5 and §8, ADR-0014).
//!
//! 1. **Writing size** S: the height of a capital or a digit of the page, 1.6 to 2.2 times the
//!    height of its small letters; every threshold is a multiple of S, so the same writing is cut
//!    the same at any size.
//! 2. **Bands:** the strokes are cut at blank vertical gaps of 1.5 S; a block never spans two
//!    bands.
//! 3. **Units** per band, by the rules of 0.3's `analysis.js` ([`analysis`]): tables, graphs,
//!    frames, the lines that belong to the writing (fraction bars, underlines, brackets),
//!    lines of writing, sketches with their labels, rules, and text.
//! 4. **Blocks:** every line of writing is a block, typed from its strokes: a heading (underlined,
//!    or written clearly larger and no formula), a formula (a fraction bar, a matrix between tall
//!    brackets, an overline, or an equals sign or raised and lowered parts in a short line, or
//!    many of them in a long one), a list item (a bullet before it) or a paragraph line. A formula
//!    is one line however tall it is: a fraction bar holds what stands right above and below it, a
//!    pair of tall brackets the rows between them, an overline goes with what it covers, and a
//!    small mark right over or under a line (the limit of a sum, a dot) belongs to that line. Tables, graphs and drawings are sketch blocks that export as ink until the
//!    content types arrive in v0.7; a lone line across the page is a rule; a box or ring drawn
//!    around writing is a sketch of its own, and the writing in it stays lines.
//!
//! Only strokes of tools that are typeset take part ([`Tool::is_typeset`]): pencil and
//! highlighter strokes belong to no block. The result depends only on the input: ids break ties,
//! and only `libm` does the maths, so native and wasm32 builds give the same blocks.

mod analysis;
mod board;
mod geo;
mod maths;

use std::collections::BTreeSet;

use paigares_ink::Tool;
use paigares_ink::geom::{P2, Rect};
use paigares_model::{BlockType, StrokeId};

use crate::KERNEL;
use analysis::{BandResult, Feat, TextLine, Unit, analyze_band, writing_size_of};
use geo::{B, cen, h, ov_x, w};

/// One stroke as the segmentation sees it.
#[derive(Clone, Copy, Debug)]
pub struct StrokeView<'a> {
    /// The stroke.
    pub id: StrokeId,
    /// Its tool.
    pub tool: Tool,
    /// Its centre line in page units after its transform
    /// ([`paigares_ink::pipeline::centre_line`]).
    pub points: &'a [P2],
}

/// A block of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// What the block is.
    pub block_type: BlockType,
    /// Its strokes, sorted by id; never empty.
    pub strokes: Vec<StrokeId>,
    /// The box of its strokes' centre lines, in page units.
    pub bbox: Rect,
    /// Whether a paragraph starts with this line: a blank line's worth of space, a heading or a
    /// frame lies before it. Always true for blocks that are not lines of writing.
    pub starts_paragraph: bool,
    /// The signs its strokes show whatever a reader makes of them.
    pub signs: Signs,
}

/// Signs in the ink of a line that turn a formula's meaning round when a reading loses them, as
/// far as the strokes alone show them. A reader's answer is checked against them
/// (`paigares_recognize::guard`); they never add anything to a reading. The counts err on the low
/// side: a sign the geometry is not sure of is not counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signs {
    /// Lines drawn over writing: a negation, a complement, a mean. In a line of text a line over
    /// a single letter is an umlaut or a long vowel as well; who checks a reading against this
    /// count asks only where the reading is a formula.
    pub overlines: u8,
    /// Fraction bars with writing above and below.
    pub fraction_bars: u8,
    /// Pairs of tall brackets with rows of writing between them: matrices, column vectors,
    /// determinants.
    pub matrices: u8,
    /// What stands between the first four of them, from left to right.
    pub grids: [Grid; 4],
}

/// What the strokes say about one matrix, whatever a reader makes of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    /// Its rows; 0 where the strokes do not say it clearly (rows that touch, a fraction).
    pub rows: u8,
    /// Straight bars enclose it: a determinant.
    pub bars: bool,
    /// Round or square brackets enclose it, bent clearly enough to be no bars.
    pub brackets: bool,
    /// A line runs down between its columns: an augmented matrix.
    pub ruled: bool,
}

/// The writing size of a page: the height of a capital or a digit in page units, from the boxes
/// of its strokes in writing order, rounded to an even number; 30 for a page with too little
/// writing.
pub fn writing_size(boxes: &[Rect]) -> f64 {
    let bs: Vec<B> = boxes.iter().map(|r| [r.x0, r.y0, r.x1, r.y1]).collect();
    page_sizes(&bs).0
}

/// The writing size of a page, rounded, and the height of its small letters.
fn page_sizes(boxes: &[B]) -> (f64, f64) {
    let (s, small) =
        analysis::page_size_of(boxes).unwrap_or((30.0, 30.0 / board::CAPITAL_PER_SMALL));
    let even = libm::floor(s / 2.0 + 0.5) * 2.0;
    (even, small * even / s)
}

/// The writing size of a single line or block, as the crops scale by it: the same rules, not
/// rounded. With fewer than three glyphs (a short formula, a word in joined-up writing) it is the
/// median height of the strokes that are not flat, so a small formula is not scaled as if it were
/// written at the page's default size.
pub fn block_size(boxes: &[Rect]) -> f64 {
    let bs: Vec<B> = boxes.iter().map(|r| [r.x0, r.y0, r.x1, r.y1]).collect();
    let heights: Vec<f64> = bs
        .iter()
        .filter(|&&b| !board::is_flat(b))
        .map(|&b| h(b))
        .collect();
    let fallback = if heights.is_empty() {
        bs.iter().map(|&b| h(b)).fold(0.0, f64::max)
    } else {
        geo::median(&heights)
    };
    writing_size_of(&bs, fallback.max(4.0))
}

/// The largest side of a dot, in writing sizes.
const DOT: f64 = 0.35;
/// From this many dots in lines of dots alone on, they are a shading or a dotted line; fewer are
/// an ellipsis or a colon, which the reader can read.
const SHADING_MIN: usize = 8;

/// Cuts the strokes of a page into blocks with the kernel `kernel`. This build has one kernel,
/// [`KERNEL`]; for any other version it cuts nothing, so a device never writes blocks of a kernel
/// it does not know. The blocks come top to bottom, then left to right.
pub fn segment(strokes: &[StrokeView<'_>], kernel: u16) -> Vec<Block> {
    if kernel != KERNEL {
        return Vec::new();
    }
    let mut views: Vec<&StrokeView<'_>> = strokes
        .iter()
        .filter(|v| v.tool.is_typeset() && !v.points.is_empty())
        .filter(|v| v.points.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
        .collect();
    views.sort_by_key(|v| v.id);
    views.dedup_by_key(|v| v.id);
    let ids: Vec<StrokeId> = views.iter().map(|v| v.id).collect();
    let pts: Vec<Vec<[f64; 2]>> = views
        .iter()
        .map(|v| v.points.iter().map(|p| [p.x, p.y]).collect())
        .collect();
    let boxes: Vec<B> = pts.iter().map(|p| geo::bbox(p)).collect();
    let (s, small) = page_sizes(&boxes);

    // Bands: strokes cut at blank vertical gaps (`bands` in analysis.js).
    let mut order: Vec<usize> = (0..ids.len()).collect();
    order.sort_by(|&a, &b| (boxes[a][1] - 0.75 * s).total_cmp(&(boxes[b][1] - 0.75 * s)));
    let mut bands: Vec<(f64, Vec<usize>)> = Vec::new();
    for i in order {
        let (y0, y1) = (boxes[i][1] - 0.75 * s, boxes[i][3] + 0.75 * s);
        match bands.last_mut() {
            Some((end, members)) if y0 <= *end => {
                *end = end.max(y1);
                members.push(i);
            }
            _ => bands.push((y1, vec![i])),
        }
    }

    let mut out: Vec<Block> = Vec::new();
    let mut placed: BTreeSet<usize> = BTreeSet::new();
    for (_, members) in bands {
        let mut feats: Vec<Feat> = members
            .iter()
            .map(|&i| Feat::new(i, pts[i].clone()))
            .collect();
        let band = analyze_band(&mut feats, s, small);
        let global = |fi: usize| feats[fi].id;
        let mut push =
            |kind: BlockType, local: &[usize], starts: bool, signs: Signs, out: &mut Vec<Block>| {
                let mut members: Vec<usize> = local
                    .iter()
                    .map(|&fi| global(fi))
                    .filter(|g| !placed.contains(g))
                    .collect();
                members.sort_unstable();
                members.dedup();
                if members.is_empty() {
                    return;
                }
                placed.extend(members.iter().copied());
                let bx = members
                    .iter()
                    .map(|&g| boxes[g])
                    .fold(geo::union_all([]), geo::union);
                out.push(Block {
                    block_type: kind,
                    strokes: members.iter().map(|&g| ids[g]).collect(),
                    bbox: Rect {
                        x0: bx[0],
                        y0: bx[1],
                        x1: bx[2],
                        y1: bx[3],
                    },
                    starts_paragraph: starts,
                    signs,
                });
            };
        // Many dots and nothing else are a shading or a dotted line, not writing: one drawing
        // per band, not a line per dot that the reader would be asked about one by one.
        let dots = |line: &TextLine| {
            let mut all = line.ids.iter().chain(&line.underlines);
            all.all(|&fi| w(feats[fi].bx).max(h(feats[fi].bx)) <= DOT * s)
        };
        let mut shading: Vec<usize> = Vec::new();
        for unit in &band.units {
            if let Unit::Text(lines) = unit {
                let lines = lines.iter().filter(|l| dots(l));
                shading.extend(lines.flat_map(|l| l.ids.iter().chain(&l.underlines)));
            }
        }
        if shading.len() < SHADING_MIN {
            shading.clear();
        }
        push(
            BlockType::Sketch,
            &shading,
            true,
            Signs::default(),
            &mut out,
        );
        for unit in &band.units {
            match unit {
                Unit::Drawing(local) => {
                    push(BlockType::Sketch, local, true, Signs::default(), &mut out);
                }
                Unit::Rule(f) => push(BlockType::Rule, &[*f], true, Signs::default(), &mut out),
                Unit::Frame(f) => push(BlockType::Sketch, &[*f], true, Signs::default(), &mut out),
                Unit::Text(lines) => {
                    for line in lines {
                        if !shading.is_empty() && dots(line) {
                            continue;
                        }
                        let kind = line_type(&feats, line, s, &band);
                        let mut local = line.ids.clone();
                        local.extend(line.underlines.iter().copied());
                        let signs = signs(&feats, line, s, &band);
                        push(kind, &local, line.starts_paragraph, signs, &mut out);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| {
        a.bbox
            .y0
            .total_cmp(&b.bbox.y0)
            .then(a.bbox.x0.total_cmp(&b.bbox.x0))
            .then(a.strokes[0].cmp(&b.strokes[0]))
    });
    out
}

/// The signs of a line ([`Signs`]).
fn signs(feats: &[Feat], line: &TextLine, s: f64, band: &BandResult) -> Signs {
    let count = |n: usize| u8::try_from(n).unwrap_or(u8::MAX);
    let long = line
        .ids
        .iter()
        .filter(|fi| band.overlines.contains(fi))
        .count();
    let short = letter_overlines(feats, line, s, band);
    let mut pairs: Vec<(f64, Grid)> = line
        .ids
        .iter()
        .filter_map(|fi| Some((feats[*fi].bx[0], *band.grids.get(fi)?)))
        .collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut grids = [Grid::default(); 4];
    for (to, (_, grid)) in grids.iter_mut().zip(&pairs) {
        *to = *grid;
    }
    Signs {
        overlines: count(long + short),
        fraction_bars: count(
            line.ids
                .iter()
                .filter(|fi| band.fraction_bars.contains(fi))
                .count(),
        ),
        matrices: count(pairs.len()),
        grids,
    }
}

/// Lines over a single letter (a negated A): a short flat stroke with a letter clearly under it
/// and nothing over it but a longer overline. Bars that are part of a letter are none: the bar
/// of a t or an A is crossed, the top bar of a T, an F or an E stands on a stem, that of a Z, a
/// 5 or a 7 touches the stroke under it, and the upper stroke of an equals sign has a flat
/// stroke under it.
fn letter_overlines(feats: &[Feat], line: &TextLine, s: f64, band: &BandResult) -> usize {
    let boxes: Vec<(usize, B)> = line.ids.iter().map(|&fi| (fi, feats[fi].bx)).collect();
    boxes
        .iter()
        .filter(|&&(fi, b)| {
            if band.bars.contains(&fi) || !board::is_flat(b) || w(b) < 0.4 * s || w(b) >= 1.2 * s {
                return false;
            }
            let mid = cen(b)[1];
            let others = || boxes.iter().filter(move |&&(gi, _)| gi != fi);
            let over = |g: B| ov_x(g, b) >= 0.3 * w(b).min(w(g));
            // Crossed, or with writing over it: a bar inside a letter, a minus, a fraction bar.
            let crossed = others()
                .any(|&(_, g)| ov_x(g, b) > 0.0 && g[1] < mid - 0.1 * s && g[3] > mid + 0.1 * s);
            let covered = others().any(|&(gi, g)| {
                !band.overlines.contains(&gi)
                    && over(g)
                    && g[3] <= mid + 0.05 * s
                    && g[3] >= mid - 0.8 * s
            });
            if crossed || covered {
                return false;
            }
            // What stands right under it: the nearest stroke decides.
            let mut under: Vec<B> = others()
                .map(|&(_, g)| g)
                .filter(|&g| over(g) && g[1] >= mid - 0.05 * s && g[1] <= mid + 0.6 * s)
                .collect();
            under.sort_by(|p, q| p[1].total_cmp(&q[1]));
            let Some(&first) = under.first() else {
                return false;
            };
            let gap = first[1] - b[3];
            // The strokes that start with it are the letter: wider than a stem, and a letter
            // high.
            let body = geo::union_all(
                under
                    .iter()
                    .copied()
                    .filter(|g| g[1] <= first[1] + 0.3 * s && !board::is_flat(*g)),
            );
            let letter = w(body) >= 0.4 * s && h(body) >= 0.5 * s;
            !board::is_flat(first) && gap >= 0.06 * s && letter
        })
        .count()
}

/// The left side of a result has at most this many strokes: "P(A ∩ B)", but no word and a letter.
const RESULT_SIDE: usize = 8;

/// What a line of writing is, from its strokes.
fn line_type(feats: &[Feat], line: &TextLine, s: f64, band: &BandResult) -> BlockType {
    // A formula is taller than running text (capitals, digits, brackets), so its size alone
    // makes no heading of it. An underlined line is a heading ("Fall n = 0"), except a result
    // ("y = 3", "f(x) = 2x"): it begins with the left side of its equals sign, a few strokes in
    // one piece.
    let formula = formula(feats, line, s, band);
    let result = || {
        let boxes: Vec<B> = line.ids.iter().map(|&fi| feats[fi].bx).collect();
        let Some(at) = equals_at(&boxes, s).into_iter().reduce(f64::min) else {
            return false;
        };
        let mut left: Vec<B> = boxes
            .into_iter()
            .filter(|&b| cen(b)[0] < at && !board::is_flat(b))
            .collect();
        left.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut to = f64::INFINITY;
        left.len() <= RESULT_SIDE
            && left.iter().all(|b| {
                let joined = b[0] - to <= 0.3 * s;
                to = if to.is_finite() { to.max(b[2]) } else { b[2] };
                joined
            })
    };
    if line.heading && !(formula && (line.large_only || result())) {
        return BlockType::Heading;
    }
    if formula {
        return BlockType::Math;
    }
    if line.bullet.is_some() {
        return BlockType::List;
    }
    BlockType::Paragraph
}

/// Whether a line is a formula: a fraction bar, a matrix or an overline decides; an equals sign
/// or raised and lowered parts decide in a short line (at most 12 glyphs) or when there is one per
/// 6 glyphs. In a longer line without a word in it an equals sign decides up to 20 glyphs, and
/// signs of a formula ([`maths::relations`]) where there is one per 9 glyphs. A text line with a formula inside stays text: the text reader writes inline
/// formulas as `$…$`.
fn formula(feats: &[Feat], line: &TextLine, s: f64, band: &BandResult) -> bool {
    let ids: Vec<usize> = line
        .ids
        .iter()
        .copied()
        .filter(|&fi| Some(fi) != line.bullet)
        .collect();
    if ids.iter().any(|fi| band.bars.contains(fi)) {
        return true;
    }
    let boxes: Vec<B> = ids.iter().map(|&fi| feats[fi].bx).collect();
    let glyphs: Vec<B> = board::glyph_boxes(&boxes)
        .into_iter()
        .filter(|&g| w(g).max(h(g)) >= 0.2 * s)
        .collect();
    let equals = equals_signs(&boxes, s);
    let marks = equals + scripts(&glyphs, s, false);
    if marks >= 1 && (glyphs.len() <= 12 || marks * 6 >= glyphs.len()) {
        return true;
    }
    // A longer line: signs of a formula, brackets counted with them, for every nine glyphs, and no
    // word in it.
    let strokes: Vec<&Feat> = ids.iter().map(|&fi| &feats[fi]).collect();
    let base = baseline(&glyphs, s);
    let relations = base.map_or(0, |y| maths::relations(&strokes, y, s));
    let signs =
        equals + scripts(&glyphs, s, true) + relations + letter_overlines(feats, line, s, band);
    let brackets = maths::brackets(&strokes, s);
    // An equals sign says more than the others, which a letter may look like.
    (signs >= 1 && (signs + brackets.len()) * 9 >= glyphs.len()
        || equals >= 1 && glyphs.len() <= 20)
        && !maths::has_word(&glyphs, &brackets, base, s)
}

/// The line the letters stand on: the median foot of the glyphs, without dots, flat strokes and
/// brackets.
fn baseline(glyphs: &[B], s: f64) -> Option<f64> {
    let feet: Vec<f64> = glyphs
        .iter()
        .filter(|&&g| h(g) >= 0.25 * s && h(g) <= 1.6 * s && !board::is_flat(g))
        .map(|g| g[3])
        .collect();
    (feet.len() >= 2).then(|| geo::median(&feet))
}

/// How many equals signs there are.
fn equals_signs(boxes: &[B], s: f64) -> usize {
    equals_at(boxes, s).len()
}

/// Where the equals signs begin, crossed out ones too: two flat strokes about a glyph wide, one
/// above the other, with nothing between them (the bars of a Z or a z have their stroke between
/// them).
fn equals_at(boxes: &[B], s: f64) -> Vec<f64> {
    let flat: Vec<B> = boxes
        .iter()
        .copied()
        .filter(|&b| {
            let small = h(b) <= 0.25 * s && h(b) <= 0.45 * w(b);
            (board::is_flat(b) || small) && w(b) >= 0.3 * s && w(b) <= 2.0 * s
        })
        .collect();
    let mut used = vec![false; flat.len()];
    let mut at = Vec::new();
    for i in 0..flat.len() {
        if used[i] {
            continue;
        }
        for j in i + 1..flat.len() {
            if used[j] {
                continue;
            }
            let (a, b) = (flat[i], flat[j]);
            let dy = (cen(a)[1] - cen(b)[1]).abs();
            let mid = (cen(a)[1] + cen(b)[1]) / 2.0;
            // A stroke of the sign that slopes reaches the middle itself.
            let between = boxes.iter().any(|&k| {
                k != a
                    && k != b
                    && k[1] < mid
                    && k[3] > mid
                    && ov_x(k, a).min(ov_x(k, b)) >= 0.3 * w(a).min(w(b))
                    // The stroke through a ≠ runs on over both.
                    && (k[1] > a[1].min(b[1]) - 0.1 * s || k[3] < a[3].max(b[3]) + 0.1 * s)
            });
            // The bars of a printed E or F start on its stem.
            let stem = boxes.iter().any(|&k| {
                k[0] <= a[0].max(b[0]) + 0.1 * s
                    && k[2] >= a[0].min(b[0]) - 0.25 * s
                    && w(k) <= 0.5 * h(k)
                    && k[1] <= a[1].min(b[1]) + 0.1 * s
                    && k[3] >= a[3].max(b[3]) - 0.1 * s
            });
            if (0.1 * s..=0.8 * s).contains(&dy)
                && ov_x(a, b) >= 0.6 * w(a).min(w(b))
                && !between
                && !stem
            {
                used[i] = true;
                used[j] = true;
                at.push(a[0].min(b[0]));
                break;
            }
        }
    }
    at
}

/// Raised and lowered parts: a small glyph right after a glyph on the baseline, clearly above it
/// (an exponent) or below it (an index), with nothing under or over it (not an accent or the dot
/// of an i). `shallow` ones are off the line by less, as the letters of a sloping line are too: they
/// say something only where no word stands.
fn scripts(glyphs: &[B], s: f64, shallow: bool) -> usize {
    let Some(base) = baseline(glyphs, s) else {
        return 0;
    };
    let mut n = 0;
    for (i, &g) in glyphs.iter().enumerate() {
        if h(g) > 0.8 * s || w(g).max(h(g)) < 0.35 * s || board::is_flat(g) {
            continue;
        }
        // Crossed by a taller stroke: the bar of a printed t or f, not a script.
        let crossed = glyphs.iter().enumerate().any(|(j, &k)| {
            j != i && ov_x(k, g) > 0.0 && k[1] <= g[1] && k[3] >= g[3] && h(k) > h(g)
        });
        if crossed {
            continue;
        }
        // The arm of a printed r is as high as its letter, an exponent stands above it.
        let raised = g[3] <= base - 0.45 * s
            || (shallow && g[3] <= base - 0.3 * s && g[1] <= base - 0.85 * s);
        let low = if shallow {
            g[1] >= base - 0.5 * s && g[3] >= base + 0.15 * s
        } else {
            g[1] >= base - 0.35 * s && cen(g)[1] > base + 0.15 * s
        };
        let lowered = low && h(g) >= 0.45 * s && w(g) >= 0.35 * s;
        if !raised && !lowered {
            continue;
        }
        let others = || glyphs.iter().enumerate().filter(move |&(j, _)| j != i);
        let after_base = others().any(|(_, &k)| {
            k[2] >= g[0] - 0.6 * s
                && k[2] <= g[0] + 0.2 * s
                && k[3] >= base - 0.2 * s
                && k[0] < g[0]
        });
        let stacked = others().any(|(_, &k)| ov_x(k, g) > 0.3 * w(g).max(1.0));
        if after_base && !stacked {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests;
