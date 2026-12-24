//! The typeset document of a section and the corrections behind it (plan "Erkennen und
//! Korrigieren"; architecture §4.5 and §9; `docs/screens/latex-panel.md`).
//!
//! The contract is in `paigares_model::ast` and `paigares_model::reading`; the page maps
//! `readings` and `corrections` are in `paigares_doc::page`; the rules that turn ink, readings
//! and corrections into blocks are in `paigares_export::assemble`.
//!
//! - `typeset.get`: the blocks of every page of the section, in page order.
//! - `reading.accept`, `reading.correct`, `reading.correct_same`, `reading.set_type`: write
//!   corrections under the session's peer, one undo step each. `readings_changed` goes out for
//!   every page whose readings or corrections changed (`Engine::announce`), also after undo and
//!   sync.
//! - `reading.retry` belongs to the reader (`engine/reader.rs`).
//!
//! The blocks come from [`SEGMENTER`], the kernel of `paigares-geom`: a block per line of
//! writing, typed from its strokes, and a sketch per table, graph or drawing. A page in memory
//! keeps them ([`MadeBlocks`]): while someone writes, the panel asks for the whole section after
//! every pause, and only the page that changed is cut again.

use std::collections::BTreeSet;

use paigares_doc::loro::{Frontiers, LoroDoc, LoroValue};
use paigares_doc::page;
use paigares_doc::value::{as_bytes, map_entries, map_get, parse_id_key};
use paigares_export::assemble::{
    Assembled, DEFAULT_LANG, GeomSegmenter, InkStroke, PageInput, ReaderView, Segmenter, Settings,
    assemble_page, blank, region_kind,
};
use paigares_ink::Tool;
use paigares_model::ast::{BlockStatus, Content, Doc, DocCourse, DocSection, TypesetGet};
use paigares_model::ops::{Applied, PageBackground};
use paigares_model::reading::{
    Anchor, Correction, CorrectionOp, READING_TEXT_MAX, ReadingAccept, ReadingCorrect,
    ReadingCorrectSame, ReadingCorrected, ReadingCorrectedSame, ReadingSetType, ReadingV1,
    RegionHash,
};
use paigares_model::{ApiError, BlockType, CorrectionId, DocId, ErrorCode, SectionId, StrokeId};

use super::read::section_ref;
use super::{Engine, Txn, fail, internal};
use crate::bounds::Bounds;
use crate::journal::Slot;

/// The segmenter of this build: the kernel of `paigares_geom`.
pub(crate) const SEGMENTER: GeomSegmenter = GeomSegmenter;

/// Model ids, best first. Empty until `models/manifest.toml` ranks its readers: the newest
/// reading of a region is shown.
pub(crate) const MODEL_RANK: &[&str] = &[];

/// A page of a course with its blocks.
pub(crate) struct PageBlocks {
    pub page: DocId,
    pub blocks: Vec<Assembled>,
}

/// The blocks of a page with everything they were made of that can change: the page's document
/// at a version, its number and slide, and what the reader was doing in its regions.
pub(super) struct MadeBlocks {
    at: Frontiers,
    number: u32,
    background: Option<PageBackground>,
    reader: ReaderView,
    blocks: Vec<Assembled>,
}

/// The part of the reader's view that shows in `blocks`.
fn view_of(reader: &ReaderView, blocks: &[Assembled]) -> ReaderView {
    let within = |set: &BTreeSet<RegionHash>| {
        blocks
            .iter()
            .filter_map(|b| b.block.region)
            .filter(|r| set.contains(r))
            .collect()
    };
    ReaderView {
        reading: within(&reader.reading),
        unreadable: within(&reader.unreadable),
    }
}

/// Everything `assemble_page` needs of one page, owned.
struct PageData {
    page: DocId,
    number: u32,
    background: Option<PageBackground>,
    strokes: Vec<InkStroke>,
    readings: Vec<(RegionHash, ReadingV1)>,
    corrections: Vec<(CorrectionId, Correction)>,
}

