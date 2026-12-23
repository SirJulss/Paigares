//! Commands on courses, sections and pages, the trash, preferences and the reading position.

use std::collections::HashSet;

use paigares_doc::loro::LoroValue;
use paigares_doc::notebook::{PageEntry, SectionEntry, TrashEntry};
use paigares_doc::value::{id_key, map_set, to_value};
use paigares_doc::{DocKind, key, library, new_page_at, notebook, page, private};
use paigares_model::ops::{
    Applied, CourseCreate, CourseCreated, CourseRename, CourseSetPaper, CourseTrash, Event,
    IDS_MAX, InkDelta, Location, PageRev, PageTrash, Paper, PositionSet, Prefs, PrefsSet, Purged,
    Restored, SectionCreate, SectionCreated, SectionRef, SectionTrash, TITLE_MAX, TRASH_DAYS,
    TrashEmpty, TrashPurge, TrashRef, TrashRestore, check_title, first_page_id,
};
use paigares_model::{ApiError, DocId, ErrorCode, SectionId, SectionKind, SessionId};
use serde::Serialize;

use super::{DEVICE_PREFS_KEY, DevicePrefs, Engine, FOLDS_PER_SWITCH, Txn, fail, internal};
use crate::backing::Write;
use crate::journal::Slot;

const DAY_MS: u64 = 86_400_000;

fn slot(doc: DocId, map: &'static str, key: impl Into<String>) -> Slot {
    Slot {
        doc,
        map,
        key: key.into(),
    }
}

pub(crate) fn value<T: Serialize>(v: &T) -> Result<LoroValue, ApiError> {
    to_value(v).map_err(internal)
}

fn title_error(key: &'static str) -> ApiError {
    let e = fail(ErrorCode::BadRequest, key);
    if key == "error.title_too_long" {
        e.with_param("max", TITLE_MAX)
    } else {
        e
    }
}

fn id_exists() -> ApiError {
    fail(ErrorCode::Conflict, "error.id_exists")
}

fn not_in_trash() -> ApiError {
    fail(ErrorCode::Conflict, "error.not_in_trash")
}

impl Engine {
    pub(crate) fn applied(
        &self,
        session: SessionId,
        deltas: &[InkDelta],
        in_trash: bool,
    ) -> Applied {
        Applied {
            undo: self.undo_state(session),
            pages: deltas
                .iter()
                .map(|d| PageRev {
                    page: d.page,
                    rev: d.rev,
                })
                .collect(),
            in_trash,
        }
    }

