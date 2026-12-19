//! Search: keeping the index in step with the documents, and the queries.
//!
//! What a document contributes to the index ([`IndexDoc`]) is derived from the document alone:
//! a course its title, a page the PDF page behind it. [`Engine::end`] compares it with what the
//! index holds for every document the group changed and writes the difference in the same
//! group, so after a crash the index matches the documents. A rebuild derives it for every
//! document and replaces the index in one write.
//!
//! What is in the trash stays in the index; a query leaves it out, so a restore needs no
//! reindexing. The PDF text itself comes from `search.set_pdf_text`; the storage keeps it next
//! to the index and indexes it for every page that shows the PDF.
//!
//! Queries and texts never reach a log or an error message.

use std::collections::HashMap;

use paigares_doc::loro::LoroDoc;
use paigares_doc::{DocKind, notebook, page};
use paigares_model::ops::SectionRef;
use paigares_model::search::{
    HitKind, PDF_PAGES_MAX, PDF_TEXT_MAX, QUERY_MAX, SEARCH_PAGE, SearchFind, SearchHit,
    SearchRebuild, SearchRebuilt, SearchResults, SearchSetPdfText, TextRange,
};
use paigares_model::{ApiError, DocId, ErrorCode};

use super::read::section_ref;
use super::{Engine, fail, internal, storage};
use crate::backing::{BackingError, HitPlace, IndexDoc, IndexSource, SearchArgs, Write};

/// A page's place for the order of hits: its position in the course, its lecture and number.
struct PagePlace {
    seq: u32,
    section: SectionRef,
    number: u32,
}

impl Engine {
    /// What `id` contributes to the index now, from its document.
    pub(super) fn index_doc(
        &mut self,
        id: DocId,
        cache: bool,
    ) -> Result<Option<IndexDoc>, ApiError> {
        let Some(meta) = self.catalogue.get(&id).copied() else {
            return Ok(None);
        };
        match meta.kind {
            DocKind::Notebook => {
                let nb = self.read_doc(id, cache)?;
                let title = notebook::title(&nb);
                Ok((!title.is_empty()).then_some(IndexDoc {
                    owner: id,
                    course: id,
                    page: None,
                    source: IndexSource::Title(title),
                }))
            }
            DocKind::Page => {
                let Some(course) = meta.parent else {
                    return Ok(None);
                };
                let doc = self.read_doc(id, cache)?;
                Ok(page::background(&doc).map(|bg| IndexDoc {
                    owner: id,
                    course,
                    page: Some(id),
                    source: IndexSource::Pdf {
                        blob: bg.blob,
                        page: bg.page,
                    },
                }))
            }
            DocKind::Library | DocKind::Private => Ok(None),
        }
    }

    /// A document's main replica; without `cache` one that is not loaded is read without
    /// keeping it, so a rebuild does not fill memory with every page.
    fn read_doc(&mut self, id: DocId, cache: bool) -> Result<LoroDoc, ApiError> {
        if cache || self.docs.contains_key(&id) {
            self.doc(id)
        } else {
            self.load_checked(id)
        }
    }

    /// The index as the documents say it should be. A document that cannot be read is left
    /// out: it is not searchable, and everything else still is.
    pub(super) fn derive_index(&mut self) -> Vec<IndexDoc> {
        let mut ids: Vec<DocId> = self
            .catalogue
            .values()
            .filter(|m| matches!(m.kind, DocKind::Notebook | DocKind::Page))
            .map(|m| m.id)
            .collect();
        ids.sort_unstable();
        ids.into_iter()
            .filter_map(|id| self.index_doc(id, false).ok().flatten())
            .collect()
    }

    /// Queues a rebuild of the whole index from the documents in the current group.
    pub(super) fn queue_rebuild(&mut self) -> usize {
        let docs = self.derive_index();
        let n = docs.len();
        self.batch.index_rebuilt = Some(docs.iter().map(|d| (d.owner, d.clone())).collect());
        self.batch.writes.push(Write::RebuildIndex(docs));
        n
    }

