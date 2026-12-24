//! `assemble`: blocks, readings and corrections into the typeset document (`docs/api/test3.md`
//! §2). The rules are at the top of `src/assemble.rs`.

use paigares_export::assemble::{
    AnchorSegmenter, CROP_POLICY, DEFAULT_LANG, InkStroke, PageInput, ReaderView, Segment,
    Segmenter, Settings, assemble, assemble_page, blank, exported, flows_on, parse_text,
    region_kind,
};
use paigares_geom::{RegionMember, region_hash};
use paigares_ink::Tool;
use paigares_model::ast::{BlockStatus, Content, DocCourse, DocSection, Inline};
use paigares_model::ops::{PageBackground, PageRect};
use paigares_model::reading::{
    Alt, Anchor, Correction, CorrectionOp, READING_VERSION, ReadBy, ReadingV1, RegionHash,
};
use paigares_model::{
    BlockType, CorrectionId, DocId, Hash, Id, RegionKind, SectionId, SectionKind, StrokeId, UserId,
};
use proptest::prelude::*;

const T0: u64 = 1_797_400_000_000;

fn sid(n: u64) -> StrokeId {
    StrokeId(Id::v7(T0 + n, [n as u8; 10]))
}

fn stroke(n: u64, y: f32) -> InkStroke {
    InkStroke {
        id: sid(n),
        bbox: PageRect {
            x: 100.0 + n as f32,
            y,
            w: 20.0,
            h: 10.0,
        },
        tool: Tool::Fountain,
        xf: None,
        line: Vec::new(),
    }
}

fn page() -> DocId {
    DocId(Id::from_u128(7))
}

fn region(strokes: &[InkStroke], ids: &[StrokeId], block_type: BlockType) -> RegionHash {
    let members: Vec<RegionMember<'_>> = strokes
        .iter()
        .filter(|s| ids.contains(&s.id))
        .map(|s| RegionMember {
            id: s.id,
            xf: s.xf.as_ref(),
            tool: s.tool,
        })
        .collect();
    region_hash(
        region_kind(block_type).unwrap_or(RegionKind::Line),
        DEFAULT_LANG,
        CROP_POLICY,
        &members,
    )
}

fn reading(text: &str, model: &str, at: u64, tok: Vec<u8>) -> ReadingV1 {
    ReadingV1 {
        v: READING_VERSION,
        text: text.to_owned(),
        conf: 90,
        tok,
        alts: vec![Alt {
            text: format!("{text}'"),
            conf: 20,
        }],
        model: model.to_owned(),
        prompt: 1,
        kernel: 1,
        kind: RegionKind::Line,
        lang: DEFAULT_LANG,
        by: ReadBy::Server,
        at,
        ms: 1000,
    }
}

fn correction(
    n: u128,
    op: CorrectionOp,
    strokes: &[InkStroke],
    ids: &[StrokeId],
    hash: RegionHash,
    at: u64,
) -> (CorrectionId, Correction) {
    let bbox = strokes
        .iter()
        .filter(|s| ids.contains(&s.id))
        .map(|s| s.bbox)
        .next()
        .unwrap();
    (
        CorrectionId(Id::from_u128(n)),
        Correction {
            op,
            anchor: Anchor::new(ids.to_vec(), bbox, hash),
            by: UserId(Id::from_u128(99)),
            at,
        },
    )
}

fn settings<'a>(reader: &'a ReaderView, rank: &'a [&'a str]) -> Settings<'a> {
    Settings {
        lang: DEFAULT_LANG,
        model_rank: rank,
        reader,
    }
}

fn blocks(
    strokes: &[InkStroke],
    readings: &[(RegionHash, ReadingV1)],
    corrections: &[(CorrectionId, Correction)],
) -> Vec<paigares_model::ast::Block> {
    let reader = ReaderView::default();
    let input = PageInput {
        page: page(),
        number: 1,
        background: None,
        strokes,
        readings,
        corrections,
    };
    assemble_page(&input, &AnchorSegmenter, &settings(&reader, &[]))
        .into_iter()
        .map(|a| a.block)
        .collect()
}

