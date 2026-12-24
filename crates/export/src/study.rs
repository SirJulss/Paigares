//! The study PDF (Lern-PDF) as Typst source: the Reinschrift of the chosen pages, unchecked and
//! unread blocks as vector ink, slides as images (plan, "Export"; ADR-0015).
//!
//! Nothing from a note reaches Typst's markup or code: text goes in as string literals
//! (`#"…"`), formulas only through the own converter ([`crate::conv`]), whose output holds no
//! code it did not write, and ink and slides as files the writer made itself. A formula the
//! converter rejects, or Typst after it, turns its block into ink; the source maps every block
//! to its bytes, so the caller can do that for the blocks a failed compile names.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::ops::Range;

use paigares_model::BlockType;
use paigares_model::ast::{Block, Content, Inline};
use paigares_model::ops::PageRect;

use crate::arrange::{Group, Placed, Set, arrange, body, formula, groups, steps};
use crate::assemble::exported;
use crate::bundle::{Bundle, Words};
use paigares_model::CancelToken;

use crate::{PdfOptions, TypesetDoc, TypesetError, Typesetter, conv, ink, picture};

/// Millimetres of one page unit: a page of 1000 units is drawn 160 mm wide, about the text
/// width (0.3 `latex.js`, `CM_PER_UNIT`).
pub const MM_PER_UNIT: f32 = 0.16;

/// The text width of the study PDF in millimetres (A4 with 2 cm margins).
pub const TEXT_WIDTH_MM: f32 = 170.0;

/// The tallest picture on a page of the study PDF in millimetres: the text height (A4 with 2.2 cm
/// margins, 253 mm) with 1 mm to spare.
const PICTURE_HEIGHT_MM: f32 = 252.0;

/// The generated project: the main file, the files it includes, and which bytes of the main
/// file each block wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StudySource {
    /// `main.typ`.
    pub main: String,
    /// Files next to it (`ink/3.svg`, `slides/1.svg` and its picture `slides/1.png` or
    /// `slides/1.jpg`).
    pub files: Vec<(String, Vec<u8>)>,
    /// The bytes of `main` each block wrote, by its index in the document.
    pub blocks: Vec<(Range<usize>, usize)>,
    /// Blocks that would be typeset but went in as ink: their formula does not convert, or the
    /// caller forced them after Typst rejected them.
    pub as_ink: Vec<usize>,
}

/// A Typst string literal: nothing in it is markup or code.
pub fn typst_str(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The text of an inline piece as the person reads it: `\$` is a dollar sign.
pub fn plain(text: &str) -> String {
    text.replace("\\$", "$")
}

/// The words of a theorem-like block: "Definition", "Satz" and so on.
fn env_name(words: Words, t: BlockType) -> Option<&'static str> {
    Some(match (words, t) {
        (Words::De, BlockType::Definition) | (Words::En, BlockType::Definition) => "Definition",
        (Words::De, BlockType::Theorem) => "Satz",
        (Words::En, BlockType::Theorem) => "Theorem",
        (_, BlockType::Lemma) => "Lemma",
        (Words::De, BlockType::Proof) => "Beweis",
        (Words::En, BlockType::Proof) => "Proof",
        (Words::De, BlockType::Example) => "Beispiel",
        (Words::En, BlockType::Example) => "Example",
        (Words::De, BlockType::Remark) => "Bemerkung",
        (Words::En, BlockType::Remark) => "Remark",
        _ => return None,
    })
}

/// Text pieces as markup: strings and inline formulas. `None` when a formula does not convert.
fn inlines(pieces: &[Inline]) -> Option<String> {
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Inline::Text { text } => {
                out.push('#');
                out.push_str(&typst_str(&plain(text)));
            }
            Inline::Math { tex } => {
                let code = conv::convert(tex, false).ok()?;
                let _ = write!(out, "${}$", code.trim());
            }
        }
    }
    Some(out)
}

/// A formula in the running line, in display style.
fn beside(tex: &str) -> Option<String> {
    let code = conv::convert(&format!(r"\displaystyle {tex}"), false).ok()?;
    Some(format!("${}$", code.trim()))
}

