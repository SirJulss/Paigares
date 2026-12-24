//! `typeset.get` and the `reading.*` commands on real pages (`docs/api/test3.md` §2 and §3):
//! readings that arrive by sync, corrections with undo, the same correction across a course,
//! and `readings_changed`.

mod support;

use std::sync::{Arc, Mutex};

use paigares_core::{BackingError, Core, Options, Request};
use paigares_doc::loro::{ExportMode, LoroDoc};
use paigares_doc::{ensure_peer, page};
use paigares_model::ast::{Block, BlockStatus, Content, Doc, TypesetGet};
use paigares_model::ops::*;
use paigares_model::pdf::{PdfImport, PdfPageSize};
use paigares_model::reading::{
    Alt, BlockAt, READING_TEXT_MAX, READING_VERSION, ReadBy, ReadingAccept, ReadingCorrect,
    ReadingCorrectSame, ReadingCorrected, ReadingCorrectedSame, ReadingSetType, ReadingV1,
    RegionHash,
};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{
    BlockType, CoreRole, DocId, ErrorCode, Lang, RegionKind, SectionId, SessionId, StrokeId,
};
use paigares_sync::{Imported, Source, VersionVector};
use paigares_testkit::Rng;
use support::{World, key};

fn typeset(w: &World, course: DocId, section: SectionId) -> Doc {
    w.core.run(&TypesetGet { course, section }, None).unwrap()
}

fn reading(text: &str, tok: Vec<u8>, at: u64) -> ReadingV1 {
    ReadingV1 {
        v: READING_VERSION,
        text: text.to_owned(),
        conf: 90,
        tok,
        alts: vec![Alt {
            text: format!("{text}?"),
            conf: 30,
        }],
        model: "qwen3-vl-2b-q4".to_owned(),
        prompt: 1,
        kernel: 1,
        kind: RegionKind::Line,
        lang: Lang::De,
        by: ReadBy::Server,
        at,
        ms: 1800,
    }
}

/// Stores a reading of `region` on the page as another device would: by sync.
fn read_by_sync(w: &World, page_id: DocId, region: RegionHash, r: &ReadingV1) {
    let bytes = w
        .core
        .replicas()
        .export(page_id, &VersionVector::default())
        .unwrap();
    let other = LoroDoc::new();
    other.import(&bytes).unwrap();
    let base = other.oplog_vv();
    other.set_peer_id(777).unwrap();
    ensure_peer(&other, w.core.account().user, w.id()).unwrap();
    page::put_reading(&other, region, r).unwrap();
    other.commit();
    let update = other.export(ExportMode::updates(&base)).unwrap();
    assert_eq!(
        w.core.sync_import(page_id, &update),
        Imported::Applied { changed: true }
    );
}

fn events(w: &World, course: DocId) -> Arc<Mutex<Vec<Event>>> {
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = seen.clone();
    w.core
        .subscribe(
            vec![Topic::Course { course }],
            None,
            Box::new(move |e| sink.lock().unwrap().push(e.clone())),
        )
        .unwrap();
    seen
}

fn readings_changed(seen: &Arc<Mutex<Vec<Event>>>) -> Vec<(DocId, Option<SessionId>)> {
    seen.lock()
        .unwrap()
        .drain(..)
        .filter_map(|e| match e {
            Event::ReadingsChanged { page, session, .. } => Some((page, session)),
            _ => None,
        })
        .collect()
}

fn only(doc: &Doc) -> &Block {
    assert_eq!(doc.blocks.len(), 1, "{:#?}", doc.blocks);
    &doc.blocks[0]
}