    /// The index writes for the documents the group changed, and what the index holds after
    /// them.
    pub(super) fn index_changes(
        &mut self,
        touched: &[DocId],
        rebuilt: Option<&HashMap<DocId, IndexDoc>>,
        writes: &mut Vec<Write>,
    ) -> Result<Vec<(DocId, Option<IndexDoc>)>, ApiError> {
        let mut changes = Vec::new();
        for &id in touched {
            let want = self.index_doc(id, true)?;
            let base = match rebuilt {
                Some(rebuilt) => rebuilt.get(&id),
                None => self.index.get(&id),
            };
            if want.as_ref() == base {
                continue;
            }
            writes.push(match &want {
                Some(doc) => Write::Index(doc.clone()),
                None => Write::Unindex { doc: id },
            });
            changes.push((id, want));
        }
        Ok(changes)
    }

    /// Whether the index on disk and in memory is what the documents say. The answer names
    /// counts, never content.
    pub(crate) fn check_index(&mut self) -> Result<(), String> {
        let derived: HashMap<DocId, IndexDoc> = self
            .derive_index()
            .into_iter()
            .map(|d| (d.owner, d))
            .collect();
        let stored = self
            .backing
            .search_index()
            .map_err(|e| e.to_string())?
            .ok_or("the search index was never built")?;
        let stored: HashMap<DocId, IndexDoc> = stored.into_iter().map(|d| (d.owner, d)).collect();
        let differ = |a: &HashMap<DocId, IndexDoc>| {
            derived.iter().filter(|(k, v)| a.get(k) != Some(v)).count()
                + a.keys().filter(|k| !derived.contains_key(k)).count()
        };
        match (differ(&stored), differ(&self.index)) {
            (0, 0) => Ok(()),
            (disk, memory) => Err(format!(
                "search index: {} documents derived, {disk} differ on disk, {memory} in memory",
                derived.len()
            )),
        }
    }

    pub(crate) fn search_set_pdf_text(&mut self, a: SearchSetPdfText) -> Result<(), ApiError> {
        self.session(a.session)?;
        let bytes: usize = a.pages.iter().map(String::len).sum();
        if a.pages.len() > PDF_PAGES_MAX || bytes > PDF_TEXT_MAX {
            return Err(fail(ErrorCode::PayloadTooLarge, "error.payload_too_large")
                .with_param("max", PDF_TEXT_MAX));
        }
        self.batch.writes.push(Write::PdfText {
            pdf: a.pdf,
            pages: a.pages,
        });
        Ok(())
    }

    pub(crate) fn search_rebuild(&mut self, a: SearchRebuild) -> Result<SearchRebuilt, ApiError> {
        self.session(a.session)?;
        Ok(SearchRebuilt {
            documents: self.queue_rebuild() as u32,
        })
    }

    pub(crate) fn search_find(&mut self, a: SearchFind) -> Result<SearchResults, ApiError> {
        // A longer query searches with its start, as 0.3 used only its first twelve words.
        let text: String = a.text.chars().take(QUERY_MAX).collect();
        if let Some(course) = a.course {
            self.live_course(course)?;
        }
        // The order of hits with the same score: courses as the library lists them, then
        // lectures and pages in order. Nothing in the trash has a place, so it is left out.
        let library = self.library_list()?;
        let mut courses: HashMap<DocId, (u32, String)> = HashMap::new();
        let mut pages: HashMap<DocId, PagePlace> = HashMap::new();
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
                for (number, (pid, _)) in (1u32..).zip(Self::live_pages(&nb, sid)) {
                    seq += 1;
                    pages.insert(
                        pid,
                        PagePlace {
                            seq,
                            section: section_ref(sid, &entry),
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
        };
        let mut rank = |p: &HitPlace| {
            let (course, _) = courses.get(&p.course)?;
            if p.title {
                return Some([*course, 0, 0]);
            }
            let place = pages.get(&p.page?)?;
            Some([*course, place.seq, 0])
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
            let title = courses
                .get(&h.place.course)
                .map(|(_, t)| t.clone())
                .ok_or_else(|| internal("a hit outside the library"))?;
            let place = h.place.page.and_then(|p| pages.get(&p));
            hits.push(SearchHit {
                kind: if h.place.title {
                    HitKind::Course
                } else {
                    HitKind::Pdf
                },
                course: h.place.course,
                course_title: title,
                section: place.map(|p| p.section),
                page: h.place.page,
                page_number: place.map(|p| p.number),
                snippet: h.snippet,
                matches: h
                    .marks
                    .into_iter()
                    .map(|(start, end)| TextRange { start, end })
                    .collect(),
            });
        }
        let seen = offset + hits.len();
        Ok(SearchResults {
            total: found.total as u32,
            next: (seen < found.total).then_some(seen as u32),
            hits,
        })
    }
}
