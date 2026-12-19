//! PDF slides (`pdf.file`, `pdf.read`, `pdf.import`, `blob.read`): a PDF dropped on the window
//! becomes pages of a lecture with the PDF's pages as backgrounds.
//!
//! The core never parses the PDF (ADR-0041): pdf.js in the UI reports the page sizes, which
//! [`slide_backgrounds`] bounds. The core reads only files the app's native side granted
//! ([`Engine::grant_file`]), only regular files of at most [`PDF_BYTES_MAX`] bytes that start
//! like a PDF, without blocking on a pipe, and streams them with a fixed buffer.
//!
//! `pdf.import` runs in three parts so the engine is never held while a file is copied
//! (`Core::pdf_import`): [`Engine::pdf_check`] checks the arguments and names the file,
//! [`copy_pdf`] streams it into the blob store without the engine, and [`Engine::pdf_commit`]
//! writes the pages in one step. A refused import stores nothing; a crash or a lecture that went
//! to the trash between the copy and the commit leaves an unused blob, which the blob GC
//! (architecture §5.2) collects.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use paigares_doc::value::id_key;
use paigares_doc::{DocKind, key, notebook, page};
use paigares_model::ops::{Event, PageBackground, first_page_id};
use paigares_model::pdf::{
    BLOB_READ_MAX, BlobRead, FILE_GRANTS_MAX, FileToken, PDF_BYTES_MAX, PdfFileInfo, PdfImport,
    PdfImported, PdfRead, pdf_page_id, slide_backgrounds,
};
use paigares_model::wire::Binary;
use paigares_model::{ApiError, DocId, ErrorCode, Hash, SectionId, SectionKind};

use super::{Engine, fail, internal, storage};
use crate::backing::BlobSink;
use crate::journal::Slot;

/// How far into the file the `%PDF-` header may start (pdf.js and most readers allow 1 KiB of
/// junk before it).
const HEADER_WINDOW: usize = 1024;

/// A file the app's native side granted (a drop on a window).
#[derive(Clone, Debug)]
pub(crate) struct Grant {
    token: FileToken,
    path: PathBuf,
}

/// The granted files, oldest first.
pub(crate) type Grants = VecDeque<Grant>;

fn token_unknown() -> ApiError {
    // Says nothing about any path: a token is either granted or not.
    fail(ErrorCode::NotFound, "error.file_token")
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

/// Opens a granted file: a regular file (a link to one is fine: the person dropped it) of at
/// most [`PDF_BYTES_MAX`] bytes. On Unix a pipe or device is opened without blocking and then
/// refused. Answers the file and its size.
fn open_granted(path: &Path) -> Result<(std::fs::File, u64), ApiError> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(|_| unreadable())?;
    let meta = file.metadata().map_err(|_| unreadable())?;
    if !meta.is_file() {
        return Err(not_a_pdf());
    }
    if meta.len() > PDF_BYTES_MAX {
        return Err(too_large());
    }
    Ok((file, meta.len()))
}

/// Reads the start of the file and checks for `%PDF-` within the first KiB.
fn read_header(file: &mut std::fs::File) -> Result<Vec<u8>, ApiError> {
    let mut head = Vec::with_capacity(HEADER_WINDOW + 5);
    file.by_ref()
        .take((HEADER_WINDOW + 5) as u64)
        .read_to_end(&mut head)
        .map_err(|_| unreadable())?;
    if head.windows(5).any(|w| w == b"%PDF-") {
        Ok(head)
    } else {
        Err(not_a_pdf())
    }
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

/// Streams a granted PDF into the blob store, without the engine, with a fixed buffer (the
/// store's 64 KiB). Answers the blob's hash.
pub(crate) fn copy_pdf(path: &Path, sink: &dyn BlobSink) -> Result<Hash, ApiError> {
    let (mut file, _) = open_granted(path)?;
    let head = read_header(&mut file)?;
    let mut src = Capped {
        inner: std::io::Cursor::new(head).chain(file),
        left: PDF_BYTES_MAX,
        over: false,
    };
    sink.put(&mut src).map_err(|e| match e {
        _ if src.over => too_large(),
        crate::BackingError::Full(_) => storage(e),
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

/// What `pdf_check` found: the file to copy.
pub(crate) struct Checked {
    pub(crate) path: PathBuf,
}

fn page_error(key: &'static str) -> ApiError {
    if key == "error.pdf_pages" {
        fail(ErrorCode::PayloadTooLarge, key).with_param("max", paigares_model::pdf::PDF_PAGES_MAX)
    } else {
        fail(ErrorCode::BadRequest, key)
    }
}

impl Engine {
    /// Grants a file the app's native side received (a drop on the window `window`) and tells
    /// the UI. Answers the token. The oldest grant beyond [`FILE_GRANTS_MAX`] is dropped.
    pub(crate) fn grant_file(&mut self, path: PathBuf, window: &str) -> FileToken {
        let mut bytes = [0u8; 16];
        self.env.random(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.grants.push_back(Grant {
            token: token.clone(),
            path,
        });
        while self.grants.len() > FILE_GRANTS_MAX {
            self.grants.pop_front();
        }
        self.emit(Event::FileDropped {
            token: token.clone(),
            name,
            window: window.to_owned(),
        });
        token
    }

    fn granted(&self, token: &str) -> Result<PathBuf, ApiError> {
        self.grants
            .iter()
            .find(|g| g.token == token)
            .map(|g| g.path.clone())
            .ok_or_else(token_unknown)
    }

    pub(crate) fn pdf_file(&mut self, token: &str) -> Result<PdfFileInfo, ApiError> {
        let path = self.granted(token)?;
        let (mut file, size) = open_granted(&path)?;
        read_header(&mut file)?;
        Ok(PdfFileInfo {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            size,
        })
    }

    pub(crate) fn pdf_read(&mut self, a: &PdfRead) -> Result<Binary, ApiError> {
        let path = self.granted(&a.token)?;
        let (mut file, _) = open_granted(&path)?;
        read_header(&mut file)?;
        file.seek(SeekFrom::Start(a.offset))
            .map_err(|_| unreadable())?;
        let mut out = Vec::new();
        file.take(u64::from(a.len.min(BLOB_READ_MAX)))
            .read_to_end(&mut out)
            .map_err(|_| unreadable())?;
        Ok(Binary(out))
    }

    /// The first part of `pdf.import`: everything that can be checked before the file is
    /// copied, so a refused import stores nothing.
    pub(crate) fn pdf_check(&mut self, a: &PdfImport) -> Result<Checked, ApiError> {
        self.session(a.session)?;
        slide_backgrounds(Hash::of(b""), &a.pages).map_err(page_error)?;
        if !(a.new_lecture && self.section_missing(a.course, a.section)?) {
            self.live_section(a.course, a.section)?;
        }
        let path = self.granted(&a.token)?;
        Ok(Checked { path })
    }

    /// The last part of `pdf.import`: the PDF is stored as `blob`; checks again and writes the
    /// pages in one step.
    pub(crate) fn pdf_commit(
        &mut self,
        a: &PdfImport,
        blob: Hash,
    ) -> Result<PdfImported, ApiError> {
        self.session(a.session)?;
        self.granted(&a.token)?;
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
            .ok_or_else(|| fail(ErrorCode::NotFound, "error.blob_not_found"))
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