#[test]
fn a_page_is_ink_until_a_reading_arrives() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Theoretische Informatik");
    let empty = typeset(&w, c.course, c.section);
    assert_eq!(empty.course.title, "Theoretische Informatik");
    assert_eq!(empty.section.number, 1);
    assert!(empty.blocks.is_empty(), "Noch nichts zu lesen");

    let a = w.write(s, c.page);
    let b = w.write(s, c.page);
    let doc = typeset(&w, c.course, c.section);
    let block = only(&doc).clone();
    assert_eq!(block.strokes, [a, b]);
    assert_eq!(
        (block.status, &block.content, block.page, block.page_number),
        (BlockStatus::Unread, &Content::Ink, c.page, 1)
    );
    assert_eq!(
        typeset(&w, c.course, c.section),
        doc,
        "the same ink, the same document"
    );

    let seen = events(&w, c.course);
    read_by_sync(
        &w,
        c.page,
        block.region.unwrap(),
        &reading("Sei $x > 0$.", vec![99, 98], 5),
    );
    assert_eq!(readings_changed(&seen), [(c.page, None)]);
    let read = typeset(&w, c.course, c.section);
    let block = only(&read);
    assert_eq!(block.status, BlockStatus::Read);
    assert_eq!(block.content.source(), "Sei $x > 0$.");
    assert_eq!(block.tok_conf, [99, 98]);
    assert_eq!(
        block.origin.as_ref().unwrap().model.as_deref(),
        Some("qwen3-vl-2b-q4")
    );

    let e = w
        .core
        .run(
            &TypesetGet {
                course: c.course,
                section: SectionId(w.id()),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.section_not_found")
    );
    let e = w
        .core
        .run(
            &TypesetGet {
                course: DocId(w.id()),
                section: c.section,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.course_not_found");
}

#[test]
fn accepting_confirms_what_the_person_saw_with_undo() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let region = only(&typeset(&w, c.course, c.section)).region.unwrap();
    read_by_sync(&w, c.page, region, &reading("Satz 3", vec![99, 40], 5));
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(block.status, BlockStatus::Uncertain);

    let accept = |text: &str| {
        w.core.run(
            &ReadingAccept {
                session: s,
                page: c.page,
                anchor: a,
                text: text.to_owned(),
                others: vec![],
            },
            None,
        )
    };
    let e = accept("Satz 2").unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.reading_changed")
    );
    let seen = events(&w, c.course);
    let applied = accept("Satz 3").unwrap();
    assert!(applied.undo.can_undo);
    assert_eq!(readings_changed(&seen), [(c.page, Some(s))]);
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(block.status, BlockStatus::Confirmed);
    assert_eq!(block.content.source(), "Satz 3");
    assert!(block.origin.unwrap().corrected);
    // Accepting again changes nothing.
    accept("Satz 3").unwrap();
    assert_eq!(page_corrections(&w, c.page), 1);

    let undone = w.undo(s);
    assert!(undone.applied);
    assert!(matches!(undone.location, Some(Location::Page { page, .. }) if page == c.page));
    assert_eq!(readings_changed(&seen), [(c.page, Some(s))]);
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::Uncertain
    );
    w.redo(s);
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::Confirmed
    );
}

fn page_corrections(w: &World, page_id: DocId) -> usize {
    let bytes = w
        .core
        .replicas()
        .export(page_id, &VersionVector::default())
        .unwrap();
    let doc = LoroDoc::new();
    doc.import(&bytes).unwrap();
    page::corrections(&doc).len()
}

#[test]
fn commands_name_a_block_by_one_of_its_strokes() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let accept = |anchor, page_id| {
        w.core
            .run(
                &ReadingAccept {
                    session: s,
                    page: page_id,
                    anchor,
                    text: String::new(),
                    others: vec![],
                },
                None,
            )
            .unwrap_err()
    };
    let e = accept(a, c.page);
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.reading_missing"),
        "unread: nothing to confirm"
    );
    let e = accept(paigares_model::StrokeId(w.id()), c.page);
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.block_not_found")
    );
    let e = accept(a, DocId(w.id()));
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.page_not_found")
    );
    let e = w
        .core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor: a,
                text: "x".repeat(READING_TEXT_MAX + 1),
                others: vec![],
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.reading_too_long")
    );
}

