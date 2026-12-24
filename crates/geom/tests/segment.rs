//! The segmentation on the sample pages of 0.3 (a port of `tests/analysis.test.mjs` on the
//! Hershey fixtures), its determinism and its speed.

mod synth;

use std::collections::BTreeSet;
use std::time::Instant;

use paigares_geom::KERNEL;
use paigares_geom::segment::{Block, Grid, StrokeView, segment};
use paigares_ink::Tool;
use paigares_ink::geom::P2;
use paigares_model::{BlockType, StrokeId};
use proptest::prelude::*;
use synth::{Fonts, M, Pen, Stroke, views};

fn cut(strokes: &[Stroke]) -> Vec<Block> {
    segment(&views(strokes), KERNEL)
}

fn ids(strokes: &[Stroke], range: impl IntoIterator<Item = usize>) -> BTreeSet<StrokeId> {
    range.into_iter().map(|i| strokes[i].id()).collect()
}

/// The block holding a stroke.
fn block_of(blocks: &[Block], id: StrokeId) -> &Block {
    blocks
        .iter()
        .find(|b| b.strokes.contains(&id))
        .unwrap_or_else(|| panic!("{id:?} is in no block"))
}

fn assert_partition(strokes: &[Stroke], blocks: &[Block]) {
    let mut seen = BTreeSet::new();
    for b in blocks {
        assert!(!b.strokes.is_empty());
        assert!(b.strokes.is_sorted(), "members sorted");
        for s in &b.strokes {
            assert!(seen.insert(*s), "{s:?} is in two blocks");
        }
    }
    let all: BTreeSet<StrokeId> = strokes.iter().map(Stroke::id).collect();
    assert_eq!(seen, all, "every stroke is in exactly one block");
}

#[test]
fn text_heading_paragraph_bullets_formula_fraction() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 1);
    let page = synth::text_page(&mut pen, 40.0);
    let s = &pen.strokes;
    let blocks = cut(s);
    assert_partition(s, &blocks);
    assert!(
        blocks.iter().all(|b| b.block_type != BlockType::Sketch),
        "everything on this page is text: {:?}",
        blocks.iter().map(|b| b.block_type).collect::<Vec<_>>()
    );

    // The first line is an underlined heading; the underline belongs to it.
    let heading = block_of(&blocks, s[page.heading.start].id());
    assert_eq!(heading.block_type, BlockType::Heading);
    let mut want = ids(s, page.heading.clone());
    want.insert(s[page.underline].id());
    assert_eq!(
        heading.strokes.iter().copied().collect::<BTreeSet<_>>(),
        want
    );
    assert_eq!(blocks[0], *heading, "the heading comes first");

    // Two lines of running text, each its own block; the first starts a paragraph.
    for (i, line) in page.lines.iter().enumerate() {
        let b = block_of(&blocks, s[line.start].id());
        assert_eq!(b.block_type, BlockType::Paragraph, "line {i}");
        assert_eq!(
            b.strokes.iter().copied().collect::<BTreeSet<_>>(),
            ids(s, line.clone())
        );
        assert_eq!(b.starts_paragraph, i == 0, "line {i}");
    }

    // Three bullet points, with their bullets.
    for (bullet, item) in page.bullets.iter().zip(&page.items) {
        let b = block_of(&blocks, s[item.start].id());
        assert_eq!(b.block_type, BlockType::List);
        let mut want = ids(s, item.clone());
        want.insert(s[*bullet].id());
        assert_eq!(b.strokes.iter().copied().collect::<BTreeSet<_>>(), want);
    }
    assert_eq!(
        blocks
            .iter()
            .filter(|b| b.block_type == BlockType::List)
            .count(),
        3
    );

    // A formula on its own line and a fraction: numerator, bar and denominator stay one block.
    let f = block_of(&blocks, s[page.formula.start].id());
    assert_eq!(f.block_type, BlockType::Math, "d(q,a) = p");
    assert_eq!(
        f.strokes.iter().copied().collect::<BTreeSet<_>>(),
        ids(s, page.formula.clone())
    );
    let frac = block_of(&blocks, s[page.fraction.start].id());
    assert_eq!(frac.block_type, BlockType::Math);
    assert_eq!(
        frac.strokes.iter().copied().collect::<BTreeSet<_>>(),
        ids(s, page.fraction.clone())
    );
    assert!(frac.strokes.len() >= 6);
    assert_eq!(blocks.len(), 1 + 2 + 3 + 2, "one block per line");
}

