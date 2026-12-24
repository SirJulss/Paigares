//! Formulas reach the reading model as one block: fractions, matrices, overlines, sums with
//! limits. The fixture holds 80 synthetic lecture formulas and 8 text lines (Hershey fonts, no real
//! handwriting); the tests lay them out as on a lecture page, alone and between lines of text.

mod synth;

use std::collections::BTreeSet;

use paigares_geom::KERNEL;
use paigares_geom::segment::{Block, Grid, segment, writing_size};
use paigares_ink::geom::{P2, Rect};
use paigares_model::{BlockType, StrokeId};
use synth::{Stroke, views};

const FIXTURE: &str = include_str!("fixtures/golden-formulas.txt");
const TEXT_WITH_SIGNS: &str = include_str!("fixtures/text-with-signs.txt");
/// The ruling of a lecture page, in page units.
const RULING: f64 = 47.6;
/// The blank space between two lines of text written on neighbouring rulings.
const NO_LINE_LEFT: f64 = 21.6;
/// The blank space when one ruling is left empty.
const ONE_LINE_LEFT: f64 = NO_LINE_LEFT + RULING;

struct Item {
    id: String,
    formula: bool,
    /// Strokes in page units, the item's box starting at the origin.
    strokes: Vec<Vec<P2>>,
}

fn items() -> Vec<Item> {
    items_of(FIXTURE)
}

fn items_of(fixture: &str) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for line in fixture.lines().filter(|l| !l.starts_with('#')) {
        if let Some(head) = line.strip_prefix("@ ") {
            let (id, kind) = head.split_once(' ').expect("id and kind");
            out.push(Item {
                id: id.to_owned(),
                formula: kind == "formula",
                strokes: Vec::new(),
            });
            continue;
        }
        let n: Vec<f64> = line
            .split(' ')
            .map(|v| v.parse::<f64>().expect("a number"))
            .collect();
        let (mut x, mut y) = (0.0, 0.0);
        let pts = n
            .chunks(2)
            .map(|d| {
                x += d[0];
                y += d[1];
                P2 {
                    x: x / 10.0,
                    y: y / 10.0,
                }
            })
            .collect();
        out.last_mut().expect("an item first").strokes.push(pts);
    }
    out
}

fn item<'a>(all: &'a [Item], id: &str) -> &'a Item {
    all.iter()
        .find(|i| i.id == id)
        .unwrap_or_else(|| panic!("{id} is in the fixture"))
}

/// A page in the making: every placed item with the numbers of its strokes.
#[derive(Default)]
struct Page {
    strokes: Vec<Stroke>,
    placed: Vec<(String, bool, BTreeSet<StrokeId>)>,
}

impl Page {
    /// Places an item with its top left corner at (`x`, `y`), scaled by `scale`; returns the
    /// bottom of its box.
    fn put(&mut self, it: &Item, x: f64, y: f64, scale: f64) -> f64 {
        let mut ids = BTreeSet::new();
        let mut bottom = y;
        for s in &it.strokes {
            let pts: Vec<P2> = s
                .iter()
                .map(|p| P2 {
                    x: x + p.x * scale,
                    y: y + p.y * scale,
                })
                .collect();
            bottom = pts.iter().map(|p| p.y).fold(bottom, f64::max);
            let stroke = Stroke {
                n: self.strokes.len() as u64 + 1,
                pts,
            };
            ids.insert(stroke.id());
            self.strokes.push(stroke);
        }
        self.placed.push((it.id.clone(), it.formula, ids));
        bottom
    }

    /// Places an item with its baseline (the median bottom of its strokes of letter height) at
    /// `base`, as on a ruled page.
    fn put_on(&mut self, it: &Item, x: f64, base: f64, scale: f64) {
        let mut bottoms: Vec<f64> = it
            .strokes
            .iter()
            .map(|s| {
                let ys = s.iter().map(|p| p.y);
                (
                    ys.clone().fold(f64::MAX, f64::min),
                    ys.fold(f64::MIN, f64::max),
                )
            })
            .filter(|(top, bottom)| bottom - top >= 6.0)
            .map(|(_, bottom)| bottom)
            .collect();
        bottoms.sort_by(f64::total_cmp);
        let line = bottoms[bottoms.len() / 2];
        self.put(it, x, base - line * scale, scale);
    }

