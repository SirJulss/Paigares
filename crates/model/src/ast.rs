//! The one structure behind the Reinschrift panel and every export (plan: "Ein AST speist die
//! Vorschau und alle Writer"; architecture §9; ADR-0016).
//!
//! `export::assemble(blocks, readings, corrections, items)` builds a [`Doc`] for one section;
//! `typeset.get` answers it. The preview renders it with KaTeX, the writers (Typst, LaTeX, the
//! handwriting fallbacks) walk the same blocks, so the preview always equals the export.
//!
//! A [`Block`] is derived, never stored: the segmentation kernel cuts the ink of a page into
//! blocks, and the readings and corrections of the page decide what each one shows. Every block
//! keeps its member strokes, so the UI can highlight the handwriting behind a block, draw its
//! ink crop, and name it in a `reading.*` command.

use serde::{Deserialize, Serialize};

use crate::enums::{BlockType, SectionKind};
use crate::id::{DocId, SectionId, StrokeId};
use crate::ops::{PageBackground, PageRect};
use crate::reading::{Alt, RegionHash};

/// Reads the typeset document of one section (a lecture): the content of the Reinschrift panel.
///
/// Errors: `not_found` `error.course_not_found` or `error.section_not_found`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TypesetGet {
    /// The course.
    pub course: DocId,
    /// The section.
    pub section: SectionId,
}

/// The course a [`Doc`] belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DocCourse {
    /// The course.
    pub id: DocId,
    /// Its name: the first heading of the document.
    pub title: String,
}

/// The section a [`Doc`] shows: "Vorlesung 8" with its date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DocSection {
    /// The section.
    pub id: SectionId,
    /// Its kind.
    pub kind: SectionKind,
    /// Its number within the course and kind, from 1.
    pub number: u16,
    /// Its date, in ms since the Unix epoch (when it was created).
    pub date: u64,
}

/// The typeset document of one section: its heading and its blocks in page order, top to
/// bottom on each page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Doc {
    /// The course.
    pub course: DocCourse,
    /// The section.
    pub section: DocSection,
    /// The blocks. Empty for a section without ink, slides or images ("Noch nichts zu
    /// lesen.").
    pub blocks: Vec<Block>,
}

impl Doc {
    /// Blocks the person should check: [`BlockStatus::needs_check`]. The count row of the
    /// panel ("7 Lesarten prüfen") and the note of the export surface show it.
    pub fn to_check(&self) -> u32 {
        let n = self
            .blocks
            .iter()
            .filter(|b| b.status.needs_check())
            .count();
        u32::try_from(n).unwrap_or(u32::MAX)
    }
}

/// Where a block stands between ink and typeset text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum BlockStatus {
    /// No reading yet and no job running: the block waits for a reader. Shown as its ink.
    Unread,
    /// A job reads it right now. Shown as its ink with a quiet dot ("wird gelesen").
    Reading,
    /// Read by a model with every token above the threshold, not looked at by the person.
    /// Shown and exported as typeset text.
    Read,
    /// Read, but a token is below the threshold: dotted underline; exports as ink until the
    /// person confirms it.
    Uncertain,
    /// The person confirmed or corrected it, or it needs no reading (a slide, a block marked
    /// ink only). Shown and exported as its content.
    Confirmed,
    /// The person corrected it, and the handwriting changed afterwards ("Handschrift seit
    /// deiner Korrektur geändert"): the correction stays and is shown, but it is to check again
    /// and exports as ink until the person confirms or corrects it once more.
    Stale,
    /// The reading cannot be typeset (KaTeX rejects it): the ink with a solid underline;
    /// exports as ink.
    ParseError,
    /// The reader gave up after its retries ("Nicht lesbar"); `reading.retry` tries again.
    Unreadable,
}

impl BlockStatus {
    /// Whether the block exports as typeset text. Everything else exports as vector ink: a
    /// wrong but plausible formula is worse than none (plan, "Erkennen und Korrigieren").
    pub const fn exports_typeset(self) -> bool {
        matches!(self, BlockStatus::Read | BlockStatus::Confirmed)
    }

    /// Whether the block has a reading the person should check: it appears in "Zu prüfen" and
    /// counts as unchecked in an export.
    pub const fn needs_check(self) -> bool {
        matches!(
            self,
            BlockStatus::Uncertain | BlockStatus::ParseError | BlockStatus::Stale
        )
    }
}

/// A piece of a text block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Inline {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// An inline formula, LaTeX in KaTeX's dialect without the dollar signs.
    Math {
        /// The LaTeX source.
        tex: String,
    },
}