#[test]
fn table_full_grid_is_one_drawing() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 2);
    synth::table_page(&mut pen, 40.0);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(
        blocks[0].block_type,
        BlockType::Sketch,
        "tables export as ink until v0.7"
    );
}

#[test]
fn table_plus_style_without_border_is_one_drawing() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 3);
    synth::cross_table_page(&mut pen, 40.0);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].block_type, BlockType::Sketch);
}

#[test]
fn graph_labels_belong_to_the_graph_not_to_the_text() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 4);
    synth::automaton_page(&mut pen, 40.0);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].block_type, BlockType::Sketch);
}

#[test]
fn sketch_axes_curve_and_labels_are_one_drawing() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 5);
    synth::sketch_page(&mut pen, 40.0);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    assert_eq!(blocks.len(), 1, "{blocks:?}");
    assert_eq!(blocks[0].block_type, BlockType::Sketch);
}

#[test]
fn nothing_is_lost_on_full_pages() {
    let fonts = Fonts::load();
    for seed in 1..=5 {
        let strokes = synth::full_page(&fonts, seed);
        let blocks = cut(&strokes);
        assert_partition(&strokes, &blocks);
        // Top to bottom.
        assert!(
            blocks.windows(2).all(|w| w[0].bbox.y0 <= w[1].bbox.y0),
            "seed {seed}"
        );
        let kinds: Vec<BlockType> = blocks.iter().map(|b| b.block_type).collect();
        assert_eq!(
            kinds.iter().filter(|k| **k == BlockType::Math).count(),
            2,
            "seed {seed}"
        );
        assert_eq!(
            kinds.iter().filter(|k| **k == BlockType::Heading).count(),
            1,
            "seed {seed}"
        );
        assert_eq!(
            kinds.iter().filter(|k| **k == BlockType::Sketch).count(),
            4,
            "seed {seed}"
        );
    }
}

#[test]
fn a_moved_table_keeps_its_members_and_its_box_follows() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 2);
    synth::table_page(&mut pen, 40.0);
    let before = cut(&pen.strokes);
    let moved: Vec<Stroke> = pen
        .strokes
        .iter()
        .map(|s| Stroke {
            n: s.n,
            pts: s.pts.iter().map(|p| P2::new(p.x + 200.0, p.y)).collect(),
        })
        .collect();
    let after = cut(&moved);
    assert_eq!(after.len(), before.len());
    assert_eq!(
        after[0].strokes, before[0].strokes,
        "readings stay attached"
    );
    assert!((after[0].bbox.x0 - before[0].bbox.x0 - 200.0).abs() < 1e-9);
}

#[test]
fn formulas_with_scripts_and_equals_signs_text_with_neither() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 11);
    // x2 + y2 = z2 with raised twos, written in the sans font.
    let start = pen.strokes.len();
    let mut x = 100.0;
    let small = synth::Style {
        mono: true,
        scale: 0.9,
    };
    for (base, sup, op) in [("x", "2", " + "), ("y", "2", " = "), ("z", "2", "")] {
        x = pen.text(base, x, 100.0, synth::M);
        x = pen.text(sup, x + 1.0, 86.0, small);
        x = pen.text(op, x, 100.0, synth::M);
    }
    let formula = start..pen.strokes.len();
    // Two lines of plain text further down.
    let a = pen.strokes.len();
    pen.text("Die Laufzeit ist quadratisch", 100.0, 260.0, synth::T);
    let text = a..pen.strokes.len();
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    let f = block_of(&blocks, pen.strokes[formula.start].id());
    assert_eq!(f.block_type, BlockType::Math);
    assert_eq!(f.strokes.len(), formula.len(), "{blocks:?}");
    let t = block_of(&blocks, pen.strokes[text.start].id());
    assert_eq!(t.block_type, BlockType::Paragraph);
}