    fn cut(&self) -> Vec<Block> {
        segment(&views(&self.strokes), KERNEL)
    }

    /// The page's writing size.
    fn size(&self) -> f64 {
        let boxes: Vec<Rect> = self
            .strokes
            .iter()
            .map(|s| {
                let fold = |f: fn(f64, f64) -> f64, of: fn(&P2) -> f64, from: f64| {
                    s.pts.iter().map(of).fold(from, f)
                };
                Rect {
                    x0: fold(f64::min, |p| p.x, f64::MAX),
                    y0: fold(f64::min, |p| p.y, f64::MAX),
                    x1: fold(f64::max, |p| p.x, f64::MIN),
                    y1: fold(f64::max, |p| p.y, f64::MIN),
                }
            })
            .collect();
        writing_size(&boxes)
    }
}

/// Two lines of text, the formula, two lines of text: the text on the ruling, `gap` blank space
/// above and below the formula, everything scaled by `scale`.
fn lecture_page(all: &[Item], formula: &Item, n: usize, gap: f64, scale: f64) -> Page {
    let texts: Vec<&Item> = all.iter().filter(|i| !i.formula).collect();
    let text = |k: usize| texts[(n + k) % texts.len()];
    let mut page = Page::default();
    let (left, indent) = (60.0 * scale, 160.0 * scale);
    let mut y = 60.0 * scale;
    page.put(text(0), left, y, scale);
    y += RULING * scale;
    y = page.put(text(1), left, y, scale) + gap * scale;
    y = page.put(formula, indent, y, scale) + gap * scale;
    page.put(text(2), left, y, scale);
    y += RULING * scale;
    page.put(text(3), left, y, scale);
    page
}

/// The blocks that hold strokes of the placed item `k`.
fn blocks_of<'a>(page: &Page, blocks: &'a [Block], k: usize) -> Vec<&'a Block> {
    blocks
        .iter()
        .filter(|b| b.strokes.iter().any(|s| page.placed[k].2.contains(s)))
        .collect()
}

/// Whether the placed item `k` is exactly one block that holds nothing else.
fn one_block(page: &Page, blocks: &[Block], k: usize) -> bool {
    let mine = blocks_of(page, blocks, k);
    mine.len() == 1 && mine[0].strokes.len() == page.placed[k].2.len()
}

/// The formula `id` between text, with no line and with one line left blank around it, is one
/// formula block, and every line of text around it stays a paragraph line of its own.
fn assert_one_formula(all: &[Item], id: &str) {
    for gap in [NO_LINE_LEFT, ONE_LINE_LEFT] {
        let page = lecture_page(all, item(all, id), 0, gap, 1.0);
        let blocks = page.cut();
        let types: Vec<BlockType> = blocks_of(&page, &blocks, 2)
            .iter()
            .map(|b| b.block_type)
            .collect();
        assert!(
            one_block(&page, &blocks, 2),
            "{id} with {gap} blank around it is cut into {types:?}"
        );
        assert_eq!(types, [BlockType::Math], "{id} with {gap} blank around it");
        for k in [0, 1, 3, 4] {
            assert!(one_block(&page, &blocks, k), "text line {k} beside {id}");
            assert_eq!(
                blocks_of(&page, &blocks, k)[0].block_type,
                BlockType::Paragraph,
                "text line {k} beside {id}"
            );
        }
    }
}

