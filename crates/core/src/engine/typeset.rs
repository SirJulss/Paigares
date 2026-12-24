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
//! writing, typed from its strokes, and a sketch per table, graph or drawing. The engine keeps
//! them ([`Made`]): while someone writes, the panel asks for the whole section after every pause,
//! and only the page that changed is cut again. A page that left memory is not read for them.

use std::collections::{BTreeSet, HashMap};

use paigares_doc::loro::{LoroDoc, LoroValue, VersionVector};
use paigares_doc::page;
use paigares_doc::value::{as_bytes, map_entries, map_get, parse_id_key};
use paigares_export::arrange::arrange;
use paigares_export::assemble::{
    Assembled, DEFAULT_LANG, GeomSegmenter, InkStroke, PageInput, ReaderView, Segmenter, Settings,
    assemble_page, blank, region_kind,
};
use paigares_ink::Tool;
use paigares_model::ast::{BlockStatus, Content, Doc, DocCourse, DocSection, TypesetGet};
use paigares_model::ops::{Applied, PageBackground};
use paigares_model::reading::{
    Anchor, BlockAt, Correction, CorrectionOp, READING_TEXT_MAX, ReadingAccept, ReadingCorrect,
    ReadingCorrectSame, ReadingCorrected, ReadingCorrectedSame, ReadingSetType, ReadingV1,
    RegionHash,
};
use paigares_model::{
    ApiError, BlockType, CorrectionId, DocId, ErrorCode, SectionId, SessionId, StrokeId,
};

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

/// A page of [`crate::Core::samples`]: its blocks and what their crops are made of.
#[cfg(feature = "native")]
pub(crate) struct SamplePage {
    /// The course it is of, counted from 1; its title stays out.
    pub course: u32,
    /// Its number in its lecture.
    pub number: u32,
    /// The strokes as stored.
    pub strokes: Vec<super::reader::RawStroke>,
    /// Their centre lines, sorted by id.
    pub ink: Vec<InkStroke>,
    pub readings: Vec<(RegionHash, ReadingV1)>,
    pub blocks: Vec<Assembled>,
}

/// Most pages whose blocks are kept: about 11 KB for a full page. With one more, the page asked
/// for longest ago goes.
const MADE_MAX: usize = 512;

/// The blocks of a page with everything they were made of that can change: the page's document
/// at a version, its number and slide, and what the reader was doing in its regions.
struct MadeBlocks {
    at: VersionVector,
    number: u32,
    /// The slide the page itself names, for callers that do not know the course's.
    own: Option<PageBackground>,
    background: Option<PageBackground>,
    reader: ReaderView,
    blocks: Vec<Assembled>,
    /// When they were asked for last.
    used: u64,
}

/// The blocks of pages as they were made last.
#[derive(Default)]
pub(super) struct Made {
    pages: HashMap<DocId, MadeBlocks>,
    tick: u64,
}

impl Made {
    pub(super) fn forget(&mut self, page: DocId) {
        self.pages.remove(&page);
    }

    /// The blocks of `page` if they are those of version `at` with this number and slide, while
    /// the reader does what it does now.
    fn get(
        &mut self,
        page: DocId,
        at: &VersionVector,
        number: u32,
        background: Option<PageBackground>,
        reader: &ReaderView,
    ) -> Option<Vec<Assembled>> {
        self.tick += 1;
        let made = self.pages.get_mut(&page)?;
        let same = made.at == *at
            && made.number == number
            && made.background == background.or(made.own)
            && made.reader == view_of(reader, &made.blocks);
        same.then(|| {
            made.used = self.tick;
            made.blocks.clone()
        })
    }

    fn keep(&mut self, page: DocId, mut made: MadeBlocks) {
        self.tick += 1;
        made.used = self.tick;
        self.pages.insert(page, made);
        if self.pages.len() > MADE_MAX
            && let Some(oldest) = self
                .pages
                .iter()
                .min_by_key(|(_, m)| m.used)
                .map(|(page, _)| *page)
        {
            self.pages.remove(&oldest);
        }
    }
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

    /// The version of a page as it is now, without reading it from the storage: `None` when
    /// that is not known. A page the open group changed is in memory; what is not in memory is
    /// as the storage noted it.
    pub(super) fn version_now(&self, page_id: DocId) -> Option<VersionVector> {
        match self.docs.get(&page_id) {
            Some(loaded) => Some(loaded.doc.oplog_vv()),
            None => self.versions.get(&page_id).cloned(),
        }
    }

    /// The version the kept blocks of a page were made at.
    pub(super) fn made_at(&self, page_id: DocId) -> Option<VersionVector> {
        self.made.pages.get(&page_id).map(|m| m.at.clone())
    }