/// A group of blocks as one piece of markup (`crate::arrange`), without its number; `None` when a
/// part of it goes in as ink and each block has to be set on its own. One piece per block where
/// the blocks are pieces of a line or a paragraph, else one for all.
fn together(
    blocks: &[Placed],
    group: &Group,
    words: Words,
    counter: &mut u32,
) -> Option<Vec<String>> {
    let members = &blocks[group.members.clone()];
    match &group.set {
        Set::Lines | Set::Row => {
            let in_line = group.label.is_some() || group.set == Set::Row;
            let set = |p: &Placed| match body(p) {
                Content::Math { tex, .. } if in_line => beside(&tex),
                c => typeset(&p.block, &c, words, counter),
            };
            members.iter().map(set).collect()
        }
        Set::Steps => {
            let rows: Option<Vec<String>> = members.iter().map(|p| formula(&body(p))).collect();
            let rows = rows?;
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let code = conv::convert(&steps(&rows)?, true).ok()?;
            Some(vec![format!("$ {code} $")])
        }
        Set::Code(code) => Some(vec![format!(
            "#raw({}, block: {})",
            typst_str(code),
            members.len() > 1
        )]),
    }
}

/// How the markup of a group with a number, or inside an item, begins and ends: the number
/// hangs in the margin of its item, and everything below it starts where its text does.
fn frame(group: &Group) -> (String, &'static str) {
    if let Some(label) = &group.label {
        let running = match &group.set {
            Set::Lines | Set::Row => true,
            Set::Steps => false,
            Set::Code(_) => group.members.len() == 1,
        };
        let name = if running { "pgline" } else { "pgitem" };
        (format!("#{name}({})[", typst_str(label)), "]")
    } else if group.inside {
        ("#pginside[".to_owned(), "]")
    } else {
        (String::new(), "")
    }
}

/// Numbered items for [`frame`].
const ITEMS: &str = "\
#let pgin(body) = { show math.equation.where(block: true): set align(start); body }
#let pgline(n, body) = par(hanging-indent: 2em, [#box(width: 2em, n)#body])
#let pgitem(n, body) = grid(columns: (2em, 1fr), n, pgin(body))
#let pginside(body) = pad(left: 2em, pgin(body))
";

/// The markup of one block, `None` when it must go in as ink instead.
fn typeset(block: &Block, content: &Content, words: Words, counter: &mut u32) -> Option<String> {
    let label = env_name(words, block.block_type);
    let head = |counter: &mut u32| -> String {
        match label {
            Some(name) if block.block_type == BlockType::Proof => {
                format!("#emph[#{}] ", typst_str(&format!("{name}.")))
            }
            Some(name) => {
                *counter += 1;
                format!("#strong[#{}] ", typst_str(&format!("{name} {counter}.")))
            }
            None => String::new(),
        }
    };
    let end = if block.block_type == BlockType::Proof {
        " #h(1fr) ∎"
    } else {
        ""
    };
    match content {
        Content::Math { tex, .. } => {
            let code = conv::convert(tex, true).ok()?;
            let head = head(counter);
            Some(if head.is_empty() {
                format!("$ {code} $")
            } else {
                format!("#block(width: 100%)[{head}\n$ {code} ${end}]")
            })
        }
        Content::Text { inlines: pieces } => {
            if matches!(block.block_type, BlockType::Code | BlockType::Pseudocode) {
                let text: String = pieces
                    .iter()
                    .map(|p| match p {
                        Inline::Text { text } => text.clone(),
                        Inline::Math { tex } => format!("${tex}$"),
                    })
                    .collect();
                return Some(format!("#raw({}, block: true)", typst_str(&text)));
            }
            let body = inlines(pieces)?;
            Some(match block.block_type {
                BlockType::Heading => format!("#heading(level: 2)[{body}]"),
                _ if label.is_some() => {
                    let head = head(counter);
                    format!("#block(width: 100%)[{head}{body}{end}]")
                }
                _ => body,
            })
        }
        Content::Ink | Content::Slide { .. } => None,
    }
}

/// The width in millimetres of a picture of `w` × `h` units: no wider than the text, and narrower
/// when it would be taller than the page, because Typst cuts off what stands out.
fn mm(w: f32, h: f32) -> f32 {
    let width = (w * MM_PER_UNIT).clamp(1.0, TEXT_WIDTH_MM);
    let width = width.min(PICTURE_HEIGHT_MM * w.max(1.0) / h.max(1.0));
    // Rounded down, as it is written with one digit.
    ((width * 10.0).floor() / 10.0).max(0.1)
}

