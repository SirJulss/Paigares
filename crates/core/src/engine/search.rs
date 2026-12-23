//! Search: keeping the index in step with the documents, and the queries.
//!
//! What a document contributes to the index ([`IndexDoc`]) is derived from the document alone:
//! a course its title, a page the PDF page behind it. Every write of the engine goes through
//! [`Engine::save`], which keeps the index right in the same transaction:
//!
//! - a document whose contribution the writer derived ([`Engine::end`] for every document a
//!   group changed, the pairing for every document it writes again) gets its entries written
//!   at once;
//! - any other document written is marked as waiting, and so are the pages that show a PDF
//!   whose text arrived (`search.set_pdf_text`). [`Engine::index_step`] works through what waits
//!   in short slices at quiet moments ([`crate::CoreHandle`]), never ahead of a call, so a
//!   database from before the index opens at once and big PDFs never hold up a stroke.
//!
//! What waits survives a restart (it is on disk with the documents), and `search.find` says how
//! many documents still wait. What is in the trash stays in the index; a query leaves it out,
//! so a restore needs no reindexing. The names of lectures ("Vorlesung 3") are derived from the
//! courses at query time, because they follow the lectures, not the index.
//!
//! Queries and texts never reach a log or an error message.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use paigares_doc::loro::LoroDoc;
use paigares_doc::{DocKind, notebook, page};
use paigares_model::ops::SectionRef;
use paigares_model::search::{
    HitKind, PDF_PAGES_MAX, PDF_TEXT_MAX, QUERY_MAX, QUERY_MIN, SEARCH_PAGE, SearchFind, SearchHit,
    SearchRebuild, SearchRebuilt, SearchResults, SearchSetPdfText, TextRange,
};
use paigares_model::{ApiError, DocId, ErrorCode, SectionKind};

use super::read::section_ref;
use super::{Engine, fail, internal, storage};
use crate::backing::{
    BackingError, HitPlace, HitWhat, IndexDoc, IndexSource, PdfLine, SearchArgs, Write,
};

/// Lines of a PDF page saved in one transaction of [`Engine::index_step`]: a page with more is
/// indexed in parts, so no save of a slice takes long and a slice can stop between them.
pub const SLICE_LINES: u32 = 32;

/// A page's place for the order of hits: its position in the course, its lecture and number.
struct PagePlace {
    seq: u32,
    section: SectionRef,
    number: u32,
}

/// What a list of writes does to the index, worked out before it is saved.
#[derive(Default)]
pub(super) struct IndexEffect {
    /// Documents whose place in the index the writes set (`None`: removed).
    set: Vec<(DocId, Option<IndexDoc>)>,
    /// Documents that wait afterwards, and whether they changed.
    waiting: BTreeMap<DocId, bool>,
}

/// The names of a section kind with number `n`, in German and English and as the plan
/// abbreviates them (plan, "Begriffe": "Vorlesung (VL)", "Übungsblatt (Blatt)").
fn section_names(kind: SectionKind, n: u16) -> Vec<String> {
    let names: &[&str] = match kind {
        SectionKind::Lecture => &["Vorlesung", "VL", "Lecture"],
        SectionKind::Tutorial => &["Übung", "Tutorial"],
        SectionKind::Sheet => &["Übungsblatt", "Blatt", "Exercise sheet", "Sheet"],
        SectionKind::Exam => &["Klausur", "Exam"],
    };
    names.iter().map(|name| format!("{name} {n}")).collect()
}

/// What a document of `kind` contributes, from its content.
fn contribution(
    id: DocId,
    kind: DocKind,
    parent: Option<DocId>,
    doc: &LoroDoc,
) -> Option<IndexDoc> {
    match kind {
        DocKind::Notebook => {
            let title = notebook::title(doc);
            (!title.is_empty()).then_some(IndexDoc {
                owner: id,
                course: id,
                page: None,
                source: IndexSource::Title(title),
            })
        }
        DocKind::Page => {
            let course = parent?;
            page::background(doc).map(|bg| IndexDoc {
                owner: id,
                course,
                page: Some(id),
                source: IndexSource::Pdf {
                    blob: bg.blob,
                    page: bg.page,
                },
            })
        }
        DocKind::Library | DocKind::Private => None,
    }
}

