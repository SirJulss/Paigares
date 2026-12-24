//! PDF slides (`pdf.file`, `pdf.read`, `pdf.import`, `blob.read`): a PDF dropped on the window
//! becomes pages of a lecture with the PDF's pages as backgrounds.
//!
//! The core never parses the PDF (ADR-0041): pdf.js in the UI reports the page sizes, which
//! [`slide_backgrounds`] bounds. The core reads only files the app's native side dropped and
//! granted to one window ([`open_dropped`], [`Engine::grant_file`]): opened once at the drop,
//! a regular file and not a link, of at most [`PDF_BYTES_MAX`] bytes that starts like a PDF,
//! without blocking on a pipe. Reads and the copy use that handle, never the engine.
//!
//! `pdf.import` runs in three parts so the engine is never held while a file is copied
//! (`Core::pdf_import`, one import at a time): [`Engine::pdf_check`] checks the arguments and
//! marks the grant busy,
//! [`copy_pdf`] streams it into the blob store without the engine, and [`Engine::pdf_commit`]
//! writes the pages in one step. A refused import stores nothing; a crash or a lecture that went
//! to the trash between the copy and the commit leaves an unused blob, which the blob GC
//! (architecture §5.2) collects.
//!
//! The window does the copy ahead with `pdf.store` (`Core::pdf_store`: [`Engine::pdf_store_check`],
//! [`copy_pdf`], [`Engine::pdf_stored`]), so that no stroke waits behind it: the grant remembers
//! its blob, and the `pdf.import` that follows is only the check and the commit. What the
//! lecture looks like (which page is its blank first page) is read in the commit, never before
//! the copy. `pdf.remove` ([`Engine::pdf_remove`]) takes slides back without the person's pages.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

use paigares_doc::value::id_key;
use paigares_doc::{DocKind, key, notebook, page};
use paigares_model::ops::{Event, PageBackground, first_page_id};
use paigares_model::pdf::{
    BLOB_READ_MAX, BlobRead, FILE_GRANTS_MAX, FileToken, PDF_BYTES_MAX, PdfFileInfo, PdfImport,
    PdfImported, PdfRead, PdfRemove, PdfRemoved, pdf_page_id, slide_backgrounds,
};
use paigares_model::wire::Binary;
use paigares_model::{ApiError, DocId, ErrorCode, Hash, SectionId, SectionKind};

use super::write::value;
use super::{Engine, fail, internal, storage};
use crate::backing::BlobSink;
use crate::journal::Slot;

/// How far into the file the `%PDF-` header may start (pdf.js and most readers allow 1 KiB of
/// junk before it).
const HEADER_WINDOW: usize = 1024;

/// A dropped file, opened once when it was dropped ([`open_dropped`]). Every later read and the
/// copy use this handle, so the file pdf.js measured is the file stored, and no path is opened
/// again.
#[derive(Debug)]
pub struct Opened {
    file: Mutex<std::fs::File>,
    size: u64,
}

/// What a drop gave: the file's name and the opened file, or why it cannot be imported.
#[derive(Debug)]
pub struct DroppedFile {
    name: String,
    opened: Result<Arc<Opened>, ApiError>,
}

/// A file the app's native side granted to one window.
#[derive(Debug)]
pub(crate) struct Grant {
    token: FileToken,
    window: String,
    file: DroppedFile,
    /// An import or a copy of it is running (between `pdf_check` and its end).
    busy: bool,
    /// The blob `pdf.store` copied it to: the import that follows does not copy again.
    stored: Option<Hash>,
}

/// The granted files, oldest first.
pub(crate) type Grants = VecDeque<Grant>;

fn token_unknown() -> ApiError {
    // Says nothing about any path or window: a token is either granted to the caller or not.
    fail(ErrorCode::NotFound, "error.file_token")
}

fn busy() -> ApiError {
    fail(ErrorCode::Conflict, "error.file_busy")
}

fn unreadable() -> ApiError {
    fail(ErrorCode::NotFound, "error.pdf_unreadable")
}

fn not_a_pdf() -> ApiError {
    fail(ErrorCode::BadRequest, "error.pdf_invalid")
}