/// The Typst source of the study PDF. `force_ink` names blocks (by index) that go in as ink
/// whatever they show.
pub fn study_source(bundle: &Bundle, force_ink: &BTreeSet<usize>) -> StudySource {
    let mut src = StudySource::default();
    let Some(doc) = &bundle.doc else {
        return src;
    };
    let words = bundle.words;
    let lang = match words {
        Words::De => "de",
        Words::En => "en",
    };
    let title = format!(
        "{}, {} {}",
        doc.course.title,
        words.section(doc.section.kind),
        doc.section.number
    );
    let main = &mut src.main;
    let _ = writeln!(main, "#set document(title: {})", typst_str(&title));
    main.push_str(
        "#set page(paper: \"a4\", margin: (x: 2cm, y: 2.2cm), numbering: \"1\")\n\
         #set text(font: \"Libertinus Serif\", size: 11pt, lang: \"",
    );
    main.push_str(lang);
    main.push_str(
        "\")\n\
         #set par(justify: true)\n\
         #set heading(numbering: none)\n\
         #show math.equation: set text(font: \"New Computer Modern Math\")\n\
         #show raw: set text(font: \"Atkinson Hyperlegible Mono\", size: 9pt)\n\
         #show raw.where(block: true): block.with(fill: luma(246), inset: 0.6em, width: 100%)\n",
    );
    main.push_str(conv::PRELUDE);
    main.push_str(ITEMS);
    main.push('\n');
    let _ = writeln!(
        main,
        "#heading(level: 1)[#{}]\n#text(size: 9pt, fill: luma(90))[#{}]\n",
        typst_str(&title),
        typst_str(&words.date(doc.section.date))
    );
    let mut counter = 0u32;
    let blocks = arrange(&doc.blocks);
    for group in groups(&blocks, |p| force_ink.contains(&p.at)) {
        let (open, close) = frame(&group);
        let members = &blocks[group.members.clone()];
        let before = counter;
        let text = if members.iter().any(|p| force_ink.contains(&p.at)) {
            None
        } else {
            together(&blocks, &group, words, &mut counter)
        };
        src.main.push_str(&open);
        if let Some(pieces) = text {
            for (n, piece) in pieces.iter().enumerate() {
                if n > 0 {
                    // Typst sets one line break as a space: the lines stay one paragraph.
                    let row = group.set == Set::Row;
                    src.main.push_str(if row { " #h(2em) " } else { "\n" });
                }
                let start = src.main.len();
                src.main.push_str(piece);
                let range = start..src.main.len();
                // One piece per block, or one for all of them.
                let of = if pieces.len() == members.len() {
                    &members[n..=n]
                } else {
                    members
                };
                src.blocks.extend(of.iter().map(|p| (range.clone(), p.at)));
            }
        } else {
            counter = before;
            for p in members {
                single(bundle, p, force_ink, &mut counter, &mut src);
            }
        }
        src.main.push_str(close);
        src.main.push_str("\n\n");
    }
    src
}

