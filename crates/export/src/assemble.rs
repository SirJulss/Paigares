//! `assemble`: the typeset document of a section from its ink, its readings and its corrections
//! (architecture §4.5 and §9; ADR-0011, ADR-0016; `docs/api/test3.md` §2).
//!
//! The rules, in the order they apply to one page:
//!
//! 1. **Blocks.** A [`Segmenter`] cuts the strokes into [`Segment`]s. Until the kernel of
//!    `paigares-geom` cuts lines and formulas, [`AnchorSegmenter`] makes one block of the strokes
//!    each correction was made on and one block of the rest of the page.
//! 2. **Corrections attach** to the block that holds at least half of the anchor's strokes that
//!    still exist, else to the block whose box covers at least half of the anchor's box. Of
//!    several corrections with the same op on one block the newest counts. Nothing a machine
//!    writes replaces a correction: a reading never overwrites one.
//! 3. **Type**: a `type` correction, else the segment's type. The type decides what the block is
//!    read as ([`region_kind`]) and with it the block's region hash.
//! 4. **Text**: a `reading` correction beats the reading of the highest-ranked model, which beats
//!    the newest. A reading counts only for the region hash it was made for; a correction whose
//!    hash is not the block's any more is `stale` (the ink changed since). A correction that
//!    shows nothing ([`blank`]) counts as "stays ink": it never hides the handwriting.
//! 5. **Status**: see [`BlockStatus`]. Only `read` and `confirmed` blocks export as typeset text
//!    ([`exported`]); an unchecked reading exports as ink.
//!
//! The result depends only on the input, never on the order of readings or corrections, so every
//! device shows the same document.

use std::collections::{BTreeMap, BTreeSet};

use paigares_geom::segment::{Signs, StrokeView, segment};
use paigares_geom::{KERNEL, RegionMember, block_region};
use paigares_ink::Tool;
use paigares_ink::geom::P2;
use paigares_model::ast::{
    Block, BlockStatus, Content, Doc, DocCourse, DocSection, Inline, Origin,
};
use paigares_model::ops::{PageBackground, PageRect};
use paigares_model::reading::{
    ALTS_MAX, ANCHOR_STROKES_MAX, Alt, Correction, CorrectionOp, READING_VERSION, ReadingV1,
    RegionHash,
};
use paigares_model::{BlockType, CorrectionId, DocId, Lang, RegionKind, StrokeId};

use crate::{arrange, conv};

pub use paigares_geom::{CROP_POLICY, region_kind};

/// The language regions are read in while a course has no language of its own (architecture
/// §4.2 gives every course one; the course document does not carry it yet).
pub const DEFAULT_LANG: Lang = Lang::De;

/// One stroke of a page as the blocks need it.
#[derive(Clone, Debug, PartialEq)]
pub struct InkStroke {
    /// The stroke.
    pub id: StrokeId,
    /// The box of its points in page units, after its transform.
    pub bbox: PageRect,
    /// Its tool.
    pub tool: Tool,
    /// Its stored transform (`ink_xf`: version byte and six f32), if it has one.
    pub xf: Option<[u8; 25]>,
    /// Its centre line in page units after its transform
    /// (`paigares_ink::pipeline::centre_line`), which [`GeomSegmenter`] cuts by. Empty when only
    /// the box is known: the stroke then counts as the box's diagonal.
    pub line: Vec<P2>,
}

/// A block as the segmenter cut it: member strokes and a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    /// The member strokes, sorted, without repeats; never empty.
    pub strokes: Vec<StrokeId>,
    /// What the segmenter takes the block for.
    pub block_type: BlockType,
    /// Whether a paragraph starts with the block. `false` only for a handwritten line that
    /// goes on with the paragraph of the line above it ([`Block::continues`]).
    pub starts_paragraph: bool,
    /// The signs the segmenter saw in the block's ink (none when it does not look for any).
    pub signs: Signs,
}