#[test]
fn a_correction_stays_shown_and_goes_stale_when_its_ink_changes() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let b = w.write(s, c.page);
    let region = only(&typeset(&w, c.course, c.section)).region.unwrap();
    let fixed: ReadingCorrected = w
        .core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor: b,
                text: r"\frac{1}{2}".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    assert_eq!(fixed.same_count, 0);
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(block.status, BlockStatus::Confirmed);
    assert_eq!(block.content.source(), r"\frac{1}{2}");

    // A reading made afterwards does not replace it: no machine overwrites a correction.
    read_by_sync(
        &w,
        c.page,
        region,
        &reading("1/2", vec![99], 9_999_999_999_999),
    );
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).content.source(),
        r"\frac{1}{2}"
    );

    // New ink further down is a block of its own; the corrected block keeps its strokes.
    let r = w.stroke(100.0, 600.0);
    let later = r.id;
    w.add(s, c.page, vec![r]).unwrap();
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(doc.blocks.len(), 2);
    let corrected = doc.blocks.iter().find(|x| x.strokes == [a, b]).unwrap();
    assert_eq!(corrected.status, BlockStatus::Confirmed);
    assert!(doc.blocks.iter().any(|x| x.strokes == [later]));

    // A stroke of the block is erased: the correction stays, marked stale.
    w.erase(s, c.page, vec![a], vec![]).unwrap();
    let doc = typeset(&w, c.course, c.section);
    let stale = doc.blocks.iter().find(|x| x.strokes == [b]).unwrap();
    assert_eq!(stale.status, BlockStatus::Stale);
    assert_eq!(stale.content.source(), r"\frac{1}{2}");
    assert_eq!(doc.to_check(), 1);
    // Accepting settles it for the ink as it is.
    w.core
        .run(
            &ReadingAccept {
                session: s,
                page: c.page,
                anchor: b,
                text: r"\frac{1}{2}".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    let doc = typeset(&w, c.course, c.section);
    let settled = doc.blocks.iter().find(|x| x.strokes == [b]).unwrap();
    assert_eq!(settled.status, BlockStatus::Confirmed);
}

#[test]
fn reading_as_another_type_changes_the_block_and_its_reading() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Lineare Algebra");
    let a = w.write(s, c.page);
    let set = |block_type| {
        w.core.run(
            &ReadingSetType {
                session: s,
                page: c.page,
                anchor: a,
                block_type,
            },
            None,
        )
    };
    let line = only(&typeset(&w, c.course, c.section)).region.unwrap();
    set(BlockType::Math).unwrap();
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(block.block_type, BlockType::Math);
    assert_ne!(block.region.unwrap(), line, "read as a formula now");
    read_by_sync(
        &w,
        c.page,
        block.region.unwrap(),
        &reading(r"A^{-1}", vec![99], 7),
    );
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).content,
        Content::Math {
            tex: r"A^{-1}".into(),
            display: true
        }
    );
    let e = set(BlockType::Unknown).unwrap_err();
    assert_eq!(e.code, ErrorCode::BadRequest);
    w.undo(s);
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).block_type,
        BlockType::Paragraph
    );
}