#[test]
fn pencil_and_highlighter_strokes_are_in_no_block() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 1);
    synth::text_page(&mut pen, 40.0);
    let mut v = views(&pen.strokes);
    let pencil = v[0].id;
    let marker = v[1].id;
    v[0].tool = Tool::Pencil;
    v[1].tool = Tool::Highlighter;
    let blocks = segment(&v, KERNEL);
    assert!(
        blocks
            .iter()
            .all(|b| !b.strokes.contains(&pencil) && !b.strokes.contains(&marker))
    );
    assert_eq!(
        blocks.iter().map(|b| b.strokes.len()).sum::<usize>(),
        pen.strokes.len() - 2
    );
}

#[test]
fn edge_cases_cut_nothing_or_one_block() {
    assert!(segment(&[], KERNEL).is_empty());
    let one = [P2::new(10.0, 10.0)];
    let v = [StrokeView {
        id: synth::stroke_id(1),
        tool: Tool::Ballpoint,
        points: &one,
    }];
    let blocks = segment(&v, KERNEL);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].strokes, vec![synth::stroke_id(1)]);
    // A kernel this build does not know cuts nothing.
    assert!(segment(&v, KERNEL + 1).is_empty());
    // Points that are not finite are skipped with their stroke.
    let bad = [P2::new(f64::NAN, 1.0)];
    let v = [StrokeView {
        id: synth::stroke_id(2),
        tool: Tool::Ballpoint,
        points: &bad,
    }];
    assert!(segment(&v, KERNEL).is_empty());
}

/// A digest of the blocks: types, members and the exact bits of every box.
fn digest(blocks: &[Block]) -> String {
    let mut h = blake3::Hasher::new();
    for b in blocks {
        h.update(&[b.block_type as u8, u8::from(b.starts_paragraph)]);
        for s in &b.strokes {
            h.update(s.0.as_bytes());
        }
        for v in [b.bbox.x0, b.bbox.y0, b.bbox.x1, b.bbox.y1] {
            h.update(&v.to_bits().to_le_bytes());
        }
    }
    h.finalize().to_hex()[..16].to_owned()
}

/// The wasm32 golden (`crates/geom/golden`) computes the same digests in WebAssembly; both
/// compare against this file.
#[test]
fn golden_digests_of_the_full_pages() {
    let fonts = Fonts::load();
    let want = include_str!("golden/segment-digests.txt");
    let mut got = String::new();
    for seed in 1..=5 {
        let strokes = synth::full_page(&fonts, seed);
        got.push_str(&format!("{seed} {}\n", digest(&cut(&strokes))));
    }
    assert_eq!(
        got, want,
        "update tests/golden/segment-digests.txt only with a new KERNEL"
    );
}

proptest! {
    /// The blocks depend only on the strokes, not on the order they are given in.
    #[test]
    fn the_order_of_the_input_does_not_matter(seed in 1u32..1000, shuffle in any::<u64>()) {
        let fonts = Fonts::load();
        let strokes = synth::full_page(&fonts, seed);
        let mut v = views(&strokes);
        let a = segment(&v, KERNEL);
        // Fisher-Yates with a fixed LCG.
        let mut r = shuffle | 1;
        for i in (1..v.len()).rev() {
            r = r.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let j = (r >> 33) as usize % (i + 1);
            v.swap(i, j);
        }
        let b = segment(&v, KERNEL);
        prop_assert_eq!(&a, &b);
        prop_assert_eq!(digest(&a), digest(&segment(&views(&strokes), KERNEL)));
    }
}

#[test]
fn a_full_page_is_cut_quickly() {
    let fonts = Fonts::load();
    let strokes = synth::full_page(&fonts, 7);
    let v = views(&strokes);
    let runs = 20;
    let start = Instant::now();
    for _ in 0..runs {
        std::hint::black_box(segment(&v, KERNEL));
    }
    let per = start.elapsed() / runs;
    // Noted, not gated: the 30 ms of ADR-0014 hold on release builds of R1.
    println!(
        "segmentation of a full page ({} strokes): {per:?}",
        strokes.len()
    );
}

