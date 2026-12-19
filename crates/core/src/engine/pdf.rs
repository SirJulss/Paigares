//! PDF slides (`pdf.import`, `blob.read`): a PDF the user picked becomes pages of a lecture with
//! the PDF's pages as backgrounds.
//!
//! The PDF is untrusted. The core reads at most [`PDF_BYTES_MAX`] bytes of a regular file,
//! needs the `%PDF-` header near the start, parses it with hayro-syntax (ADR-0041) only for the
//! page count and each page's size, and refuses a file with more than [`PDF_PAGES_MAX`] pages
//! or a page no page could show. A parser panic is caught and refused like a broken file.
//! Only a PDF that passed is stored, before any page names it (a crash in between leaves an
//! unused blob at most).

use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use paigares_doc::{DocKind, key, notebook, page};
use paigares_model::ops::{PageBackground, PageRect, first_page_id};
use paigares_model::pdf::{
    BLOB_READ_MAX, BlobRead, PDF_BYTES_MAX, PDF_PAGES_MAX, PdfImport, PdfImported, pdf_page_id,
};
use paigares_model::wire::Binary;
use paigares_model::{ApiError, DocId, ErrorCode, Hash, SectionId, SectionKind};

use super::{Engine, fail, internal, storage};
use crate::journal::Slot;

/// How far into the file the `%PDF-` header may start (pdf.js and most readers allow 1 KiB of
/// junk before it).
const HEADER_WINDOW: usize = 1024;

/// Why a PDF was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PdfRefusal {
    /// Not a PDF, or one the parser cannot read.
    Invalid,
    /// Encrypted with a password.
    Encrypted,
    /// More than [`PDF_PAGES_MAX`] pages, or none.
    Pages,
    /// A page whose size gives no valid background (zero, endless or extreme aspect ratio).
    PageSize,
}

impl PdfRefusal {
    fn into_error(self) -> ApiError {
        match self {
            PdfRefusal::Invalid => fail(ErrorCode::BadRequest, "error.pdf_invalid"),
            PdfRefusal::Encrypted => fail(ErrorCode::BadRequest, "error.pdf_encrypted"),
            PdfRefusal::Pages => {
                fail(ErrorCode::PayloadTooLarge, "error.pdf_pages").with_param("max", PDF_PAGES_MAX)
            }
            PdfRefusal::PageSize => fail(ErrorCode::BadRequest, "error.pdf_page_size"),
        }
    }
}

/// The background of each page of a PDF on a page 1000 units wide: the full width, in the PDF
/// page's aspect ratio as shown (crop box, rotation included), as for the 0.3 import.
pub(crate) fn inspect(bytes: Arc<Vec<u8>>, blob: Hash) -> Result<Vec<PageBackground>, PdfRefusal> {
    let head = &bytes[..bytes.len().min(HEADER_WINDOW + 5)];
    if !head.windows(5).any(|w| w == b"%PDF-") {
        return Err(PdfRefusal::Invalid);
    }
    // hayro-syntax is fuzzed and meant never to panic; if it does, the file is refused like
    // any broken one and the core goes on.
    let sizes =
        catch_unwind(AssertUnwindSafe(|| page_sizes(bytes))).unwrap_or(Err(PdfRefusal::Invalid))?;
    sizes
        .into_iter()
        .zip(1u32..)
        .map(|((w, h), n)| {
            let bg = PageBackground {
                blob,
                page: n,
                rect: PageRect {
                    x: 0.0,
                    y: 0.0,
                    w: 1000.0,
                    h: (1000.0 * h / w) as f32,
                },
            };
            let sane = w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0;
            if sane && page::background_valid(&bg) && bg.rect.h >= 1.0 {
                Ok(bg)
            } else {
                Err(PdfRefusal::PageSize)
            }
        })
        .collect()
}

fn page_sizes(bytes: Arc<Vec<u8>>) -> Result<Vec<(f64, f64)>, PdfRefusal> {
    use hayro_syntax::{LoadPdfError, Pdf};
    let pdf = Pdf::new(bytes).map_err(|e| match e {
        LoadPdfError::Decryption(_) => PdfRefusal::Encrypted,
        LoadPdfError::Invalid => PdfRefusal::Invalid,
    })?;
    let pages = pdf.pages();
    if pages.is_empty() || pages.len() > PDF_PAGES_MAX as usize {
        return Err(PdfRefusal::Pages);
    }
    Ok(pages
        .iter()
        .map(|p| {
            let (w, h) = p.render_dimensions();
            (f64::from(w), f64::from(h))
        })
        .collect())
}