#[test]
fn the_same_misreading_is_corrected_across_the_course_in_one_step() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let first = w.write(s, c.page);
    let second: SectionCreated = w
        .core
        .run(
            &SectionCreate {
                session: s,
                id: SectionId(w.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    w.write(s, second.page);
    let wrong = reading(r"$\epsilon$-Umgebung", vec![99], 3);
    for (page_id, section) in [(c.page, c.section), (second.page, second.section.id)] {
        let region = only(&typeset(&w, c.course, section)).region.unwrap();
        read_by_sync(&w, page_id, region, &wrong);
    }
    let fixed: ReadingCorrected = w
        .core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor: first,
                text: r"$\varepsilon$-Umgebung".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    assert_eq!(fixed.same_count, 1);
    let same: ReadingCorrectedSame = w
        .core
        .run(
            &ReadingCorrectSame {
                session: s,
                page: c.page,
                anchor: first,
            },
            None,
        )
        .unwrap();
    assert_eq!(same.count, 1);
    let other = only(&typeset(&w, c.course, second.section.id)).clone();
    assert_eq!(other.status, BlockStatus::Confirmed);
    assert_eq!(other.content.source(), r"$\varepsilon$-Umgebung");
    // Once more: nothing left to fix.
    let again: ReadingCorrectedSame = w
        .core
        .run(
            &ReadingCorrectSame {
                session: s,
                page: c.page,
                anchor: first,
            },
            None,
        )
        .unwrap();
    assert_eq!(again.count, 0);
    // One undo step takes back every block it fixed.
    w.undo(s);
    assert_eq!(
        only(&typeset(&w, c.course, second.section.id)).status,
        BlockStatus::Read
    );
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::Confirmed
    );
}

/// Regression (issue 110): an entry of "Zu prüfen" that stands for several blocks was decided
/// block by block, so Rückgängig took as many presses to take one tap back.
#[test]
fn a_decision_for_several_blocks_is_one_undo_step() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let mut at = vec![BlockAt {
        page: c.page,
        anchor: w.write(s, c.page),
    }];
    let mut sections = vec![c.section];
    for _ in 0..3 {
        let more: SectionCreated = w
            .core
            .run(
                &SectionCreate {
                    session: s,
                    id: SectionId(w.id()),
                    course: c.course,
                },
                None,
            )
            .unwrap();
        at.push(BlockAt {
            page: more.page,
            anchor: w.write(s, more.page),
        });
        sections.push(more.section.id);
    }
    for (at, section) in at.iter().zip(&sections) {
        let region = only(&typeset(&w, c.course, *section)).region.unwrap();
        read_by_sync(&w, at.page, region, &reading("Satz 3", vec![99, 40], 5));
    }
    let shown = |w: &World| -> Vec<(BlockStatus, String)> {
        sections
            .iter()
            .map(|section| {
                let doc = typeset(w, c.course, *section);
                (only(&doc).status, only(&doc).content.source())
            })
            .collect()
    };
    let unsure = vec![(BlockStatus::Uncertain, "Satz 3".to_owned()); 4];
    assert_eq!(shown(&w), unsure);
    let mut confirmed = unsure.clone();
    for block in &mut confirmed[..3] {
        block.0 = BlockStatus::Confirmed;
    }

    // The block itself among the others counts once.
    let accept = |others: &[BlockAt]| {
        w.core.run(
            &ReadingAccept {
                session: s,
                page: at[0].page,
                anchor: at[0].anchor,
                text: "Satz 3".into(),
                others: others.to_vec(),
            },
            None,
        )
    };
    accept(&at[..3]).unwrap();
    assert_eq!(shown(&w), confirmed);
    w.undo(s);
    assert_eq!(shown(&w), unsure, "one press takes the tap back");

    // Three of the four are corrected; the fourth is what the course still has.
    let correct = |others: &[BlockAt]| -> Result<ReadingCorrected, _> {
        w.core.run(
            &ReadingCorrect {
                session: s,
                page: at[0].page,
                anchor: at[0].anchor,
                text: "Satz 8".into(),
                others: others.to_vec(),
            },
            None,
        )
    };
    assert_eq!(correct(&at[1..3]).unwrap().same_count, 1);
    for block in &mut confirmed[..3] {
        block.1 = "Satz 8".into();
    }
    assert_eq!(shown(&w), confirmed);
    w.undo(s);
    assert_eq!(shown(&w), unsure);

    // One of them reads otherwise by now: none is confirmed.
    let region = only(&typeset(&w, c.course, sections[2])).region.unwrap();
    read_by_sync(&w, at[2].page, region, &reading("Satz 5", vec![99, 40], 9));
    let before = shown(&w);
    assert_eq!(before[2].1, "Satz 5");
    assert_eq!(key(&accept(&at[1..]).unwrap_err()), "error.reading_changed");
    let gone = BlockAt {
        page: at[1].page,
        anchor: at[0].anchor,
    };
    assert_eq!(
        key(&correct(&[at[1], gone]).unwrap_err()),
        "error.block_not_found"
    );
    assert_eq!(shown(&w), before, "all of them or none");
}