fn indexable(kind: DocKind) -> bool {
    matches!(kind, DocKind::Notebook | DocKind::Page)
}

impl Engine {
    /// What `id` contributes to the index now, from its document.
    fn index_doc(&mut self, id: DocId, cache: bool) -> Result<Option<IndexDoc>, ApiError> {
        let Some(meta) = self.catalogue.get(&id).copied() else {
            return Ok(None);
        };
        if !indexable(meta.kind) {
            return Ok(None);
        }
        let doc = if cache || self.docs.contains_key(&id) {
            self.doc(id)?
        } else {
            // Not kept: indexing in the background does not fill memory with every page.
            self.load_checked(id)?
        };
        Ok(contribution(id, meta.kind, meta.parent, &doc))
    }

    /// The index write for a document whose content is `doc`, for writers that hold it.
    pub(super) fn index_write(
        id: DocId,
        kind: DocKind,
        parent: Option<DocId>,
        doc: &LoroDoc,
    ) -> Write {
        match contribution(id, kind, parent, doc) {
            Some(d) => Write::Index(d),
            None => Write::Unindex { doc: id },
        }
    }

    /// Saves `writes` in one transaction and keeps the index right with them: documents in
    /// `checked` had their contribution worked out by the writer (an [`Write::Index`] or
    /// [`Write::Unindex`] among the writes, or none because it did not change); every other
    /// document written waits for [`Engine::index_step`]. On an error nothing changed.
    pub(super) fn save(
        &mut self,
        mut writes: Vec<Write>,
        checked: &HashSet<DocId>,
    ) -> Result<(), BackingError> {
        if writes.is_empty() {
            return Ok(());
        }
        let effect = self.index_effect(&writes, checked);
        for (&doc, &reload) in &effect.waiting {
            if self.unindexed.get(&doc).is_none_or(|&was| reload && !was) {
                writes.push(Write::IndexDirty { doc, reload });
            }
        }
        // A document indexed in parts starts over when it or any PDF text changes.
        let restart = self.index_part.as_ref().is_some_and(|(part, _, _)| {
            let id = part.owner;
            effect.waiting.contains_key(&id)
                || effect.set.iter().any(|(d, _)| *d == id)
                || writes.iter().any(|w| matches!(w, Write::PdfText { .. }))
        });
        let versions = super::sync::version_effect(&writes);
        if let Err(e) = self.backing.apply(writes) {
            self.versions_in_doubt(versions.into_keys());
            return Err(e);
        }
        self.versions_saved(versions);
        if restart {
            self.index_part = None;
        }
        for (id, doc) in effect.set {
            self.unindexed.remove(&id);
            match doc {
                Some(doc) => self.index.insert(id, doc),
                None => self.index.remove(&id),
            };
        }
        for (doc, reload) in effect.waiting {
            *self.unindexed.entry(doc).or_insert(reload) |= reload;
        }
        Ok(())
    }