/// Cuts the strokes of a page into blocks. The seam where the kernel of `paigares-geom` plugs in.
pub trait Segmenter {
    /// The blocks of a page. `strokes` are sorted by id; `corrections` are the page's winning
    /// corrections (structural corrections steer the cut).
    fn segment(
        &self,
        strokes: &[InkStroke],
        corrections: &[(CorrectionId, Correction)],
    ) -> Vec<Segment>;

    /// Whether a correction none of whose strokes exist any more attaches to the block whose
    /// box covers at least half of its box (the ink was written anew in the same place). A
    /// segmenter whose blocks are not places on the page says no.
    fn attaches_by_box(&self) -> bool {
        true
    }
}

/// The segmenter until the kernel cuts lines and formulas: the strokes each correction was made
/// on form a block (the anchor of the newest correction per anchor stroke, smallest anchor stroke
/// first, each stroke in one block only), and the rest of the page is one paragraph. A block the
/// person corrected therefore keeps its strokes, and ink written afterwards joins the rest.
/// Highlighter strokes belong to no block: they are never typeset.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnchorSegmenter;

impl Segmenter for AnchorSegmenter {
    /// The rest of a page is no place: a correction whose strokes are all gone attaches to
    /// nothing, rather than to the rest of the page.
    fn attaches_by_box(&self) -> bool {
        false
    }

    fn segment(
        &self,
        strokes: &[InkStroke],
        corrections: &[(CorrectionId, Correction)],
    ) -> Vec<Segment> {
        let present: BTreeSet<StrokeId> = strokes
            .iter()
            .filter(|s| s.tool != Tool::Highlighter)
            .map(|s| s.id)
            .collect();
        // The newest anchor per anchor stroke.
        let mut anchors: BTreeMap<StrokeId, &(CorrectionId, Correction)> = BTreeMap::new();
        for c in corrections {
            let Some(key) = c.1.anchor.key_stroke() else {
                continue;
            };
            match anchors.get(&key) {
                Some(have) if newer(have, c) => {}
                _ => {
                    anchors.insert(key, c);
                }
            }
        }
        let mut claimed: BTreeSet<StrokeId> = BTreeSet::new();
        let mut out = Vec::new();
        for c in anchors.values() {
            let anchor = &c.1.anchor.strokes;
            let mut members: Vec<StrokeId> = anchor
                .iter()
                .copied()
                .filter(|s| present.contains(s) && !claimed.contains(s))
                .collect();
            // A full anchor keeps only the smallest strokes of a larger block: the block's
            // later strokes belong to it as well.
            if anchor.len() == ANCHOR_STROKES_MAX
                && let Some(last) = anchor.last()
            {
                members.extend(
                    present
                        .range((std::ops::Bound::Excluded(*last), std::ops::Bound::Unbounded))
                        .filter(|s| !claimed.contains(s)),
                );
            }
            if members.is_empty() {
                continue;
            }
            claimed.extend(members.iter().copied());
            out.push(Segment {
                strokes: members,
                block_type: BlockType::Paragraph,
                starts_paragraph: true,
                signs: Signs::default(),
            });
        }
        let rest: Vec<StrokeId> = present.difference(&claimed).copied().collect();
        if !rest.is_empty() {
            out.push(Segment {
                strokes: rest,
                block_type: BlockType::Paragraph,
                starts_paragraph: true,
                signs: Signs::default(),
            });
        }
        out
    }
}

/// The segmenter of `paigares-geom` ([`paigares_geom::segment`], kernel [`KERNEL`]): every line
/// of writing is a block (a heading, a formula, a list item or a paragraph line), tables, graphs
/// and drawings are sketches that stay ink, a lone line across the page is a rule. Pencil and
/// highlighter strokes belong to no block. Corrections do not steer the cut yet; they attach to
/// the blocks it makes.
#[derive(Clone, Copy, Debug, Default)]
pub struct GeomSegmenter;