/// Review of the first build: a reading that cannot be typeset could be confirmed as it is,
/// and then exported as a broken formula.
#[test]
fn a_reading_that_cannot_be_typeset_is_not_confirmed() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    w.core
        .run(
            &ReadingSetType {
                session: s,
                page: c.page,
                anchor: a,
                block_type: BlockType::Math,
            },
            None,
        )
        .unwrap();
    let region = only(&typeset(&w, c.course, c.section)).region.unwrap();
    read_by_sync(&w, c.page, region, &reading(r"\frac{1}{", vec![99], 5));
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::ParseError
    );
    let e = w
        .core
        .run(
            &ReadingAccept {
                session: s,
                page: c.page,
                anchor: a,
                text: r"\frac{1}{".into(),
                others: vec![],
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::Conflict, "error.reading_missing")
    );
}

/// Review of the first build: the same correction was written into blocks of another kind,
/// where it cannot be typeset.
#[test]
fn the_same_correction_stays_within_its_kind() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let text = w.write(s, c.page);
    let second: SectionCreated = w
        .core
        .run(
            &SectionCreate {
                session: s,
                id: SectionId(w.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    let formula = w.write(s, second.page);
    w.core
        .run(
            &ReadingSetType {
                session: s,
                page: second.page,
                anchor: formula,
                block_type: BlockType::Math,
            },
            None,
        )
        .unwrap();
    for (page_id, section) in [(c.page, c.section), (second.page, second.section.id)] {
        let region = only(&typeset(&w, c.course, section)).region.unwrap();
        read_by_sync(&w, page_id, region, &reading("x", vec![99], 3));
    }
    let fixed: ReadingCorrected = w
        .core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor: text,
                text: "$x^2$".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    assert_eq!(fixed.same_count, 0);
    let same: ReadingCorrectedSame = w
        .core
        .run(
            &ReadingCorrectSame {
                session: s,
                page: c.page,
                anchor: text,
            },
            None,
        )
        .unwrap();
    assert_eq!(same.count, 0);
    assert_eq!(
        only(&typeset(&w, c.course, second.section.id)).status,
        BlockStatus::Read
    );
}

/// Review of the first build: a correction from a device whose clock runs ahead kept winning
/// after its anchor stroke was erased, so accepting a stale block never settled it.
#[test]
fn accepting_settles_a_stale_block_whatever_the_other_clock_said() {
    use paigares_model::ops::PageRect;
    use paigares_model::reading::{Anchor, Correction, CorrectionOp};
    use paigares_model::{CorrectionId, UserId};

    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let b = w.write(s, c.page);
    let block = only(&typeset(&w, c.course, c.section)).clone();
    // The other device corrects the block with a clock an hour ahead.
    let bytes = w
        .core
        .replicas()
        .export(c.page, &VersionVector::default())
        .unwrap();
    let other = LoroDoc::new();
    other.import(&bytes).unwrap();
    let base = other.oplog_vv();
    other.set_peer_id(778).unwrap();
    ensure_peer(&other, w.core.account().user, w.id()).unwrap();
    let ahead = Correction {
        op: CorrectionOp::Reading { text: "y".into() },
        anchor: Anchor::new(
            block.strokes.clone(),
            PageRect {
                x: block.bbox.x,
                y: block.bbox.y,
                w: block.bbox.w,
                h: block.bbox.h,
            },
            block.region.unwrap(),
        ),
        by: UserId(w.id()),
        at: support::START_MS + 3_600_000,
    };
    page::put_correction(&other, CorrectionId(w.id()), &ahead).unwrap();
    other.commit();
    let update = other.export(ExportMode::updates(&base)).unwrap();
    assert_eq!(
        w.core.sync_import(c.page, &update),
        Imported::Applied { changed: true }
    );
    w.erase(s, c.page, vec![a], vec![]).unwrap();
    let stale = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(
        (stale.status, stale.strokes.as_slice()),
        (BlockStatus::Stale, &[b][..])
    );
    w.core
        .run(
            &ReadingAccept {
                session: s,
                page: c.page,
                anchor: b,
                text: "y".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::Confirmed
    );
}

fn correct(w: &World, s: SessionId, c: &CourseCreated, anchor: StrokeId, text: &str) -> Refused {
    w.core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor,
                text: text.into(),
                others: vec![],
            },
            None,
        )
        .map(|_| ())
        .map_err(|e| (e.code, key(&e).to_owned()))
}

type Refused = Result<(), (ErrorCode, String)>;

fn refused(code: ErrorCode, key: &str) -> Refused {
    Err((code, key.to_owned()))
}

/// Review of the panel, finding 4: an empty source was saved as a confirmed correction. The
/// block showed nothing and its handwriting was missing from both exports.
#[test]
fn a_correction_without_a_text_is_refused() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    for text in ["", " ", "\t\n \u{a0}", "$$", " $ $ "] {
        assert_eq!(
            correct(&w, s, &c, a, text),
            refused(ErrorCode::BadRequest, "error.reading_empty"),
            "{text:?}"
        );
    }
    assert_eq!(page_corrections(&w, c.page), 0);
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).status,
        BlockStatus::Unread
    );
    // The text that was there stays.
    correct(&w, s, &c, a, "x").unwrap();
    correct(&w, s, &c, a, " ").unwrap_err();
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(
        (block.status, block.content.source().as_str()),
        (BlockStatus::Confirmed, "x")
    );
}

