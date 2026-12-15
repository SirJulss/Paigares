//! `import.legacy`: Paigares 0.3 notes into this core (`paigares-import-v03` reads, maps and checks;
//! this file writes and reads back).
//!
//! - Each notebook is written in its own transaction and saved before the next one starts, so a
//!   large import never holds everything in memory, and an import that stops half-way keeps
//!   what it saved: running it again adds the rest (every id is derived from the 0.3 data).
//! - The writes go to a session replica under the session's peer, like every command, but join
//!   no undo journal: the import is not one step to take back.
//! - Nothing already there is changed: an existing course keeps its title, paper and trash
//!   state; an existing page gets only the strokes it lacks (matched by identity) and a
//!   background if it has none.
//! - A course's and its pages' last change is 0.3's `modified`, so the library lists the
//!   imported courses in 0.3's order.
//! - Afterwards the result is read back from the stored documents and compared with the 0.3
//!   data ([`paigares_import_v03::verify`]); the report names every deviation by position.

use std::collections::HashSet;
use std::path::Path;

use paigares_doc::loro::LoroValue;
use paigares_doc::notebook::{PageEntry, SectionEntry, TrashEntry};
use paigares_doc::value::id_key;
use paigares_doc::{DocKind, key, library, new_page_at, notebook, page};
use paigares_import_v03::plan::{PlannedNotebook, plan};
use paigares_import_v03::verify::{ResultCourse, ResultPage, ResultView};
use paigares_import_v03::{ids, source, verify};
use paigares_model::import::{ImportCounts, ImportReport, ImportV03};
use paigares_model::{ApiError, DocId, ErrorCode, SectionKind, SessionId};

use super::write::value;
use super::{Engine, fail, internal, storage};
use crate::journal::Slot;

fn slot(doc: DocId, map: &'static str, key: impl Into<String>) -> Slot {
    Slot {
        doc,
        map,
        key: key.into(),
    }
}

impl Engine {
    pub(crate) fn import_v03(&mut self, a: ImportV03) -> Result<ImportReport, ApiError> {
        self.session(a.session)?;
        let root = source::read_root(Path::new(&a.root)).map_err(|e| {
            fail(ErrorCode::NotFound, "error.import_folder").with_param("reason", e.to_string())
        })?;
        let plan = plan(&root, self.env.now_ms());
        let mut created = ImportCounts::default();
        for nb in &plan.notebooks {
            self.import_notebook(a.session, nb, &mut created)?;
            // Saved notebook by notebook (see the module documentation); the group the command
            // runs in saves what follows.
            self.end()?;
            self.begin();
        }
        let view = self.import_view(&plan.notebooks)?;
        let mut report = ImportReport {
            ok: false,
            counts: ImportCounts {
                created_courses: created.created_courses,
                created_pages: created.created_pages,
                created_strokes: created.created_strokes,
                created_blobs: created.created_blobs,
                ..verify::counts(&root, &view)
            },
            deviations: plan.deviations,
        };
        report.deviations.extend(verify::verify(&root, &view));
        report.finish();
        Ok(report)
    }

    fn import_notebook(
        &mut self,
        session: SessionId,
        nb: &PlannedNotebook,
        created: &mut ImportCounts,
    ) -> Result<(), ApiError> {
        // Blobs first: a document never names a blob that is not stored.
        for p in &nb.pages {
            if let Some((file, bg)) = &p.background
                && !self.backing.blob_has(&bg.blob).map_err(storage)?
            {
                let bytes = std::fs::read(file).map_err(internal)?;
                let hash = self.backing.blob_put(&bytes).map_err(storage)?;
                if hash != bg.blob {
                    // The file changed while the import ran; the verification reports the page.
                    continue;
                }
                created.created_blobs += 1;
            }
        }
        let mut txn = self.txn(session)?;
        let mut touched: Vec<DocId> = Vec::new();
        let result = self.write_notebook(&mut txn, nb, created, &mut touched);
        if let Err(e) = result {
            self.abort(txn);
            return Err(e);
        }
        let changes = self.finish(txn)?;
        if changes.is_empty() {
            return Ok(());
        }
        self.announce(None, &changes)?;
        // The course's last change is 0.3's, not this run's.
        for doc in touched {
            if let Some(m) = self.catalogue.get_mut(&doc) {
                m.updated = nb.updated;
                self.batch.summaries.insert(doc);
            }
        }
        Ok(())
    }