impl Segmenter for GeomSegmenter {
    fn segment(
        &self,
        strokes: &[InkStroke],
        _corrections: &[(CorrectionId, Correction)],
    ) -> Vec<Segment> {
        let diagonals: Vec<[P2; 2]> = strokes
            .iter()
            .map(|s| {
                let b = s.bbox;
                [
                    P2::new(f64::from(b.x), f64::from(b.y)),
                    P2::new(f64::from(b.x + b.w), f64::from(b.y + b.h)),
                ]
            })
            .collect();
        let views: Vec<StrokeView<'_>> = strokes
            .iter()
            .zip(&diagonals)
            .map(|(s, d)| StrokeView {
                id: s.id,
                tool: s.tool,
                points: if s.line.is_empty() { d } else { &s.line },
            })
            .collect();
        segment(&views, KERNEL)
            .into_iter()
            .map(|b| Segment {
                strokes: b.strokes,
                block_type: b.block_type,
                starts_paragraph: b.starts_paragraph,
                signs: b.signs,
            })
            .collect()
    }
}

/// Whether `a` wins over `b` among corrections of the same op: the later time, then the greater
/// correction id.
fn newer(a: &(CorrectionId, Correction), b: &(CorrectionId, Correction)) -> bool {
    (a.1.at, a.0) > (b.1.at, b.0)
}

/// What the reader is doing right now, for the statuses `reading` and `unreadable`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReaderView {
    /// Regions a job reads right now.
    pub reading: BTreeSet<RegionHash>,
    /// Regions the reader gave up on after its retries.
    pub unreadable: BTreeSet<RegionHash>,
}

/// What every page of a document is assembled with.
#[derive(Clone, Copy, Debug)]
pub struct Settings<'a> {
    /// The language regions are read in.
    pub lang: Lang,
    /// Model ids, best first (`models/manifest.toml`); readings of other models rank below them,
    /// newest first.
    pub model_rank: &'a [&'a str],
    /// What the reader is doing.
    pub reader: &'a ReaderView,
}

/// One page's input.
#[derive(Clone, Copy, Debug)]
pub struct PageInput<'a> {
    /// The page.
    pub page: DocId,
    /// Its number in the section, from 1.
    pub number: u32,
    /// Its PDF background.
    pub background: Option<&'a PageBackground>,
    /// Its strokes, sorted by id.
    pub strokes: &'a [InkStroke],
    /// Its readings, by region.
    pub readings: &'a [(RegionHash, ReadingV1)],
    /// Its winning corrections (`paigares_doc::page::winning_corrections`).
    pub corrections: &'a [(CorrectionId, Correction)],
}

/// A block with what the commands need beyond the wire form.
#[derive(Clone, Debug, PartialEq)]
pub struct Assembled {
    /// The block as `typeset.get` answers it.
    pub block: Block,
    /// The source text of the reading a model made of the block (the best one), whether it is
    /// shown or a correction replaced it.
    pub machine: Option<String>,
    /// The `reading` correction the block shows, if any.
    pub correction: Option<CorrectionId>,
    /// The signs the segmenter saw in the block's ink; a reader's answer is checked against
    /// them (`paigares_recognize::guard::check_signs`).
    pub signs: Signs,
}

/// What a block exports as: its content while it is `read` or `confirmed`, otherwise its ink. A
/// wrong but plausible formula is worse than none (plan, "Erkennen und Korrigieren").
pub fn exported(block: &Block) -> Content {
    if block.status.exports_typeset() {
        block.content.clone()
    } else {
        Content::Ink
    }
}

/// Splits the source text of a text block into pieces: inline formulas are between unescaped
/// `$`; `\$` stays in the text as it is. `None` for an odd number of `$`.
pub fn parse_text(source: &str) -> Option<Vec<Inline>> {
    let mut out = Vec::new();
    let mut piece = String::new();
    let mut in_math = false;
    let mut chars = source.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                piece.push('\\');
                if let Some(next) = chars.next() {
                    piece.push(next);
                }
            }
            '$' => {
                let text = std::mem::take(&mut piece);
                if in_math {
                    out.push(Inline::Math { tex: text });
                } else if !text.is_empty() {
                    out.push(Inline::Text { text });
                }
                in_math = !in_math;
            }
            c => piece.push(c),
        }
    }
    if in_math {
        return None;
    }
    if !piece.is_empty() {
        out.push(Inline::Text { text: piece });
    }
    Some(out)
}