    /// The blocks of one page with the slide its course names, or else its own: as they were
    /// made last, or made now when anything they come from has changed. A page that is not in
    /// memory is read for it and not kept there.
    pub(super) fn page_blocks(
        &mut self,
        page_id: DocId,
        number: u32,
        background: Option<PageBackground>,
    ) -> Result<Vec<Assembled>, ApiError> {
        if let Some(at) = self.version_now(page_id)
            && let Some(blocks) = self
                .made
                .get(page_id, &at, number, background, &self.reader.view)
        {
            // Every test that asks twice checks that the kept blocks are those of the page.
            #[cfg(feature = "testing")]
            if let Some(doc) = self.docs.get(&page_id).map(|l| l.doc.clone()) {
                let background = background.or_else(|| page::background(&doc));
                assert_eq!(
                    blocks,
                    self.make_blocks(page_id, &doc, number, background),
                    "the kept blocks of a page are out of date"
                );
            }
            return Ok(blocks);
        }
        let doc = self.peek(page_id)?;
        let own = page::background(&doc);
        let background = background.or(own);
        let blocks = self.make_blocks(page_id, &doc, number, background);
        self.made.keep(
            page_id,
            MadeBlocks {
                at: doc.oplog_vv(),
                number,
                own,
                background,
                reader: view_of(&self.reader.view, &blocks),
                blocks: blocks.clone(),
                used: 0,
            },
        );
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

    /// The pages of [`crate::Core::samples`]: of the course with the title `course`, or of all
    /// courses that are not in the trash.
    #[cfg(feature = "native")]
    pub(crate) fn sample_pages(
        &mut self,
        course: Option<&str>,
    ) -> Result<Vec<SamplePage>, ApiError> {
        let mut courses = self.library_list()?.courses;
        if let Some(title) = course {
            let wanted = title.trim().to_lowercase();
            courses.retain(|c| c.title.trim().to_lowercase() == wanted);
            if courses.is_empty() {
                return Err(crate::samples::course_missing());
            }
        }
        let mut out = Vec::new();
        for (c, number) in courses.iter().zip(1u32..) {
            let nb = self.notebook(c.id)?;
            for (page_id, page_number) in Self::course_pages(&nb) {
                let blocks = self.blocks_of(page_id, page_number)?;
                let Some(snapshot) = self.reader_snapshot(page_id) else {
                    continue;
                };
                let doc = self.peek(page_id)?;
                out.push(SamplePage {
                    course: number,
                    number: page_number,
                    ink: self.ink_strokes(page_id, &doc),
                    strokes: snapshot.strokes,
                    readings: snapshot.readings,
                    blocks,
                });
            }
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
        let blocks = arrange(&blocks).into_iter().map(|p| p.block).collect();
        Ok(Doc {
            course,
            section,
            blocks,
        })
    }

    /// The blocks a decision is for, each of them once: the one it names and the `others`.
    fn decided(
        &mut self,
        page: DocId,
        anchor: StrokeId,
        others: &[BlockAt],
    ) -> Result<Vec<(DocId, Assembled)>, ApiError> {
        let mut out: Vec<(DocId, Assembled)> = Vec::new();
        for at in std::iter::once(&BlockAt { page, anchor }).chain(others) {
            let block = self.block_at(at.page, at.anchor)?;
            takes_text(&block)?;
            if !out.iter().any(|(_, b)| b.block.key == block.block.key) {
                out.push((at.page, block));
            }
        }
        Ok(out)
    }

    /// Gives `blocks` the person's `text`, in one step. A block that is confirmed with this
    /// text already stays as it is.
    fn settle(
        &mut self,
        session: SessionId,
        blocks: &[(DocId, Assembled)],
        text: &str,
    ) -> Result<(), ApiError> {
        let open: Vec<_> = blocks
            .iter()
            .filter(|(_, b)| {
                b.correction.is_none()
                    || b.block.status != BlockStatus::Confirmed
                    || b.block.content.source() != text
            })
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        self.step(session, |e, txn| {
            for (page_id, block) in open {
                let text = text.to_owned();
                e.put_correction(txn, *page_id, block, CorrectionOp::Reading { text })?;
            }
            Ok(())
        })?;
        Ok(())
    }

    pub(crate) fn reading_accept(&mut self, a: ReadingAccept) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        let blocks = self.decided(a.page, a.anchor, &a.others)?;
        for (_, Assembled { block, .. }) in &blocks {
            // A reading that cannot be typeset is edited, never confirmed as it is.
            let typeset = matches!(block.content, Content::Text { .. } | Content::Math { .. });
            if !typeset || block.status == BlockStatus::ParseError {
                return Err(fail(ErrorCode::Conflict, "error.reading_missing"));
            }
            if block.content.source() != a.text {
                return Err(fail(ErrorCode::Conflict, "error.reading_changed"));
            }
        }
        self.settle(a.session, &blocks, &a.text)?;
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
        let blocks = self.decided(a.page, a.anchor, &a.others)?;
        let block = &blocks[0].1;
        let kind = region_kind(block.block.block_type);
        if blocks
            .iter()
            .any(|(_, b)| region_kind(b.block.block_type) != kind)
        {
            return Err(fail(ErrorCode::Conflict, "error.reading_changed"));
        }
        // An empty text would stand for the handwriting and show nothing.
        if blank(block.block.block_type, &a.text) {
            return Err(fail(ErrorCode::BadRequest, "error.reading_empty"));
        }
        let same_count = match &block.machine {
            Some(replaced) if *replaced != a.text => {
                let nb = self.live_page(a.page)?.nb;
                self.same_readings(&nb, replaced, block)?
                    .iter()
                    .filter(|(_, s)| !blocks.iter().any(|(_, b)| b.block.key == s.block.key))
                    .count() as u32
            }
            _ => 0,
        };
        self.settle(a.session, &blocks, &a.text)?;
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