    /// What `writes` do to the index, in their order, as the storage applies them.
    fn index_effect(&self, writes: &[Write], checked: &HashSet<DocId>) -> IndexEffect {
        let mut kinds: HashMap<DocId, DocKind> = HashMap::new();
        let mut changed: BTreeSet<DocId> = BTreeSet::new();
        let mut set: HashMap<DocId, Option<IndexDoc>> = HashMap::new();
        let mut order: Vec<DocId> = Vec::new();
        let mut waiting: BTreeMap<DocId, bool> = BTreeMap::new();
        let mut place = |id: DocId, doc: Option<IndexDoc>, set: &mut HashMap<_, _>| {
            if set.insert(id, doc).is_none() {
                order.push(id);
            }
        };
        for w in writes {
            match w {
                Write::Create { doc, kind, .. } => {
                    kinds.insert(*doc, *kind);
                    if indexable(*kind) && !checked.contains(doc) {
                        changed.insert(*doc);
                    }
                }
                Write::Append { doc, .. } => {
                    let kind = kinds
                        .get(doc)
                        .copied()
                        .or_else(|| self.catalogue.get(doc).map(|m| m.kind));
                    if kind.is_none_or(indexable) && !checked.contains(doc) {
                        changed.insert(*doc);
                    }
                }
                Write::Delete { doc } | Write::Unindex { doc } => {
                    changed.remove(doc);
                    waiting.remove(doc);
                    place(*doc, None, &mut set);
                }
                Write::Index(d)
                | Write::IndexLines {
                    doc: d, last: true, ..
                } => {
                    changed.remove(&d.owner);
                    waiting.remove(&d.owner);
                    place(d.owner, Some(d.clone()), &mut set);
                }
                // A part: the document still waits.
                Write::IndexLines { last: false, .. } => {}
                Write::IndexDirty { doc, reload } => {
                    *waiting.entry(*doc).or_insert(*reload) |= *reload;
                }
                Write::PdfText { pdf, pages, whole } => {
                    let shows = |d: &IndexDoc| match d.source {
                        IndexSource::Pdf { blob, page } => {
                            blob == *pdf && (*whole || pages.iter().any(|(n, _)| *n == page))
                        }
                        IndexSource::Title(_) => false,
                    };
                    let mut showing: Vec<DocId> = self
                        .index
                        .values()
                        .filter(|d| !set.contains_key(&d.owner) && shows(d))
                        .map(|d| d.owner)
                        .collect();
                    showing.extend(set.values().flatten().filter(|d| shows(d)).map(|d| d.owner));
                    for doc in showing {
                        waiting.entry(doc).or_insert(false);
                    }
                }
                Write::Summary { .. }
                | Write::HubSeq { .. }
                | Write::Version { .. }
                | Write::KvPut { .. }
                | Write::PdfGc { .. } => {}
            }
        }
        for doc in changed {
            waiting.insert(doc, true);
        }
        IndexEffect {
            set: order
                .into_iter()
                .map(|id| (id, set.remove(&id).flatten()))
                .collect(),
            waiting,
        }
    }

    /// The index writes for the documents a group changed: a document whose contribution
    /// differs from the index gets it written. Answers the documents worked out; one that
    /// cannot be read now is left to wait, and the group is saved anyway. A document that
    /// already waits, or a page whose PDF text has more than [`SLICE_LINES`] lines, is left to
    /// the background slices: a stroke's save never takes on indexing work it did not cause,
    /// nor a large page (row 9).
    pub(super) fn index_changes(
        &mut self,
        touched: &[DocId],
        writes: &mut Vec<Write>,
    ) -> HashSet<DocId> {
        let mut checked = HashSet::new();
        for &id in touched {
            if self.unindexed.contains_key(&id) {
                continue;
            }
            let Ok(want) = self.index_doc(id, true) else {
                continue;
            };
            if want.as_ref() != self.index.get(&id) {
                let large = match want.as_ref().map(|d| &d.source) {
                    Some(IndexSource::Pdf { blob, page }) => self
                        .backing
                        .pdf_line_count(blob, *page)
                        .is_ok_and(|n| n > SLICE_LINES),
                    _ => false,
                };
                if large {
                    continue;
                }
                writes.push(match want {
                    Some(doc) => Write::Index(doc),
                    None => Write::Unindex { doc: id },
                });
            }
            checked.insert(id);
        }
        checked
    }

    /// Documents the index has not caught up with.
    pub(crate) fn index_pending(&self) -> usize {
        self.unindexed.len()
    }

