//! Ink commands: add, erase, transform, restyle and move to another page.
//!
//! A stroke is four keys of its page, all under the stroke id: `ink` (the bytes; the stroke is
//! on the page while this key is there), `ink_author`, `ink_xf` and `ink_style`. A command
//! writes the keys it needs in one commit of the session's replica, so after a crash a stroke
//! is there with its author or not at all (plan, invariant I12).

use paigares_doc::loro::LoroValue;
use paigares_doc::validate::MAX_STROKE_BYTES;
use paigares_doc::value::{id_key, map_get};
use paigares_doc::{notebook, page};
use paigares_ink::Colour;
use paigares_model::ops::{
    Applied, IDS_MAX, InkAdd, InkErase, InkMoveToPage, InkRestyle, InkTransform, Matrix, PenColour,
};
use paigares_model::wire::{InkBatch, StyleOverride};
use paigares_model::{ApiError, DocId, ErrorCode, StrokeId};

use super::{Engine, Txn, fail};
use crate::journal::Slot;

const FACETS: [&str; 4] = [page::INK, page::INK_AUTHOR, page::INK_XF, page::INK_STYLE];

fn slot(page_id: DocId, map: &'static str, id: StrokeId) -> Slot {
    Slot {
        doc: page_id,
        map,
        key: id_key(id.0),
    }
}

fn check_ids(ids: &[StrokeId]) -> Result<(), ApiError> {
    if ids.len() > IDS_MAX {
        return Err(fail(ErrorCode::PayloadTooLarge, "error.too_many_ids"));
    }
    Ok(())
}

fn check_matrix(m: Matrix) -> Result<(), ApiError> {
    if !m.is_valid() {
        return Err(fail(ErrorCode::BadRequest, "error.matrix_invalid"));
    }
    Ok(())
}

/// Decodes the ink batch of a request and checks it: layout, page, no authors, UUIDv7 ids,
/// and every stroke decodes and is no larger than a page may hold.
fn request_batch(page_id: DocId, payload: &[u8]) -> Result<InkBatch, ApiError> {
    let batch = InkBatch::decode_request(payload).map_err(|e| e.into_api_error())?;
    batch.check_request(page_id)?;
    for (index, r) in batch.records.iter().enumerate() {
        // The same limit as the check every loaded page goes through: a larger stroke would
        // be stored now and make its whole page unreadable at the next load.
        if r.stroke.len() > MAX_STROKE_BYTES {
            return Err(fail(ErrorCode::BadRequest, "error.stroke_invalid")
                .with_param("index", index)
                .with_param("reason", "size"));
        }
        if paigares_ink::decode(&r.stroke).is_err() {
            return Err(fail(ErrorCode::BadRequest, "error.stroke_invalid")
                .with_param("index", index)
                .with_param("reason", "stroke"));
        }
    }
    Ok(batch)
}

impl Engine {
    /// Removes a stroke with everything stored next to it.
    fn remove_stroke(
        &mut self,
        txn: &mut Txn,
        page_id: DocId,
        id: StrokeId,
    ) -> Result<(), ApiError> {
        for map in FACETS {
            self.set(txn, slot(page_id, map, id), None)?;
        }
        Ok(())
    }

    /// Writes a stroke with everything stored next to it; absent parts are removed, so nothing
    /// left under this id from an earlier life of the stroke shines through.
    pub(super) fn put_stroke(
        &mut self,
        txn: &mut Txn,
        page_id: DocId,
        id: StrokeId,
        stroke: page::StoredStroke,
    ) -> Result<(), ApiError> {
        let author = stroke.author.unwrap_or(self.user);
        self.set(
            txn,
            slot(page_id, page::INK, id),
            Some(LoroValue::from(stroke.stroke)),
        )?;
        self.set(
            txn,
            slot(page_id, page::INK_AUTHOR, id),
            Some(page::encode_author(author)),
        )?;
        self.set(
            txn,
            slot(page_id, page::INK_XF, id),
            stroke.xf.map(page::encode_xf),
        )?;
        self.set(
            txn,
            slot(page_id, page::INK_STYLE, id),
            stroke.style.map(page::encode_style),
        )
    }