/// The content of a block of this type with this source text; `None` when it cannot be typeset
/// (a formula the converter rejects, an odd number of `$`).
pub fn content_of(block_type: BlockType, source: &str) -> Option<Content> {
    match region_kind(block_type) {
        Some(RegionKind::Math) => {
            let tex = source.trim();
            conv::convert(tex, true).ok()?;
            Some(Content::Math {
                tex: tex.to_owned(),
                display: true,
            })
        }
        Some(RegionKind::Code) => Some(Content::Text {
            inlines: vec![Inline::Text {
                text: source.to_owned(),
            }],
        }),
        _ => {
            let inlines = parse_text(source)?;
            for piece in &inlines {
                if let Inline::Math { tex } = piece {
                    conv::convert(tex, false).ok()?;
                }
            }
            Some(Content::Text { inlines })
        }
    }
}

/// The content of a correction: as [`content_of`], but the person's text always shows; one the
/// converter rejects is kept as it is (the surface saves only what KaTeX parses).
fn corrected_content(block_type: BlockType, source: &str) -> Content {
    if let Some(c) = content_of(block_type, source) {
        return c;
    }
    match region_kind(block_type) {
        Some(RegionKind::Math) => Content::Math {
            tex: source.trim().to_owned(),
            display: true,
        },
        _ => Content::Text {
            inlines: vec![Inline::Text {
                text: source.to_owned(),
            }],
        },
    }
}

/// Whether `source` shows nothing as the text of a block of this type: only white space, or only
/// formulas with nothing in them. No correction may say that: it would stand for the handwriting
/// and leave a gap where it was. `reading.correct` refuses such a text, and a stored one (an
/// older version, another client) leaves the block as ink.
pub fn blank(block_type: BlockType, source: &str) -> bool {
    match corrected_content(block_type, source) {
        Content::Text { inlines } => inlines.iter().all(|piece| match piece {
            Inline::Text { text } => text.trim().is_empty(),
            Inline::Math { tex } => tex.trim().is_empty(),
        }),
        Content::Math { tex, .. } => tex.trim().is_empty(),
        Content::Ink | Content::Slide { .. } => true,
    }
}

fn union(a: PageRect, b: PageRect) -> PageRect {
    let x0 = a.x.min(b.x);
    let y0 = a.y.min(b.y);
    let x1 = (a.x + a.w).max(b.x + b.w);
    let y1 = (a.y + a.h).max(b.y + b.h);
    PageRect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

fn area(r: PageRect) -> f64 {
    f64::from(r.w.max(0.0)) * f64::from(r.h.max(0.0))
}

fn overlap(a: PageRect, b: PageRect) -> f64 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if w <= 0.0 || h <= 0.0 {
        0.0
    } else {
        f64::from(w) * f64::from(h)
    }
}

/// A segment with its box, while the page is assembled.
struct Cut {
    strokes: Vec<StrokeId>,
    bbox: PageRect,
    block_type: BlockType,
    starts_paragraph: bool,
    signs: Signs,
    /// The winning correction of each op attached to it.
    reading: Option<(CorrectionId, Correction)>,
    kind: Option<(CorrectionId, Correction)>,
    ink_only: Option<(CorrectionId, Correction)>,
}

/// The cut a correction belongs to: the one holding at least half of the anchor's strokes that
/// still exist (most strokes, then the smallest first stroke), else the one whose box covers at
/// least half of the anchor's box (most cover, then the smallest first stroke).
fn attach(
    cuts: &[Cut],
    present: &BTreeSet<StrokeId>,
    c: &Correction,
    by_box: bool,
) -> Option<usize> {
    let surviving: Vec<StrokeId> = c
        .anchor
        .strokes
        .iter()
        .copied()
        .filter(|s| present.contains(s))
        .collect();
    if !surviving.is_empty() {
        let mut best: Option<(usize, usize)> = None;
        for (i, cut) in cuts.iter().enumerate() {
            let n = surviving
                .iter()
                .filter(|s| cut.strokes.binary_search(s).is_ok())
                .count();
            if n * 2 >= surviving.len() && best.is_none_or(|(_, m)| n > m) {
                best = Some((i, n));
            }
        }
        if let Some((i, _)) = best {
            return Some(i);
        }
    }
    let want = area(c.anchor.bbox);
    if !by_box || want <= 0.0 {
        return None;
    }
    let mut best: Option<(usize, f64)> = None;
    for (i, cut) in cuts.iter().enumerate() {
        let o = overlap(cut.bbox, c.anchor.bbox);
        if o * 2.0 >= want && best.is_none_or(|(_, m)| o > m) {
            best = Some((i, o));
        }
    }
    best.map(|(i, _)| i)
}