fn ids(strokes: &[InkStroke]) -> Vec<StrokeId> {
    strokes.iter().map(|s| s.id).collect()
}

#[test]
fn ink_without_readings_is_one_unread_block_without_the_highlighter() {
    let mut strokes = vec![stroke(1, 100.0), stroke(2, 140.0), stroke(3, 120.0)];
    strokes[2].tool = Tool::Highlighter;
    let b = blocks(&strokes, &[], &[]);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].strokes, [sid(1), sid(2)]);
    assert_eq!(b[0].status, BlockStatus::Unread);
    assert_eq!(b[0].content, Content::Ink);
    assert_eq!(b[0].block_type, BlockType::Paragraph);
    assert_eq!(b[0].bbox.y, 100.0);
    assert_eq!(b[0].bbox.h, 50.0);
    assert!(blocks(&[], &[], &[]).is_empty());
}

#[test]
fn a_certain_reading_is_read_and_an_uncertain_one_exports_as_ink() {
    let strokes = vec![stroke(1, 100.0), stroke(2, 100.0)];
    let all = ids(&strokes);
    let hash = region(&strokes, &all, BlockType::Paragraph);
    let sure = reading(
        r"Sei $\varepsilon > 0$ beliebig.",
        "m",
        T0,
        vec![99, 90, 80],
    );
    let b = blocks(&strokes, &[(hash, sure.clone())], &[]);
    assert_eq!(b[0].status, BlockStatus::Read);
    assert_eq!(b[0].content.source(), sure.text);
    assert_eq!(b[0].tok_conf, [99, 90, 80]);
    assert_eq!(b[0].region, Some(hash));
    assert_eq!(b[0].alts.len(), 1);
    assert_eq!(exported(&b[0]), b[0].content);
    let origin = b[0].origin.clone().unwrap();
    assert_eq!(
        (origin.model.as_deref(), origin.corrected),
        (Some("m"), false)
    );

    let unsure = reading("x", "m", T0, vec![99, 60]);
    let b = blocks(&strokes, &[(hash, unsure)], &[]);
    assert_eq!(b[0].status, BlockStatus::Uncertain);
    assert_eq!(b[0].content.source(), "x", "the panel shows it");
    assert_eq!(exported(&b[0]), Content::Ink);

    // A reading of another region is not this block's.
    let b = blocks(&strokes, &[(RegionHash([3; 16]), sure)], &[]);
    assert_eq!(b[0].status, BlockStatus::Unread);
}

#[test]
fn a_correction_beats_every_reading_and_goes_stale_when_the_ink_changes() {
    let strokes = vec![stroke(1, 100.0), stroke(2, 100.0), stroke(3, 300.0)];
    let two = vec![sid(1), sid(2)];
    let hash = region(&strokes, &two, BlockType::Paragraph);
    let fix = correction(
        1,
        CorrectionOp::Reading {
            text: "Satz 1".into(),
        },
        &strokes,
        &two,
        hash,
        T0 + 5,
    );
    // A newer reading of the same region arrives later: the correction stays.
    let later = reading("Sutz 1", "m", T0 + 10, vec![99]);
    let b = blocks(&strokes, &[(hash, later)], std::slice::from_ref(&fix));
    assert_eq!(b.len(), 2, "the corrected block and the rest of the page");
    assert_eq!(b[0].strokes, two);
    assert_eq!(b[0].status, BlockStatus::Confirmed);
    assert_eq!(b[0].content.source(), "Satz 1");
    assert!(b[0].tok_conf.is_empty());
    assert_eq!(
        b[0].alts[0].text, "Sutz 1",
        "the replaced reading is an alternative"
    );
    assert!(b[0].origin.as_ref().unwrap().corrected);
    assert_eq!(b[1].strokes, [sid(3)]);
    assert_eq!(b[1].status, BlockStatus::Unread);

    // A stroke of the block is erased, even the anchor stroke: the correction re-attaches to
    // the surviving strokes, stays shown, and is stale.
    let erased = vec![stroke(2, 100.0), stroke(3, 300.0)];
    let b = blocks(&erased, &[], std::slice::from_ref(&fix));
    assert_eq!(b[0].strokes, [sid(2)]);
    assert_eq!(b[0].status, BlockStatus::Stale);
    assert_eq!(b[0].content.source(), "Satz 1");
    assert_eq!(exported(&b[0]), Content::Ink);
}