/// Reads the picked file: a regular file of at most [`PDF_BYTES_MAX`] bytes. It may be a link
/// (the user picked it); a pipe or device is refused without blocking on it.
fn read_picked(path: &Path) -> Result<Vec<u8>, ApiError> {
    let unreadable = |e: std::io::Error| {
        fail(ErrorCode::NotFound, "error.pdf_unreadable").with_param("reason", e.kind().to_string())
    };
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path).map_err(unreadable)?;
    let meta = file.metadata().map_err(unreadable)?;
    if !meta.is_file() {
        return Err(fail(ErrorCode::BadRequest, "error.pdf_invalid"));
    }
    let too_large =
        || fail(ErrorCode::PayloadTooLarge, "error.pdf_too_large").with_param("max", PDF_BYTES_MAX);
    if meta.len() > PDF_BYTES_MAX {
        return Err(too_large());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    // The file may grow after the check: read one byte more than allowed to notice.
    file.take(PDF_BYTES_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > PDF_BYTES_MAX {
        return Err(too_large());
    }
    Ok(bytes)
}

fn slot(doc: DocId, map: &'static str, key: impl Into<String>) -> Slot {
    Slot {
        doc,
        map,
        key: key.into(),
    }
}

impl Engine {
    pub(crate) fn pdf_import(&mut self, a: PdfImport) -> Result<PdfImported, ApiError> {
        self.session(a.session)?;
        // A new lecture only when the course does not have it yet: a retry of the same call
        // finds it and goes on as for an existing lecture.
        let new_number = if a.new_lecture && self.section_missing(a.course, a.section)? {
            Some(self.next_lecture_number(a.course)?)
        } else {
            self.live_section(a.course, a.section)?;
            None
        };
        let bytes = Arc::new(read_picked(Path::new(&a.path))?);
        let blob = Hash::of(&bytes);
        let backgrounds = inspect(Arc::clone(&bytes), blob).map_err(PdfRefusal::into_error)?;
        let pdf_pages = backgrounds.len() as u32;
        // Blob first: a document never names a blob that is not stored.
        if !self.backing.blob_has(&blob).map_err(storage)? {
            let stored = self.backing.blob_put(&bytes).map_err(storage)?;
            if stored != blob {
                return Err(internal("the stored PDF has another hash"));
            }
        }
        drop(bytes);
        // Loading the course may have swept it; read it again.
        let nb = match new_number {
            Some(_) => self.live_course(a.course)?,
            None => self.live_section(a.course, a.section)?.0,
        };
        let showing = self.pages_showing(&nb, a.section, blob)?;
        if !showing.is_empty() {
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
        let live = Self::live_pages(&nb, a.section);
        let blank_first = match live.as_slice() {
            // A new lecture's first page comes with it, empty.
            _ if new_number.is_some() => Some(first_page_id(a.section)),
            [(only, _)] if notebook::pages_of(&nb, a.section).len() == 1 => {
                let empty = self.catalogue.get(only).is_some_and(|m| m.strokes == 0)
                    && page::background(&self.doc(*only)?).is_none();
                empty.then_some(*only)
            }
            _ => None,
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
        // One undo step, the new lecture included.
        self.step(a.session, |e, txn| {
            if let Some(number) = new_number {
                e.add_section(txn, a.course, a.section, number, now)?;
            }
            for (id, order, bg) in &plan {
                if let Some(order) = order {
                    e.add_page(txn, a.course, a.section, *id, *order, now)?;
                }
                let v = page::encode_background(bg).map_err(internal)?;
                e.set(txn, slot(*id, key::META, page::BG), Some(v))?;
            }
            Ok(())
        })?;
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
        &mut self,
        nb: &paigares_doc::loro::LoroDoc,
        section: SectionId,
        blob: Hash,
    ) -> Result<Vec<DocId>, ApiError> {
        let mut found = Vec::new();
        for (id, _) in notebook::pages_of(nb, section) {
            if !self.catalogue.contains_key(&id) {
                continue;
            }
            if let Some(bg) = page::background(&self.doc(id)?)
                && bg.blob == blob
            {
                found.push((bg.page, id));
            }
        }
        found.sort_unstable();
        Ok(found.into_iter().map(|(_, id)| id).collect())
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
    fn junk_is_refused_before_parsing() {
        let blob = Hash::of(b"x");
        for bytes in [&b""[..], b"hello", &[0u8; 4096][..]] {
            assert_eq!(
                inspect(Arc::new(bytes.to_vec()), blob),
                Err(PdfRefusal::Invalid)
            );
        }
    }

    // The synthetic PDFs come with the 0.3 importer, which only native builds have.
    #[cfg(feature = "native")]
    #[test]
    fn inspect_takes_the_page_cap() {
        let at = paigares_import_v03::synth::tiny_pdf(&vec![(100, 50); PDF_PAGES_MAX as usize]);
        let bgs = inspect(Arc::new(at), Hash::of(b"x")).unwrap();
        assert_eq!(bgs.len(), PDF_PAGES_MAX as usize);
        assert!(bgs.iter().all(|b| b.rect.h == 500.0));
        let over =
            paigares_import_v03::synth::tiny_pdf(&vec![(100, 50); PDF_PAGES_MAX as usize + 1]);
        assert_eq!(
            inspect(Arc::new(over), Hash::of(b"x")),
            Err(PdfRefusal::Pages)
        );
    }
}