    pub(crate) fn ink_add(&mut self, a: InkAdd, payload: &[u8]) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        let batch = request_batch(a.page, payload)?;
        // The pen never loses ink: a page in the trash takes it and stays there. Only a page
        // that does not exist, and is not asked for with `new_page`, is an error.
        let existing = match self.page_ctx(a.page) {
            Ok(ctx) => Some(ctx),
            Err(e) if e.code == ErrorCode::NotFound => None,
            Err(e) => return Err(e),
        };
        let (course, in_trash, new_page) = match (&existing, a.new_page) {
            (Some(ctx), new_page) => {
                if new_page
                    .is_some_and(|n| n.section != ctx.entry.section || n.course != ctx.course)
                {
                    return Err(fail(ErrorCode::Conflict, "error.page_elsewhere"));
                }
                (ctx.course, ctx.in_trash, None)
            }
            (None, None) => return Err(fail(ErrorCode::NotFound, "error.page_not_found")),
            (None, Some(n)) => {
                let nb = self.course(n.course)?;
                if notebook::section(&nb, n.section).is_none() {
                    return Err(fail(ErrorCode::NotFound, "error.section_not_found"));
                }
                // A new page gets its id from the window that writes on it: a UUIDv7, like the
                // ids of its strokes.
                if a.page.0.version() != 7 {
                    return Err(fail(ErrorCode::BadRequest, "error.bad_arguments")
                        .with_param("command", "ink.add")
                        .with_param("reason", "page"));
                }
                // The id may belong to a page of this course whose creation was undone; any
                // other document under it is a conflict. So is a section of the course: pages
                // and sections share the keys of the course's trash, and a page under a
                // section's id would take the whole lecture with it when it is purged.
                if self.catalogue.get(&a.page).is_some_and(|m| {
                    m.kind != paigares_doc::DocKind::Page || m.parent != Some(n.course)
                }) || a.page == n.course
                    || notebook::section(&nb, paigares_model::SectionId(a.page.0)).is_some()
                {
                    return Err(fail(ErrorCode::Conflict, "error.page_elsewhere"));
                }
                let in_trash = notebook::trashed(&nb, n.section.0).is_some()
                    || self.course_trashed(n.course)?;
                let order = notebook::pages_of(&nb, n.section)
                    .iter()
                    .map(|(_, e)| e.order)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1);
                (n.course, in_trash, Some((n.section, order)))
            }
        };
        if existing.is_some() {
            let doc = self.doc(a.page)?;
            for r in &batch.records {
                if page::stroke_bytes(&doc, r.id).is_some_and(|old| old != r.stroke) {
                    return Err(fail(ErrorCode::Conflict, "error.stroke_exists"));
                }
            }
        }
        let now = self.env.now_ms();
        let (_, deltas) = self.step(a.session, |e, txn| {
            if let Some((section, order)) = new_page {
                e.add_page(txn, course, section, a.page, order, now)?;
            }
            let view = e.view(txn, a.page)?;
            for r in batch.records {
                // Already there with the same bytes: a retry, nothing to do.
                if page::has_stroke(&view, r.id) {
                    continue;
                }
                let stroke = page::StoredStroke {
                    stroke: r.stroke,
                    xf: r.xf,
                    style: r.style,
                    author: None,
                };
                e.put_stroke(txn, a.page, r.id, stroke)?;
            }
            Ok(())
        })?;
        Ok(self.applied(a.session, &deltas, in_trash))
    }

    pub(crate) fn ink_erase(&mut self, a: InkErase, payload: &[u8]) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        check_ids(&a.remove)?;
        let ctx = self.page_ctx(a.page)?;
        let batch = request_batch(a.page, payload)?;
        batch.check_pieces(&a.remove, &a.parents)?;
        let doc = self.doc(a.page)?;
        for r in &batch.records {
            if page::has_stroke(&doc, r.id) && !a.remove.contains(&r.id) {
                return Err(fail(ErrorCode::Conflict, "error.stroke_exists"));
            }
        }
        let (_, deltas) = self.step(a.session, |e, txn| {
            // The keys of a stroke erased whole are one unit as well: if another window wrote
            // the stroke again since (a retried `ink.add`), undo must not put back the parts
            // that happen to match, such as an old transform on the new stroke.
            for id in a.remove.iter().filter(|id| !a.parents.contains(id)) {
                txn.begin_unit();
                e.remove_stroke(txn, a.page, *id)?;
                txn.end_unit();
            }
            // A stroke and the pieces it was cut into are one unit of the step: undo brings
            // the stroke back only where it can take every piece away, and the other way
            // round.
            let mut cut: Vec<StrokeId> = Vec::new();
            for parent_id in &a.parents {
                if cut.contains(parent_id) {
                    continue;
                }
                cut.push(*parent_id);
                // A parent another window erased first takes its pieces with it.
                let Some(parent) = page::stroke(&doc, *parent_id) else {
                    continue;
                };
                txn.begin_unit();
                e.remove_stroke(txn, a.page, *parent_id)?;
                for (r, _) in batch
                    .records
                    .iter()
                    .zip(&a.parents)
                    .filter(|(_, p)| *p == parent_id)
                {
                    // A piece keeps the author, transform and style of the stroke it was cut
                    // from.
                    let piece = page::StoredStroke {
                        stroke: r.stroke.clone(),
                        ..parent.clone()
                    };
                    e.put_stroke(txn, a.page, r.id, piece)?;
                }
                txn.end_unit();
            }
            Ok(())
        })?;
        Ok(self.applied(a.session, &deltas, ctx.in_trash))
    }

    pub(crate) fn ink_transform(&mut self, a: InkTransform) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        check_ids(&a.ids)?;
        check_matrix(a.matrix)?;
        self.live_page(a.page)?;
        let doc = self.doc(a.page)?;
        let mut moves = Vec::new();
        for id in &a.ids {
            if !page::has_stroke(&doc, *id) {
                continue;
            }
            let current = page::stroke_xf(&doc, *id).unwrap_or(Matrix::IDENTITY);
            let next = a.matrix.after(current);
            // A product of valid matrices can leave the valid range; refuse instead of storing
            // a transform no reader accepts.
            check_matrix(next)?;
            moves.push((*id, next));
        }
        let (_, deltas) = self.step(a.session, |e, txn| {
            for (id, m) in moves {
                e.set(
                    txn,
                    slot(a.page, page::INK_XF, id),
                    Some(page::encode_xf(m)),
                )?;
            }
            Ok(())
        })?;
        Ok(self.applied(a.session, &deltas, false))
    }

    pub(crate) fn ink_restyle(&mut self, a: InkRestyle) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        check_ids(&a.ids)?;
        self.live_page(a.page)?;
        let doc = self.doc(a.page)?;
        let colour = match a.colour {
            PenColour::Ink(id) => Colour::Ink(id),
            PenColour::Highlighter(id) => Colour::Highlighter(id),
        };
        let (_, deltas) = self.step(a.session, |e, txn| {
            for id in &a.ids {
                if !page::has_stroke(&doc, *id) {
                    continue;
                }
                let key = id_key(id.0);
                let width = map_get(&doc, page::INK_STYLE, &key)
                    .and_then(|v| page::decode_style(&v))
                    .and_then(|s| s.width);
                let style = StyleOverride {
                    colour: Some(colour),
                    width,
                };
                e.set(
                    txn,
                    slot(a.page, page::INK_STYLE, *id),
                    Some(page::encode_style(style)),
                )?;
            }
            Ok(())
        })?;
        Ok(self.applied(a.session, &deltas, false))
    }

    pub(crate) fn ink_move_to_page(&mut self, a: InkMoveToPage) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        check_ids(&a.ids)?;
        check_matrix(a.matrix)?;
        if a.from == a.to {
            return Err(fail(ErrorCode::BadRequest, "error.same_page"));
        }
        let from = self.live_page(a.from)?;
        let to = self.live_page(a.to)?;
        if from.course != to.course {
            return Err(fail(ErrorCode::BadRequest, "error.other_course"));
        }
        let (source, target) = (self.doc(a.from)?, self.doc(a.to)?);
        let mut moves = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for id in a.ids.iter().filter(|id| seen.insert(**id)) {
            let Some(mut stroke) = page::stroke(&source, *id) else {
                continue;
            };
            if page::has_stroke(&target, *id) {
                return Err(fail(ErrorCode::Conflict, "error.stroke_exists"));
            }
            let xf = a.matrix.after(stroke.xf.unwrap_or(Matrix::IDENTITY));
            check_matrix(xf)?;
            stroke.xf = Some(xf);
            moves.push((*id, stroke));
        }
        // One step over both pages: on disk it is one transaction, so after a crash the strokes
        // are on exactly one of the two.
        let (_, deltas) = self.step(a.session, |e, txn| {
            for (id, stroke) in moves {
                // Both halves are one unit of the step: undo never applies one without the
                // other, which would leave the stroke on both pages or on none.
                txn.begin_unit();
                e.remove_stroke(txn, a.from, id)?;
                e.put_stroke(txn, a.to, id, stroke)?;
                txn.end_unit();
            }
            Ok(())
        })?;
        Ok(self.applied(a.session, &deltas, false))
    }
}