    fn write_notebook(
        &mut self,
        txn: &mut super::Txn,
        nb: &PlannedNotebook,
        created: &mut ImportCounts,
        touched: &mut Vec<DocId>,
    ) -> Result<(), ApiError> {
        let now = self.env.now_ms();
        let library_id = self.library;
        let lib = self.library()?;
        let course = nb.course;
        let conflict = || fail(ErrorCode::Conflict, "error.id_exists");
        if library::course(&lib, course).is_none() {
            match self.catalogue.get(&course).map(|m| m.kind) {
                // Left from an undone creation: the document is there, the course is not.
                Some(DocKind::Notebook) => {
                    self.notebook(course)?;
                    let v = LoroValue::from(nb.title.as_str());
                    self.set(txn, slot(course, key::META, notebook::TITLE), Some(v))?;
                }
                Some(_) => return Err(conflict()),
                None => {
                    let doc =
                        notebook::new_notebook(&nb.title, nb.paper, nb.created, Some(txn.peer))
                            .map_err(internal)?;
                    self.swept.insert(course);
                    self.create(txn, course, DocKind::Notebook, None, doc)?;
                }
            }
            let section = SectionEntry {
                kind: SectionKind::Lecture,
                number: 1,
                created: nb.created,
            };
            self.set(
                txn,
                slot(course, notebook::SECTIONS, id_key(nb.section.0)),
                Some(value(&section)?),
            )?;
            let entry = library::CourseEntry {
                created: nb.created,
            };
            self.set(
                txn,
                slot(library_id, library::COURSES, id_key(course.0)),
                Some(value(&entry)?),
            )?;
            if nb.trashed {
                let at = TrashEntry { at: now, n: None };
                self.set(
                    txn,
                    slot(library_id, library::TRASH, id_key(course.0)),
                    Some(value(&at)?),
                )?;
            }
            created.created_courses += 1;
            touched.push(course);
        }
        let nb_view = self.view(txn, course)?;
        for p in &nb.pages {
            let new_page = notebook::page(&nb_view, p.id).is_none();
            if new_page {
                match self.catalogue.get(&p.id) {
                    Some(m) if m.kind == DocKind::Page && m.parent == Some(course) => {}
                    Some(_) => return Err(conflict()),
                    None => {
                        let doc =
                            new_page_at(course, nb.created, Some(txn.peer)).map_err(internal)?;
                        self.create(txn, p.id, DocKind::Page, Some(course), doc)?;
                    }
                }
                let entry = PageEntry {
                    section: nb.section,
                    order: p.order,
                    created: nb.created,
                };
                self.set(
                    txn,
                    slot(course, notebook::PAGE_INDEX, id_key(p.id.0)),
                    Some(value(&entry)?),
                )?;
                if p.removed {
                    let at = TrashEntry {
                        at: now,
                        n: Some(p.order),
                    };
                    self.set(
                        txn,
                        slot(course, notebook::TRASH, id_key(p.id.0)),
                        Some(value(&at)?),
                    )?;
                }
                created.created_pages += 1;
            }
            let page_view = self.view(txn, p.id)?;
            let mut wrote = false;
            if let Some((_, bg)) = &p.background
                && page::background(&page_view).is_none()
                && self.backing.blob_has(&bg.blob).map_err(storage)?
            {
                let v = page::encode_background(bg).map_err(internal)?;
                self.set(txn, slot(p.id, key::META, page::BG), Some(v))?;
                wrote = true;
            }
            let have: HashSet<[u8; 10]> = page::stroke_ids(&page_view)
                .into_iter()
                .map(ids::identity)
                .collect();
            for s in &p.strokes {
                if have.contains(&ids::identity(s.id)) {
                    continue;
                }
                let k = id_key(s.id.0);
                self.set(
                    txn,
                    slot(p.id, page::INK, k.clone()),
                    Some(LoroValue::from(s.bytes.clone())),
                )?;
                self.set(
                    txn,
                    slot(p.id, page::INK_AUTHOR, k),
                    Some(page::encode_author(self.user)),
                )?;
                created.created_strokes += 1;
                wrote = true;
            }
            if new_page || wrote {
                touched.push(p.id);
            }
        }
        if !touched.is_empty() && !touched.contains(&course) {
            touched.push(course);
        }
        Ok(())
    }

    /// The result as the stored documents hold it, for the verification.
    fn import_view(&mut self, notebooks: &[PlannedNotebook]) -> Result<ResultView, ApiError> {
        let library: Vec<DocId> = self
            .library_list()?
            .courses
            .into_iter()
            .map(|c| c.id)
            .collect();
        let lib = self.library()?;
        let mut view = ResultView {
            library,
            ..ResultView::default()
        };
        for nb in notebooks {
            let known = library::course(&lib, nb.course).is_some()
                && self
                    .catalogue
                    .get(&nb.course)
                    .is_some_and(|m| m.kind == DocKind::Notebook);
            if !known {
                continue;
            }
            let nb_doc = self.doc(nb.course)?;
            let mut course = ResultCourse {
                title: notebook::title(&nb_doc),
                trashed: library::trashed(&lib, nb.course).is_some(),
                pages: Vec::new(),
            };
            for (id, _) in notebook::pages_of(&nb_doc, nb.section) {
                if !self.catalogue.contains_key(&id) {
                    continue;
                }
                let doc = self.doc(id)?;
                let background = page::background(&doc);
                let blob_stored = match &background {
                    Some(bg) => self.backing.blob_has(&bg.blob).map_err(storage)?,
                    None => false,
                };
                course.pages.push(ResultPage {
                    id,
                    trashed: notebook::trashed(&nb_doc, id.0).is_some(),
                    background,
                    blob_stored,
                    strokes: page::strokes(&doc)
                        .into_iter()
                        .map(|(sid, s)| (sid, s.stroke))
                        .collect(),
                });
            }
            view.courses.insert(nb.course, course);
        }
        Ok(view)
    }
}