impl PageData {
    fn input(&self) -> PageInput<'_> {
        PageInput {
            page: self.page,
            number: self.number,
            background: self.background.as_ref(),
            strokes: &self.strokes,
            readings: &self.readings,
            corrections: &self.corrections,
        }
    }
}

fn block_not_found() -> ApiError {
    fail(ErrorCode::NotFound, "error.block_not_found")
}

/// Whether the block is of a type that has a reading. A drawing, a figure or a rule stays ink:
/// a text for it would be stored and never shown, so it is refused. "Lesen als…"
/// (`reading.set_type`) gives such a block a type that is read.
fn takes_text(block: &Assembled) -> Result<(), ApiError> {
    match region_kind(block.block.block_type) {
        Some(_) => Ok(()),
        None => Err(fail(ErrorCode::Conflict, "error.reading_no_text")),
    }
}

/// One stroke of a page as the blocks need it, from its stored bytes and its stored transform
/// (the `ink_xf` value, if any); `bounds` is the box of its points when the page's cache has
/// it. `None` when the bytes are no stroke. The typeset document and the read loop both build
/// their strokes here, so both cut the same blocks with the same region hashes.
pub(crate) fn ink_stroke(
    id: StrokeId,
    bytes: &[u8],
    stored_xf: Option<&LoroValue>,
    bounds: Option<Bounds>,
) -> Option<(InkStroke, Bounds)> {
    // The stroke format keeps the tool in its third byte (`paigares_ink::codec`).
    let tool = bytes.get(2).copied().and_then(Tool::from_code)?;
    let raw = bounds.or_else(|| Bounds::of_stroke(bytes))?;
    let xf = stored_xf.and_then(page::decode_xf);
    let xf_bytes = stored_xf
        .filter(|_| xf.is_some())
        .and_then(as_bytes)
        .and_then(|b| <[u8; 25]>::try_from(b).ok());
    // The centre line the segmentation cuts by, after the transform.
    let line = paigares_ink::decode(bytes)
        .map(|stroke| {
            let affine = xf_bytes.as_ref().and_then(paigares_geom::stored_transform);
            paigares_ink::pipeline::centre_line(&stroke, affine)
        })
        .unwrap_or_default();
    Some((
        InkStroke {
            id,
            bbox: raw.transformed(xf).rect(),
            tool,
            xf: xf_bytes,
            line,
        },
        raw,
    ))
}

impl Engine {
    /// The strokes of a page with their boxes, tools, transforms and centre lines. The boxes come
    /// from the page's cache; the centre lines are decoded each time.
    fn ink_strokes(&mut self, page_id: DocId, doc: &LoroDoc) -> Vec<InkStroke> {
        let ink = map_entries(doc, page::INK);
        let mut out = Vec::with_capacity(ink.len());
        let loaded = self.docs.get_mut(&page_id);
        let mut cache = loaded.map(|l| &mut l.bounds);
        for (key, value) in &ink {
            let (Some(id), Some(bytes)) = (parse_id_key(key).map(StrokeId), as_bytes(value)) else {
                continue;
            };
            let cached = cache.as_mut().and_then(|c| c.get(&id).copied());
            let stored = map_get(doc, page::INK_XF, key);
            let Some((stroke, raw)) = ink_stroke(id, bytes, stored.as_ref(), cached) else {
                continue;
            };
            if cached.is_none()
                && let Some(c) = cache.as_mut()
            {
                c.insert(id, raw);
            }
            out.push(stroke);
        }
        out.sort_unstable_by_key(|s| s.id);
        out
    }

    fn page_data(
        &mut self,
        page_id: DocId,
        doc: &LoroDoc,
        number: u32,
        background: Option<PageBackground>,
    ) -> PageData {
        let strokes = self.ink_strokes(page_id, doc);
        let corrections = page::winning_corrections(doc)
            .into_iter()
            .map(|c| (c.id, c.correction))
            .collect();
        PageData {
            page: page_id,
            number,
            background,
            strokes,
            readings: page::readings(doc),
            corrections,
        }
    }

