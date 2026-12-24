//! A hand with small round letters, half as tall as its capitals, and with lines drawn quickly:
//! bars that sag, short bars, results underlined twice, letters of two strokes. Drawn with the
//! synthetic pen, no handwriting.

mod synth;

use paigares_geom::KERNEL;
use paigares_geom::segment::{Block, segment};
use paigares_model::{BlockType, StrokeId};
use synth::{Fonts, M, Pen, Stroke, views};

/// The scale of the letters: a capital is 21 units of the font tall.
const CAPITAL: f64 = 21.0 * M.scale;
/// From the top of a line to its baseline.
const BASE: f64 = 22.0 * M.scale;

fn cut(strokes: &[Stroke]) -> Vec<Block> {
    segment(&views(strokes), KERNEL)
}

/// Writes a line with its small letters at three quarters of their height in the font, which
/// makes them half as tall as the capitals; returns where it ends.
fn write(pen: &mut Pen<'_>, text: &str, mut x: f64, y: f64) -> f64 {
    for ch in text.chars() {
        let first = pen.strokes.len();
        x = pen.text(&ch.to_string(), x, y, M);
        if "acegmnopqrsuvwxyz".contains(ch) {
            let base = y + BASE;
            for stroke in &mut pen.strokes[first..] {
                for p in &mut stroke.pts {
                    p.y = base - (base - p.y) * 0.75;
                }
            }
        }
    }
    x
}

/// The limits of a sum.
const LIMIT: synth::Style = synth::Style {
    mono: true,
    scale: 0.8,
};

const TEXT: [&str; 4] = [
    "Der Kern ist ein Unterraum von V",
    "Ein Baum mit n Knoten hat n Kanten weniger",
    "Der Rang ist die Zahl der Zeilen",
    "Man nimmt an, dass V endlich ist",
];

/// A page in this hand: four lines of text around what `draw` writes from y = 300 to 500, and
/// the blocks the strokes of `draw` are in.
fn between_text(draw: impl Fn(&mut Pen<'_>)) -> Vec<(BlockType, usize, usize)> {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 5);
    write(&mut pen, TEXT[0], 60.0, 100.0);
    write(&mut pen, TEXT[1], 60.0, 180.0);
    let first = pen.strokes.len();
    draw(&mut pen);
    let last = pen.strokes.len();
    write(&mut pen, TEXT[2], 60.0, 620.0);
    write(&mut pen, TEXT[3], 60.0, 700.0);
    let own: Vec<StrokeId> = pen.strokes[first..last].iter().map(Stroke::id).collect();
    cut(&pen.strokes)
        .iter()
        .filter(|b| own.iter().any(|id| b.strokes.contains(id)))
        .map(|b| {
            let inside = own.iter().filter(|&id| b.strokes.contains(id)).count();
            (b.block_type, inside, b.strokes.len() - inside)
        })
        .collect()
}

/// `draw` makes one block of its own of this type, with every stroke in it.
fn assert_one(what: &str, block_type: BlockType, draw: impl Fn(&mut Pen<'_>)) {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 5);
    draw(&mut pen);
    assert_eq!(
        between_text(&draw),
        [(block_type, pen.strokes.len(), 0)],
        "{what}"
    );
}

/// The writing size is the height of a capital, not a fixed multiple of the small letters.
#[test]
fn the_writing_size_is_that_of_the_capitals() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 5);
    for (k, line) in TEXT.iter().enumerate() {
        write(&mut pen, line, 60.0, 100.0 + 80.0 * k as f64);
    }
    let boxes: Vec<_> = pen
        .strokes
        .iter()
        .map(|s| {
            let mut r = paigares_ink::geom::Rect::EMPTY;
            for &p in &s.pts {
                r.include(p);
            }
            r
        })
        .collect();
    let size = paigares_geom::segment::writing_size(&boxes);
    assert!(
        (size - CAPITAL).abs() <= 0.1 * CAPITAL,
        "{size} for capitals of {CAPITAL}"
    );
}

/// A line drawn quickly: a small hook where the pen comes down, then a sag.
fn quick_line(pen: &mut Pen<'_>, x0: f64, x1: f64, y: f64) {
    let mut pts = vec![[x0 + 3.0, y - 3.5], [x0 + 1.0, y - 2.0], [x0, y]];
    for k in 1..=20 {
        let t = f64::from(k) / 20.0;
        let sag = 2.5 * libm::sin(t * std::f64::consts::PI);
        pts.push([x0 + (x1 - x0) * t, y + sag]);
    }
    pen.add(&pts);
}

