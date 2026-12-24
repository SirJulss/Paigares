//! Fixtures of the export tests: the formula corpus and a lecture with every kind of block.
#![allow(dead_code)]

use paigares_export::bundle::{Bundle, Words};
use paigares_export::ink::InkLine;
use paigares_ink::{Colour, InkId, Point, Stroke, Tool};
use paigares_model::ast::{
    Block, BlockStatus, Content, Doc, DocCourse, DocSection, Inline, Origin,
};
use paigares_model::ops::{PageBackground, PageRect};
use paigares_model::{BlockType, DocId, Hash, Id, SectionId, SectionKind, StrokeId};
use serde_json::Value;

/// The formulas KaTeX accepts: id, LaTeX, display.
pub fn corpus() -> Vec<(String, String, bool)> {
    let text = include_str!("../corpus/formulas.jsonl");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("a JSON line"))
        .filter(|v| v["katex_ok"] == Value::Bool(true))
        .map(|v| {
            (
                v["id"].as_str().unwrap().to_owned(),
                v["latex"].as_str().unwrap().to_owned(),
                v["display"].as_bool().unwrap_or(false),
            )
        })
        .collect()
}

/// The text of an uncertain reading in the fixture: it must never reach a file.
pub const UNCERTAIN: &str = "Ungesicherte Lesart";

pub const T0: u64 = 1_797_400_000_000;

fn page() -> DocId {
    DocId(Id::from_u128(7))
}

fn sid(n: u64) -> StrokeId {
    StrokeId(Id::v7(T0 + n, [n as u8; 10]))
}

fn rect(y: f32) -> PageRect {
    PageRect {
        x: 80.0,
        y,
        w: 400.0,
        h: 40.0,
    }
}

fn line(n: u64, y: f32) -> InkLine {
    let mut s = Stroke::new(Tool::Ballpoint, Colour::Ink(InkId::Ink), 160);
    // Quanta: 20 per page unit.
    s.points = (0..30)
        .map(|i| Point {
            x: 1600 + i * 200 + (n as i32) * 3,
            y: (y as i32) * 20 + 200 + (i % 4) * 60,
            ..Point::default()
        })
        .collect();
    InkLine {
        stroke: s,
        xf: None,
        colour: Colour::Ink(InkId::Ink),
        width: None,
    }
}

fn block(n: u64, block_type: BlockType, status: BlockStatus, content: Content, y: f32) -> Block {
    Block {
        key: format!("{n}"),
        page: page(),
        page_number: 1,
        block_type,
        bbox: rect(y),
        strokes: vec![sid(n)],
        region: None,
        status,
        content,
        tok_conf: Vec::new(),
        uncertain: Vec::new(),
        alts: Vec::new(),
        origin: Some(Origin {
            model: None,
            at: T0,
            corrected: true,
        }),
        continues: None,
        lead: None,
        code: None,
    }
}

/// Adds a paragraph line at the end; `continues` says that it goes on with the paragraph of
/// the block before it.
pub fn add_line(bundle: &mut Bundle, t: &str, status: BlockStatus, continues: bool) {
    let doc = bundle.doc.as_mut().unwrap();
    let n = doc.blocks.len() as u64 + 100;
    let mut b = block(n, BlockType::Paragraph, status, text(t), 1200.0 + n as f32);
    b.continues = continues.then_some(true);
    doc.blocks.push(b);
}

fn text(t: &str) -> Content {
    Content::Text {
        inlines: vec![Inline::Text { text: t.into() }],
    }
}