/// What a block shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Content {
    /// Text: a heading, a paragraph, a list item, code (one text piece, kept verbatim), an
    /// environment's body. The block type says how to set it.
    Text {
        /// The pieces in reading order.
        inlines: Vec<Inline>,
    },
    /// A formula, LaTeX in KaTeX's dialect.
    Math {
        /// The LaTeX source.
        tex: String,
        /// A displayed formula (its own line), not an inline one.
        display: bool,
    },
    /// The block's ink as it is on the page: unread or unreadable blocks, sketches, blocks
    /// marked ink only. The UI draws the strokes of the block inside its box.
    Ink,
    /// A slide: the page's PDF background as a figure, with the page's ink over it.
    Slide {
        /// The PDF page.
        background: PageBackground,
    },
}

impl Content {
    /// The source text a correction edits and the uncertain spans count in: the LaTeX of a
    /// formula; for text the pieces in order, inline formulas wrapped in `$…$`. Empty for ink
    /// and slides.
    pub fn source(&self) -> String {
        match self {
            Content::Math { tex, .. } => tex.clone(),
            Content::Text { inlines } => {
                let mut out = String::new();
                for piece in inlines {
                    match piece {
                        Inline::Text { text } => out.push_str(text),
                        Inline::Math { tex } => {
                            out.push('$');
                            out.push_str(tex);
                            out.push('$');
                        }
                    }
                }
                out
            }
            Content::Ink | Content::Slide { .. } => String::new(),
        }
    }
}

/// A range of a block's source text ([`Content::source`]), in UTF-16 code units as JavaScript
/// counts them: `start` inclusive, `end` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Span {
    /// The first code unit.
    pub start: u32,
    /// The code unit after the last.
    pub end: u32,
}

/// Where the text of a block comes from: the block sheet shows it (page, model, time, confirmed
/// or unchecked).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Origin {
    /// The model that read the block; absent when no reading exists for its ink.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// When the shown text came into being: the time of the correction, else of the reading,
    /// in ms since the Unix epoch.
    pub at: u64,
    /// The shown text is the person's: a correction or a confirmed reading.
    pub corrected: bool,
}