/// The bar of a T under a fraction bar is no second underline of what stands over it.
#[test]
fn a_t_below_a_fraction_bar_stays_in_the_fraction() {
    for wide in [54.0, 60.0, 70.0] {
        assert_one("1/T", BlockType::Math, |pen| {
            write(pen, "f =", 100.0, 330.0);
            pen.text("1", 200.0, 300.0, M);
            quick_line(pen, 212.0 - wide / 2.0, 212.0 + wide / 2.0, 344.0);
            pen.text("T", 200.0, 354.0, M);
        });
    }
}

/// A fraction bar not wider than a digit, beside an equals sign.
#[test]
fn a_short_fraction_beside_an_equals_sign_is_one_formula() {
    for wide in [27.0, 30.0, 36.0] {
        assert_one(&format!("2/2 = 1, {wide} wide"), BlockType::Math, |pen| {
            pen.text("2", 100.0, 300.0, M);
            quick_line(pen, 114.0 - wide / 2.0, 114.0 + wide / 2.0, 341.0);
            pen.text("2", 100.0, 348.0, M);
            write(pen, "= 1", 150.0, 324.0);
        });
    }
}

/// A result underlined twice is one formula with its lines, no heading and no fraction.
#[test]
fn a_result_underlined_twice_is_a_formula() {
    for gap in [8.0, 12.0, 16.0] {
        assert_one("y = 3", BlockType::Math, |pen| {
            let end = write(pen, "y = 3", 100.0, 320.0);
            quick_line(pen, 98.0, end, 372.0);
            quick_line(pen, 100.0, end + 4.0, 372.0 + gap);
        });
    }
}

/// A sum sign in two strokes that touch, with its limits, before a fraction.
#[test]
fn a_sum_sign_in_two_strokes_keeps_its_limits() {
    assert_one("sum", BlockType::Math, |pen| {
        pen.add(&[[142.0, 326.0], [104.0, 327.0], [126.0, 352.0]]);
        pen.add(&[[126.5, 353.0], [104.0, 380.0], [144.0, 381.0]]);
        pen.text("n", 116.0, 298.0, LIMIT);
        pen.text("k=1", 104.0, 386.0, LIMIT);
        write(pen, "k =", 170.0, 332.0);
        write(pen, "n", 262.0, 310.0);
        quick_line(pen, 250.0, 300.0, 352.0);
        pen.text("2", 262.0, 358.0, M);
    });
}

/// The top bars of T and F are no lines over writing, in whatever order the strokes come.
#[test]
fn the_top_bar_of_a_letter_is_no_overline() {
    let fonts = Fonts::load();
    for text in ["Tag und Form", "F = T", "Typ Fuge Test"] {
        let mut pen = Pen::new(&fonts, 5);
        for (k, line) in TEXT.iter().enumerate() {
            write(&mut pen, line, 60.0, 100.0 + 80.0 * k as f64);
        }
        write(&mut pen, text, 60.0, 420.0);
        let blocks = cut(&pen.strokes);
        assert!(blocks.iter().all(|b| b.signs.overlines == 0), "{text}");
    }
}

/// The number of a task before a formula, or a letter that is small in this hand, makes no word
/// of it.
#[test]
fn short_formulas_with_a_number_before_them_are_formulas() {
    for text in ["2 f(x) = x - 4x + 3", "8 K = K (1 + i)", "7 y = mx + b"] {
        assert_one(text, BlockType::Math, |pen| {
            write(pen, text, 100.0, 320.0);
        });
    }
}

/// One word of a line underlined: the line stays a line of text and keeps the underline.
#[test]
fn an_underlined_word_makes_no_heading() {
    assert_one("one word", BlockType::Paragraph, |pen| {
        let x = write(pen, "Jeder Baum mit ", 60.0, 320.0);
        let end = write(pen, "zwei", x, 320.0);
        write(pen, " Knoten hat eine Kante", end, 320.0);
        quick_line(pen, x, end, 372.0);
    });
}

/// A denominator written close under its bar does not turn the bar into the top of a T, near or
/// far as the numerator may stand.
#[test]
fn a_denominator_that_touches_its_bar_stays_in_the_fraction() {
    for up in [0.0, 6.0, 12.0] {
        for (over, under) in [("A", "B"), ("n", "k"), ("1", "T")] {
            assert_one(&format!("{over}/{under}, {up}"), BlockType::Math, |pen| {
                write(pen, "f =", 100.0, 330.0);
                write(pen, over, 200.0, 308.0 - up);
                quick_line(pen, 188.0, 240.0, 350.0);
                write(pen, under, 200.0, 353.0);
            });
        }
    }
}