/// Regression (review of the kernel): a line of fewer than three glyphs took the fixed size 30
/// instead of the page's, so in small writing a short line came out as a heading.
#[test]
fn a_short_line_in_small_writing_is_no_heading() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 21);
    let small = synth::Style {
        mono: false,
        scale: 0.9,
    };
    pen.text("Die Laufzeit ist quadratisch", 60.0, 100.0, small);
    let a = pen.strokes.len();
    pen.text("so", 60.0, 125.0, small);
    let short = a;
    let c = pen.strokes.len();
    pen.text("Die Laufzeit ist linear", 60.0, 150.0, small);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    let b = block_of(&blocks, pen.strokes[short].id());
    assert_eq!(b.block_type, BlockType::Paragraph, "{blocks:?}");
    assert_eq!(
        b.strokes.len(),
        pen.strokes.len() - short - (pen.strokes.len() - c),
        "{blocks:?}"
    );
    assert!(blocks.iter().all(|b| b.block_type != BlockType::Heading));
}

/// Regression (review of the kernel): a heading written larger with blank space under it is alone
/// in its band and was never "big".
#[test]
fn a_large_heading_alone_in_its_band_is_a_heading() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 22);
    pen.text(
        "Kapitel drei",
        60.0,
        40.0,
        synth::Style {
            mono: false,
            scale: 4.0,
        },
    );
    let a = pen.strokes.len();
    pen.text("Ein DFA ist ein 5-Tupel aus", 60.0, 300.0, synth::T);
    pen.text("Zustaenden und Uebergaengen.", 60.0, 358.0, synth::T);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    assert_eq!(
        block_of(&blocks, pen.strokes[0].id()).block_type,
        BlockType::Heading
    );
    assert_eq!(
        block_of(&blocks, pen.strokes[a].id()).block_type,
        BlockType::Paragraph
    );
}

/// Regression (review of the kernel): writing circled with an ellipse became part of a sketch and
/// was never read. The outline is a sketch of its own; the writing stays a line.
#[test]
fn circled_writing_stays_writing() {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 23);
    let a = pen.strokes.len();
    pen.text("x = 3", 200.0, 100.0, synth::M);
    let text = a..pen.strokes.len();
    let ring: Vec<[f64; 2]> = (0..=80)
        .map(|k| {
            let t = -2.2 + 2.0 * std::f64::consts::PI * f64::from(k) / 74.0;
            [240.0 + 75.0 * libm::cos(t), 116.0 + 35.0 * libm::sin(t)]
        })
        .collect();
    let ring = pen.add(&ring);
    let blocks = cut(&pen.strokes);
    assert_partition(&pen.strokes, &blocks);
    let line = block_of(&blocks, pen.strokes[text.start].id());
    assert_ne!(line.block_type, BlockType::Sketch, "{blocks:?}");
    assert_eq!(
        line.strokes.iter().copied().collect::<BTreeSet<_>>(),
        ids(&pen.strokes, text)
    );
    assert_eq!(
        block_of(&blocks, pen.strokes[ring].id()).block_type,
        BlockType::Sketch
    );
}

/// Regression (review of the kernel): the separate crossbar of a printed t sat at x-height after
/// a glyph on the baseline and counted as an exponent, so short printed words became formulas.
#[test]
fn printed_words_with_a_t_are_text() {
    let fonts = Fonts::load();
    for word in ["Test", "Satz", "Ast"] {
        let mut pen = Pen::new(&fonts, 24);
        pen.text(
            word,
            100.0,
            100.0,
            synth::Style {
                mono: true,
                scale: 2.2,
            },
        );
        let blocks = cut(&pen.strokes);
        assert_eq!(blocks.len(), 1, "{word}: {blocks:?}");
        assert_eq!(blocks[0].block_type, BlockType::Paragraph, "{word}");
    }
}