/// Keeps the newer of two corrections of the same op.
fn keep_newer(slot: &mut Option<(CorrectionId, Correction)>, c: &(CorrectionId, Correction)) {
    if slot.as_ref().is_none_or(|have| newer(c, have)) {
        *slot = Some(c.clone());
    }
}

/// The reading a block shows of those made for its region: version 1 only, a ranked model before
/// an unranked one, then the better rank, then the newest, then the greater model id.
fn best_reading<'a>(
    readings: &'a [(RegionHash, ReadingV1)],
    region: RegionHash,
    rank: &[&str],
) -> Option<&'a ReadingV1> {
    let rank_of = |r: &ReadingV1| {
        rank.iter()
            .position(|m| *m == r.model)
            .unwrap_or(usize::MAX)
    };
    readings
        .iter()
        .filter(|(h, r)| *h == region && r.v == READING_VERSION)
        .map(|(_, r)| r)
        .min_by(|a, b| {
            rank_of(a)
                .cmp(&rank_of(b))
                .then(b.at.cmp(&a.at))
                .then(b.model.cmp(&a.model))
        })
}

/// Up to [`ALTS_MAX`] alternatives, best first, without the shown text and without repeats.
fn alternatives(
    block_type: BlockType,
    shown: &str,
    candidates: impl IntoIterator<Item = Alt>,
) -> Vec<Alt> {
    let mut out: Vec<Alt> = Vec::new();
    for alt in candidates {
        // One that shows nothing could be tapped and then not be saved.
        if alt.text != shown
            && !out.iter().any(|a| a.text == alt.text)
            && !blank(block_type, &alt.text)
        {
            out.push(alt);
        }
        if out.len() == ALTS_MAX {
            break;
        }
    }
    out
}