/// Review of the panel, finding 5: a correction of a drawing or a rule was stored, answered as
/// done and never shown.
#[test]
fn a_drawing_takes_no_text_until_it_is_read_as_something_else() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let read_as = |block_type| {
        w.core
            .run(
                &ReadingSetType {
                    session: s,
                    page: c.page,
                    anchor: a,
                    block_type,
                },
                None,
            )
            .unwrap();
    };
    for block_type in [BlockType::Sketch, BlockType::Rule, BlockType::Graph] {
        read_as(block_type);
        let before = page_corrections(&w, c.page);
        let no_text = refused(ErrorCode::Conflict, "error.reading_no_text");
        assert_eq!(correct(&w, s, &c, a, "x"), no_text, "{block_type:?}");
        for text in ["", "x"] {
            let accepted = w.core.run(
                &ReadingAccept {
                    session: s,
                    page: c.page,
                    anchor: a,
                    text: text.into(),
                    others: vec![],
                },
                None,
            );
            let accepted = accepted
                .map(|_| ())
                .map_err(|e| (e.code, key(&e).to_owned()));
            assert_eq!(accepted, no_text, "{block_type:?}");
        }
        assert_eq!(page_corrections(&w, c.page), before);
        assert_eq!(
            only(&typeset(&w, c.course, c.section)).content,
            Content::Ink
        );
    }
    read_as(BlockType::Paragraph);
    correct(&w, s, &c, a, "x").unwrap();
    assert_eq!(
        only(&typeset(&w, c.course, c.section)).content.source(),
        "x"
    );
}

/// Finding 4 again, for a correction that is stored already: the block shows its handwriting,
/// offers what the reader read, and gives its emptiness to no other block of the course.
#[test]
fn a_stored_correction_without_a_text_leaves_the_block_as_ink() {
    use paigares_model::reading::CorrectionOp;

    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    let region = only(&typeset(&w, c.course, c.section)).region.unwrap();
    read_by_sync(&w, c.page, region, &reading("Beweis", vec![99], 5));
    let blank = CorrectionOp::Reading { text: "\n".into() };
    support::correct_elsewhere(&w, c.course, c.section, blank);
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(
        (block.status, &block.content),
        (BlockStatus::Confirmed, &Content::Ink)
    );
    assert_eq!(block.alts[0].text, "Beweis");

    // Another page with the same reading.
    let second: SectionCreated = w
        .core
        .run(
            &SectionCreate {
                session: s,
                id: SectionId(w.id()),
                course: c.course,
            },
            None,
        )
        .unwrap();
    w.write(s, second.page);
    let region = only(&typeset(&w, c.course, second.section.id))
        .region
        .unwrap();
    read_by_sync(&w, second.page, region, &reading("Beweis", vec![99], 5));
    let same: ReadingCorrectedSame = w
        .core
        .run(
            &ReadingCorrectSame {
                session: s,
                page: c.page,
                anchor: a,
            },
            None,
        )
        .unwrap();
    assert_eq!(same.count, 0);

    // The person takes the reader's text after all.
    correct(&w, s, &c, a, "Beweis").unwrap();
    let block = only(&typeset(&w, c.course, c.section)).clone();
    assert_eq!(
        (block.status, block.content.source().as_str()),
        (BlockStatus::Confirmed, "Beweis")
    );
}