/// Regression: the bar of a fraction after "Z =" was taken for an underline, so the numerator
/// became a heading, "Z =" a formula and the denominator a paragraph.
#[test]
fn a_fraction_after_an_equals_sign_is_one_formula() {
    let all = items();
    // Z = K·p·t / (100·360); x_BE = K_f / (p − k_v); A = (AK − RW) / n; E = (Δx/x) / (Δp/p).
    for id in ["F073", "F064", "F071", "F077"] {
        assert_one_formula(&all, id);
    }
    // With a factor after the fraction: ROI = G/K · 100; L_1 = LM/kVb · 100.
    for id in ["F066", "F078"] {
        assert_one_formula(&all, id);
    }
}

/// Regression: a bar shorter than an underline (1/T) left its numerator alone.
#[test]
fn a_small_fraction_is_one_formula() {
    let all = items();
    for id in ["F040", "F072"] {
        assert_one_formula(&all, id);
    }
}

/// A short flat stroke is a fraction bar only between a numerator and a denominator: the shaft
/// of an arrow with its head on it is none. `δ: Q × Σ → Q` stays in its line and is a formula for
/// its arrow, not for a bar.
#[test]
fn an_arrow_is_no_fraction_bar() {
    let all = items();
    let mut page = Page::default();
    page.put(item(&all, "T001"), 60.0, 60.0, 1.0);
    page.put(item(&all, "F045"), 160.0, 60.0 + RULING, 1.0);
    page.put(item(&all, "T005"), 60.0, 60.0 + 2.0 * RULING, 1.0);
    let blocks = page.cut();
    assert!(one_block(&page, &blocks, 1));
    let arrow = blocks_of(&page, &blocks, 1)[0];
    assert_eq!(arrow.block_type, BlockType::Math);
    assert_eq!(arrow.signs.fraction_bars, 0);
}

/// Fractions side by side on one line are one formula, not one block per part.
#[test]
fn fractions_in_a_row_are_one_formula() {
    let all = items();
    let mut page = Page::default();
    // k = K/x, then f = 1/T, then Z = K·p·t / (100·360), their bars on one height.
    let mut x = 160.0;
    let mut ids = BTreeSet::new();
    for (id, y) in [("F072", 100.0), ("F040", 100.0), ("F073", 97.0)] {
        let it = item(&all, id);
        page.put(it, x, y, 1.0);
        ids.extend(page.placed.last().expect("placed").2.iter().copied());
        let right = it.strokes.iter().flatten().map(|p| p.x).fold(0.0, f64::max);
        x += right + 28.0;
    }
    page.put(item(&all, "T001"), 60.0, 100.0 - RULING, 1.0);
    page.put(item(&all, "T005"), 60.0, 100.0 + 2.0 * RULING, 1.0);
    let blocks = page.cut();
    let formula: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.strokes.iter().any(|s| ids.contains(s)))
        .collect();
    assert_eq!(formula.len(), 1, "one block for the three fractions");
    assert_eq!(formula[0].block_type, BlockType::Math);
    assert_eq!(
        formula[0].strokes.len(),
        ids.len(),
        "and nothing else in it"
    );
    assert_eq!(blocks.len(), 3, "the text lines above and below stay");
}

/// Regression: a matrix was cut between its columns and its rows became lines of their own.
#[test]
fn a_matrix_between_brackets_is_one_formula() {
    let all = items();
    // A = (1 2; 3 4); a product of a matrix and a column vector; a column of three; the 3×3
    // identity; det(...) = 5.
    for id in ["F001", "F011", "F014", "F016", "F017"] {
        assert_one_formula(&all, id);
    }
}

/// Regression: a line over writing became a sketch, and the reading lost the negation.
#[test]
fn an_overline_belongs_to_its_formula() {
    let all = items();
    // ¬(A ∧ B) = ¬A ∨ ¬B, its dual, and a bar over two bars.
    for id in ["F021", "F022", "F032"] {
        assert_one_formula(&all, id);
    }
}

/// Regression: the limit over a sum sign was a block of its own.
#[test]
fn a_sum_keeps_its_limits() {
    let all = items();
    for id in ["F019", "F068"] {
        assert_one_formula(&all, id);
    }
}