fn too_large() -> ApiError {
    fail(ErrorCode::PayloadTooLarge, "error.pdf_too_large").with_param("max", PDF_BYTES_MAX)
}

/// Opens a dropped file once: a regular file, not a link (`O_NOFOLLOW` on Unix, the reparse
/// point itself on Windows, so a link is refused as not a file), of at most [`PDF_BYTES_MAX`]
/// bytes with `%PDF-` in its first KiB. On Unix a pipe or device is opened without blocking and
/// then refused (ADR-0040). Runs on the thread that received the drop, never under the engine.
pub fn open_dropped(path: &Path) -> DroppedFile {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    DroppedFile {
        name,
        opened: open(path).map(Arc::new),
    }
}

fn open(path: &Path) -> Result<Opened, ApiError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: a link is opened itself, and is not a file.
        options.custom_flags(0x0020_0000);
    }
    // An open that fails on something that is not a regular file (a directory, which Windows
    // does not open at all; a link, which `O_NOFOLLOW` refuses) is "not a PDF" on every
    // platform; only a missing or unreadable file is "unreadable". The look at the path only
    // names the error: the file is refused either way.
    let mut file = options
        .open(path)
        .map_err(|_| match std::fs::symlink_metadata(path) {
            Ok(meta) if !meta.is_file() => not_a_pdf(),
            _ => unreadable(),
        })?;
    let meta = file.metadata().map_err(|_| unreadable())?;
    if !meta.is_file() {
        return Err(not_a_pdf());
    }
    if meta.len() > PDF_BYTES_MAX {
        // The file's size too, so the screen can say both numbers (pdf-import.md).
        return Err(too_large().with_param("size", meta.len()));
    }
    let mut head = Vec::with_capacity(HEADER_WINDOW + 5);
    file.by_ref()
        .take((HEADER_WINDOW + 5) as u64)
        .read_to_end(&mut head)
        .map_err(|_| unreadable())?;
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(not_a_pdf());
    }
    Ok(Opened {
        file: Mutex::new(file),
        size: meta.len(),
    })
}

impl Opened {
    fn file(&self) -> std::sync::MutexGuard<'_, std::fs::File> {
        self.file.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Reads up to `len` (at most 4 MiB) bytes from `offset` of an opened file, without the engine.
pub(crate) fn read_range(opened: &Opened, offset: u64, len: u32) -> Result<Binary, ApiError> {
    let mut file = opened.file();
    file.seek(SeekFrom::Start(offset))
        .map_err(|_| unreadable())?;
    let mut out = Vec::new();
    (&mut *file)
        .take(u64::from(len.min(BLOB_READ_MAX)))
        .read_to_end(&mut out)
        .map_err(|_| unreadable())?;
    Ok(Binary(out))
}

/// A reader that fails once more than `left` bytes came through, so a file that grew past the
/// limit after it was checked is not stored.
struct Capped<R> {
    inner: R,
    left: u64,
    over: bool,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        match self.left.checked_sub(n as u64) {
            Some(left) => {
                self.left = left;
                Ok(n)
            }
            None => {
                self.over = true;
                Err(std::io::Error::other("over the PDF limit"))
            }
        }
    }
}

/// Streams an opened PDF into the blob store, without the engine, with a fixed buffer (the
/// store's 64 KiB). Answers the blob's hash.
pub(crate) fn copy_pdf(opened: &Opened, sink: &dyn BlobSink) -> Result<Hash, ApiError> {
    let mut file = opened.file();
    file.seek(SeekFrom::Start(0)).map_err(|_| unreadable())?;
    let mut src = Capped {
        inner: &mut *file,
        left: PDF_BYTES_MAX,
        over: false,
    };
    sink.put(&mut src).map_err(|e| match e {
        _ if src.over => too_large(),
        crate::BackingError::Full(_) | crate::BackingError::Unsupported => storage(e),
        crate::BackingError::Other(_) => unreadable(),
    })
}

fn slot(doc: DocId, map: &'static str, key: impl Into<String>) -> Slot {
    Slot {
        doc,
        map,
        key: key.into(),
    }
}