/// Regression (issue 127): the grouping started afresh after every merge, so its time grew with
/// the cube of the number of small strokes: 2000 single dots (a dotted shading) beside a few
/// lines of writing took 2.2 s in a release build and far longer in a test build; now 20 ms and
/// well under a second. The limit is loose on purpose, a loaded machine must not trip it.
#[test]
fn a_page_of_single_dots_is_cut_in_time() {
    let mut strokes: Vec<Stroke> = Vec::new();
    let mut add = |pts: Vec<P2>| {
        let n = strokes.len() as u64 + 1;
        strokes.push(Stroke { n, pts });
    };
    // Lines of letters, so that the writing size is that of writing.
    for line in 0..12 {
        for col in 0..30 {
            let (x, y) = (60.0 + f64::from(col) * 22.0, 40.0 + f64::from(line) * 40.0);
            add(vec![
                P2 { x, y: y + 12.0 },
                P2 { x: x + 6.0, y },
                P2 {
                    x: x + 12.0,
                    y: y + 12.0,
                },
            ]);
        }
    }
    for i in 0..2000u32 {
        let x = 40.0 + f64::from(i % 30) * 30.0 + f64::from(i * 7919 % 13) / 13.0 * 9.0;
        let y = 560.0 + f64::from(i / 30) * 30.0 + f64::from(i * 104_729 % 17) / 17.0 * 9.0;
        add(vec![
            P2 { x, y },
            P2 {
                x: x + 1.5,
                y: y + 1.5,
            },
        ]);
    }
    let v = views(&strokes);
    let start = Instant::now();
    let blocks = segment(&v, KERNEL);
    let took = start.elapsed();
    assert_partition(&strokes, &blocks);
    assert!(took.as_secs() < 5, "2000 dots took {took:?}");
    // A row of dots is one drawing: as lines of text each dot would go to the reader.
    let dotted: Vec<&Block> = blocks.iter().filter(|b| b.bbox.y0 >= 540.0).collect();
    assert_eq!(blocks.len() - dotted.len(), 12, "the lines of letters");
    let drawn = |b: &&Block| b.block_type == BlockType::Sketch;
    assert!(dotted.iter().all(drawn), "every dot is drawn, none is read");
    assert!(dotted.len() <= 67, "{} drawings of dots", dotted.len());
}

/// An ellipsis on a line of its own is writing: too few dots for a shading.
#[test]
fn three_dots_stay_a_line() {
    let mut strokes: Vec<Stroke> = Vec::new();
    let mut add = |pts: Vec<P2>| {
        let n = strokes.len() as u64 + 1;
        strokes.push(Stroke { n, pts });
    };
    for col in 0..30 {
        let x = 60.0 + f64::from(col) * 22.0;
        let foot = P2 {
            x: x + 12.0,
            y: 52.0,
        };
        add(vec![
            P2 { x, y: 52.0 },
            P2 {
                x: x + 6.0,
                y: 40.0,
            },
            foot,
        ]);
    }
    for i in 0..3 {
        let x = 60.0 + f64::from(i) * 9.0;
        add(vec![
            P2 { x, y: 110.0 },
            P2 {
                x: x + 1.5,
                y: 111.5,
            },
        ]);
    }
    let blocks = segment(&views(&strokes), KERNEL);
    assert_partition(&strokes, &blocks);
    let last = blocks.last().unwrap();
    assert_eq!(last.strokes.len(), 3);
    assert_ne!(last.block_type, BlockType::Sketch, "the reader is asked");
}

// ---------------------------------------------------------------------------------------------
// Matrices: what the strokes say about them, and what is none
// ---------------------------------------------------------------------------------------------

/// The matrices the segmentation sees below two lines of text; a digit is about 32 units high.
fn grids(draw: impl Fn(&mut Pen<'_>)) -> Vec<Grid> {
    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 7);
    pen.text("Wir betrachten dazu", 60.0, 40.0, M);
    pen.text("das folgende Beispiel", 60.0, 110.0, M);
    draw(&mut pen);
    let mut out = Vec::new();
    for block in cut(&pen.strokes) {
        out.extend(&block.signs.grids[..usize::from(block.signs.matrices)]);
    }
    out
}

/// A tall bracket from `y0` to `y1`, its ends `bend` right of its middle (negative: left).
fn bracket(pen: &mut Pen<'_>, x: f64, y0: f64, y1: f64, bend: f64) {
    let pts: Vec<[f64; 2]> = (0..=30)
        .map(|k| {
            let t = f64::from(k) / 15.0 - 1.0;
            [x + bend * t * t, y0 + (y1 - y0) * f64::from(k) / 30.0]
        })
        .collect();
    pen.add(&pts);
}

/// Entries in rows `high` apart and columns `wide` apart.
fn entries(pen: &mut Pen<'_>, x: f64, y: f64, wide: f64, high: f64, rows: &[&[&str]]) {
    for (r, row) in rows.iter().enumerate() {
        for (c, entry) in row.iter().enumerate() {
            pen.text(entry, x + wide * c as f64, y + high * r as f64, M);
        }
    }
}