/// One block on its own: typeset, or as the picture of its slide or its ink.
fn single(
    bundle: &Bundle,
    Placed { at, block, .. }: &Placed,
    force_ink: &BTreeSet<usize>,
    counter: &mut u32,
    src: &mut StudySource,
) {
    let (i, words) = (*at, bundle.words);
    let content = exported(block);
    let typeset_text = if force_ink.contains(&i) {
        None
    } else {
        typeset(block, &content, words, counter)
    };
    let start = src.main.len();
    if typeset_text.is_none() && matches!(content, Content::Math { .. } | Content::Text { .. }) {
        src.as_ink.push(i);
    }
    match (typeset_text, &content) {
        (Some(text), _) => src.main.push_str(&text),
        (None, Content::Slide { background }) => {
            let w = mm(background.rect.w, background.rect.h);
            let h = w * background.rect.h / background.rect.w.max(1.0);
            match bundle.slides.get(&(background.blob, background.page)) {
                Some(bytes) => {
                    let file = format!("slides/{i}.svg");
                    let picture = format!("{i}.{}", picture::extension(bytes));
                    src.files.push((format!("slides/{picture}"), bytes.clone()));
                    src.files.push((
                        file.clone(),
                        slide_svg(&picture, background.rect).into_bytes(),
                    ));
                    let _ = write!(src.main, "#image({}, width: {w:.1}mm)", typst_str(&file));
                }
                None => {
                    let label = format!("{} {}", words.slide(), background.page);
                    let _ = write!(
                        src.main,
                        "#rect(width: {w:.1}mm, height: {h:.1}mm, stroke: 0.5pt + luma(170))[#align(center + horizon)[#text(fill: luma(110))[#{}]]]",
                        typst_str(&label)
                    );
                }
            }
        }
        (None, _) => {
            let lines: Vec<ink::InkLine> = bundle.lines(block).into_iter().cloned().collect();
            if !lines.is_empty() {
                let frame = ink::frame(block.bbox);
                let file = format!("ink/{i}.svg");
                src.files
                    .push((file.clone(), ink::svg(&lines, frame).into_bytes()));
                let _ = write!(
                    src.main,
                    "#image({}, width: {:.1}mm)",
                    typst_str(&file),
                    mm(frame.w, frame.h)
                );
            } else if matches!(content, Content::Math { .. } | Content::Text { .. }) {
                // No ink to show: the source as plain text rather than nothing.
                let _ = write!(
                    src.main,
                    "#raw({}, block: true)",
                    typst_str(&content.source())
                );
            }
        }
    }
    let end = src.main.len();
    src.main.push_str("\n\n");
    src.blocks.push((start..end, i));
}

/// An SVG in the shape of a slide that shows the file `picture` beside it. Typst keeps every raster
/// image it loads decoded until the PDF is written, 12 to 31 MB for an A4 page at 200 dpi, so a
/// lecture of 100 slides took gigabytes. The picture inside an SVG stays the PNG it is until the
/// PDF writer decodes it, one per thread, and keeps only the compressed data; a JPEG goes into
/// the PDF as it is.
fn slide_svg(picture: &str, rect: PageRect) -> String {
    let (w, h) = (rect.w.max(1.0), rect.h.max(1.0));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><image href="{picture}" width="{w}" height="{h}" preserveAspectRatio="none"/></svg>"#
    )
}

/// A study PDF and the blocks that went in as ink though they would be typeset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudyPdf {
    /// The PDF.
    pub pdf: Vec<u8>,
    /// Indexes of the blocks set as ink because a formula did not convert or Typst rejected it.
    pub as_ink: Vec<usize>,
}

/// Most compiles of one study PDF: each failed one sets the blocks its errors name as ink.
const ATTEMPTS: usize = 4;

/// Typesets the study PDF. When the engine rejects the source, the blocks its errors point at
/// go in as ink and it tries again; only an error outside any block, the deadline or a cancel
/// fails the export.
pub fn study_pdf(
    bundle: &Bundle,
    engine: &dyn Typesetter,
    cancel: &CancelToken,
) -> Result<StudyPdf, TypesetError> {
    let mut force: BTreeSet<usize> = BTreeSet::new();
    let mut last = TypesetError::Rejected(String::new(), Vec::new());
    for _ in 0..ATTEMPTS {
        let src = study_source(bundle, &force);
        let doc = TypesetDoc {
            source: src.main,
            files: src.files,
        };
        match engine.render(&doc, &PdfOptions::default(), cancel.clone()) {
            Ok(pdf) => {
                return Ok(StudyPdf {
                    pdf,
                    as_ink: src.as_ink,
                });
            }
            Err(TypesetError::Rejected(message, at)) => {
                let hit: Vec<usize> = src
                    .blocks
                    .iter()
                    .filter(|(range, i)| {
                        !force.contains(i)
                            && at.iter().any(|r| {
                                r.start < range.end && range.start < r.end.max(r.start + 1)
                            })
                    })
                    .map(|(_, i)| *i)
                    .collect();
                if hit.is_empty() {
                    return Err(TypesetError::Rejected(message, at));
                }
                force.extend(hit);
                last = TypesetError::Rejected(message, at);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_hold_no_markup() {
        assert_eq!(typst_str(r#"a"b\c#d"#), r#""a\"b\\c#d""#);
        assert_eq!(typst_str("x\ny\u{7}"), r#""x\ny ""#);
        assert_eq!(plain(r"5 \$ und \(x\)"), r"5 $ und \(x\)");
    }
}