fn page_error(key: &'static str) -> ApiError {
    match key {
        "error.pdf_pages" => fail(ErrorCode::PayloadTooLarge, key)
            .with_param("max", paigares_model::pdf::PDF_PAGES_MAX),
        _ => fail(ErrorCode::BadRequest, key),
    }
}

impl Engine {
    /// Grants a dropped file to the window `window` and tells that window (only). Answers the
    /// token. The oldest grant beyond [`FILE_GRANTS_MAX`] is dropped, unless an import of it
    /// runs.
    pub(crate) fn grant_file(&mut self, file: DroppedFile, window: &str) -> FileToken {
        let name = file.name.clone();
        let token = self.grant_quietly(file, window);
        self.emit(Event::FileDropped {
            token: token.clone(),
            name,
            window: window.to_owned(),
        });
        token
    }

    /// Grants a file chosen in the system file dialog (`pdf.choose`) to the window `window`, as
    /// a drop, without `file_dropped`: the answer of the call carries the token.
    #[cfg_attr(not(feature = "native"), allow(dead_code))]
    pub(crate) fn grant_chosen(&mut self, file: DroppedFile, window: &str) -> (FileToken, String) {
        let name = file.name.clone();
        (self.grant_quietly(file, window), name)
    }

    fn grant_quietly(&mut self, file: DroppedFile, window: &str) -> FileToken {
        let mut bytes = [0u8; 16];
        self.env.random(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.grants.push_back(Grant {
            token: token.clone(),
            window: window.to_owned(),
            file,
            busy: false,
            stored: None,
        });
        while self.grants.len() > FILE_GRANTS_MAX {
            match self.grants.iter().position(|g| !g.busy) {
                Some(i) => {
                    self.grants.remove(i);
                }
                None => break,
            }
        }
        token
    }

    /// Files are dragged over the window `window`, or the drag ended there with `dropped` files:
    /// tells that window (only).
    pub(crate) fn file_hover(&mut self, window: &str, over: bool, dropped: u32) {
        self.emit(Event::FileHover {
            window: window.to_owned(),
            over,
            dropped,
        });
    }

    /// Drops the grants of a window that closed or reloaded.
    pub(crate) fn release_grants(&mut self, window: &str) {
        self.grants.retain(|g| g.window != window);
    }

    /// The grant of `token`, if it was granted to the window `owner`.
    fn grant(&mut self, token: &str, owner: Option<&str>) -> Result<&mut Grant, ApiError> {
        let owner = owner.ok_or_else(token_unknown)?;
        self.grants
            .iter_mut()
            .find(|g| g.token == token && g.window == owner)
            .ok_or_else(token_unknown)
    }

    fn opened(grant: &Grant) -> Result<Arc<Opened>, ApiError> {
        if grant.busy {
            return Err(busy());
        }
        grant.file.opened.clone()
    }

    pub(crate) fn pdf_file(
        &mut self,
        token: &str,
        owner: Option<&str>,
    ) -> Result<PdfFileInfo, ApiError> {
        let grant = self.grant(token, owner)?;
        let opened = grant.file.opened.clone()?;
        Ok(PdfFileInfo {
            name: grant.file.name.clone(),
            size: opened.size,
        })
    }

    /// The file `pdf.read` reads, outside the engine ([`read_range`]).
    pub(crate) fn pdf_read_file(
        &mut self,
        a: &PdfRead,
        owner: Option<&str>,
    ) -> Result<Arc<Opened>, ApiError> {
        Self::opened(self.grant(&a.token, owner)?)
    }

    /// The first part of `pdf.import`: everything that can be checked before the file is
    /// copied, so a refused import stores nothing. Marks the grant busy, so no second import
    /// copies it; [`Engine::pdf_unbusy`] or the commit end that.
    ///
    /// Answers the file and, when `pdf.store` copied it already and the blob is still there, its
    /// blob: then nothing is left to copy.
    pub(crate) fn pdf_check(
        &mut self,
        a: &PdfImport,
        owner: Option<&str>,
    ) -> Result<(Arc<Opened>, Option<Hash>), ApiError> {
        self.session(a.session)?;
        slide_backgrounds(Hash::of(b""), &a.pages).map_err(page_error)?;
        if !(a.new_lecture && self.section_missing(a.course, a.section)?) {
            self.live_section(a.course, a.section)?;
        }
        let grant = self.grant(&a.token, owner)?;
        let opened = Self::opened(grant)?;
        let stored = grant.stored;
        let stored = match stored {
            Some(blob) if self.backing.blob_has(&blob).map_err(storage)? => Some(blob),
            _ => None,
        };
        self.grant(&a.token, owner)?.busy = true;
        Ok((opened, stored))
    }

    /// The first part of `pdf.store`: the granted file, marked busy until [`Engine::pdf_stored`]
    /// or [`Engine::pdf_unbusy`].
    pub(crate) fn pdf_store_check(
        &mut self,
        token: &str,
        owner: Option<&str>,
    ) -> Result<Arc<Opened>, ApiError> {
        let grant = self.grant(token, owner)?;
        let opened = Self::opened(grant)?;
        grant.busy = true;
        Ok(opened)
    }

    /// The end of `pdf.store`: the grant remembers its blob and can be imported.
    pub(crate) fn pdf_stored(&mut self, token: &str, blob: Hash) {
        if let Some(g) = self.grants.iter_mut().find(|g| g.token == token) {
            g.busy = false;
            g.stored = Some(blob);
        }
    }

    /// Ends a failed import: its grant can be imported again.
    pub(crate) fn pdf_unbusy(&mut self, token: &str) {
        if let Some(g) = self.grants.iter_mut().find(|g| g.token == token) {
            g.busy = false;
        }
    }

    /// The last part of `pdf.import`: the PDF is stored as `blob`; checks again and writes the
    /// pages in one step.
    pub(crate) fn pdf_commit(
        &mut self,
        a: &PdfImport,
        owner: Option<&str>,
        blob: Hash,
    ) -> Result<PdfImported, ApiError> {
        self.session(a.session)?;
        self.grant(&a.token, owner)?;
        let backgrounds = slide_backgrounds(blob, &a.pages).map_err(page_error)?;
        let pdf_pages = backgrounds.len() as u32;
        if !self.backing.blob_has(&blob).map_err(storage)? {
            return Err(internal("the copied PDF is not stored"));
        }
        // A new lecture only when the course does not have it yet: a retry of the same call
        // finds it and goes on as for an existing lecture.
        let new_number = if a.new_lecture && self.section_missing(a.course, a.section)? {
            Some(self.next_lecture_number(a.course)?)
        } else {
            self.live_section(a.course, a.section)?;
            None
        };
        // Loading the course may have swept it; read it again.
        let nb = match new_number {
            Some(_) => self.live_course(a.course)?,
            None => self.live_section(a.course, a.section)?.0,
        };
        let showing = self.pages_showing(&nb, a.section, blob);
        if !showing.is_empty() {
            self.grants.retain(|g| g.token != a.token);
            return Ok(PdfImported {
                blob,
                pdf_pages,
                pages: showing,
                created: 0,
                already: true,
                undo: self.undo_state(a.session),
            });
        }
        // A lecture that has only its first page, with nothing on it, takes the first slide
        // there instead of keeping an empty page before the slides.
        let blank_first = if new_number.is_some() {
            // A new lecture's first page comes with it, empty.
            Some(first_page_id(a.section))
        } else {
            match notebook::pages_of(&nb, a.section).as_slice() {
                [(only, _)]
                    if notebook::trashed(&nb, only.0).is_none()
                        && notebook::background(&nb, *only).is_none()
                        && self.catalogue.get(only).is_some_and(|m| m.strokes == 0) =>
                {
                    Some(*only)
                }
                _ => None,
            }
        };
        let mut order = notebook::pages_of(&nb, a.section)
            .iter()
            .map(|(_, e)| e.order)
            .max()
            .unwrap_or(if new_number.is_some() { 1 } else { 0 });
        let mut plan: Vec<(DocId, Option<u32>, PageBackground)> = Vec::new();
        for bg in backgrounds {
            if bg.page == 1
                && let Some(first) = blank_first
            {
                plan.push((first, None, bg));
                continue;
            }
            let id = pdf_page_id(a.section, &blob, bg.page);
            // A page document of this course left from an undone import is used again; any
            // other document under the id, or a page the course lists, is a conflict.
            let free = match self.catalogue.get(&id) {
                None => true,
                Some(m) => m.kind == DocKind::Page && m.parent == Some(a.course),
            } && notebook::page(&nb, id).is_none();
            if !free {
                return Err(fail(ErrorCode::Conflict, "error.id_exists"));
            }
            order = order
                .checked_add(1)
                .ok_or_else(|| fail(ErrorCode::Conflict, "error.id_exists"))?;
            plan.push((id, Some(order), bg));
        }
        let now = self.env.now_ms();
        let created = plan.iter().filter(|(_, o, _)| o.is_some()).count() as u32;
        // One undo step, the new lecture included. The page keeps its background in `meta.bg`,
        // the course a copy for the page list.
        self.step(a.session, |e, txn| {
            if let Some(number) = new_number {
                e.add_section(txn, a.course, a.section, number, now)?;
            }
            for (id, order, bg) in &plan {
                if let Some(order) = order {
                    e.add_page(txn, a.course, a.section, *id, *order, now)?;
                }
                let v = page::encode_background(bg).map_err(internal)?;
                e.set(txn, slot(*id, key::META, page::BG), Some(v.clone()))?;
                e.set(
                    txn,
                    slot(a.course, notebook::BACKGROUNDS, id_key(id.0)),
                    Some(v),
                )?;
            }
            Ok(())
        })?;
        self.grants.retain(|g| g.token != a.token);
        Ok(PdfImported {
            blob,
            pdf_pages,
            pages: plan.into_iter().map(|(id, _, _)| id).collect(),
            created,
            already: false,
            undo: self.undo_state(a.session),
        })
    }

    /// `pdf.remove`: the slides of `blob` leave the lecture in one step. A page the import made
    /// and that holds no ink goes to the trash; any other page only loses its background.
    pub(crate) fn pdf_remove(&mut self, a: PdfRemove) -> Result<PdfRemoved, ApiError> {
        self.session(a.session)?;
        let (nb, _) = self.live_section(a.course, a.section)?;
        let live = Self::live_pages(&nb, a.section);
        // A page the course lists whose document is not here (another device made it, and
        // sync brought the course first) may hold ink this device has not seen: it is never
        // empty, and nothing can be written to it, so it is left as it is. A page this device
        // made always has its entry: `add_page` creates the document in the step that lists it.
        let known = |e: &Engine, id: &DocId| e.catalogue.contains_key(id);
        let empty = |e: &Engine, id: &DocId| e.catalogue.get(id).is_some_and(|m| m.strokes == 0);
        let slide = |id: DocId| notebook::background(&nb, id).filter(|bg| bg.blob == a.blob);
        let showing: Vec<(DocId, PageBackground)> = live
            .iter()
            .filter(|(id, _)| known(self, id))
            .filter_map(|(id, _)| slide(*id).map(|bg| (*id, bg)))
            .collect();
        if showing.is_empty() {
            return Ok(PdfRemoved {
                trashed: Vec::new(),
                kept: Vec::new(),
                lecture_trashed: false,
                undo: self.undo_state(a.session),
            });
        }
        let now = self.env.now_ms();
        // The lecture the import made, with nothing in it but empty pages and empty slides.
        let whole = a.lecture
            && live.iter().all(|(id, _)| {
                empty(self, id) && notebook::background(&nb, *id).is_none_or(|bg| bg.blob == a.blob)
            });
        if whole {
            let entry = notebook::TrashEntry { at: now, n: None };
            self.step(a.session, |e, txn| {
                e.set(
                    txn,
                    slot(a.course, notebook::TRASH, id_key(a.section.0)),
                    Some(value(&entry)?),
                )
            })?;
            return Ok(PdfRemoved {
                trashed: Vec::new(),
                kept: Vec::new(),
                lecture_trashed: true,
                undo: self.undo_state(a.session),
            });
        }
        let mut trashed = Vec::new();
        let mut kept = Vec::new();
        for (id, bg) in &showing {
            if *id == pdf_page_id(a.section, &a.blob, bg.page) && empty(self, id) {
                trashed.push(*id);
            } else {
                kept.push(*id);
            }
        }
        // The number a page had among the live pages when it went, as `page.trash` notes it.
        let mut left: Vec<DocId> = live.iter().map(|(id, _)| *id).collect();
        let mut entries = Vec::with_capacity(trashed.len());
        for id in &trashed {
            let at = left.iter().position(|p| p == id).unwrap_or(0);
            left.remove(at);
            entries.push((
                *id,
                notebook::TrashEntry {
                    at: now,
                    n: Some(at as u32 + 1),
                },
            ));
        }
        self.step(a.session, |e, txn| {
            for (id, entry) in &entries {
                e.set(
                    txn,
                    slot(a.course, notebook::TRASH, id_key(id.0)),
                    Some(value(entry)?),
                )?;
            }
            for id in &kept {
                e.set(txn, slot(*id, key::META, page::BG), None)?;
                e.set(
                    txn,
                    slot(a.course, notebook::BACKGROUNDS, id_key(id.0)),
                    None,
                )?;
            }
            Ok(())
        })?;
        Ok(PdfRemoved {
            trashed,
            kept,
            lecture_trashed: false,
            undo: self.undo_state(a.session),
        })
    }

    /// Whether the course (live) has no section `section`; an id another document holds is a
    /// conflict.
    fn section_missing(&mut self, course: DocId, section: SectionId) -> Result<bool, ApiError> {
        let nb = self.live_course(course)?;
        if notebook::section(&nb, section).is_some() {
            return Ok(false);
        }
        let page = first_page_id(section);
        let page_free = match self.catalogue.get(&page) {
            None => true,
            Some(m) => m.kind == DocKind::Page && m.parent == Some(course),
        };
        if self.catalogue.contains_key(&DocId(section.0)) || !page_free {
            return Err(fail(ErrorCode::Conflict, "error.id_exists"));
        }
        Ok(true)
    }

    /// The number of the next lecture (lectures in the trash count, as for `section.create`).
    fn next_lecture_number(&mut self, course: DocId) -> Result<u16, ApiError> {
        let nb = self.live_course(course)?;
        notebook::sections(&nb)
            .iter()
            .filter(|(_, e)| e.kind == SectionKind::Lecture)
            .map(|(_, e)| e.number)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| fail(ErrorCode::Conflict, "error.id_exists"))
    }