/// Regression of the first cut of kernel 2: a letter with a long tail (a script Z) reaches down
/// into the next line and takes its first word along, as kernel 1 did; the rest of that line
/// lies under the group then, not beside it, and stays a block of its own. Forty lines stay at
/// least forty blocks.
#[test]
fn a_tail_into_the_next_line_does_not_merge_the_lines() {
    let fonts = synth::Fonts::load();
    let mut pen = synth::Pen::new(&fonts, 19);
    for n in 0..40 {
        pen.text(
            &format!("Zeile {n} hier"),
            60.0,
            60.0 + 70.0 * f64::from(n),
            synth::T,
        );
    }
    let blocks = segment(&views(&pen.strokes), KERNEL);
    assert!(blocks.len() >= 40, "{} blocks", blocks.len());
}

/// Regression (issue 126): a letter with a long tail took the first word of the next line into
/// its block (8 mixed blocks of 40 lines with kernels 1 and 2). A stroke now goes to the line
/// whose letters it stands among, so every line is a block of its own, also where the tails
/// reach deep into the next line.
#[test]
fn a_tail_into_the_next_line_leaves_that_line_whole() {
    let fonts = synth::Fonts::load();
    for pitch in [70.0, 58.0] {
        let mut pen = synth::Pen::new(&fonts, 19);
        let mut lines: Vec<BTreeSet<StrokeId>> = Vec::new();
        for n in 0..40 {
            let from = pen.strokes.len();
            pen.text(
                &format!("Zeile {n} hier"),
                60.0,
                60.0 + pitch * f64::from(n),
                synth::T,
            );
            lines.push(pen.strokes[from..].iter().map(Stroke::id).collect());
        }
        let blocks = segment(&views(&pen.strokes), KERNEL);
        assert_eq!(blocks.len(), 40, "pitch {pitch}");
        for (n, line) in lines.iter().enumerate() {
            let block = blocks
                .iter()
                .find(|b| line.contains(&b.strokes[0]))
                .expect("a block");
            let got: BTreeSet<StrokeId> = block.strokes.iter().copied().collect();
            assert_eq!(&got, line, "line {n} at pitch {pitch}");
        }
    }
}

/// Regression (issue 126): lines of text closer than about two writing sizes became one block,
/// and the writing size itself was never under 20 units, so small writing counted as close. The
/// eight text lines of the fixture, upright print with small letters of 2, 2.5 and 4 mm, on the
/// baselines of squared paper (5 mm, 23.8 units), of ruled paper (8 mm, 38 units) and of two
/// squares: down to a pitch of twice the height of the small letters every line is one block.
#[test]
fn lines_on_squared_and_ruled_paper_are_one_block_each() {
    let all = items();
    let texts: Vec<&Item> = all.iter().filter(|i| !i.formula).collect();
    for (scale, pitch) in [
        (0.79, 23.8),
        (1.0, 23.8),
        (1.0, 38.0),
        (1.59, 38.0),
        (1.59, 47.6),
    ] {
        let mut page = Page::default();
        for (n, text) in texts.iter().enumerate() {
            page.put_on(text, 60.0, 100.0 + pitch * n as f64, scale);
        }
        let blocks = page.cut();
        assert_eq!(blocks.len(), texts.len(), "scale {scale}, pitch {pitch}");
        for k in 0..texts.len() {
            assert!(
                one_block(&page, &blocks, k),
                "line {k} at scale {scale}, pitch {pitch}"
            );
            assert_eq!(
                blocks_of(&page, &blocks, k)[0].block_type,
                BlockType::Paragraph,
                "line {k} at scale {scale}, pitch {pitch}"
            );
        }
    }
}