const BARS: Grid = Grid {
    rows: 3,
    bars: true,
    brackets: false,
    ruled: false,
};
const THREE: &[&[&str]] = &[&["1", "0", "2"], &["0", "1", "0"], &["3", "0", "1"]];

/// Two long lines with something in three rows between them are a determinant where it has three
/// columns too and nothing else is drawn there. Pictures and lists are none.
#[test]
fn two_long_lines_around_rows_are_rarely_a_determinant() {
    let lines = |pen: &mut Pen<'_>, x0: f64, x1: f64| {
        pen.line(x0, 214.0, x0, 400.0, 0.6);
        pen.line(x1, 214.0, x1, 400.0, 0.6);
    };
    assert_eq!(
        grids(|pen| {
            lines(pen, 180.0, 380.0);
            entries(pen, 200.0, 222.0, 60.0, 62.0, THREE);
        }),
        [BARS]
    );
    let abc: &[&[&str]] = &[&["A"], &["B"], &["Z"]];
    for wide in [50.0, 70.0, 100.0] {
        // A stack, open or with a floor or with a line between its cells.
        for floors in [0..0, 3..4, 1..4] {
            let seen = grids(|pen| {
                lines(pen, 200.0, 200.0 + wide);
                entries(pen, 190.0 + wide / 2.0, 222.0, 1.0, 62.0, abc);
                for k in floors.clone() {
                    let y = 214.0 + 62.0 * f64::from(k);
                    pen.line(200.0, y, 200.0 + wide, y, 0.6);
                }
            });
            assert_eq!(seen, [], "a stack {wide} wide with {floors:?}");
        }
    }
    // The lifelines of two parties with three messages between them.
    for (wide, head) in [(130.0, "hook"), (200.0, "hook"), (240.0, "separate")] {
        let seen = grids(|pen| {
            pen.text("A", 190.0, 170.0, M);
            pen.text("B", 190.0 + wide, 170.0, M);
            lines(pen, 200.0, 200.0 + wide);
            for (k, name) in ["SYN", "ACK", "FIN"].iter().enumerate() {
                let y = 258.0 + 58.0 * k as f64;
                pen.text(name, 170.0 + wide / 2.0, y - 38.0, M);
                let (from, to) = (204.0, 196.0 + wide);
                let (from, to) = if k == 1 { (to, from) } else { (from, to) };
                pen.arrow(from, y, to, y + 3.0, 0.0, head);
            }
        });
        assert_eq!(seen, [], "a sequence diagram {wide} wide");
    }
    // A list in three columns, and three short equations between two lines.
    let list: &[&[&str]] = &[&["1", "A", "x"], &["2", "B", "y"], &["3", "Z", "z"]];
    let seen = grids(|pen| {
        lines(pen, 220.0, 360.0);
        entries(pen, 100.0, 222.0, 170.0, 62.0, list);
    });
    assert_eq!(seen, [], "a list");
    let equations: &[&[&str]] = &[&["x = 1"], &["y = 2"], &["z = 3"]];
    let seen = grids(|pen| {
        lines(pen, 180.0, 340.0);
        entries(pen, 200.0, 222.0, 1.0, 62.0, equations);
    });
    assert_eq!(seen, [], "equations");
    // A table with every line down and none across.
    let seen = grids(|pen| {
        for x in [180.0, 240.0, 300.0, 360.0] {
            pen.line(x, 214.0, x, 400.0, 0.6);
        }
        entries(pen, 198.0, 222.0, 60.0, 62.0, THREE);
    });
    assert_eq!(seen, [], "a table");
}

/// A step of an elimination: the line in each of two augmented matrices belongs to its own
/// brackets, and what stands between them is no determinant.
#[test]
fn an_elimination_step_has_two_augmented_matrices() {
    for (arrow, rows) in [(true, 2_u8), (false, 2), (true, 3)] {
        let bottom = 210.0 + 56.0 * f64::from(rows);
        let seen = grids(|pen| {
            for (x, first) in [(120.0, "1"), (420.0, "2")] {
                bracket(pen, x, 206.0, bottom, 14.0);
                let row: &[&str] = &[first, "3", "5"];
                entries(pen, x + 24.0, 214.0, 52.0, 56.0, &vec![row; rows.into()]);
                pen.line(x + 118.0, 210.0, x + 118.0, bottom - 4.0, 0.5);
                bracket(pen, x + 176.0, 206.0, bottom, -14.0);
            }
            if arrow {
                pen.arrow(320.0, 260.0, 392.0, 261.0, 0.0, "hook");
            }
        });
        let one = Grid {
            rows,
            bars: false,
            brackets: true,
            ruled: true,
        };
        assert_eq!(seen, [one, one], "{rows} rows, arrow {arrow}");
    }
}