/// One block of the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Block {
    /// The block's key for the UI: stable while its smallest stroke and its type stay
    /// (architecture §4.5), unique within the document. Opaque: the UI only compares it.
    pub key: String,
    /// The page the block is on.
    pub page: DocId,
    /// The page's number in the section, from 1 ("Seite 4").
    pub page_number: u32,
    /// The block's type, after `type` corrections.
    pub block_type: BlockType,
    /// Its bounding box on the page in page units, after transforms.
    pub bbox: PageRect,
    /// Its member strokes, sorted; empty for a slide. The UI highlights and crops them; the
    /// first one is the `anchor` of the `reading.*` commands.
    pub strokes: Vec<StrokeId>,
    /// The region input hash of its strokes; absent for a slide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<RegionHash>,
    /// Where it stands.
    pub status: BlockStatus,
    /// What it shows. A block that is `uncertain`, `parse_error` or `stale` carries its reading
    /// or correction here, so the panel can show and edit it; the export goes by the status and
    /// writes ink.
    pub content: Content,
    /// Confidence per token of the reading it shows, 0 to 100; empty without a reading or
    /// after a correction.
    #[serde(default)]
    pub tok_conf: Vec<u8>,
    /// The uncertain parts of the source text, for the dotted underline, in order and without
    /// overlap. Empty when the reading carries no positions: the UI then underlines the whole
    /// block while its status is `uncertain`.
    #[serde(default)]
    pub uncertain: Vec<Span>,
    /// Up to 3 alternatives, best first: other readings of the model, and the reading a
    /// correction of another person replaced.
    #[serde(default)]
    pub alts: Vec<Alt>,
    /// Where the shown text comes from; absent for ink and slides without a reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// `true` when this handwritten line goes on with the paragraph of the block before it:
    /// the panel and the writers set both as one paragraph, joined by a space, as long as both
    /// are typeset. Absent for a block that starts a paragraph and for everything that is not
    /// a line of a paragraph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues: Option<bool>,
    /// How many code units at the start of the block's first formula are the number of a task
    /// ("2", "13)") and not part of the formula; absent without one. They are shown apart from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lead: Option<u32>,
    /// This line of text reads as program code, indented this many steps; absent for other text.
    /// It is set in the code font, one line per handwritten line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub code: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Hash;
    use crate::id::Id;
    use serde_json::json;

    fn block(status: BlockStatus, content: Content) -> Block {
        Block {
            key: "01JXA:math".to_owned(),
            page: DocId(Id::from_u128(2)),
            page_number: 1,
            block_type: BlockType::Math,
            bbox: PageRect {
                x: 80.0,
                y: 120.0,
                w: 420.0,
                h: 60.0,
            },
            strokes: vec![StrokeId(Id::from_u128(11)), StrokeId(Id::from_u128(12))],
            region: Some(RegionHash([1; 16])),
            status,
            content,
            tok_conf: vec![99, 60],
            uncertain: vec![Span { start: 4, end: 7 }],
            alts: vec![Alt {
                text: "x^3".to_owned(),
                conf: 20,
            }],
            origin: Some(Origin {
                model: Some("qwen3.5-2b-q8_0".to_owned()),
                at: 1_797_400_000_000,
                corrected: false,
            }),
            continues: None,
            lead: None,
            code: None,
        }
    }

    #[test]
    fn wire_shape() {
        let math = Content::Math {
            tex: "x^2".to_owned(),
            display: true,
        };
        let b = block(BlockStatus::Uncertain, math);
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["status"], "uncertain");
        assert_eq!(v["block_type"], "math");
        assert_eq!(
            v["content"],
            json!({"kind": "math", "tex": "x^2", "display": true})
        );
        assert_eq!(v["uncertain"], json!([{"start": 4, "end": 7}]));
        assert_eq!(v["region"], "01".repeat(16));
        assert!(
            v.get("continues").is_none(),
            "absent unless the line goes on"
        );
        assert_eq!(serde_json::from_value::<Block>(v).unwrap(), b);
        let line = Block {
            continues: Some(true),
            lead: None,
            code: None,
            ..b.clone()
        };
        let v = serde_json::to_value(&line).unwrap();
        assert_eq!(v["continues"], true);
        assert_eq!(serde_json::from_value::<Block>(v).unwrap(), line);

        let slide = Block {
            strokes: Vec::new(),
            region: None,
            origin: None,
            tok_conf: Vec::new(),
            uncertain: Vec::new(),
            alts: Vec::new(),
            ..block(
                BlockStatus::Confirmed,
                Content::Slide {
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
            )
        };
        let v = serde_json::to_value(&slide).unwrap();
        assert!(v.get("region").is_none() && v.get("origin").is_none());
        assert_eq!(v["content"]["kind"], "slide");
        assert_eq!(v["content"]["background"]["page"], 3);
        assert_eq!(
            serde_json::to_value(Content::Ink).unwrap(),
            json!({"kind": "ink"})
        );
    }

    #[test]
    fn only_checked_or_certain_blocks_export_as_text() {
        use BlockStatus::*;
        let typeset: Vec<_> = [
            Unread, Reading, Read, Uncertain, Confirmed, Stale, ParseError, Unreadable,
        ]
        .into_iter()
        .filter(|s| s.exports_typeset())
        .collect();
        assert_eq!(typeset, [Read, Confirmed]);
        assert!(Uncertain.needs_check() && ParseError.needs_check());
        // Review of PR 49: a correction on ink that changed since counted as checked and
        // exported its old text.
        assert!(Stale.needs_check() && !Stale.exports_typeset());
        assert_eq!(serde_json::to_value(Stale).unwrap(), json!("stale"));
        assert!(!Unread.needs_check() && !Unreadable.needs_check() && !Read.needs_check());

        let doc = Doc {
            course: DocCourse {
                id: DocId(Id::from_u128(1)),
                title: "Theoretische Informatik".to_owned(),
            },
            section: DocSection {
                id: SectionId(Id::from_u128(3)),
                kind: SectionKind::Lecture,
                number: 8,
                date: 1_797_400_000_000,
            },
            blocks: vec![
                block(Uncertain, Content::Ink),
                block(ParseError, Content::Ink),
                block(Read, Content::Ink),
                block(Stale, Content::Ink),
                block(Confirmed, Content::Ink),
            ],
        };
        assert_eq!(doc.to_check(), 3);
        let v = serde_json::to_value(&doc).unwrap();
        assert_eq!(v["section"]["kind"], "lecture");
        assert_eq!(v["course"]["title"], "Theoretische Informatik");
    }

    #[test]
    fn the_source_of_a_block() {
        let text = Content::Text {
            inlines: vec![
                Inline::Text {
                    text: "Sei ".to_owned(),
                },
                Inline::Math {
                    tex: r"\varepsilon > 0".to_owned(),
                },
                Inline::Text {
                    text: " beliebig.".to_owned(),
                },
            ],
        };
        assert_eq!(text.source(), r"Sei $\varepsilon > 0$ beliebig.");
        assert_eq!(
            serde_json::to_value(&text).unwrap()["inlines"][1],
            json!({"kind": "math", "tex": r"\varepsilon > 0"})
        );
        assert_eq!(Content::Ink.source(), "");
    }
}