/// The writing size is the height of a capital, whatever the size of the writing and whatever
/// the page holds: text (small letters of 12 units at scale 1, so about 20), text with a formula,
/// or formulas alone, whose capitals and digits are 20 units tall. With kernel 2 it was the
/// median glyph and never under 20: 20 for text at any small size, and the height of the small
/// letters (a capital then 1.6 writing sizes) for larger writing.
#[test]
fn the_writing_size_is_the_height_of_a_capital() {
    let all = items();
    let texts: Vec<&Item> = all.iter().filter(|i| !i.formula).collect();
    for scale in [0.7, 1.0, 1.6] {
        let mut text = Page::default();
        for (n, t) in texts.iter().enumerate() {
            text.put_on(t, 60.0, (100.0 + RULING * n as f64) * scale, scale);
        }
        let mixed = lecture_page(&all, item(&all, "F073"), 0, NO_LINE_LEFT, scale);
        let mut formulas = Page::default();
        let mut y = 60.0 * scale;
        for id in ["F003", "F005", "F007", "F012", "F029", "F033"] {
            y = formulas.put(item(&all, id), 160.0 * scale, y, scale) + RULING * scale;
        }
        for (what, page) in [("text", &text), ("mixed", &mixed), ("formulas", &formulas)] {
            let s = page.size();
            assert!(
                (s - 20.0 * scale).abs() <= 3.0 * scale,
                "{what} at scale {scale}: {s}"
            );
        }
    }
}

/// A line drawn under a line of text stays its underline when the next line follows closely: it
/// is no overline of that line and no fraction bar between the two.
#[test]
fn an_underline_with_text_right_below_makes_a_heading() {
    let all = items();
    for gap in [14.0, NO_LINE_LEFT, 30.0] {
        let mut page = Page::default();
        let bottom = page.put(item(&all, "T021"), 60.0, 60.0, 1.0);
        let n = page.strokes.len() as u64 + 1;
        let line: Vec<P2> = (0..=40)
            .map(|k| P2 {
                x: 62.0 + f64::from(k) * 12.0,
                y: bottom + 4.0 + f64::from(k % 3) * 0.2,
            })
            .collect();
        let underline = Stroke { n, pts: line };
        let underline_id = underline.id();
        page.strokes.push(underline);
        page.put(item(&all, "T025"), 60.0, bottom + 5.0 + gap, 1.0);
        let blocks = page.cut();
        assert_eq!(blocks.len(), 2, "{gap}: {blocks:?}");
        assert_eq!(blocks[0].block_type, BlockType::Heading, "{gap}");
        assert!(blocks[0].strokes.contains(&underline_id), "{gap}");
        assert_eq!(blocks[0].strokes.len(), page.placed[0].2.len() + 1, "{gap}");
        assert_eq!(blocks[1].block_type, BlockType::Paragraph, "{gap}");
    }
}

/// How many of the 80 formulas are not exactly one block, and how many text lines around them
/// are not exactly one paragraph line, for one layout.
fn count(all: &[Item], gap: Option<f64>, scale: f64) -> (usize, usize) {
    let (mut formulas, mut texts) = (0, 0);
    for (n, f) in all.iter().filter(|i| i.formula).enumerate() {
        let Some(gap) = gap else {
            let mut page = Page::default();
            page.put(f, 160.0 * scale, 60.0 * scale, scale);
            formulas += usize::from(!one_block(&page, &page.cut(), 0));
            continue;
        };
        let page = lecture_page(all, f, n, gap, scale);
        let blocks = page.cut();
        formulas += usize::from(!one_block(&page, &blocks, 2));
        texts += [0, 1, 3, 4]
            .iter()
            .filter(|&&k| {
                !one_block(&page, &blocks, k)
                    || blocks_of(&page, &blocks, k)[0].block_type != BlockType::Paragraph
            })
            .count();
    }
    (formulas, texts)
}