    /// Whether `id` is free for a new course, section or page of `course`. A page document of
    /// the same course may be left from an undone creation and is used again.
    fn id_free(&self, id: DocId, course: DocId, kind: DocKind) -> bool {
        match self.catalogue.get(&id) {
            None => true,
            Some(m) => {
                m.kind == kind
                    && match kind {
                        DocKind::Page => m.parent == Some(course),
                        _ => id == course,
                    }
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Courses
    // -----------------------------------------------------------------------------------------

    pub(crate) fn course_create(&mut self, a: CourseCreate) -> Result<CourseCreated, ApiError> {
        self.session(a.session)?;
        let title = check_title(&a.title).map_err(title_error)?.to_owned();
        let page = first_page_id(a.section);
        let lib = self.library()?;
        if library::course(&lib, a.id).is_some() {
            // The same call again (a retry, a double tap) gets the same answer; the same id
            // with anything else is a conflict.
            let nb = self.course(a.id).map_err(|_| id_exists())?;
            let same = notebook::section(&nb, a.section)
                .is_some_and(|s| s.kind == SectionKind::Lecture && s.number == 1)
                && notebook::page(&nb, page).is_some_and(|p| p.section == a.section)
                && notebook::title(&nb) == title;
            if !same {
                return Err(id_exists());
            }
        } else {
            let free = a.id.0 != a.section.0
                && self.id_free(a.id, a.id, DocKind::Notebook)
                && self.id_free(page, a.id, DocKind::Page)
                && !self.catalogue.contains_key(&DocId(a.section.0));
            if !free {
                return Err(id_exists());
            }
            let now = self.env.now_ms();
            let library_id = self.library;
            self.step(a.session, |e, txn| {
                if e.catalogue.contains_key(&a.id) {
                    // Left from an undone creation: the document is there, the course is not.
                    e.notebook(a.id)?;
                    let v = LoroValue::from(title.as_str());
                    e.set(txn, slot(a.id, key::META, notebook::TITLE), Some(v))?;
                } else {
                    let nb = notebook::new_notebook(&title, Paper::default(), now, Some(txn.peer))
                        .map_err(internal)?;
                    e.swept.insert(a.id);
                    e.create(txn, a.id, DocKind::Notebook, None, nb)?;
                }
                e.add_section(txn, a.id, a.section, 1, now)?;
                let entry = library::CourseEntry { created: now };
                e.set(
                    txn,
                    slot(library_id, library::COURSES, id_key(a.id.0)),
                    Some(value(&entry)?),
                )
            })?;
        }
        Ok(CourseCreated {
            course: a.id,
            section: a.section,
            page,
            undo: self.undo_state(a.session),
        })
    }

    /// Writes a new lecture and its first page into a course.
    pub(crate) fn add_section(
        &mut self,
        txn: &mut Txn,
        course: DocId,
        section: SectionId,
        number: u16,
        now: u64,
    ) -> Result<(), ApiError> {
        let entry = SectionEntry {
            kind: SectionKind::Lecture,
            number,
            created: now,
        };
        self.set(
            txn,
            slot(course, notebook::SECTIONS, id_key(section.0)),
            Some(value(&entry)?),
        )?;
        self.add_page(txn, course, section, first_page_id(section), 1, now)
    }

    /// Writes a page into a course: its document, unless one is left from an undone creation,
    /// and its entry in the course's page index.
    pub(crate) fn add_page(
        &mut self,
        txn: &mut Txn,
        course: DocId,
        section: SectionId,
        page: DocId,
        order: u32,
        now: u64,
    ) -> Result<(), ApiError> {
        if !self.catalogue.contains_key(&page) {
            let doc = new_page_at(course, now, Some(txn.peer)).map_err(internal)?;
            self.create(txn, page, DocKind::Page, Some(course), doc)?;
        }
        let entry = PageEntry {
            section,
            order,
            created: now,
        };
        self.set(
            txn,
            slot(course, notebook::PAGE_INDEX, id_key(page.0)),
            Some(value(&entry)?),
        )
    }

    pub(crate) fn course_rename(&mut self, a: CourseRename) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        let title = check_title(&a.title).map_err(title_error)?.to_owned();
        self.live_course(a.course)?;
        self.step(a.session, |e, txn| {
            let v = LoroValue::from(title.as_str());
            e.set(txn, slot(a.course, key::META, notebook::TITLE), Some(v))
        })?;
        Ok(self.applied(a.session, &[], false))
    }

    pub(crate) fn course_set_paper(&mut self, a: CourseSetPaper) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        self.live_course(a.course)?;
        self.step(a.session, |e, txn| {
            e.set(
                txn,
                slot(a.course, key::META, notebook::PAPER),
                Some(value(&a.paper)?),
            )
        })?;
        Ok(self.applied(a.session, &[], false))
    }

    pub(crate) fn course_trash(&mut self, a: CourseTrash) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        self.live_course(a.course)?;
        let entry = TrashEntry {
            at: self.env.now_ms(),
            n: None,
        };
        let library_id = self.library;
        self.step(a.session, |e, txn| {
            e.set(
                txn,
                slot(library_id, library::TRASH, id_key(a.course.0)),
                Some(value(&entry)?),
            )
        })?;
        Ok(self.applied(a.session, &[], false))
    }

    // -----------------------------------------------------------------------------------------
    // Sections and pages
    // -----------------------------------------------------------------------------------------

    pub(crate) fn section_create(&mut self, a: SectionCreate) -> Result<SectionCreated, ApiError> {
        self.session(a.session)?;
        let page = first_page_id(a.id);
        let nb = self.course(a.course)?;
        let number = match notebook::section(&nb, a.id) {
            // The same call again gets the same answer.
            Some(entry) => entry.number,
            None => {
                if self.course_trashed(a.course)? {
                    return Err(fail(ErrorCode::Conflict, "error.in_trash"));
                }
                if self.catalogue.contains_key(&DocId(a.id.0))
                    || !self.id_free(page, a.course, DocKind::Page)
                {
                    return Err(id_exists());
                }
                // Lectures in the trash count too, so numbers never repeat.
                let highest = notebook::sections(&nb)
                    .iter()
                    .filter(|(_, e)| e.kind == SectionKind::Lecture)
                    .map(|(_, e)| e.number)
                    .max()
                    .unwrap_or(0);
                let number = highest
                    .checked_add(1)
                    .ok_or_else(|| fail(ErrorCode::Conflict, "error.id_exists"))?;
                let now = self.env.now_ms();
                self.step(a.session, |e, txn| {
                    e.add_section(txn, a.course, a.id, number, now)
                })?;
                number
            }
        };
        Ok(SectionCreated {
            section: SectionRef {
                id: a.id,
                kind: SectionKind::Lecture,
                number,
            },
            page,
            undo: self.undo_state(a.session),
        })
    }