/// The core keeps the blocks of a page while it is in memory. What they show of the course, the
/// page's number and its slide, changes without a stroke on the page.
#[test]
fn a_page_shows_its_new_number_and_slide_without_new_ink() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Algorithmen");
    let slides = |doc: &Doc| {
        doc.blocks
            .iter()
            .filter(|b| matches!(b.content, Content::Slide { .. }))
            .count()
    };
    assert_eq!(slides(&typeset(&w, c.course, c.section)), 0);
    // A slide goes onto the blank first page.
    let path = dir.path().join("Folie.pdf");
    std::fs::write(
        &path,
        paigares_import_v03::synth::tiny_pdf(&[(960, 540), (960, 540)]),
    )
    .unwrap();
    let token = w.core.grant_file(path, "main");
    w.core
        .run_as(
            "main",
            &PdfImport {
                session: s,
                course: c.course,
                section: c.section,
                new_lecture: false,
                token,
                pages: vec![PdfPageSize { w: 960.0, h: 540.0 }; 2],
            },
            None,
        )
        .unwrap();
    assert_eq!(slides(&typeset(&w, c.course, c.section)), 2);
    let pages = w.pages(c.course, c.section).pages;
    let numbers = |doc: &Doc| {
        doc.blocks
            .iter()
            .map(|b| (b.page, b.page_number))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        numbers(&typeset(&w, c.course, c.section)),
        [(pages[0].id, 1), (pages[1].id, 2)]
    );
    // The first page goes to the trash: the second is page 1 from now on.
    let _: Applied = w
        .core
        .run(
            &PageTrash {
                session: s,
                page: pages[0].id,
            },
            None,
        )
        .unwrap();
    assert_eq!(
        numbers(&typeset(&w, c.course, c.section)),
        [(pages[1].id, 1)]
    );
}

/// A lecture of more pages than stay in memory: the panel asks for all of it after every pause,
/// and only the page that changed is read again.
#[test]
fn a_lecture_longer_than_memory_is_not_read_again() {
    let w = World::with(Options {
        max_loaded_pages: 4,
        ..Options::default()
    });
    let s = w.session();
    let c = w.course(s, "Analysis");
    let new = Some(NewPage {
        course: c.course,
        section: c.section,
    });
    let pages: Vec<DocId> = (0..12)
        .map(|_| {
            let page = DocId(w.id());
            w.add_to(s, page, new, vec![w.stroke(100.0, 200.0)])
                .unwrap();
            page
        })
        .collect();
    let first = typeset(&w, c.course, c.section);
    assert_eq!(first.blocks.len(), 12);

    let loads = w.backing.loads();
    assert_eq!(typeset(&w, c.course, c.section), first);
    assert_eq!(w.backing.loads(), loads, "nothing changed");

    w.add(s, pages[0], vec![w.stroke(100.0, 700.0)]).unwrap();
    assert_eq!(typeset(&w, c.course, c.section).blocks.len(), 13);
    assert!(w.backing.loads() <= loads + 1, "only the page written on");
}