/// What the strokes do not say clearly is left open instead of being held against the reading.
#[test]
fn unclear_strokes_of_a_matrix_say_so() {
    let two: &[&[&str]] = &[&["a", "b"], &["c", "d"]];
    let round = |pen: &mut Pen<'_>, x1: f64, bottom: f64| {
        bracket(pen, 170.0, 210.0, bottom, 14.0);
        bracket(pen, x1, 210.0, bottom, -14.0);
    };
    // The general matrix: dots between its rows stand for more of them.
    let seen = grids(|pen| {
        round(pen, 330.0, 370.0);
        entries(pen, 190.0, 216.0, 90.0, 110.0, two);
        for x in [202.0, 292.0] {
            for y in [276.0, 288.0, 300.0] {
                pen.dot(x, y);
            }
        }
    });
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].rows, seen[0].brackets), (0, true), "dots");
    // Without them the same matrix has two.
    let seen = grids(|pen| {
        round(pen, 330.0, 370.0);
        entries(pen, 190.0, 216.0, 90.0, 110.0, two);
    });
    assert_eq!((seen.len(), seen[0].rows), (1, 2));
    // Rows of long fractions.
    let seen = grids(|pen| {
        round(pen, 320.0, 372.0);
        for y in [204.0, 288.0] {
            pen.text("a+c", 208.0, y, M);
            pen.line(200.0, y + 40.0, 290.0, y + 41.0, 0.4);
            pen.text("x", 232.0, y + 36.0, M);
        }
    });
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].rows, 0, "fractions");
    // Bars a little bent are neither clearly bars nor clearly brackets.
    let seen = grids(|pen| {
        bracket(pen, 180.0, 210.0, 312.0, 4.0);
        bracket(pen, 320.0, 210.0, 312.0, -4.0);
        entries(pen, 200.0, 216.0, 60.0, 52.0, two);
    });
    assert_eq!(seen.len(), 1);
    assert!(!seen[0].bars && !seen[0].brackets, "bent bars");
}

/// The top of a 7 or a 5 below another digit is no fraction bar: the column keeps its rows.
#[test]
fn a_column_of_digits_keeps_its_rows() {
    for column in [&["5", "6", "7"][..], &["6", "7"], &["3", "5"]] {
        let bottom = 208.0 + 52.0 * column.len() as f64;
        let seen = grids(|pen| {
            bracket(pen, 180.0, 208.0, bottom, 14.0);
            bracket(pen, 250.0, 208.0, bottom, -14.0);
            for (k, digit) in column.iter().enumerate() {
                pen.text(digit, 200.0, 216.0 + 52.0 * k as f64, M);
            }
        });
        let rows = u8::try_from(column.len()).unwrap();
        assert_eq!((seen.len(), seen[0].rows), (1, rows), "{column:?}");
    }
}

/// A single fraction in brackets has writing above and below its bar, but no rows.
#[test]
fn a_fraction_in_brackets_is_no_matrix() {
    for (long, straight) in [(true, false), (false, false), (true, true)] {
        let seen = grids(|pen| {
            let (x0, x1) = if long { (200.0, 290.0) } else { (222.0, 262.0) };
            let bend = if straight { 0.0 } else { 14.0 };
            bracket(pen, x0 - 26.0, 206.0, 308.0, bend);
            bracket(pen, x1 + 26.0, 206.0, 308.0, -bend);
            if long {
                pen.text("a+1", 208.0, 212.0, M);
            } else {
                pen.text("1", 230.0, 212.0, M);
            }
            pen.line(x0, 256.0, x1, 257.0, 0.4);
            pen.text("2", 230.0, 264.0, M);
        });
        assert_eq!(seen, [], "long bar {long}, straight {straight}");
    }
}