/// The edges of a flat tree are no fraction bars between the letters at their ends.
#[test]
fn a_flat_tree_without_circles_is_a_drawing() {
    for drop in [14.0, 28.0, 40.0] {
        assert_one(&format!("tree, {drop}"), BlockType::Sketch, |pen| {
            let y = 350.0 + drop;
            pen.text("A", 300.0, 308.0, M);
            pen.line(300.0, 350.0, 120.0, y, 0.8);
            pen.line(325.0, 350.0, 505.0, y, 0.8);
            pen.text("B", 100.0, y + 6.0, M);
            pen.text("C", 495.0, y + 6.0, M);
        });
    }
}

/// A line drawn close over letters covers them all; the top bar of a T has one stem under it.
#[test]
fn a_line_close_over_letters_is_an_overline() {
    let fonts = Fonts::load();
    for (letters, gap) in [("AB", 1.0), ("AB", 4.0), ("xy", 2.5)] {
        let mut pen = Pen::new(&fonts, 5);
        for (k, line) in TEXT.iter().enumerate() {
            write(&mut pen, line, 60.0, 100.0 + 80.0 * k as f64);
        }
        let capitals = letters == "AB";
        let top = 420.0 + BASE - if capitals { CAPITAL } else { 0.52 * CAPITAL };
        pen.line(100.0, top - gap, 142.0, top - gap, 0.5);
        let end = write(&mut pen, letters, 100.0, 420.0);
        write(&mut pen, "= C", end + 20.0, 420.0);
        let blocks = cut(&pen.strokes);
        let formula = blocks.last().unwrap();
        assert_eq!(formula.block_type, BlockType::Math, "{letters}, {gap}");
        assert_eq!(formula.signs.overlines, 1, "{letters}, {gap}");
    }
}

/// Large words with tall letters are words, underlined or not.
#[test]
fn a_large_heading_is_no_formula() {
    for text in ["Abbildungen", "Lineare Algebra", "Relationen"] {
        for scale in [1.4, 1.6, 1.8] {
            let large = synth::Style {
                mono: true,
                scale: M.scale * scale,
            };
            let fonts = Fonts::load();
            let mut pen = Pen::new(&fonts, 5);
            let strokes = {
                pen.text(text, 60.0, 320.0, large);
                pen.strokes.len()
            };
            let plain = between_text(|pen| {
                pen.text(text, 60.0, 320.0, large);
            });
            assert!(
                matches!(plain[..], [(BlockType::Heading | BlockType::Paragraph, n, 0)] if n == strokes),
                "{text} {scale}: {plain:?}"
            );
            assert_one(&format!("{text} {scale}"), BlockType::Heading, |pen| {
                let end = pen.text(text, 60.0, 320.0, large);
                let y = 320.0 + 22.0 * large.scale + 12.0;
                quick_line(pen, 60.0, end, y);
            });
        }
    }
}

/// An underlined heading may hold an equation; an equation alone, underlined, is a result.
#[test]
fn an_underlined_heading_with_an_equation_stays_a_heading() {
    for (text, block_type) in [
        ("Fall n = 0", BlockType::Heading),
        ("Basis n = 1", BlockType::Heading),
        ("Ziel: P = NP", BlockType::Heading),
        ("y = 3", BlockType::Math),
    ] {
        assert_one(text, block_type, |pen| {
            let end = write(pen, text, 100.0, 320.0);
            quick_line(pen, 98.0, end, 368.0);
        });
    }
}

/// A small table of three horizontal rules and no vertical ones stays in one piece, with narrow
/// rules or rows far apart too.
#[test]
fn a_small_table_of_three_rules_is_one_block() {
    let fonts = Fonts::load();
    for (width, rows, pitch) in [(150.0, 1, 48.0), (165.0, 1, 48.0), (320.0, 2, 70.0)] {
        let table = |pen: &mut Pen<'_>| {
            let low = 356.0 + pitch * f64::from(rows);
            for y in [300.0, 350.0, low] {
                pen.line(100.0, y, 100.0 + width, y, 0.8);
            }
            write(pen, "n", 105.0, 308.0);
            write(pen, "T", 60.0 + width, 308.0);
            for row in 0..rows {
                let y = 356.0 + pitch * f64::from(row);
                write(pen, "1", 105.0, y);
                write(pen, "4", 60.0 + width, y);
            }
        };
        let mut pen = Pen::new(&fonts, 5);
        table(&mut pen);
        let blocks = between_text(table);
        assert_eq!(blocks.len(), 1, "{width}, {rows} rows: {blocks:?}");
        assert_eq!((blocks[0].1, blocks[0].2), (pen.strokes.len(), 0));
    }
}