/// The blocks of one page, slide first, then top to bottom, left to right.
pub fn assemble_page(
    input: &PageInput<'_>,
    segmenter: &dyn Segmenter,
    settings: &Settings<'_>,
) -> Vec<Assembled> {
    let boxes: BTreeMap<StrokeId, &InkStroke> = input.strokes.iter().map(|s| (s.id, s)).collect();
    let present: BTreeSet<StrokeId> = boxes.keys().copied().collect();
    let mut cuts: Vec<Cut> = Vec::new();
    for seg in segmenter.segment(input.strokes, input.corrections) {
        let mut strokes: Vec<StrokeId> = seg
            .strokes
            .into_iter()
            .filter(|s| present.contains(s))
            .collect();
        strokes.sort_unstable();
        strokes.dedup();
        let Some(bbox) = strokes
            .iter()
            .filter_map(|s| boxes.get(s).map(|k| k.bbox))
            .reduce(union)
        else {
            continue;
        };
        cuts.push(Cut {
            strokes,
            bbox,
            block_type: seg.block_type,
            starts_paragraph: seg.starts_paragraph,
            signs: seg.signs,
            reading: None,
            kind: None,
            ink_only: None,
        });
    }
    // Deterministic order before attaching, so ties go the same way everywhere.
    cuts.sort_by_key(|c| c.strokes.first().copied());
    let mut corrections: Vec<&(CorrectionId, Correction)> = input.corrections.iter().collect();
    corrections.sort_by_key(|c| (c.1.at, c.0));
    for c in corrections {
        let Some(i) = attach(&cuts, &present, &c.1, segmenter.attaches_by_box()) else {
            continue;
        };
        let cut = &mut cuts[i];
        match c.1.op {
            CorrectionOp::Reading { .. } => keep_newer(&mut cut.reading, c),
            CorrectionOp::Type { .. } => keep_newer(&mut cut.kind, c),
            CorrectionOp::InkOnly => keep_newer(&mut cut.ink_only, c),
        }
    }

    let mut out = Vec::with_capacity(cuts.len() + 1);
    if let Some(bg) = input.background {
        out.push(Assembled {
            block: Block {
                key: format!("{}:slide", input.page),
                page: input.page,
                page_number: input.number,
                block_type: BlockType::Figure,
                bbox: bg.rect,
                strokes: Vec::new(),
                region: None,
                status: BlockStatus::Confirmed,
                content: Content::Slide { background: *bg },
                tok_conf: Vec::new(),
                uncertain: Vec::new(),
                alts: Vec::new(),
                origin: None,
                continues: None,
                lead: None,
                code: None,
            },
            machine: None,
            correction: None,
            signs: Signs::default(),
        });
    }
    let mut blocks: Vec<(Assembled, bool)> = cuts
        .into_iter()
        .map(|cut| {
            let (starts, signs) = (cut.starts_paragraph, cut.signs);
            let mut block = block_of(input, settings, &boxes, cut);
            block.signs = signs;
            let ink: Vec<PageRect> = (block.block.strokes.iter())
                .filter_map(|s| boxes.get(s).map(|k| k.bbox))
                .collect();
            block.block.lead = arrange::set_apart(&block.block.content, &ink);
            (block, starts)
        })
        .collect();
    blocks.sort_by(|(a, _), (b, _)| {
        let (ra, rb) = (a.block.bbox, b.block.bbox);
        ra.y.total_cmp(&rb.y)
            .then(ra.x.total_cmp(&rb.x))
            .then(a.block.strokes.first().cmp(&b.block.strokes.first()))
    });
    // A line goes on with the paragraph above it only while both are paragraph lines after
    // the type corrections, and the line above is the block right before it.
    let mut above_is_paragraph = false;
    for (a, starts) in &mut blocks {
        let paragraph = a.block.block_type == BlockType::Paragraph;
        if paragraph && !*starts && above_is_paragraph {
            a.block.continues = Some(true);
        }
        above_is_paragraph = paragraph;
    }
    out.extend(blocks.into_iter().map(|(a, _)| a));
    out
}

/// Whether `block` and the block before it in the document, `above`, are set as one paragraph:
/// the line goes on with the paragraph ([`Block::continues`]), both are on the same page and
/// both export as typeset text. A line that is still ink keeps its place between the text.
pub fn flows_on(above: &Block, block: &Block) -> bool {
    block.continues == Some(true)
        && above.page == block.page
        && above.status.exports_typeset()
        && block.status.exports_typeset()
        && matches!(above.content, Content::Text { .. })
        && matches!(block.content, Content::Text { .. })
}