#[test]
fn the_newest_correction_of_an_op_wins_and_ink_only_stays_ink() {
    let strokes = vec![stroke(1, 100.0)];
    let all = ids(&strokes);
    let hash = region(&strokes, &all, BlockType::Paragraph);
    let text = |t: &str| CorrectionOp::Reading { text: t.into() };
    let old = correction(1, text("alt"), &strokes, &all, hash, T0 + 9);
    let new = correction(2, text("neu"), &strokes, &all, hash, T0 + 9);
    let b = blocks(&strokes, &[], &[new.clone(), old.clone()]);
    assert_eq!(b[0].content.source(), "neu", "same time: the greater id");
    let ink = correction(3, CorrectionOp::InkOnly, &strokes, &all, hash, T0 + 1);
    let b = blocks(&strokes, &[], &[old, ink]);
    assert_eq!(b[0].status, BlockStatus::Confirmed);
    assert_eq!(b[0].content, Content::Ink);
}

/// A text that shows nothing never stands for the handwriting, whatever the ink is now.
#[test]
fn a_blank_correction_leaves_the_block_as_ink() {
    let strokes = vec![stroke(1, 100.0)];
    let all = ids(&strokes);
    let hash = region(&strokes, &all, BlockType::Paragraph);
    let read = (hash, reading("eins", "a", T0, vec![99]));
    for text in ["", " \n", "$$", "$ $ "] {
        for made_on in [hash, RegionHash([7; 16])] {
            let op = CorrectionOp::Reading { text: text.into() };
            let c = correction(1, op, &strokes, &all, made_on, T0 + 1);
            let b = blocks(&strokes, std::slice::from_ref(&read), &[c]);
            assert_eq!(b[0].status, BlockStatus::Confirmed, "{text:?}");
            assert_eq!(exported(&b[0]), Content::Ink, "{text:?}");
            assert_eq!(b[0].alts[0].text, "eins", "the reading stays on offer");
        }
    }
    assert!(!blank(BlockType::Paragraph, "$x$"));
    assert!(!blank(BlockType::Math, r"\frac{1}{"), "shown as it is");
    assert!(blank(BlockType::Math, "\t"));
    assert!(blank(BlockType::Code, "\n\n"));
}

/// Regression (issue 110): an empty formula of the model was set, and the line was a gap in the
/// Reinschrift and in the PDF.
#[test]
fn a_blank_reading_leaves_the_block_as_ink() {
    let strokes = vec![stroke(1, 100.0)];
    let hash = region(&strokes, &ids(&strokes), BlockType::Paragraph);
    for text in ["", " \n", "$$", "$ $ "] {
        let read = (hash, reading(text, "a", T0, vec![99]));
        let b = blocks(&strokes, &[read], &[]);
        assert_eq!(b[0].status, BlockStatus::Unreadable, "{text:?}");
        assert_eq!(exported(&b[0]), Content::Ink, "{text:?}");
    }
}

#[test]
fn a_type_correction_reads_the_block_as_a_formula() {
    let strokes = vec![stroke(1, 100.0), stroke(2, 100.0)];
    let all = ids(&strokes);
    let line = region(&strokes, &all, BlockType::Paragraph);
    let math = region(&strokes, &all, BlockType::Math);
    assert_ne!(line, math, "the kind is part of the region hash");
    let to_math = correction(
        1,
        CorrectionOp::Type {
            block_type: BlockType::Math,
        },
        &strokes,
        &all,
        line,
        T0,
    );
    let r = reading(r"\frac{1}{2}", "m", T0, vec![99]);
    let b = blocks(&strokes, &[(math, r)], std::slice::from_ref(&to_math));
    assert_eq!(b[0].block_type, BlockType::Math);
    assert_eq!(
        b[0].content,
        Content::Math {
            tex: r"\frac{1}{2}".into(),
            display: true
        }
    );
    assert_eq!(b[0].status, BlockStatus::Read);
    assert!(b[0].key.ends_with(":Math"));

    // A formula the converter rejects is a parse error and exports as ink.
    let bad = reading(r"\frac{1}{", "m", T0, vec![99]);
    let b = blocks(&strokes, &[(math, bad)], std::slice::from_ref(&to_math));
    assert_eq!(b[0].status, BlockStatus::ParseError);
    assert_eq!(b[0].content.source(), r"\frac{1}{");
    assert_eq!(exported(&b[0]), Content::Ink);

    // Sketches are not read: confirmed ink.
    let sketch = correction(
        2,
        CorrectionOp::Type {
            block_type: BlockType::Sketch,
        },
        &strokes,
        &all,
        line,
        T0 + 1,
    );
    let b = blocks(&strokes, &[], &[sketch]);
    assert_eq!(
        (b[0].status, &b[0].content),
        (BlockStatus::Confirmed, &Content::Ink)
    );
}

