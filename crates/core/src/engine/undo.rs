//! Undo and redo (plan, "Rückgängig"; `docs/api/test1.md` §5).
//!
//! A step lists the keys a command wrote, with the value before and after. Taking a step back
//! writes "before" into each key, but only where all of this holds:
//!
//! 1. the key still holds what the step wrote;
//! 2. the last peer that wrote the key is this session's own (another window that wrote the
//!    same value again still counts as another window);
//! 3. a created course, section or page is removed only while it is empty: no ink on the page,
//!    no page left in the section, no section left in the course.
//!
//! A key on a page or in a course that is gone (purged, or its creation undone by the window that
//! made it) is skipped as well: ink is never put where nobody can reach it. Keys that fail a
//! test are skipped and the rest of the step applies, so undo never takes back another
//! session's change (plan, invariant I10). The keys that carry one stroke from one place to
//! another (`ink.move_to_page`; a stroke and the pieces a precise erase cut it into), and the keys
//! of a stroke erased whole, are a unit of their step: if one of them fails a test, all of them
//! are skipped, so a stroke another window erased, moved on or wrote again stays as that window
//! left it. What was actually written becomes
//! the step for the opposite direction. A step that changes nothing is dropped and the next one is
//! tried, so one press always does something while anything is left.
//!
//! Loro's own `UndoManager` is not used: it keeps one stack per document, and the journal here
//! spans documents, has to drop single keys when something is purged, and applies rule 3.

use paigares_doc::value::{as_bytes, last_editor, map_get, parse_id_key};
use paigares_doc::{DocKind, key, library, notebook, page};
use paigares_model::ops::{Event, Location, UndoResult};
use paigares_model::{ApiError, DocId, SectionId, SessionId, StrokeId};

use std::collections::HashMap;

use super::{Engine, Txn, is_ink_map};
use crate::bounds::Bounds;
use crate::journal::{ALONE, Change, Slot, Step};

impl Engine {
    pub(crate) fn undo_redo(
        &mut self,
        session: SessionId,
        undo: bool,
    ) -> Result<UndoResult, ApiError> {
        self.session(session)?;
        let mut dropped = false;
        loop {
            let journal = self.journal_mut(session)?;
            let step = if undo {
                journal.pop_undo()
            } else {
                journal.pop_redo()
            };
            let Some(step) = step else {
                let state = self.undo_state(session);
                if dropped {
                    self.emit(Event::UndoChanged {
                        session,
                        undo: state,
                    });
                }
                return Ok(UndoResult {
                    applied: false,
                    location: None,
                    ink: Vec::new(),
                    undo: state,
                });
            };
            dropped = true;
            let mut txn = self.txn(session)?;
            if let Err(e) = self.revert(&mut txn, &step) {
                // Nothing reached the main replicas: put the step back where it was.
                self.abort(txn);
                let journal = self.journal_mut(session)?;
                if undo {
                    journal.push_undo(step);
                } else {
                    journal.push_redo(step);
                }
                return Err(e);
            }
            let changes = self.finish(txn)?;
            if changes.is_empty() {
                continue;
            }
            let inverse = Step::new(changes.clone());
            let journal = self.journal_mut(session)?;
            if undo {
                journal.push_redo(inverse);
            } else {
                journal.push_undo(inverse);
            }
            let ink = self.announce(Some(session), &changes)?;
            let state = self.undo_state(session);
            self.emit(Event::UndoChanged {
                session,
                undo: state,
            });
            return Ok(UndoResult {
                applied: true,
                location: self.location(&changes)?,
                ink,
                undo: state,
            });
        }
    }

    /// Writes the "before" of every change of `step` that passes the tests.
    fn revert(&mut self, txn: &mut Txn, step: &Step) -> Result<(), ApiError> {
        // What comes back, comes back from the outside in (course, section, page, then ink), so
        // ink never lands on a page that is not there yet. What goes, goes from the inside out
        // (ink, page, section, course), so each emptiness test sees what this very step already
        // removed.
        let rank = |c: &Change| -> u8 {
            let presence = match c.slot.map {
                library::COURSES => Some(0),
                notebook::SECTIONS => Some(1),
                notebook::PAGE_INDEX => Some(2),
                m if is_ink_map(m) => Some(4),
                _ => None,
            };
            match (presence, c.before.is_some()) {
                (Some(depth), true) => depth,
                (Some(depth), false) => 9 - depth,
                (None, _) => 3,
            }
        };
        let mut order: Vec<&Change> = step.iter().collect();
        order.sort_by_key(|c| rank(c));
        // A unit (a stroke that went from one page to another, or was cut into pieces) goes
        // back as a whole or not at all: half of it would put the stroke on two pages or on
        // none, or bring back what another window erased. Its verdict is made when its first
        // key is reached. Units hold ink keys only, which come after everything that brings a
        // page back and before everything that takes one away, and no key is in a step twice,
        // so the verdict does not change while the unit is written.
        let mut units: HashMap<u32, bool> = HashMap::new();
        for c in order {
            let passes = if c.unit == ALONE {
                self.passes(txn, c)?
            } else if let Some(&verdict) = units.get(&c.unit) {
                verdict
            } else {
                let mut verdict = true;
                for member in step.iter().filter(|m| m.unit == c.unit) {
                    if !self.passes(txn, member)? {
                        verdict = false;
                        break;
                    }
                }
                units.insert(c.unit, verdict);
                verdict
            };
            if !passes {
                continue;
            }
            txn.unit = c.unit;
            self.set(txn, c.slot.clone(), c.before.clone())?;
        }
        txn.unit = ALONE;
        Ok(())
    }