    fn settings<'a>(reader: &'a ReaderView) -> Settings<'a> {
        Settings {
            lang: DEFAULT_LANG,
            model_rank: MODEL_RANK,
            reader,
        }
    }

    /// The pages of a course that are not in the trash, nor in a section that is, with their
    /// numbers in their sections.
    fn course_pages(nb: &LoroDoc) -> Vec<(DocId, u32)> {
        let mut out = Vec::new();
        for (section, _) in paigares_doc::notebook::sections(nb) {
            if paigares_doc::notebook::trashed(nb, section.0).is_some() {
                continue;
            }
            for ((page_id, _), number) in Self::live_pages(nb, section).into_iter().zip(1u32..) {
                out.push((page_id, number));
            }
        }
        out
    }

    /// The number of a page in its section, from 1.
    pub(crate) fn page_number(nb: &LoroDoc, section: SectionId, page_id: DocId) -> u32 {
        Self::live_pages(nb, section)
            .iter()
            .position(|(p, _)| *p == page_id)
            .map_or(1, |i| i as u32 + 1)
    }

    /// The blocks of one page.
    pub(crate) fn blocks_of(
        &mut self,
        page_id: DocId,
        number: u32,
    ) -> Result<Vec<Assembled>, ApiError> {
        self.page_blocks(page_id, number, None)
    }

    /// The blocks of one page with the slide its course names, or else its own: as they were
    /// made last, or made now when anything they come from has changed.
    fn page_blocks(
        &mut self,
        page_id: DocId,
        number: u32,
        background: Option<PageBackground>,
    ) -> Result<Vec<Assembled>, ApiError> {
        let doc = self.doc(page_id)?;
        let background = background.or_else(|| page::background(&doc));
        let at = doc.state_frontiers();
        let made = self
            .docs
            .get(&page_id)
            .and_then(|l| l.blocks.as_ref())
            .filter(|m| {
                m.at == at
                    && m.number == number
                    && m.background == background
                    && m.reader == view_of(&self.reader.view, &m.blocks)
            })
            .map(|m| m.blocks.clone());
        if let Some(blocks) = made {
            // Every test that asks twice checks that the kept blocks are those of the page.
            #[cfg(debug_assertions)]
            assert_eq!(
                blocks,
                self.make_blocks(page_id, &doc, number, background),
                "the kept blocks of a page are out of date"
            );
            return Ok(blocks);
        }
        let blocks = self.make_blocks(page_id, &doc, number, background);
        let reader = view_of(&self.reader.view, &blocks);
        if let Some(loaded) = self.docs.get_mut(&page_id) {
            loaded.blocks = Some(MadeBlocks {
                at,
                number,
                background,
                reader,
                blocks: blocks.clone(),
            });
        }
        Ok(blocks)
    }

    fn make_blocks(
        &mut self,
        page_id: DocId,
        doc: &LoroDoc,
        number: u32,
        background: Option<PageBackground>,
    ) -> Vec<Assembled> {
        let data = self.page_data(page_id, doc, number, background);
        assemble_page(
            &data.input(),
            &SEGMENTER as &dyn Segmenter,
            &Self::settings(&self.reader.view),
        )
    }

    /// The blocks of every page of a course.
    fn course_blocks(&mut self, nb: &LoroDoc) -> Result<Vec<PageBlocks>, ApiError> {
        let mut out = Vec::new();
        for (page_id, number) in Self::course_pages(nb) {
            let blocks = self.blocks_of(page_id, number)?;
            out.push(PageBlocks {
                page: page_id,
                blocks,
            });
        }
        Ok(out)
    }

    /// The block of a live page that holds `anchor` now.
    pub(crate) fn block_at(
        &mut self,
        page_id: DocId,
        anchor: StrokeId,
    ) -> Result<Assembled, ApiError> {
        let ctx = self.live_page(page_id)?;
        let number = Self::page_number(&ctx.nb, ctx.entry.section, page_id);
        self.blocks_of(page_id, number)?
            .into_iter()
            .find(|a| a.block.strokes.binary_search(&anchor).is_ok())
            .ok_or_else(block_not_found)
    }

    /// Writes a correction of `block` in the transaction: the anchor is the block as it is now,
    /// the time later than every correction of the same op it supersedes.
    fn put_correction(
        &mut self,
        txn: &mut Txn,
        page_id: DocId,
        block: &Assembled,
        op: CorrectionOp,
    ) -> Result<(), ApiError> {
        let b = &block.block;
        let region = b.region.ok_or_else(block_not_found)?;
        let anchor = Anchor::new(b.strokes.clone(), b.bbox, region);
        let key_stroke = anchor.key_stroke().ok_or_else(block_not_found)?;
        let doc = self.view(txn, page_id)?;
        // Later than every correction of the op on this anchor stroke, and than every one that
        // shares a stroke with the block: after an erase the block's anchor stroke is another
        // one, and the correction it settles must still lose to this one.
        let shared = page::corrections(&doc)
            .into_iter()
            .filter(|c| {
                c.correction.op.name() == op.name()
                    && c.correction
                        .anchor
                        .strokes
                        .iter()
                        .any(|s| b.strokes.binary_search(s).is_ok())
            })
            .map(|c| c.correction.at.saturating_add(1))
            .max()
            .unwrap_or(0);
        let at = page::correction_time(&doc, key_stroke, &op, self.env.now_ms())
            .max(shared)
            .min(paigares_model::reading::TIME_MAX);
        let correction = Correction {
            op,
            anchor,
            by: self.user,
            at,
        };
        let id = CorrectionId(self.new_id());
        let key = page::correction_key(&correction, id).ok_or_else(block_not_found)?;
        let value = page::encode_correction(&correction).map_err(internal)?;
        self.set(
            txn,
            Slot {
                doc: page_id,
                map: page::CORRECTIONS,
                key,
            },
            Some(value),
        )
    }

    pub(crate) fn typeset_get(&mut self, a: TypesetGet) -> Result<Doc, ApiError> {
        let (nb, entry) = self.live_section(a.course, a.section)?;
        let course = DocCourse {
            id: a.course,
            title: paigares_doc::notebook::title(&nb),
        };
        let section = section_ref(a.section, &entry);
        let section = DocSection {
            id: section.id,
            kind: section.kind,
            number: section.number,
            date: entry.created,
        };
        let mut blocks = Vec::new();
        for ((page_id, _), number) in Self::live_pages(&nb, a.section).into_iter().zip(1u32..) {
            let background = paigares_doc::notebook::background(&nb, page_id);
            let page = self.page_blocks(page_id, number, background)?;
            blocks.extend(page.into_iter().map(|a| a.block));
        }
        Ok(Doc {
            course,
            section,
            blocks,
        })
    }

    pub(crate) fn reading_accept(&mut self, a: ReadingAccept) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        let block = self.block_at(a.page, a.anchor)?;
        takes_text(&block)?;
        // A reading that cannot be typeset is edited, never confirmed as it is.
        let typeset = matches!(
            block.block.content,
            Content::Text { .. } | Content::Math { .. }
        );
        if !typeset || block.block.status == BlockStatus::ParseError {
            return Err(fail(ErrorCode::Conflict, "error.reading_missing"));
        }
        let shown = block.block.content.source();
        if shown != a.text {
            return Err(fail(ErrorCode::Conflict, "error.reading_changed"));
        }
        // Confirmed already: the person's own text for the ink as it is.
        let settled = block.correction.is_some() && block.block.status == BlockStatus::Confirmed;
        if !settled {
            self.step(a.session, |e, txn| {
                e.put_correction(txn, a.page, &block, CorrectionOp::Reading { text: shown })
            })?;
        }
        Ok(self.applied(a.session, &[], false))
    }

    pub(crate) fn reading_correct(
        &mut self,
        a: ReadingCorrect,
    ) -> Result<ReadingCorrected, ApiError> {
        if a.text.len() > READING_TEXT_MAX {
            return Err(fail(ErrorCode::BadRequest, "error.reading_too_long")
                .with_param("max", READING_TEXT_MAX));
        }
        self.session(a.session)?;
        let block = self.block_at(a.page, a.anchor)?;
        takes_text(&block)?;
        // An empty text would stand for the handwriting and show nothing.
        if blank(block.block.block_type, &a.text) {
            return Err(fail(ErrorCode::BadRequest, "error.reading_empty"));
        }
        let same_count = match &block.machine {
            Some(replaced) if *replaced != a.text => {
                let nb = self.live_page(a.page)?.nb;
                self.same_readings(&nb, replaced, &block)?.len() as u32
            }
            _ => 0,
        };
        let unchanged = block.correction.is_some()
            && block.block.status == BlockStatus::Confirmed
            && block.block.content.source() == a.text;
        if !unchanged {
            let text = a.text.clone();
            self.step(a.session, |e, txn| {
                e.put_correction(txn, a.page, &block, CorrectionOp::Reading { text })
            })?;
        }
        Ok(ReadingCorrected {
            same_count,
            undo: self.undo_state(a.session),
        })
    }

    /// The other blocks of a course that show `replaced`, a model's reading nobody corrected.
    /// Only blocks read as the same kind count, so a text never lands in a formula.
    fn same_readings(
        &mut self,
        nb: &LoroDoc,
        replaced: &str,
        like: &Assembled,
    ) -> Result<Vec<(DocId, Assembled)>, ApiError> {
        let kind = region_kind(like.block.block_type);
        let mut out = Vec::new();
        for page in self.course_blocks(nb)? {
            for a in page.blocks {
                let shows = matches!(a.block.content, Content::Text { .. } | Content::Math { .. });
                if a.correction.is_none()
                    && shows
                    && a.block.key != like.block.key
                    && region_kind(a.block.block_type) == kind
                    && a.machine.as_deref() == Some(replaced)
                {
                    out.push((page.page, a));
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn reading_correct_same(
        &mut self,
        a: ReadingCorrectSame,
    ) -> Result<ReadingCorrectedSame, ApiError> {
        self.session(a.session)?;
        let block = self.block_at(a.page, a.anchor)?;
        let text = block.block.content.source();
        let targets = match (&block.correction, &block.machine) {
            // A correction that shows nothing is no text to give to other blocks.
            (Some(_), Some(replaced))
                if *replaced != text && !blank(block.block.block_type, &text) =>
            {
                let nb = self.live_page(a.page)?.nb;
                self.same_readings(&nb, replaced, &block)?
            }
            _ => Vec::new(),
        };
        if !targets.is_empty() {
            self.step(a.session, |e, txn| {
                for (page_id, target) in &targets {
                    e.put_correction(
                        txn,
                        *page_id,
                        target,
                        CorrectionOp::Reading { text: text.clone() },
                    )?;
                }
                Ok(())
            })?;
        }
        Ok(ReadingCorrectedSame {
            count: targets.len() as u32,
            undo: self.undo_state(a.session),
        })
    }

    pub(crate) fn reading_set_type(&mut self, a: ReadingSetType) -> Result<Applied, ApiError> {
        if a.block_type == BlockType::Unknown {
            return Err(fail(ErrorCode::BadRequest, "error.bad_arguments")
                .with_param("command", "reading.set_type")
                .with_param("reason", "unknown block type"));
        }
        self.session(a.session)?;
        let block = self.block_at(a.page, a.anchor)?;
        if block.block.block_type != a.block_type {
            self.step(a.session, |e, txn| {
                e.put_correction(
                    txn,
                    a.page,
                    &block,
                    CorrectionOp::Type {
                        block_type: a.block_type,
                    },
                )
            })?;
        }
        Ok(self.applied(a.session, &[], false))
    }
}