#[test]
fn a_ranked_model_beats_a_newer_one() {
    let strokes = vec![stroke(1, 100.0)];
    let all = ids(&strokes);
    let hash = region(&strokes, &all, BlockType::Paragraph);
    let readings = [
        (hash, reading("klein", "small", T0 + 50, vec![99])),
        (hash, reading("groß", "big", T0, vec![99])),
    ];
    let reader = ReaderView::default();
    let input = PageInput {
        page: page(),
        number: 1,
        background: None,
        strokes: &strokes,
        readings: &readings,
        corrections: &[],
    };
    let shown = |rank: &[&str]| {
        assemble_page(&input, &AnchorSegmenter, &settings(&reader, rank))[0]
            .block
            .content
            .source()
    };
    assert_eq!(shown(&[]), "klein", "unranked: the newest");
    assert_eq!(shown(&["big", "small"]), "groß");
}

#[test]
fn the_reader_marks_blocks_it_reads_or_gave_up_on() {
    let strokes = vec![stroke(1, 100.0)];
    let hash = region(&strokes, &ids(&strokes), BlockType::Paragraph);
    let input = PageInput {
        page: page(),
        number: 1,
        background: None,
        strokes: &strokes,
        readings: &[],
        corrections: &[],
    };
    let mut reader = ReaderView::default();
    reader.reading.insert(hash);
    let b = assemble_page(&input, &AnchorSegmenter, &settings(&reader, &[]));
    assert_eq!(b[0].block.status, BlockStatus::Reading);
    let mut reader = ReaderView::default();
    reader.unreadable.insert(hash);
    let b = assemble_page(&input, &AnchorSegmenter, &settings(&reader, &[]));
    assert_eq!(b[0].block.status, BlockStatus::Unreadable);
}

#[test]
fn a_document_has_its_pages_in_order_with_the_slide_first() {
    let strokes = vec![stroke(1, 100.0)];
    let others = vec![stroke(5, 100.0)];
    let bg = PageBackground {
        blob: Hash::of(b"%PDF"),
        page: 2,
        rect: PageRect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 562.5,
        },
    };
    let reader = ReaderView::default();
    let first = PageInput {
        page: DocId(Id::from_u128(1)),
        number: 1,
        background: Some(&bg),
        strokes: &strokes,
        readings: &[],
        corrections: &[],
    };
    let second = PageInput {
        page: DocId(Id::from_u128(2)),
        number: 2,
        background: None,
        strokes: &others,
        readings: &[],
        corrections: &[],
    };
    let doc = assemble(
        DocCourse {
            id: DocId(Id::from_u128(9)),
            title: "Analysis".into(),
        },
        DocSection {
            id: SectionId(Id::from_u128(8)),
            kind: SectionKind::Lecture,
            number: 2,
            date: T0,
        },
        &[second, first],
        &AnchorSegmenter,
        &settings(&reader, &[]),
    );
    let kinds: Vec<(u32, BlockStatus, bool)> = doc
        .blocks
        .iter()
        .map(|b| {
            (
                b.page_number,
                b.status,
                matches!(b.content, Content::Slide { .. }),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (1, BlockStatus::Confirmed, true),
            (1, BlockStatus::Unread, false),
            (2, BlockStatus::Unread, false)
        ]
    );
    assert!(doc.blocks[0].strokes.is_empty() && doc.blocks[0].region.is_none());
    let keys: std::collections::BTreeSet<&str> =
        doc.blocks.iter().map(|b| b.key.as_str()).collect();
    assert_eq!(keys.len(), 3, "keys are unique");
}

