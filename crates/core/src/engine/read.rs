//! Lookups and queries: the library, a course, a section's pages, a page's ink, the reading
//! position and the trash list. Queries never write, with one exception the contract names:
//! listing the trash purges what has been there for 30 days.

use std::collections::HashMap;

use paigares_doc::loro::LoroDoc;
use paigares_doc::notebook::{PageEntry, SectionEntry};
use paigares_doc::{DocKind, library, notebook, page, private};
use paigares_model::ops::{
    Course, CourseSummary, IDS_MAX, LastPosition, Library, PageSummary, Pages, Position,
    SectionRef, SectionSummary, TRASH_DAYS, Trash, TrashItem, TrashRef,
};
use paigares_model::wire::{Binary, InkBatch, InkRecord};
use paigares_model::{ApiError, DocId, ErrorCode, SectionId, SectionKind, StrokeId};

use super::{Engine, fail};

const DAY_MS: u64 = 86_400_000;

/// A page with the course it belongs to.
pub(crate) struct PageCtx {
    pub course: DocId,
    pub nb: LoroDoc,
    pub entry: PageEntry,
    /// The page is in the trash, or its section or course is.
    pub in_trash: bool,
}

pub(crate) fn section_ref(id: SectionId, entry: &SectionEntry) -> SectionRef {
    SectionRef {
        id,
        kind: entry.kind,
        number: entry.number,
    }
}

impl Engine {
    /// The document of a course that is in the library, in the trash or not.
    pub(crate) fn course(&mut self, course: DocId) -> Result<LoroDoc, ApiError> {
        let lib = self.library()?;
        let known = library::course(&lib, course).is_some()
            && self
                .catalogue
                .get(&course)
                .is_some_and(|m| m.kind == DocKind::Notebook);
        if !known {
            return Err(fail(ErrorCode::NotFound, "error.course_not_found"));
        }
        self.notebook(course)
    }

    pub(crate) fn course_trashed(&mut self, course: DocId) -> Result<bool, ApiError> {
        Ok(library::trashed(&self.library()?, course).is_some())
    }

    /// A course that is not in the trash.
    pub(crate) fn live_course(&mut self, course: DocId) -> Result<LoroDoc, ApiError> {
        let nb = self.course(course)?;
        if self.course_trashed(course)? {
            return Err(fail(ErrorCode::Conflict, "error.in_trash"));
        }
        Ok(nb)
    }

    /// A section that is not in the trash, of a course that is not either.
    pub(crate) fn live_section(
        &mut self,
        course: DocId,
        section: SectionId,
    ) -> Result<(LoroDoc, SectionEntry), ApiError> {
        let nb = self.live_course(course)?;
        let entry = notebook::section(&nb, section)
            .ok_or_else(|| fail(ErrorCode::NotFound, "error.section_not_found"))?;
        if notebook::trashed(&nb, section.0).is_some() {
            return Err(fail(ErrorCode::Conflict, "error.in_trash"));
        }
        Ok((nb, entry))
    }

    /// A page that exists: it has a document and its course lists it.
    pub(crate) fn page_ctx(&mut self, page_id: DocId) -> Result<PageCtx, ApiError> {
        let missing = || fail(ErrorCode::NotFound, "error.page_not_found");
        let course = self
            .catalogue
            .get(&page_id)
            .filter(|m| m.kind == DocKind::Page)
            .and_then(|m| m.parent)
            .ok_or_else(missing)?;
        let nb = self.course(course).map_err(|e| {
            if e.code == ErrorCode::NotFound {
                missing()
            } else {
                e
            }
        })?;
        let entry = notebook::page(&nb, page_id).ok_or_else(missing)?;
        let in_trash = notebook::trashed(&nb, page_id.0).is_some()
            || notebook::trashed(&nb, entry.section.0).is_some()
            || self.course_trashed(course)?;
        Ok(PageCtx {
            course,
            nb,
            entry,
            in_trash,
        })
    }

    /// A page the lasso may change: not in the trash, and neither its section nor its course.
    pub(crate) fn live_page(&mut self, page_id: DocId) -> Result<PageCtx, ApiError> {
        let ctx = self.page_ctx(page_id)?;
        if ctx.in_trash {
            return Err(fail(ErrorCode::Conflict, "error.in_trash"));
        }
        Ok(ctx)
    }