/// The count over the whole fixture, so a later change cannot lose a class of formula unseen.
/// Kernel 1 cut 14 of the 80 formulas into pieces at the size they were written in (15 between
/// text, where one text line in eight lost a dot to a block of its own). Kernel 2 cut none at
/// that size but 8 at 1.3 times and 26 at 1.6 times the size, where its writing size (the median
/// glyph, mostly small letters) was small against capitals and digits. With kernel 3 the writing
/// size is the height of a capital at any size, and none is cut from 0.7 to 1.6 times the size.
#[test]
fn the_golden_formulas_are_one_block_each() {
    let all = items();
    assert_eq!(all.iter().filter(|i| i.formula).count(), 80);
    let mut table = String::new();
    let mut failed = Vec::new();
    for scale in [0.7, 0.85, 1.0, 1.15, 1.3, 1.6] {
        for gap in [None, Some(NO_LINE_LEFT), Some(ONE_LINE_LEFT)] {
            let (formulas, texts) = count(&all, gap, scale);
            table.push_str(&format!(
                "scale {scale} gap {gap:?}: {formulas} formulas, {texts} text lines\n"
            ));
            if formulas > 0 || texts > 0 {
                failed.push((scale, gap, formulas, texts));
            }
        }
    }
    println!("{table}");
    assert!(failed.is_empty(), "{failed:?}\n{table}");
}

/// A formula is typed as one, so it is read by the task for formulas and set as one. Up to kernel
/// 4 a longer line needed an equals sign or an index for every six glyphs: about every third
/// formula between text was a paragraph (`ker(A) = {x | Ax = 0}`, `S → aSb | ε`). Now a sign of a
/// formula in a line without a word is enough. What is left are formulas made of words (`Umsatz =
/// Preis · Menge`) and those whose letters stand as close as a word's.
#[test]
fn a_formula_between_text_is_typed_as_one() {
    let all = items();
    let mut table = String::new();
    let mut worst = 0;
    for scale in [0.7, 1.0, 1.3, 1.6] {
        for gap in [NO_LINE_LEFT, ONE_LINE_LEFT] {
            let missed: Vec<&str> = all
                .iter()
                .filter(|i| i.formula)
                .enumerate()
                .filter(|&(n, f)| {
                    let page = lecture_page(&all, f, n, gap, scale);
                    let blocks = page.cut();
                    blocks_of(&page, &blocks, 2)
                        .iter()
                        .any(|b| b.block_type != BlockType::Math)
                })
                .map(|(_, f)| f.id.as_str())
                .collect();
            worst = worst.max(missed.len());
            table.push_str(&format!("scale {scale} gap {gap}: {missed:?}\n"));
        }
    }
    println!("{table}");
    assert!(worst <= 8, "{table}");
}

/// A line of text stays text for the reader of text, who sets the formulas inside it apart, also
/// when it holds an equals sign, a plus or brackets.
#[test]
fn a_line_with_words_stays_text() {
    let all = items();
    let lines = items_of(TEXT_WITH_SIGNS);
    assert_eq!(lines.len(), 8);
    for scale in [0.7, 1.0, 1.3, 1.6] {
        for (n, line) in lines.iter().enumerate() {
            let page = lecture_page(&all, line, n, NO_LINE_LEFT, scale);
            let blocks = page.cut();
            let types: Vec<BlockType> = blocks_of(&page, &blocks, 2)
                .iter()
                .map(|b| b.block_type)
                .collect();
            assert_eq!(types, [BlockType::Paragraph], "{} at {scale}", line.id);
        }
    }
}

/// The signs a reader's answer is checked against (issue 128): the lines over writing and the
/// fraction bars of every formula between text, as the strokes show them. No formula without
/// one has one (a reading must not be doubted for a sign that is not there), no line of text
/// has any, and the counts are those the geometry is sure of: a line over several glyphs
/// always, a line over a single letter where it clearly stands off the letter (not over an L,
/// whose stem under a bar is a T).
#[test]
fn the_signs_of_the_ink_are_seen_and_none_is_invented() {
    let all = items();
    let overlines = [
        ("F021", 3),
        ("F022", 3),
        ("F024", 2),
        ("F028", 1),
        ("F030", 1),
        ("F032", 3),
        ("F036", 2),
        ("F059", 0),
    ];
    let fractions = [
        "F040", "F064", "F066", "F068", "F070", "F071", "F072", "F073", "F076", "F077", "F078",
    ];
    for (n, f) in all.iter().filter(|i| i.formula).enumerate() {
        let page = lecture_page(&all, f, n, NO_LINE_LEFT, 1.0);
        let blocks = page.cut();
        let signs = blocks_of(&page, &blocks, 2)[0].signs;
        let want = overlines
            .iter()
            .find(|(id, _)| *id == f.id)
            .map_or(0, |(_, n)| *n);
        assert_eq!(signs.overlines, want, "overlines of {}", f.id);
        assert_eq!(
            signs.fraction_bars > 0,
            fractions.contains(&f.id.as_str()),
            "fraction bars of {}",
            f.id
        );
        for k in [0, 1, 3, 4] {
            let text = blocks_of(&page, &blocks, k)[0].signs;
            assert_eq!(text, Default::default(), "text line {k} beside {}", f.id);
        }
    }
}