    /// Slices of background indexing in a row whose save failed.
    pub(crate) fn index_failures(&self) -> u32 {
        self.index_failures
    }

    /// One slice of background indexing: documents that wait, until `budget_ms` milliseconds
    /// are spent, at least one save. Every document is its own short transaction, and a page
    /// with more than [`SLICE_LINES`] lines is saved in parts, so the time a slice holds the
    /// core is about its budget plus one part. Answers how many still wait. A document that
    /// cannot be read leaves the index (it is not searchable) rather than waiting for ever. A
    /// failed save ends the slice; [`Engine::index_failures`] counts it.
    pub(crate) fn index_step(&mut self, budget_ms: u64) -> usize {
        let started = self.env.now_ms();
        while !self.unindexed.is_empty() {
            let write = self.index_next();
            if self.save(vec![write], &HashSet::new()).is_err() {
                self.index_failures = self.index_failures.saturating_add(1);
                self.index_part = None;
                return self.unindexed.len();
            }
            self.index_failures = 0;
            if self.unindexed.is_empty() {
                // Caught up: text of PDFs no page shows goes, unless its blob is stored and no
                // page showed it yet (its pages may come later).
                let keep: Vec<_> = self
                    .backing
                    .pdf_orphans()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| self.backing.blob_has(p).unwrap_or(true))
                    .collect();
                if self
                    .save(vec![Write::PdfGc { keep }], &HashSet::new())
                    .is_err()
                {
                    self.index_failures = self.index_failures.saturating_add(1);
                }
            }
            if self.env.now_ms().saturating_sub(started) >= budget_ms {
                break;
            }
        }
        self.unindexed.len()
    }

    /// The next write of background indexing: the next part of a page indexed in parts, or the
    /// waiting document that comes first (courses first: a few titles make the library
    /// searchable early).
    fn index_next(&mut self) -> Write {
        if let Some((doc, from, total)) = self.index_part.take()
            && self.unindexed.contains_key(&doc.owner)
        {
            let last = from.saturating_add(SLICE_LINES) >= total;
            if !last {
                self.index_part = Some((doc.clone(), from + SLICE_LINES, total));
            }
            return Write::IndexLines {
                doc,
                from,
                count: SLICE_LINES,
                last,
            };
        }
        let key = |id: &DocId| {
            let course = self
                .catalogue
                .get(id)
                .is_some_and(|m| m.kind == DocKind::Notebook);
            (!course, *id)
        };
        let Some((&id, &reload)) = self.unindexed.iter().min_by_key(|(id, _)| key(id)) else {
            unreachable!("index_next runs only while documents wait");
        };
        let known = (!reload).then(|| self.index.get(&id).cloned()).flatten();
        let doc = match known {
            // Only the text changed: the place is known, the document is not read.
            Some(doc) => doc,
            None => match self.index_doc(id, false) {
                Ok(Some(doc)) => doc,
                Ok(None) | Err(_) => return Write::Unindex { doc: id },
            },
        };
        let total = match doc.source {
            IndexSource::Pdf { blob, page } => {
                self.backing.pdf_line_count(&blob, page).unwrap_or(0)
            }
            IndexSource::Title(_) => 0,
        };
        if total <= SLICE_LINES {
            return Write::Index(doc);
        }
        self.index_part = Some((doc.clone(), SLICE_LINES, total));
        Write::IndexLines {
            doc,
            from: 0,
            count: SLICE_LINES,
            last: false,
        }
    }

    /// Whether the index on disk and in memory is what the documents say for every document
    /// that does not wait, and whether disk and memory agree on what waits. The answer names
    /// counts, never content.
    pub(crate) fn check_index(&mut self) -> Result<(), String> {
        let mut ids: Vec<DocId> = self
            .catalogue
            .values()
            .filter(|m| indexable(m.kind))
            .map(|m| m.id)
            .collect();
        ids.sort_unstable();
        let mut derived: HashMap<DocId, IndexDoc> = HashMap::new();
        for id in ids {
            if self.unindexed.contains_key(&id) {
                continue;
            }
            if let Ok(Some(d)) = self.index_doc(id, false) {
                derived.insert(id, d);
            }
        }
        let state = self.backing.search_state().map_err(|e| e.to_string())?;
        let waiting: HashMap<DocId, bool> = state.dirty.into_iter().collect();
        let stored: HashMap<DocId, IndexDoc> = state
            .docs
            .into_iter()
            .filter(|d| !waiting.contains_key(&d.owner))
            .map(|d| (d.owner, d))
            .collect();
        let memory: HashMap<DocId, IndexDoc> = self
            .index
            .iter()
            .filter(|(k, _)| !self.unindexed.contains_key(k))
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        let differ = |a: &HashMap<DocId, IndexDoc>| {
            derived.iter().filter(|(k, v)| a.get(k) != Some(v)).count()
                + a.keys().filter(|k| !derived.contains_key(k)).count()
        };
        let waits_differ = waiting != self.unindexed;
        match (differ(&stored), differ(&memory), waits_differ) {
            (0, 0, false) => Ok(()),
            (disk, memory, _) => Err(format!(
                "search index: {} documents derived, {disk} differ on disk, {memory} in \
                 memory; {} wait on disk, {} in memory",
                derived.len(),
                waiting.len(),
                self.unindexed.len()
            )),
        }
    }

    pub(crate) fn search_set_pdf_text(&mut self, a: SearchSetPdfText) -> Result<(), ApiError> {
        self.session(a.session)?;
        let bytes: usize = a.pages.iter().flatten().map(|l| l.text.len() + 16).sum();
        if a.pages.len() > PDF_PAGES_MAX || bytes > PDF_TEXT_MAX {
            return Err(fail(ErrorCode::PayloadTooLarge, "error.payload_too_large")
                .with_param("max", PDF_TEXT_MAX));
        }
        // Stored now, indexed at the next quiet moments: a long PDF never holds up a stroke.
        self.batch.writes.push(Write::PdfText {
            pdf: a.pdf,
            pages: (1u32..)
                .zip(a.pages)
                .map(|(n, lines)| {
                    let lines = lines
                        .into_iter()
                        .map(|l| PdfLine {
                            text: l.text,
                            rect: l.rect,
                        })
                        .collect();
                    (n, lines)
                })
                .collect(),
            whole: true,
        });
        Ok(())
    }

    pub(crate) fn search_rebuild(&mut self, a: SearchRebuild) -> Result<SearchRebuilt, ApiError> {
        self.session(a.session)?;
        let mut ids: Vec<DocId> = self
            .catalogue
            .values()
            .filter(|m| indexable(m.kind))
            .map(|m| m.id)
            .collect();
        ids.sort_unstable();
        let documents = ids.len() as u32;
        self.batch.writes.extend(
            ids.into_iter()
                .map(|doc| Write::IndexDirty { doc, reload: true }),
        );
        Ok(SearchRebuilt { documents })
    }

    pub(crate) fn search_find(&mut self, a: SearchFind) -> Result<SearchResults, ApiError> {
        // A longer query searches with its start, as 0.3 used only its first twelve words.
        let text: String = a.text.chars().take(QUERY_MAX).collect();
        if let Some(course) = a.course {
            self.live_course(course)?;
        }
        // One character is not a search (the UI's rule, docs/screens/search.md), and neither
        // are words of one letter each: they would score every line.
        let longest = text
            .split(|c: char| !c.is_alphanumeric())
            .map(|w| w.chars().count())
            .max()
            .unwrap_or(0);
        if longest < QUERY_MIN {
            return Ok(SearchResults {
                hits: Vec::new(),
                total: 0,
                next: None,
                pending: self.unindexed.len() as u32,
            });
        }
        // The order of hits with the same score: courses as the library lists them, then
        // lectures and pages in order. Nothing in the trash has a place, so it is left out.
        let library = self.library_list()?;
        let mut courses: HashMap<DocId, (u32, String)> = HashMap::new();
        let mut pages: HashMap<DocId, PagePlace> = HashMap::new();
        // Sections by label key: the course, its place, the first page and the rank.
        let mut sections: Vec<(DocId, SectionRef, Option<DocId>, u32)> = Vec::new();
        let mut labels: Vec<(u32, DocId, String)> = Vec::new();
        for (rank, c) in (0u32..).zip(library.courses) {
            if a.course.is_some_and(|only| only != c.id) {
                continue;
            }
            let nb = self.notebook(c.id)?;
            let mut seq = 0;
            for (sid, entry) in notebook::sections(&nb) {
                if notebook::trashed(&nb, sid.0).is_some() {
                    continue;
                }
                let at = section_ref(sid, &entry);
                let live = Self::live_pages(&nb, sid);
                let key = sections.len() as u32;
                sections.push((c.id, at, live.first().map(|(p, _)| *p), seq + 1));
                labels.extend(
                    section_names(at.kind, at.number)
                        .into_iter()
                        .map(|name| (key, c.id, name)),
                );
                for (number, (pid, _)) in (1u32..).zip(live) {
                    seq += 1;
                    pages.insert(
                        pid,
                        PagePlace {
                            seq,
                            section: at,
                            number,
                        },
                    );
                }
            }
            courses.insert(c.id, (rank, c.title));
        }
        let offset = a.cursor.unwrap_or(0) as usize;
        let args = SearchArgs {
            text: &text,
            course: a.course,
            offset,
            limit: SEARCH_PAGE as usize,
            labels: &labels,
        };
        let mut rank = |p: &HitPlace| {
            let (course, _) = courses.get(&p.course)?;
            match p.what {
                HitWhat::Title => Some([*course, 0, 0]),
                HitWhat::Label(key) => {
                    let (_, _, _, seq) = sections.get(key as usize)?;
                    Some([*course, *seq, 0])
                }
                HitWhat::Pdf => Some([*course, pages.get(&p.page?)?.seq, 1]),
            }
        };
        let found = match self.backing.search(&args, &mut rank) {
            Ok(found) => found,
            Err(BackingError::Unsupported) => {
                return Err(fail(ErrorCode::NotImplemented, "error.not_implemented"));
            }
            Err(e) => return Err(storage(e)),
        };
        let mut hits = Vec::with_capacity(found.hits.len());
        for h in found.hits {
            let course_title = courses
                .get(&h.place.course)
                .map(|(_, t)| t.clone())
                .ok_or_else(|| internal("a hit outside the library"))?;
            let matches = h
                .marks
                .into_iter()
                .map(|(start, end)| TextRange { start, end })
                .collect();
            let (kind, section, page, page_number) = match h.place.what {
                HitWhat::Title => (HitKind::Course, None, None, None),
                HitWhat::Label(key) => {
                    let (_, at, first, _) = sections
                        .get(key as usize)
                        .ok_or_else(|| internal("a label hit without its section"))?;
                    (HitKind::Section, Some(*at), *first, None)
                }
                HitWhat::Pdf => {
                    let place = h.place.page.and_then(|p| pages.get(&p));
                    (
                        HitKind::Pdf,
                        place.map(|p| p.section),
                        h.place.page,
                        place.map(|p| p.number),
                    )
                }
            };
            hits.push(SearchHit {
                kind,
                course: h.place.course,
                course_title,
                section,
                page,
                page_number,
                snippet: h.snippet,
                matches,
                rect: h.rect,
            });
        }
        let seen = offset + hits.len();
        Ok(SearchResults {
            total: found.total as u32,
            next: (seen < found.total).then_some(seen as u32),
            pending: self.unindexed.len() as u32,
            hits,
        })
    }
}