fn block_of(
    input: &PageInput<'_>,
    settings: &Settings<'_>,
    boxes: &BTreeMap<StrokeId, &InkStroke>,
    cut: Cut,
) -> Assembled {
    let block_type = match &cut.kind {
        Some((
            _,
            Correction {
                op: CorrectionOp::Type { block_type },
                ..
            },
        )) => *block_type,
        _ => cut.block_type,
    };
    let kind = region_kind(block_type);
    let members: Vec<RegionMember<'_>> = cut
        .strokes
        .iter()
        .filter_map(|s| boxes.get(s))
        .map(|s| RegionMember {
            id: s.id,
            xf: s.xf.as_ref(),
            tool: s.tool,
        })
        .collect();
    let region = block_region(block_type, settings.lang, &members);
    let key = format!(
        "{}:{block_type:?}",
        cut.strokes.first().copied().unwrap_or_default()
    );
    let mut block = Block {
        key,
        page: input.page,
        page_number: input.number,
        block_type,
        bbox: cut.bbox,
        strokes: cut.strokes,
        region: Some(region),
        status: BlockStatus::Unread,
        content: Content::Ink,
        tok_conf: Vec::new(),
        uncertain: Vec::new(),
        alts: Vec::new(),
        origin: None,
        continues: None,
        lead: None,
        code: None,
    };
    let reading = kind.and_then(|_| best_reading(input.readings, region, settings.model_rank));
    let machine = reading.map(|r| r.text.clone());

    // Marked ink only by the person: no reading, exported as ink.
    if let Some((_, c)) = &cut.ink_only {
        block.status = BlockStatus::Confirmed;
        block.origin = Some(Origin {
            model: None,
            at: c.at,
            corrected: true,
        });
        return Assembled {
            block,
            machine,
            correction: None,
            signs: Signs::default(),
        };
    }
    // Blocks that are not read: diagrams, sketches, figures.
    if kind.is_none() {
        block.status = BlockStatus::Confirmed;
        return Assembled {
            block,
            machine: None,
            correction: None,
            signs: Signs::default(),
        };
    }
    // The person's text.
    if let Some((
        id,
        Correction {
            op: CorrectionOp::Reading { text },
            anchor,
            at,
            ..
        },
    )) = &cut.reading
    {
        if blank(block_type, text) {
            // Nothing to show or to check: the block stays its ink, whatever the ink is now.
            block.status = BlockStatus::Confirmed;
        } else {
            block.content = corrected_content(block_type, text);
            block.status = if anchor.hash == region {
                BlockStatus::Confirmed
            } else {
                BlockStatus::Stale
            };
        }
        block.origin = Some(Origin {
            model: reading.map(|r| r.model.clone()),
            at: *at,
            corrected: true,
        });
        let candidates = reading
            .into_iter()
            .flat_map(|r| {
                std::iter::once(Alt {
                    text: r.text.clone(),
                    conf: r.conf,
                })
                .chain(r.alts.iter().cloned())
            })
            .collect::<Vec<_>>();
        block.alts = alternatives(block_type, text, candidates);
        return Assembled {
            block,
            machine,
            correction: Some(*id),
            signs: Signs::default(),
        };
    }
    // A model's text.
    let Some(r) = reading else {
        block.status = if settings.reader.reading.contains(&region) {
            BlockStatus::Reading
        } else if settings.reader.unreadable.contains(&region) {
            BlockStatus::Unreadable
        } else {
            BlockStatus::Unread
        };
        return Assembled {
            block,
            machine: None,
            correction: None,
            signs: Signs::default(),
        };
    };
    block.origin = Some(Origin {
        model: Some(r.model.clone()),
        at: r.at,
        corrected: false,
    });
    block.alts = alternatives(block_type, &r.text, r.alts.iter().cloned());
    if blank(block_type, &r.text) {
        // White space or an empty formula (`$ $`): it would leave a gap where the ink was.
        block.status = BlockStatus::Unreadable;
    } else if let Some(content) = content_of(block_type, &r.text) {
        block.content = content;
        block.tok_conf = r.tok.clone();
        block.status = if r.is_uncertain() {
            BlockStatus::Uncertain
        } else {
            BlockStatus::Read
        };
    } else {
        // Kept so the panel can show and edit it; it exports as ink.
        block.content = corrected_content(block_type, &r.text);
        block.status = BlockStatus::ParseError;
    }
    Assembled {
        block,
        machine,
        correction: None,
        signs: Signs::default(),
    }
}

/// The typeset document of a section: its pages in order, each assembled by [`assemble_page`].
pub fn assemble(
    course: DocCourse,
    section: DocSection,
    pages: &[PageInput<'_>],
    segmenter: &dyn Segmenter,
    settings: &Settings<'_>,
) -> Doc {
    let mut ordered: Vec<&PageInput<'_>> = pages.iter().collect();
    ordered.sort_by(|a, b| a.number.cmp(&b.number).then(a.page.cmp(&b.page)));
    let blocks = ordered
        .into_iter()
        .flat_map(|p| assemble_page(p, segmenter, settings))
        .map(|a| a.block)
        .collect();
    Doc {
        course,
        section,
        blocks,
    }
}