/// Whatever happens to a lecture, what the panel gets is what an engine that kept nothing makes
/// of the same storage. Three pages stay in memory of up to eight.
#[test]
fn kept_blocks_are_those_of_the_stored_pages() {
    let options = Options {
        max_loaded_pages: 3,
        ..Options::default()
    };
    for seed in 0..12 {
        let w = World::with(options);
        let mut rng = Rng::new(seed);
        let s = w.session();
        let c = w.course(s, "Analysis");
        let new = Some(NewPage {
            course: c.course,
            section: c.section,
        });
        let mut pages: Vec<DocId> = Vec::new();
        for step in 0..60 {
            let pick = |rng: &mut Rng, of: usize| (rng.next_u64() % of as u64) as usize;
            let what = pick(&mut rng, 10);
            let y = 100.0 + 90.0 * pick(&mut rng, 12) as f64;
            if pages.is_empty() || (what == 0 && pages.len() < 8) {
                let page = DocId(w.id());
                if w.add_to(s, page, new, vec![w.stroke(100.0, y)]).is_ok() {
                    pages.push(page);
                }
                continue;
            }
            let page = pages[pick(&mut rng, pages.len())];
            // Pages an undo took away answer an error; the lecture is compared all the same.
            let ids = w
                .core
                .ink(&InkPage { page })
                .map(|b| b.records.iter().map(|r| r.id).collect::<Vec<_>>())
                .unwrap_or_default();
            match what {
                0..=3 => {
                    let _ = w.add(s, page, vec![w.stroke(100.0, y)]);
                }
                4 if !ids.is_empty() => {
                    let one = ids[pick(&mut rng, ids.len())];
                    w.erase(s, page, vec![one], Vec::new()).unwrap();
                }
                5 if !ids.is_empty() => {
                    let to = pages[pick(&mut rng, pages.len())];
                    let _ = w.core.run(
                        &InkMoveToPage {
                            session: s,
                            from: page,
                            to,
                            ids: vec![ids[0]],
                            matrix: Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 40.0]),
                        },
                        None,
                    );
                }
                6 | 7 => {
                    w.undo(s);
                }
                8 => {
                    w.redo(s);
                }
                9 if !ids.is_empty() => {
                    // The storage refuses a save: the group is taken back.
                    let full = BackingError::Other("full".into());
                    w.backing.fail_apply(1, full);
                    w.add(s, page, vec![w.stroke(100.0, y)]).unwrap_err();
                }
                _ => {}
            }
            let fresh = Core::with(
                CoreRole::Device,
                Box::new(w.backing.copy()),
                w.env.clone(),
                options,
            )
            .unwrap();
            let get = TypesetGet {
                course: c.course,
                section: c.section,
            };
            // An undo can take the course away as well: then both say so.
            assert_eq!(
                w.core.run(&get, None),
                fresh.run(&get, None),
                "seed {seed}, step {step}, action {what}"
            );
        }
    }
}

/// The panel asks in the same group as a stroke whose save fails. The next stroke gets the
/// version the lost one had, so nothing made of that version may be shown.
#[test]
fn blocks_of_a_group_that_was_not_saved_are_forgotten() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Analysis");
    let get = TypesetGet {
        course: c.course,
        section: c.section,
    };
    let add = |r: InkRecord| Request {
        payload: InkBatch {
            page: c.page,
            rev: 0,
            records: vec![r],
        }
        .encode(),
        ..Request::json("ink.add", serde_json::json!({"session": s, "page": c.page}))
    };
    let ask = Request::json("typeset.get", serde_json::to_value(&get).unwrap());
    w.write(s, c.page);

    let full = BackingError::Full("no space".into());
    w.backing.fail_apply(1, full);
    let lost = w.core.group(&[add(w.stroke(100.0, 700.0)), ask]);
    assert!(lost.iter().all(Result::is_err));

    let kept = w.stroke(100.0, 1100.0);
    let id = kept.id;
    w.core.group(&[add(kept)]).remove(0).unwrap();
    let doc = typeset(&w, c.course, c.section);
    assert_eq!(doc.blocks.len(), 2);
    assert_eq!(doc.blocks[1].strokes, [id]);
}