    pub(crate) fn section_trash(&mut self, a: SectionTrash) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        self.live_section(a.course, a.section)?;
        let entry = TrashEntry {
            at: self.env.now_ms(),
            n: None,
        };
        self.step(a.session, |e, txn| {
            e.set(
                txn,
                slot(a.course, notebook::TRASH, id_key(a.section.0)),
                Some(value(&entry)?),
            )
        })?;
        Ok(self.applied(a.session, &[], false))
    }

    pub(crate) fn page_trash(&mut self, a: PageTrash) -> Result<Applied, ApiError> {
        self.session(a.session)?;
        let ctx = self.page_ctx(a.page)?;
        if notebook::trashed(&ctx.nb, a.page.0).is_some() {
            return Err(fail(ErrorCode::Conflict, "error.in_trash"));
        }
        let number = Self::live_pages(&ctx.nb, ctx.entry.section)
            .iter()
            .position(|(p, _)| *p == a.page)
            .map_or(1, |i| i as u32 + 1);
        let entry = TrashEntry {
            at: self.env.now_ms(),
            n: Some(number),
        };
        self.step(a.session, |e, txn| {
            e.set(
                txn,
                slot(ctx.course, notebook::TRASH, id_key(a.page.0)),
                Some(value(&entry)?),
            )
        })?;
        Ok(self.applied(a.session, &[], false))
    }

    // -----------------------------------------------------------------------------------------
    // Trash
    // -----------------------------------------------------------------------------------------

    pub(crate) fn trash_restore(&mut self, a: TrashRestore) -> Result<Restored, ApiError> {
        self.session(a.session)?;
        let library_id = self.library;
        // Brings back the item and any trashed course or section above it.
        let course_slot = |course: DocId| slot(library_id, library::TRASH, id_key(course.0));
        let location = match a.target {
            TrashRef::Course { course } => {
                self.course(course).map_err(|_| not_in_trash())?;
                if !self.course_trashed(course)? {
                    return Err(not_in_trash());
                }
                self.step(a.session, |e, txn| e.set(txn, course_slot(course), None))?;
                Location::Course { course }
            }
            TrashRef::Section { course, section } => {
                let nb = self.course(course).map_err(|_| not_in_trash())?;
                if notebook::section(&nb, section).is_none()
                    || notebook::trashed(&nb, section.0).is_none()
                {
                    return Err(not_in_trash());
                }
                self.step(a.session, |e, txn| {
                    e.set(txn, course_slot(course), None)?;
                    e.set(txn, slot(course, notebook::TRASH, id_key(section.0)), None)
                })?;
                Location::Course { course }
            }
            TrashRef::Page { page } => {
                let ctx = self.page_ctx(page).map_err(|_| not_in_trash())?;
                if notebook::trashed(&ctx.nb, page.0).is_none() {
                    return Err(not_in_trash());
                }
                let (course, section) = (ctx.course, ctx.entry.section);
                self.step(a.session, |e, txn| {
                    e.set(txn, course_slot(course), None)?;
                    e.set(txn, slot(course, notebook::TRASH, id_key(section.0)), None)?;
                    e.set(txn, slot(course, notebook::TRASH, id_key(page.0)), None)
                })?;
                Location::Page {
                    course,
                    section,
                    page,
                    rect: None,
                }
            }
        };
        Ok(Restored {
            location,
            undo: self.undo_state(a.session),
        })
    }

    fn in_trash(&mut self, target: &TrashRef) -> Result<bool, ApiError> {
        let found = |r: Result<bool, ApiError>| match r {
            Err(e) if e.code == ErrorCode::NotFound => Ok(false),
            other => other,
        };
        match *target {
            TrashRef::Course { course } => found(
                self.course(course)
                    .and_then(|_| self.course_trashed(course)),
            ),
            TrashRef::Section { course, section } => found(self.course(course).map(|nb| {
                notebook::section(&nb, section).is_some()
                    && notebook::trashed(&nb, section.0).is_some()
            })),
            TrashRef::Page { page } => found(
                self.page_ctx(page)
                    .map(|ctx| notebook::trashed(&ctx.nb, page.0).is_some()),
            ),
        }
    }

    pub(crate) fn trash_purge(&mut self, a: TrashPurge) -> Result<Purged, ApiError> {
        self.session(a.session)?;
        if a.targets.len() > IDS_MAX {
            return Err(fail(ErrorCode::PayloadTooLarge, "error.too_many_ids"));
        }
        for target in &a.targets {
            if !self.in_trash(target)? {
                return Err(not_in_trash());
            }
        }
        self.purge(Some(a.session), &a.targets)?;
        Ok(Purged {
            items: a.targets.len() as u32,
        })
    }

    pub(crate) fn trash_empty(&mut self, a: TrashEmpty) -> Result<Purged, ApiError> {
        self.session(a.session)?;
        let targets: Vec<TrashRef> = self.trash_items()?.into_iter().map(|i| i.target).collect();
        self.purge(Some(a.session), &targets)?;
        Ok(Purged {
            items: targets.len() as u32,
        })
    }

    /// Deletes items for good: their documents, their entries, and every journal step that
    /// touches them, in every session. `by` is the session that asked, or nobody when the 30 days
    /// of the trash are over; the events name it.
    fn purge(&mut self, by: Option<SessionId>, targets: &[TrashRef]) -> Result<(), ApiError> {
        if targets.is_empty() {
            return Ok(());
        }
        let mut dead_docs: HashSet<DocId> = HashSet::new();
        let mut dead_keys: HashSet<String> = HashSet::new();
        let mut courses: Vec<DocId> = Vec::new();
        for target in targets {
            match *target {
                TrashRef::Course { course } => {
                    if !self.catalogue.contains_key(&course) {
                        continue;
                    }
                    let pages: Vec<DocId> = self
                        .catalogue
                        .values()
                        .filter(|m| m.parent == Some(course))
                        .map(|m| m.id)
                        .collect();
                    for doc in pages.into_iter().chain([course]) {
                        self.delete_doc(doc);
                        dead_docs.insert(doc);
                    }
                    let k = id_key(course.0);
                    self.direct(self.library, |d| {
                        map_set(d, library::COURSES, &k, None)?;
                        map_set(d, library::TRASH, &k, None)
                    })?;
                    self.direct(self.private, |d| private::set_position(d, course, None))?;
                    dead_keys.insert(k);
                    self.emit(Event::CourseChanged {
                        course,
                        session: by,
                    });
                }
                TrashRef::Section { course, section } => {
                    if !self.catalogue.contains_key(&course) {
                        continue;
                    }
                    let nb = self.notebook(course)?;
                    let pages: Vec<DocId> = notebook::pages_of(&nb, section)
                        .into_iter()
                        .map(|(p, _)| p)
                        .collect();
                    let keys: Vec<String> = pages
                        .iter()
                        .map(|p| id_key(p.0))
                        .chain([id_key(section.0)])
                        .collect();
                    self.direct(course, |d| {
                        for k in &keys {
                            map_set(d, notebook::PAGE_INDEX, k, None)?;
                            map_set(d, notebook::BACKGROUNDS, k, None)?;
                            map_set(d, notebook::SECTIONS, k, None)?;
                            map_set(d, notebook::TRASH, k, None)?;
                        }
                        Ok(())
                    })?;
                    for p in pages {
                        if self.catalogue.contains_key(&p) {
                            self.delete_doc(p);
                        }
                        dead_docs.insert(p);
                    }
                    dead_keys.extend(keys);
                    courses.push(course);
                }
                TrashRef::Page { page } => {
                    let Some(course) = self.catalogue.get(&page).and_then(|m| m.parent) else {
                        continue;
                    };
                    let k = id_key(page.0);
                    if self.catalogue.contains_key(&course) {
                        self.notebook(course)?;
                        self.direct(course, |d| {
                            map_set(d, notebook::PAGE_INDEX, &k, None)?;
                            map_set(d, notebook::BACKGROUNDS, &k, None)?;
                            map_set(d, notebook::TRASH, &k, None)
                        })?;
                        courses.push(course);
                    }
                    self.delete_doc(page);
                    dead_docs.insert(page);
                    dead_keys.insert(k);
                }
            }
        }
        // Journal steps never bring back what was deleted for good.
        let sessions: Vec<SessionId> = self.sessions.keys().copied().collect();
        for session in sessions {
            let dropped = self.journal_mut(session)?.forget(|s| {
                dead_docs.contains(&s.doc) || (s.map != key::META && dead_keys.contains(&s.key))
            });
            if dropped {
                let undo = self.undo_state(session);
                self.emit(Event::UndoChanged { session, undo });
            }
        }
        self.emit(Event::TrashChanged);
        self.emit(Event::LibraryChanged);
        for course in courses {
            if self.catalogue.contains_key(&course) {
                self.emit(Event::CourseChanged {
                    course,
                    session: by,
                });
            }
        }
        Ok(())
    }

    /// Purges everything that has been in the trash for 30 days.
    pub(crate) fn purge_due(&mut self) -> Result<(), ApiError> {
        let now = self.env.now_ms();
        let due: Vec<TrashRef> = self
            .trash_items()?
            .into_iter()
            .filter(|i| i.purge_at <= now)
            .map(|i| i.target)
            .collect();
        self.purge(None, &due)
    }

    /// Whether a page holds ink. The stroke count the catalogue keeps answers for a written
    /// page without reading it. A count of 0 is not trusted (a device paired by a build before
    /// issue 47 was fixed has 0 for written pages), so such a page is read; one that cannot be
    /// read counts as written: when in doubt it stays.
    pub(crate) fn has_ink(&mut self, page_id: DocId) -> bool {
        if self.catalogue.get(&page_id).is_some_and(|m| m.strokes > 0) {
            return true;
        }
        let doc = match self.docs.get(&page_id) {
            Some(loaded) => Ok(loaded.doc.clone()),
            None => self.load_checked(page_id),
        };
        doc.map_or(true, |d| {
            !paigares_doc::value::map_entries(&d, page::INK).is_empty()
        })
    }

    /// Whether a leftover may be deleted: only this device ever wrote it, and it holds no ink
    /// (a course: none of its pages here does). Ink is never deleted because nothing lists
    /// its page: the entry may be gone because another device undid the creation of the
    /// course, section or page without knowing of the ink, and before this rule the sweep took
    /// the only copy of what was written (found by the sync property; plan, I4).
    fn leftover(&mut self, doc: DocId) -> bool {
        let Some(meta) = self.catalogue.get(&doc).copied() else {
            return false;
        };
        let written = match meta.kind {
            DocKind::Page => self.has_ink(doc),
            DocKind::Notebook => {
                let pages: Vec<DocId> = self
                    .catalogue
                    .values()
                    .filter(|m| m.parent == Some(doc))
                    .map(|m| m.id)
                    .collect();
                pages.into_iter().any(|p| self.has_ink(p))
            }
            DocKind::Library | DocKind::Private => true,
        };
        !written && self.only_mine(doc)
    }

    /// At the start: deletes empty documents no course of the library owns (an undone creation,
    /// with the journal that could bring it back gone) and purges courses that are due.
    pub(crate) fn sweep_library(&mut self) -> Result<(), ApiError> {
        let lib = self.library()?;
        let mut orphans: Vec<(bool, DocId)> = self
            .catalogue
            .values()
            .filter(|m| match m.kind {
                DocKind::Notebook => library::course(&lib, m.id).is_none(),
                DocKind::Page => m.parent.is_none_or(|p| library::course(&lib, p).is_none()),
                _ => false,
            })
            .map(|m| (m.kind == DocKind::Notebook, m.id))
            .collect();
        // Pages first: a course goes only when no page of it with ink is left here.
        orphans.sort_unstable();
        for (_, doc) in orphans {
            // A document from another device waits for its course to arrive by sync.
            if self.leftover(doc) {
                self.delete_doc(doc);
            }
        }
        let now = self.env.now_ms();
        let due: Vec<TrashRef> = library::courses(&lib)
            .into_iter()
            .filter(|(c, _)| {
                library::trashed(&lib, *c).is_some_and(|t| t.at + TRASH_DAYS * DAY_MS <= now)
            })
            .map(|(course, _)| TrashRef::Course { course })
            .collect();
        self.purge(None, &due)
    }

    /// On a course's first use in a run: deletes empty page documents its index does not list
    /// and purges its sections and pages that are due.
    pub(crate) fn sweep_course(
        &mut self,
        course: DocId,
        nb: &paigares_doc::loro::LoroDoc,
    ) -> Result<(), ApiError> {
        let orphans: Vec<DocId> = self
            .catalogue
            .values()
            .filter(|m| m.parent == Some(course) && notebook::page(nb, m.id).is_none())
            .map(|m| m.id)
            .collect();
        for doc in orphans {
            // A page from another device waits for its index entry to arrive by sync.
            if self.leftover(doc) {
                self.delete_doc(doc);
            }
        }
        let now = self.env.now_ms();
        let due: Vec<TrashRef> = notebook::trash(nb)
            .into_iter()
            .filter(|(_, t)| t.at + TRASH_DAYS * DAY_MS <= now)
            .filter_map(|(id, _)| {
                if notebook::section(nb, SectionId(id)).is_some() {
                    Some(TrashRef::Section {
                        course,
                        section: SectionId(id),
                    })
                } else {
                    notebook::page(nb, DocId(id)).map(|_| TrashRef::Page { page: DocId(id) })
                }
            })
            .collect();
        self.purge(None, &due)
    }

    // -----------------------------------------------------------------------------------------
    // Preferences and the reading position
    // -----------------------------------------------------------------------------------------

    pub(crate) fn prefs_set(&mut self, a: PrefsSet) -> Result<Prefs, ApiError> {
        for theme in [&a.theme_light, &a.theme_dark].into_iter().flatten() {
            let known = !theme.is_empty()
                && theme.len() <= 64
                && theme
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
            if !known {
                return Err(fail(ErrorCode::BadRequest, "error.theme_unknown")
                    .with_param("theme", theme.as_str()));
            }
        }
        let mut prefs = self.prefs()?;
        a.apply(&mut prefs);
        let device = DevicePrefs::of(&prefs);
        if device != self.device_prefs {
            let route = self.device_prefs.reader;
            self.batch.device_prefs.get_or_insert(self.device_prefs);
            self.device_prefs = device;
            if device.reader != route {
                self.reader_route_changed(route);
            }
            self.batch.mutations += 1;
            self.batch.writes.push(Write::KvPut {
                key: DEVICE_PREFS_KEY.to_owned(),
                value: serde_json::to_vec(&device).map_err(internal)?,
            });
        }
        self.direct(self.private, |d| private::write_prefs(d, &prefs))?;
        self.emit(Event::PrefsChanged {
            prefs: prefs.clone(),
        });
        Ok(prefs)
    }

    pub(crate) fn position_set(&mut self, a: PositionSet) -> Result<(), ApiError> {
        self.session(a.session)?;
        let ctx = self.page_ctx(a.page)?;
        if ctx.course != a.course {
            return Err(fail(ErrorCode::NotFound, "error.page_not_found"));
        }
        if !a.y.is_finite() {
            return Err(fail(ErrorCode::BadRequest, "error.bad_arguments")
                .with_param("command", "position.set")
                .with_param("reason", "y"));
        }
        let entry = private::PositionEntry {
            page: a.page,
            y: a.y,
            at: self.env.now_ms(),
        };
        self.direct(self.private, |d| {
            private::set_position(d, a.course, Some(entry))
        })?;
        self.left_pages(a.session, a.page);
        // The page in view is read first.
        self.reader
            .note(super::reader::Note::Visible { page: a.page });
        Ok(())
    }

    /// The session now reads `page`: pages no session reads any more fold their update tail
    /// into one blob after this save, at most [`FOLDS_PER_SWITCH`] of them, the longest tails
    /// first, and free pages go back to the file system. This runs on `position.set`, which the
    /// editor sends when scrolling stops with the pen up, so it never delays a stroke
    /// (SP-LORO, ADR-0006).
    fn left_pages(&mut self, session: SessionId, page: DocId) {
        let sessions = &self.sessions;
        self.reading.retain(|s, _| sessions.contains_key(s));
        self.reading.insert(session, page);
        let read: HashSet<DocId> = self.reading.values().copied().collect();
        let mut left: Vec<(u32, DocId)> = self
            .docs
            .keys()
            .copied()
            .filter(|id| !read.contains(id))
            .filter_map(|id| {
                self.catalogue
                    .get(&id)
                    .filter(|m| m.kind == DocKind::Page && m.tail_n > 1)
                    .map(|m| (m.tail_n, id))
            })
            .collect();
        left.sort_unstable_by(|a, b| b.cmp(a));
        self.batch
            .compact
            .extend(left.into_iter().take(FOLDS_PER_SWITCH).map(|(_, id)| id));
        self.batch.tidy = true;
    }
}