    /// The pages of a section that are not in the trash, in order.
    pub(crate) fn live_pages(nb: &LoroDoc, section: SectionId) -> Vec<(DocId, PageEntry)> {
        let mut pages = notebook::pages_of(nb, section);
        pages.retain(|(id, _)| notebook::trashed(nb, id.0).is_none());
        pages
    }

    /// The last change of each course: of its own document or of any of its pages.
    fn course_updates(&self) -> HashMap<DocId, u64> {
        let mut out: HashMap<DocId, u64> = HashMap::new();
        for m in self.catalogue.values() {
            let course = match m.kind {
                DocKind::Notebook => m.id,
                DocKind::Page => match m.parent {
                    Some(p) => p,
                    None => continue,
                },
                _ => continue,
            };
            let at = out.entry(course).or_default();
            *at = (*at).max(m.updated);
        }
        out
    }

    pub(crate) fn library_list(&mut self) -> Result<Library, ApiError> {
        let lib = self.library()?;
        let updates = self.course_updates();
        let mut courses = Vec::new();
        for (id, entry) in library::courses(&lib) {
            if library::trashed(&lib, id).is_some() || !self.catalogue.contains_key(&id) {
                continue;
            }
            let nb = self.notebook(id)?;
            let lectures: Vec<(SectionId, SectionEntry)> = notebook::sections(&nb)
                .into_iter()
                .filter(|(s, e)| {
                    e.kind == SectionKind::Lecture && notebook::trashed(&nb, s.0).is_none()
                })
                .collect();
            courses.push(CourseSummary {
                id,
                title: notebook::title(&nb),
                paper: notebook::paper(&nb),
                lectures: lectures.len() as u32,
                last_lecture: lectures
                    .iter()
                    .max_by_key(|(_, e)| e.number)
                    .map(|(s, e)| section_ref(*s, e)),
                created_at: entry.created,
                updated_at: updates.get(&id).copied().unwrap_or(0).max(entry.created),
            });
        }
        courses.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.title.cmp(&b.title))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(Library { courses })
    }

    pub(crate) fn course_get(&mut self, course: DocId) -> Result<Course, ApiError> {
        let nb = self.live_course(course)?;
        let created = library::course(&self.library()?, course).map_or(0, |e| e.created);
        let updated = self.course_updates().get(&course).copied().unwrap_or(0);
        let sections = notebook::sections(&nb)
            .into_iter()
            .filter(|(s, _)| notebook::trashed(&nb, s.0).is_none())
            .map(|(id, entry)| {
                let pages = Self::live_pages(&nb, id);
                let last = pages
                    .iter()
                    .filter_map(|(p, _)| self.catalogue.get(p).map(|m| m.updated))
                    .max()
                    .unwrap_or(0);
                SectionSummary {
                    id,
                    kind: entry.kind,
                    number: entry.number,
                    created_at: entry.created,
                    updated_at: last.max(entry.created),
                    pages: pages.len() as u32,
                    first_page: pages.first().map(|(p, _)| *p),
                }
            })
            .collect();
        Ok(Course {
            id: course,
            title: notebook::title(&nb),
            paper: notebook::paper(&nb),
            created_at: created,
            updated_at: updated.max(created),
            sections,
        })
    }

    pub(crate) fn page_list(
        &mut self,
        course: DocId,
        section: SectionId,
    ) -> Result<Pages, ApiError> {
        let (nb, entry) = self.live_section(course, section)?;
        let mut pages = Vec::new();
        for ((id, _), number) in Self::live_pages(&nb, section).into_iter().zip(1u32..) {
            let m = self.catalogue.get(&id).copied();
            // The background lives in the page document, so a listed page is loaded (cached).
            let background = match m {
                Some(_) => page::background(&self.doc(id)?),
                None => None,
            };
            pages.push(PageSummary {
                id,
                number,
                rev: m.map_or(0, |m| m.rev),
                strokes: m.map_or(0, |m| m.strokes),
                ink_bottom: m.map_or(0.0, |m| m.ink_bottom),
                background,
            });
        }
        Ok(Pages {
            course,
            section: section_ref(section, &entry),
            paper: notebook::paper(&nb),
            pages,
        })
    }

    /// The ink of a page as a batch: all of it, or the given strokes that are still there.
    pub(crate) fn ink_page(
        &mut self,
        page_id: DocId,
        ids: Option<&[StrokeId]>,
    ) -> Result<Binary, ApiError> {
        if ids.is_some_and(|ids| ids.len() > IDS_MAX) {
            return Err(fail(ErrorCode::PayloadTooLarge, "error.too_many_ids"));
        }
        self.page_ctx(page_id)?;
        let doc = self.doc(page_id)?;
        let record = |id: StrokeId, s: page::StoredStroke| InkRecord {
            id,
            stroke: s.stroke,
            xf: s.xf,
            style: s.style,
            author: s.author,
        };
        let records = match ids {
            None => page::strokes(&doc)
                .into_iter()
                .map(|(id, s)| record(id, s))
                .collect(),
            Some(ids) => {
                let mut seen = std::collections::HashSet::with_capacity(ids.len());
                ids.iter()
                    .filter(|id| seen.insert(**id))
                    .filter_map(|id| page::stroke(&doc, *id).map(|s| record(*id, s)))
                    .collect()
            }
        };
        let batch = InkBatch {
            page: page_id,
            rev: self.catalogue.get(&page_id).map_or(0, |m| m.rev),
            records,
        };
        Ok(Binary(batch.encode()))
    }

    pub(crate) fn position_last(&mut self) -> Result<LastPosition, ApiError> {
        let positions = private::positions(&self.doc(self.private)?);
        let Some((course, entry)) = positions.into_iter().max_by_key(|(c, e)| (e.at, *c)) else {
            return Ok(LastPosition::default());
        };
        let position = match self.page_ctx(entry.page) {
            Ok(ctx) if !ctx.in_trash && ctx.course == course => Some(Position {
                course,
                section: ctx.entry.section,
                page: entry.page,
                y: entry.y,
                at: entry.at,
            }),
            Ok(_) => None,
            Err(e) if e.code == ErrorCode::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(LastPosition { position })
    }

    /// Everything in the trash, newest first.
    pub(crate) fn trash_items(&mut self) -> Result<Vec<TrashItem>, ApiError> {
        let lib = self.library()?;
        let mut items = Vec::new();
        for (course, _) in library::courses(&lib) {
            if !self.catalogue.contains_key(&course) {
                continue;
            }
            let nb = self.notebook(course)?;
            let title = notebook::title(&nb);
            let mut add = |target, at: u64, section, page_number| {
                items.push(TrashItem {
                    target,
                    course,
                    course_title: title.clone(),
                    section,
                    page_number,
                    trashed_at: at,
                    purge_at: at + TRASH_DAYS * DAY_MS,
                });
            };
            if let Some(t) = library::trashed(&lib, course) {
                add(TrashRef::Course { course }, t.at, None, None);
            }
            for (id, t) in notebook::trash(&nb) {
                if let Some(entry) = notebook::section(&nb, SectionId(id)) {
                    let section = SectionId(id);
                    add(
                        TrashRef::Section { course, section },
                        t.at,
                        Some(section_ref(section, &entry)),
                        None,
                    );
                } else if let Some(entry) = notebook::page(&nb, DocId(id)) {
                    let section = notebook::section(&nb, entry.section)
                        .map(|s| section_ref(entry.section, &s));
                    add(
                        TrashRef::Page { page: DocId(id) },
                        t.at,
                        section,
                        Some(t.n.unwrap_or(1)),
                    );
                }
            }
        }
        items.sort_by(|a, b| {
            b.trashed_at
                .cmp(&a.trashed_at)
                .then_with(|| format!("{:?}", a.target).cmp(&format!("{:?}", b.target)))
        });
        Ok(items)
    }

    pub(crate) fn trash_list(&mut self) -> Result<Trash, ApiError> {
        self.purge_due()?;
        Ok(Trash {
            items: self.trash_items()?,
        })
    }
}