/// The pairs of tall brackets with rows between them are handed on with the block
/// (`Signs::matrices`), so the reader can be asked for a matrix and an answer without one is
/// doubted. Formulas without such a pair have none: a pair of round brackets around one row
/// (`(AB)^T`), a set in braces, the bars of `|w|`.
#[test]
fn the_matrices_of_the_ink_are_counted() {
    let all = items();
    let matrices = [
        ("F001", 1),
        ("F011", 3),
        ("F014", 1),
        ("F016", 1),
        ("F017", 1),
    ];
    for (n, f) in all.iter().filter(|i| i.formula).enumerate() {
        let page = lecture_page(&all, f, n, NO_LINE_LEFT, 1.0);
        let blocks = page.cut();
        let want = matrices
            .iter()
            .find(|(id, _)| *id == f.id)
            .map_or(0, |(_, n)| *n);
        assert_eq!(
            blocks_of(&page, &blocks, 2)[0].signs.matrices,
            want,
            "matrices of {}",
            f.id
        );
        for k in [0, 1, 3, 4] {
            assert_eq!(blocks_of(&page, &blocks, k)[0].signs.matrices, 0);
        }
    }
}

/// Issue 154: what stands between a pair of tall brackets is handed on with the block
/// (`Signs::grids`), so a reading with other rows, without the bars of a determinant or without
/// the line of an augmented matrix is doubted. Every fact is one the strokes are sure of.
#[test]
fn the_ink_says_what_stands_between_the_brackets() {
    let all = items();
    let grids = |f: &Item, n: usize, scale: f64| {
        let page = lecture_page(&all, f, n, NO_LINE_LEFT, scale);
        let blocks = page.cut();
        let signs = blocks_of(&page, &blocks, 2)[0].signs;
        signs.grids[..usize::from(signs.matrices)].to_vec()
    };
    let plain = |rows| Grid {
        rows,
        brackets: true,
        ..Grid::default()
    };
    let want = [
        ("F001", vec![plain(2)]),
        ("F011", vec![plain(2), plain(2), plain(2)]),
        ("F014", vec![plain(3)]),
        ("F016", vec![plain(3)]),
        ("F017", vec![plain(2)]),
    ];
    for (n, f) in all.iter().filter(|i| i.formula).enumerate() {
        let want = want.iter().find(|(id, _)| *id == f.id);
        for scale in [0.7, 1.0, 1.5] {
            assert_eq!(
                grids(f, n, scale),
                want.map_or(Vec::new(), |(_, g)| g.clone()),
                "{} at {scale}",
                f.id
            );
        }
    }

    // The same matrices with straight bars for brackets, and with a line down between two
    // columns. The brackets are the two tallest strokes.
    let span = |stroke: &[P2]| {
        let ys = || stroke.iter().map(|p| p.y);
        let xs = || stroke.iter().map(|p| p.x);
        let least = |v: &mut dyn Iterator<Item = f64>| v.fold(f64::MAX, f64::min);
        let most = |v: &mut dyn Iterator<Item = f64>| v.fold(f64::MIN, f64::max);
        (
            least(&mut xs()),
            least(&mut ys()),
            most(&mut xs()),
            most(&mut ys()),
        )
    };
    let line = |x: f64, y0: f64, y1: f64| -> Vec<P2> {
        (0..=12)
            .map(|k| P2 {
                x: x + 0.05 * f64::from(k),
                y: y0 + (y1 - y0) * f64::from(k) / 12.0,
            })
            .collect()
    };
    let with = |id: &str, bars: bool, ruled: bool| {
        let from = item(&all, id);
        let mut strokes = from.strokes.clone();
        let mut order: Vec<usize> = (0..strokes.len()).collect();
        let height = |k: usize| span(&strokes[k]).3 - span(&strokes[k]).1;
        order.sort_by(|a, b| height(*b).total_cmp(&height(*a)));
        let pair = [span(&strokes[order[0]]), span(&strokes[order[1]])];
        let (x0, x1) = (pair[0].0.min(pair[1].0), pair[0].2.max(pair[1].2));
        let (top, bottom) = (pair[0].1, pair[0].3);
        if bars {
            for (k, at) in order[..2].iter().zip(&pair) {
                strokes[*k] = line((at.0 + at.2) / 2.0, at.1, at.3);
            }
        }
        if ruled {
            // Halfway between the last column and the one before it.
            let mut inner: Vec<(f64, f64)> = strokes
                .iter()
                .enumerate()
                .filter(|(k, _)| !order[..2].contains(k))
                .map(|(_, s)| (span(s).0, span(s).2))
                .filter(|(a, b)| *a > x0 && *b < x1)
                .collect();
            inner.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut columns: Vec<(f64, f64)> = Vec::new();
            for (a, b) in inner {
                match columns.last_mut() {
                    Some(last) if a <= last.1 + 6.0 => last.1 = last.1.max(b),
                    _ => columns.push((a, b)),
                }
            }
            let [.., before, last] = columns[..] else {
                panic!("{id} has two columns")
            };
            strokes.push(line((before.1 + last.0) / 2.0, top + 3.0, bottom - 3.0));
        }
        Item {
            id: id.to_owned(),
            formula: true,
            strokes,
        }
    };
    let grid = |rows, bars: bool, ruled| {
        vec![Grid {
            rows,
            bars,
            brackets: !bars,
            ruled,
        }]
    };
    // Three rows stand about five writing sizes high.
    for (id, rows) in [("F001", 2), ("F016", 3), ("F017", 2)] {
        assert_eq!(
            grids(&with(id, true, false), 0, 1.0),
            grid(rows, true, false)
        );
    }
    for (id, rows) in [("F001", 2), ("F016", 3), ("F017", 2)] {
        assert_eq!(
            grids(&with(id, false, true), 0, 1.0),
            grid(rows, false, true)
        );
    }
}

/// Two long lines down a page with writing on both sides are the lines of a table, however clear
/// the rows between them are: the block between them is no determinant.
#[test]
fn the_lines_of_a_table_are_no_determinant() {
    let all = items();
    let texts: Vec<&Item> = all.iter().filter(|i| !i.formula).collect();
    let mut page = Page::default();
    // The first strokes of a line of text are a word: three rows in three columns.
    let word = |k: usize| Item {
        id: format!("word {k}"),
        formula: false,
        strokes: texts[k % texts.len()].strokes[..3].to_vec(),
    };
    for row in 0..3 {
        for column in 0..3 {
            page.put(
                &word(row * 3 + column),
                100.0 + 110.0 * column as f64,
                100.0 + 36.0 * row as f64,
                1.0,
            );
        }
    }
    for x in [195.0, 305.0] {
        let stroke = Stroke {
            n: page.strokes.len() as u64 + 1,
            pts: (0..=20)
                .map(|k| P2 {
                    x,
                    y: 92.0 + 6.0 * f64::from(k),
                })
                .collect(),
        };
        page.strokes.push(stroke);
    }
    assert!(page.cut().iter().all(|b| b.signs.matrices == 0));
}