/// A lecture: a slide without its image, a heading, a paragraph with a formula, a displayed
/// formula, a theorem, a proof, code, an uncertain reading, an unread block and a stale one.
pub fn bundle() -> Bundle {
    use BlockStatus::*;
    let mut blocks = vec![
        Block {
            strokes: Vec::new(),
            region: None,
            origin: None,
            key: "slide".into(),
            block_type: BlockType::Figure,
            content: Content::Slide {
                background: PageBackground {
                    blob: Hash::of(b"%PDF"),
                    page: 3,
                    rect: PageRect {
                        x: 0.0,
                        y: 0.0,
                        w: 1000.0,
                        h: 562.5,
                    },
                },
            },
            ..block(0, BlockType::Figure, Confirmed, Content::Ink, 0.0)
        },
        block(1, BlockType::Heading, Confirmed, text("Grenzwerte"), 600.0),
        block(
            2,
            BlockType::Paragraph,
            Read,
            Content::Text {
                inlines: vec![
                    Inline::Text {
                        text: "Sei ".into(),
                    },
                    Inline::Math {
                        tex: r"\varepsilon > 0".into(),
                    },
                    Inline::Text {
                        text: r" beliebig, Preis 5 \$ & 50 %.".into(),
                    },
                ],
            },
            660.0,
        ),
        block(
            3,
            BlockType::Math,
            Confirmed,
            Content::Math {
                tex: r"\lim_{n \to \infty} \frac{1}{n} = 0".into(),
                display: true,
            },
            720.0,
        ),
        block(
            4,
            BlockType::Theorem,
            Confirmed,
            text("Jede konvergente Folge ist beschränkt."),
            780.0,
        ),
        block(
            5,
            BlockType::Proof,
            Confirmed,
            Content::Text {
                inlines: vec![
                    Inline::Text {
                        text: "Wähle ".into(),
                    },
                    Inline::Math {
                        tex: r"N \in \mathbb{N}".into(),
                    },
                    Inline::Text { text: ".".into() },
                ],
            },
            840.0,
        ),
        block(
            6,
            BlockType::Code,
            Confirmed,
            text("for (int i = 0; i < n; i++) {\n  sum += a[i]; // \\end{lstlisting}\n}"),
            900.0,
        ),
        block(7, BlockType::Paragraph, Uncertain, text(UNCERTAIN), 960.0),
        block(8, BlockType::Paragraph, Unread, Content::Ink, 1020.0),
        block(9, BlockType::Paragraph, Stale, text(UNCERTAIN), 1080.0),
    ];
    for b in &mut blocks {
        if b.status == Uncertain {
            b.origin = None;
        }
    }
    let ink = blocks
        .iter()
        .flat_map(|b| b.strokes.iter().map(move |s| (b, *s)))
        .enumerate()
        .map(|(n, (b, s))| ((b.page, s), line(n as u64, b.bbox.y)))
        .collect();
    Bundle {
        doc: Some(Doc {
            course: DocCourse {
                id: DocId(Id::from_u128(1)),
                title: "Analysis & Lineare Algebra".into(),
            },
            section: DocSection {
                id: SectionId(Id::from_u128(2)),
                kind: SectionKind::Lecture,
                number: 8,
                date: T0,
            },
            blocks,
        }),
        ink,
        slides: Default::default(),
        words: Words::De,
        ..Bundle::default()
    }
}

/// Adds a confirmed formula block at the end.
pub fn confirm_math(bundle: &mut Bundle, tex: &str) {
    let doc = bundle.doc.as_mut().unwrap();
    let n = doc.blocks.len() as u64 + 100;
    doc.blocks.push(block(
        n,
        BlockType::Math,
        BlockStatus::Confirmed,
        Content::Math {
            tex: tex.into(),
            display: true,
        },
        1200.0,
    ));
    bundle.ink.insert((page(), sid(n)), line(n, 1200.0));
}

/// Adds the lines of a numbered exercise sheet at the end, as the assembly hands them over: a
/// number, `lead` set where one stands apart from its formula, at `x` (page units).
pub fn numbered(bundle: &mut Bundle) {
    let math = |tex: &str| Content::Math {
        tex: tex.into(),
        display: true,
    };
    let lines = [
        (80.0, text("1 Ein Baum hat eine Wurzel."), None),
        (80.0, math("2 f(x) = x^2"), Some(1)),
        (80.0, text("3 for (int i = 0; i < 3; i++) {"), None),
        (160.0, text("print(i);"), None),
        (120.0, text("}"), None),
        (80.0, math(r"4 \quad 5y - 4 = 21"), Some(1)),
        (120.0, math("5y = 25"), None),
        (80.0, text("5 return a;"), None),
        (80.0, text("Danach geht es ohne Nummer weiter."), None),
    ];
    let doc = bundle.doc.as_mut().unwrap();
    for (i, (x, content, lead)) in lines.into_iter().enumerate() {
        let kind = match content {
            Content::Math { .. } => BlockType::Math,
            _ => BlockType::Paragraph,
        };
        let y = 1300.0 + 50.0 * i as f32;
        let mut b = block(i as u64 + 220, kind, BlockStatus::Read, content, y);
        b.bbox.x = x;
        b.lead = lead;
        doc.blocks.push(b);
    }
}

/// Adds a confirmed text block at the end.
pub fn confirm_text(bundle: &mut Bundle, t: &str) {
    let doc = bundle.doc.as_mut().unwrap();
    let n = doc.blocks.len() as u64 + 200;
    doc.blocks.push(block(
        n,
        BlockType::Paragraph,
        BlockStatus::Confirmed,
        text(t),
        1260.0,
    ));
}

/// Adds a confirmed paragraph with an inline formula, and no ink, at the end.
pub fn confirm_inline_math(bundle: &mut Bundle, before: &str, tex: &str, after: &str) {
    let doc = bundle.doc.as_mut().unwrap();
    let n = doc.blocks.len() as u64 + 300;
    doc.blocks.push(block(
        n,
        BlockType::Paragraph,
        BlockStatus::Confirmed,
        Content::Text {
            inlines: vec![
                Inline::Text {
                    text: before.into(),
                },
                Inline::Math { tex: tex.into() },
                Inline::Text { text: after.into() },
            ],
        },
        1320.0,
    ));
}