    /// The pages of a section (in the trash or not) whose background is the PDF `blob`, in the
    /// PDF's page order.
    fn pages_showing(
        &self,
        nb: &paigares_doc::loro::LoroDoc,
        section: SectionId,
        blob: Hash,
    ) -> Vec<DocId> {
        let mut found = Vec::new();
        for (id, _) in notebook::pages_of(nb, section) {
            if let Some(bg) = notebook::background(nb, id)
                && bg.blob == blob
            {
                found.push((bg.page, id));
            }
        }
        found.sort_unstable();
        found.into_iter().map(|(_, id)| id).collect()
    }

    pub(crate) fn blob_read(&mut self, a: BlobRead) -> Result<Binary, ApiError> {
        let len = a.len.min(BLOB_READ_MAX) as usize;
        self.backing
            .blob_read(&a.blob, a.offset, len)
            .map_err(storage)?
            .map(Binary)
            .ok_or_else(|| {
                // Why it is not here, as far as the device knows: the page says it.
                let key = match self.blob_waits.get(&a.blob) {
                    Some(false) => "error.blob_on_its_way",
                    Some(true) => "error.blob_not_on_server",
                    None => "error.blob_not_found",
                };
                fail(ErrorCode::NotFound, key)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_stops_at_the_limit() {
        let mut src = Capped {
            inner: std::io::repeat(0),
            left: 10,
            over: false,
        };
        let mut buf = [0u8; 4];
        assert_eq!(src.read(&mut buf).unwrap(), 4);
        assert_eq!(src.read(&mut buf).unwrap(), 4);
        assert!(src.read(&mut buf).is_err());
        assert!(src.over);
    }
}