#[test]
fn text_splits_at_unescaped_dollars() {
    assert_eq!(
        parse_text(r"Sei $x$ und \$5"),
        Some(vec![
            Inline::Text {
                text: "Sei ".into()
            },
            Inline::Math { tex: "x".into() },
            Inline::Text {
                text: r" und \$5".into()
            },
        ])
    );
    assert_eq!(parse_text("a $b"), None);
    let src = r"Es gilt $a^2+b^2=c^2$, also \$ bleibt.";
    let content = Content::Text {
        inlines: parse_text(src).unwrap(),
    };
    assert_eq!(content.source(), src, "the source survives the split");
}

proptest! {
    /// An unconfirmed uncertain reading never exports as a formula, and neither does a stale
    /// correction; whatever order the readings and corrections come in, the result is the same.
    #[test]
    fn unchecked_readings_never_export_as_typeset(
        tok in proptest::collection::vec(0u8..=100, 0..6),
        conf in 0u8..=100,
        fix in proptest::option::of((any::<bool>(), 0u64..20)),
        kind in prop_oneof![Just(BlockType::Math), Just(BlockType::Paragraph)],
        reversed in any::<bool>(),
    ) {
        let strokes = vec![stroke(1, 100.0), stroke(2, 100.0)];
        let all = ids(&strokes);
        let line = region(&strokes, &all, BlockType::Paragraph);
        let hash = region(&strokes, &all, kind);
        let mut r = reading(r"x^2 + y", "m", T0, tok);
        r.conf = conf;
        let readings = vec![(hash, r.clone()), (hash, reading("z", "n", T0 - 1, vec![10]))];
        let mut corrections = vec![correction(
            1,
            CorrectionOp::Type { block_type: kind },
            &strokes,
            &all,
            line,
            T0,
        )];
        if let Some((current, at)) = fix {
            let anchor_hash = if current { hash } else { RegionHash([7; 16]) };
            corrections.push(correction(
                2,
                CorrectionOp::Reading { text: "y".into() },
                &strokes,
                &all,
                anchor_hash,
                T0 + at,
            ));
        }
        let b = blocks(&strokes, &readings, &corrections);
        let mut rr = readings.clone();
        let mut cc = corrections.clone();
        if reversed {
            rr.reverse();
            cc.reverse();
        }
        prop_assert_eq!(&b, &blocks(&strokes, &rr, &cc));
        prop_assert_eq!(b.len(), 1);
        let block = &b[0];
        let typeset = !matches!(exported(block), Content::Ink);
        match fix {
            Some((true, _)) => prop_assert!(typeset && block.status == BlockStatus::Confirmed),
            Some((false, _)) => prop_assert!(!typeset && block.status == BlockStatus::Stale),
            None if r.is_uncertain() => {
                prop_assert_eq!(block.status, BlockStatus::Uncertain);
                prop_assert!(!typeset);
            }
            None => prop_assert!(typeset && block.status == BlockStatus::Read),
        }
        if typeset {
            prop_assert!(block.status.exports_typeset());
        }
    }
}

/// Review of the first build: once every stroke of a corrected block was erased, its
/// correction moved onto the rest of the page by the box fallback.
#[test]
fn a_correction_without_strokes_attaches_to_nothing() {
    let strokes = vec![stroke(1, 100.0), stroke(2, 100.0), stroke(3, 300.0)];
    let two = vec![sid(1), sid(2)];
    let hash = region(&strokes, &two, BlockType::Paragraph);
    let fix = correction(
        1,
        CorrectionOp::Type {
            block_type: BlockType::Math,
        },
        &strokes,
        &two,
        hash,
        T0,
    );
    let mut covering = fix.clone();
    covering.1.anchor.bbox = PageRect {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 1000.0,
    };
    let rest = vec![stroke(3, 300.0)];
    for c in [fix, covering] {
        let b = blocks(&rest, &[], std::slice::from_ref(&c));
        assert_eq!(b.len(), 1);
        assert_eq!(
            (b[0].block_type, b[0].status),
            (BlockType::Paragraph, BlockStatus::Unread)
        );
    }
}