    /// Whether a change of a step may be taken back now: the rules at the top of this file.
    fn passes(&mut self, txn: &mut Txn, c: &Change) -> Result<bool, ApiError> {
        // Purged since, or on a page or in a course whose creation another window undid:
        // there is no place to put it back to.
        if !self.reachable(txn, c.slot.doc)? {
            return Ok(false);
        }
        let replica = self.replica(txn, c.slot.doc)?;
        if map_get(&replica, c.slot.map, &c.slot.key) != c.after {
            return Ok(false);
        }
        if last_editor(&replica, c.slot.map, &c.slot.key).is_some_and(|p| p != txn.peer) {
            return Ok(false);
        }
        if c.before.is_none() && !self.may_remove(txn, &c.slot)? {
            return Ok(false);
        }
        // A page comes back only into a section that is still there (it may have been
        // purged while the page's creation was undone).
        if c.slot.map == notebook::PAGE_INDEX {
            let entry: Option<notebook::PageEntry> =
                c.before.as_ref().and_then(paigares_doc::value::from_value);
            let nb = self.view(txn, c.slot.doc)?;
            if entry.is_some_and(|e| notebook::section(&nb, e.section).is_none()) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether a document is part of the library as the transaction sees it: a course the
    /// library lists, or a page its course lists. Ink restored anywhere else would be out of
    /// everyone's reach, and deleted at the next start.
    fn reachable(&mut self, txn: &Txn, doc: DocId) -> Result<bool, ApiError> {
        if doc == self.library || doc == self.private {
            return Ok(true);
        }
        let Some(meta) = self.catalogue.get(&doc).copied() else {
            return Ok(false);
        };
        let course = match meta.kind {
            DocKind::Page => match meta.parent {
                Some(course) => course,
                None => return Ok(false),
            },
            _ => doc,
        };
        if !self.catalogue.contains_key(&course) {
            return Ok(false);
        }
        if library::course(&self.view(txn, self.library)?, course).is_none() {
            return Ok(false);
        }
        Ok(meta.kind != DocKind::Page || notebook::page(&self.view(txn, course)?, doc).is_some())
    }

    /// Rule 3: whether the thing a key stands for is empty and may go.
    fn may_remove(&mut self, txn: &Txn, slot: &Slot) -> Result<bool, ApiError> {
        let Some(id) = parse_id_key(&slot.key) else {
            return Ok(true);
        };
        Ok(match slot.map {
            notebook::PAGE_INDEX => {
                !self.catalogue.contains_key(&DocId(id))
                    || page::stroke_count(&self.view(txn, DocId(id))?) == 0
            }
            notebook::SECTIONS => {
                notebook::pages_of(&self.view(txn, slot.doc)?, SectionId(id)).is_empty()
            }
            library::COURSES => {
                !self.catalogue.contains_key(&DocId(id))
                    || notebook::sections(&self.view(txn, DocId(id))?).is_empty()
            }
            _ => true,
        })
    }

    /// Where a set of changes happened, so the UI can go there: a course that appeared or went
    /// is in the library, a section in its course; otherwise the changed ink with its box, then
    /// the changed page, then a renamed course (library) or its paper (course).
    fn location(&mut self, changes: &[Change]) -> Result<Option<Location>, ApiError> {
        if changes.iter().any(|c| c.slot.doc == self.library) {
            return Ok(Some(Location::Library));
        }
        let kind = |e: &Engine, c: &Change| e.catalogue.get(&c.slot.doc).map(|m| m.kind);
        // A section appeared, went, or moved in or out of the trash.
        for c in changes {
            if kind(self, c) != Some(DocKind::Notebook) {
                continue;
            }
            let is_section = c.slot.map == notebook::SECTIONS
                || (c.slot.map == notebook::TRASH
                    && parse_id_key(&c.slot.key).is_some_and(|id| {
                        self.docs
                            .get(&c.slot.doc)
                            .is_some_and(|l| notebook::section(&l.doc, SectionId(id)).is_some())
                    }));
            if is_section {
                return Ok(Some(Location::Course { course: c.slot.doc }));
            }
        }
        // Ink: the page where strokes appeared, else the page where they went.
        let ink: Vec<&Change> = changes.iter().filter(|c| is_ink_map(c.slot.map)).collect();
        let target = ink
            .iter()
            .find(|c| c.slot.map == page::INK && c.after.is_some())
            .or(ink.first());
        if let Some(target) = target {
            let page_id = target.slot.doc;
            return self.ink_location(page_id, changes).map(Some);
        }
        // A page appeared, went, or moved in or out of the trash.
        for c in changes {
            if kind(self, c) != Some(DocKind::Notebook) {
                continue;
            }
            if (c.slot.map == notebook::PAGE_INDEX || c.slot.map == notebook::TRASH)
                && let Some(id) = parse_id_key(&c.slot.key)
            {
                return self.page_location(c.slot.doc, DocId(id), changes).map(Some);
            }
        }
        // A correction: the page of the block it was made on.
        if let Some(c) = changes.iter().find(|c| c.slot.map == page::CORRECTIONS)
            && let Some(course) = self.catalogue.get(&c.slot.doc).and_then(|m| m.parent)
        {
            return self.page_location(course, c.slot.doc, changes).map(Some);
        }
        Ok(changes
            .iter()
            .find(|c| c.slot.map == key::META)
            .map(|c| match c.slot.key.as_str() {
                notebook::TITLE => Location::Library,
                _ => Location::Course { course: c.slot.doc },
            }))
    }

    /// The location of a page. A page that is gone (its creation was undone) answers the last
    /// page of its section, where the UI shows the empty page that stands for it.
    fn page_location(
        &mut self,
        course: DocId,
        page_id: DocId,
        changes: &[Change],
    ) -> Result<Location, ApiError> {
        let nb = self.doc(course)?;
        if let Some(entry) = notebook::page(&nb, page_id) {
            return Ok(Location::Page {
                course,
                section: entry.section,
                page: page_id,
                rect: None,
            });
        }
        let was: Option<notebook::PageEntry> = changes
            .iter()
            .find(|c| {
                c.slot.doc == course
                    && c.slot.map == notebook::PAGE_INDEX
                    && parse_id_key(&c.slot.key) == Some(page_id.0)
            })
            .and_then(|c| c.before.as_ref())
            .and_then(paigares_doc::value::from_value);
        let last = was.and_then(|e| {
            Self::live_pages(&nb, e.section)
                .last()
                .map(|(p, _)| (e.section, *p))
        });
        Ok(match last {
            Some((section, page)) => Location::Page {
                course,
                section,
                page,
                rect: None,
            },
            None => Location::Course { course },
        })
    }

    /// The location of changed ink on a page, with the box around the changed strokes: where
    /// they are now, or where they were if they are gone.
    fn ink_location(&mut self, page_id: DocId, changes: &[Change]) -> Result<Location, ApiError> {
        let Some(course) = self.catalogue.get(&page_id).and_then(|m| m.parent) else {
            return Ok(Location::Library);
        };
        let doc = self.doc(page_id)?;
        let on_page = |c: &&Change| c.slot.doc == page_id && is_ink_map(c.slot.map);
        let mut rect: Option<Bounds> = None;
        let mut seen: Vec<StrokeId> = Vec::new();
        for c in changes.iter().filter(on_page) {
            let Some(id) = parse_id_key(&c.slot.key).map(StrokeId) else {
                continue;
            };
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let now = page::stroke(&doc, id).map(|s| (s.stroke, s.xf));
            let stroke = now.or_else(|| {
                // Gone: the bytes this step removed, with the transform it had.
                let was = |map: &str| {
                    changes
                        .iter()
                        .filter(on_page)
                        .find(|c| c.slot.map == map && parse_id_key(&c.slot.key) == Some(id.0))
                        .and_then(|c| c.before.clone())
                };
                let bytes = was(page::INK)?;
                let xf = was(page::INK_XF)
                    .or_else(|| map_get(&doc, page::INK_XF, &c.slot.key))
                    .and_then(|v| page::decode_xf(&v));
                Some((as_bytes(&bytes)?.to_vec(), xf))
            });
            if let Some(b) =
                stroke.and_then(|(bytes, xf)| Bounds::of_stroke(&bytes).map(|b| b.transformed(xf)))
            {
                rect = Some(rect.map_or(b, |r| r.union(b)));
            }
        }
        let mut location = self.page_location(course, page_id, changes)?;
        if let Location::Page {
            page: found,
            rect: r,
            ..
        } = &mut location
            && *found == page_id
        {
            *r = rect.map(Bounds::rect);
        }
        Ok(location)
    }
}