/// Review of the first build: the anchor of a block of more than 4096 strokes keeps the
/// smallest ones, and the block split in two and went stale at once.
#[test]
fn a_block_larger_than_its_anchor_stays_whole() {
    let strokes: Vec<InkStroke> = (1..=4100).map(|n| stroke(n, 100.0)).collect();
    let all = ids(&strokes);
    let hash = region(&strokes, &all, BlockType::Paragraph);
    let fix = correction(
        1,
        CorrectionOp::Reading {
            text: "lang".into(),
        },
        &strokes,
        &all,
        hash,
        T0,
    );
    assert_eq!(fix.1.anchor.strokes.len(), 4096);
    let b = blocks(&strokes, &[], &[fix]);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].strokes.len(), 4100);
    assert_eq!(b[0].status, BlockStatus::Confirmed);
}

/// One paragraph line per stroke; the lines listed in `on` go on with the paragraph above.
struct Lines {
    on: Vec<StrokeId>,
}

impl Segmenter for Lines {
    fn segment(
        &self,
        strokes: &[InkStroke],
        _corrections: &[(CorrectionId, Correction)],
    ) -> Vec<Segment> {
        strokes
            .iter()
            .map(|s| Segment {
                strokes: vec![s.id],
                block_type: BlockType::Paragraph,
                starts_paragraph: !self.on.contains(&s.id),
                signs: Default::default(),
            })
            .collect()
    }
}

/// Issue 74: handwritten lines of one paragraph are marked, so the panel and the writers set
/// them as one paragraph instead of breaking after every line.
#[test]
fn lines_of_one_paragraph_flow_together() {
    let strokes: Vec<InkStroke> = (1..=4).map(|n| stroke(n, 100.0 * n as f32)).collect();
    let lines = Lines {
        on: vec![sid(2), sid(4)],
    };
    let reader = ReaderView::default();
    let cut = |readings: &[(RegionHash, ReadingV1)], corrections: &[(CorrectionId, Correction)]| {
        let input = PageInput {
            page: page(),
            number: 1,
            background: None,
            strokes: &strokes,
            readings,
            corrections,
        };
        assemble_page(&input, &lines, &settings(&reader, &[]))
            .into_iter()
            .map(|a| a.block)
            .collect::<Vec<_>>()
    };
    let b = cut(&[], &[]);
    assert_eq!(
        b.iter().map(|b| b.continues).collect::<Vec<_>>(),
        [None, Some(true), None, Some(true)]
    );
    // Ink does not flow: a line that is not typeset keeps its place.
    assert!(!flows_on(&b[0], &b[1]));

    // Both lines read: one paragraph. An unchecked one stays apart, as it exports as ink.
    let hash = |n: u64| region(&strokes, &[sid(n)], BlockType::Paragraph);
    let sure = |n: u64| (hash(n), reading("Zeile", "m", T0, vec![99]));
    let unsure = |n: u64| (hash(n), reading("Zeile", "m", T0, vec![40]));
    let b = cut(&[sure(1), sure(2), sure(3), unsure(4)], &[]);
    assert!(flows_on(&b[0], &b[1]));
    assert!(!flows_on(&b[1], &b[2]), "the third line starts a paragraph");
    assert!(!flows_on(&b[2], &b[3]), "an unchecked line exports as ink");

    // The line above became a heading: nothing goes on with a heading.
    let heading = correction(
        1,
        CorrectionOp::Type {
            block_type: BlockType::Heading,
        },
        &strokes,
        &[sid(1)],
        hash(1),
        T0,
    );
    let b = cut(&[], &[heading]);
    assert_eq!(b[0].block_type, BlockType::Heading);
    assert_eq!(b[1].continues, None);
    assert_eq!(b[3].continues, Some(true));

    // A block the anchors cut, or a slide, never goes on with anything.
    assert!(
        blocks(&strokes, &[], &[])
            .iter()
            .all(|b| b.continues.is_none())
    );
}
