//! Exporting a lecture (plan "Export"; architecture §9; `docs/screens/export.md`).
//!
//! The contract is in `paigares_model::export`; the writers are in `paigares_export`.
//!
//! - `export.info`: the pages of the section as `page.list` answers them, and how many of its
//!   blocks carry an unchecked reading.
//! - `export.choose`: where the app has a save dialog (`Core::set_save_dialog`), it opens it and
//!   grants the chosen file as a single-use token (ADR-0017: the UI never names a path);
//!   otherwise the file stays in memory.
//! - `export.run`: checks the request and gathers what the writer needs, except the ink, under
//!   the core's lock ([`Engine::export_prepare`]); the job then runs on a thread of its own
//!   (`Core::export_run`), so the person keeps writing. It fetches the ink page by page
//!   ([`Engine::export_ink`]) and holds the lock only to copy one page's strokes, never to
//!   decode them. It reports with `export_progress`, `export_done` and `export_failed`. One
//!   export runs at a time.
//! - `export.cancel`, `export.read`: stop a job; read the newest export kept in memory.
//!
//! The formats this build writes are the study PDF, the LaTeX project, the handwriting PDF and
//! the images; the others answer `not_implemented` `error.export_format` ([`writes`]), the place
//! where more join. A job that needs slides gets their pictures from the UI first (`engine/slides.rs`).
//!
//! The browser core runs no job thread: it has the checks and answers `export.run` with
//! `not_implemented`, so most of this module is unused there.
#![cfg_attr(not(feature = "native"), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use paigares_doc::loro::VersionVector;
use paigares_doc::page;
use paigares_export::bundle::{Bundle, Words};
use paigares_export::sheet::InkPage;
use paigares_model::ast::{Block, TypesetGet};
use paigares_model::export::{
    EXPORT_NAME_MAX, EXPORT_PAGES_MAX, ExportCancel, ExportChoose, ExportChosen, ExportInfo,
    ExportOverview, ExportRead, ExportRun, ExportStarted, ExportTarget, SlideWanted,
};
use paigares_model::ops::{Event, Language, PageBackground, Topic};
use paigares_model::pdf::{BLOB_READ_MAX, FileToken};
use paigares_model::wire::Binary;
use paigares_model::{ApiError, CancelToken, DocId, ErrorCode, ExportFormat, JobId, StrokeId};

use super::read::section_ref;
use super::slides::{SLIDE_WAIT, SlideInbox, SlideKey};
use super::{Engine, fail};

/// Whether this build writes a format.
pub(crate) const fn writes(format: ExportFormat) -> bool {
    matches!(
        format,
        ExportFormat::StudyPdf | ExportFormat::TexZip | ExportFormat::InkPdf | ExportFormat::Png
    )
}

/// Whether a format draws the pages with their ink and paper rather than the typeset document.
pub(crate) const fn draws_pages(format: ExportFormat) -> bool {
    matches!(format, ExportFormat::InkPdf | ExportFormat::Png)
}

/// Most save grants kept; the oldest goes first.
const SAVE_GRANTS_MAX: usize = 16;

/// Where a running export writes.
#[derive(Clone, Debug)]
pub(crate) enum Destination {
    /// The core keeps it for `export.read`.
    Memory,
    /// A file the person chose.
    File(PathBuf),
}

/// An export ready to run off the lock.
pub(crate) struct Prepared {
    pub job: JobId,
    pub format: ExportFormat,
    pub pages: u32,
    pub name: String,
    /// What the writer draws from, still without its ink.
    pub bundle: Bundle,
    /// The strokes the job fetches before it writes, page by page.
    pub ink: Vec<InkWanted>,
    pub destination: Destination,
    pub cancel: CancelToken,
    /// The window that asked; only it reads the export kept in memory.
    pub owner: Option<String>,
    /// The slides the job needs pictures of, and where they arrive.
    pub wanted: Vec<SlideWanted>,
    pub slides: Arc<SlideInbox>,
    /// The chosen pages that have a slide: page number, PDF and its page.
    pub slide_pages: Vec<(u32, SlideKey)>,
    /// How long the job waits for the next picture.
    pub slide_wait: Duration,
}

/// A page whose ink an export needs.
pub(crate) struct InkWanted {
    pub page: DocId,
    /// The version the job has its ink of; `None` until it was fetched.
    at: Option<VersionVector>,
    /// The blocks the job draws of the page; `None` when it draws the page as it is, with all
    /// its ink.
    blocks: Option<BlocksOf>,
}

/// The blocks an export draws of one page.
struct BlocksOf {
    /// The version of the page they are made of.
    at: Option<VersionVector>,
    number: u32,
    background: Option<PageBackground>,
    /// Their strokes.
    strokes: BTreeSet<StrokeId>,
}

/// The ink of one page as it is stored, not decoded yet.
pub(crate) struct PageInk {
    /// The strokes in the order they were written.
    pub strokes: Vec<(StrokeId, page::StoredStroke)>,
    /// The lowest point of the page's ink (`PageSummary::ink_bottom`).
    pub bottom: f32,
    /// The page's blocks in place of those the job has, when they are of another version than
    /// the ink.
    pub blocks: Option<(u32, Vec<Block>)>,
}

/// A file the save dialog chose, granted once to the window that asked.
struct SaveGrant {
    token: FileToken,
    path: PathBuf,
    name: String,
    owner: Option<String>,
    /// The format and page count the file was chosen for: its extension follows from them.
    format: ExportFormat,
    pages: u32,
}

/// Whether a file named for `format` and `named` pages can take an export of `pages` pages:
/// the same format and the same extension (one PNG, or a zip of several).
fn same_kind(format: ExportFormat, named: u32, run: ExportFormat, pages: u32) -> bool {
    format == run && format.file_extension(named) == run.file_extension(pages)
}

/// The exports of this core: the one running, the newest kept in memory (with the window that
/// may read it), the save grants.
#[derive(Default)]
pub(crate) struct Exports {
    /// The running job, its cancel and the window that started it.
    running: Option<(JobId, CancelToken, Option<String>)>,
    /// The newest export kept in memory, per window.
    done: Vec<(JobId, Arc<Vec<u8>>, Option<String>)>,
    grants: Vec<SaveGrant>,
    /// Where the slide pictures of the running job arrive.
    inbox: Option<(JobId, Arc<SlideInbox>)>,
    /// How long a job waits for the next slide picture; [`SLIDE_WAIT`] unless a test sets it.
    pub(crate) slide_wait: Option<Duration>,
}

/// A file name for the system: characters a file system forbids become hyphens.
fn file_name(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect()
}

impl Engine {
    pub(crate) fn export_info(&mut self, a: ExportInfo) -> Result<ExportOverview, ApiError> {
        let (nb, entry) = self.live_section(a.course, a.section)?;
        let pages = self.page_list(a.course, a.section)?;
        let doc = self.typeset_get(TypesetGet {
            course: a.course,
            section: a.section,
        })?;
        Ok(ExportOverview {
            course_title: paigares_doc::notebook::title(&nb),
            section: section_ref(a.section, &entry),
            paper: pages.paper,
            pages: pages.pages,
            unchecked: doc.to_check(),
        })
    }

    /// The name with its extension, or `bad_request` `error.export_name`.
    pub(crate) fn export_name(a: &ExportChoose) -> Result<String, ApiError> {
        let name = file_name(&a.name);
        let n = name.chars().count();
        if n == 0 || n > EXPORT_NAME_MAX {
            return Err(
                fail(ErrorCode::BadRequest, "error.export_name").with_param("max", EXPORT_NAME_MAX)
            );
        }
        Ok(format!("{name}.{}", a.format.file_extension(a.pages)))
    }

    /// `export.choose` without a save dialog: the export stays in memory.
    pub(crate) fn export_choose(&mut self, a: ExportChoose) -> Result<ExportChosen, ApiError> {
        let name = Self::export_name(&a)?;
        Ok(ExportChosen::Target {
            target: ExportTarget::Memory { name: name.clone() },
            name,
        })
    }

    /// Grants a file the save dialog chose, once, to the window that asked.
    pub(crate) fn grant_save(
        &mut self,
        path: PathBuf,
        name: String,
        owner: Option<String>,
        chosen: &ExportChoose,
    ) -> FileToken {
        let mut bytes = [0u8; 16];
        self.env.random(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.exports.grants.push(SaveGrant {
            token: token.clone(),
            path,
            name,
            owner,
            format: chosen.format,
            pages: chosen.pages,
        });
        if self.exports.grants.len() > SAVE_GRANTS_MAX {
            self.exports.grants.remove(0);
        }
        token
    }

    /// Drops the save grants and the kept export of a window that closed and cancels the job it
    /// started: nobody is left to answer its slides, to stop it or to hear how it ended.
    pub(crate) fn release_exports(&mut self, owner: &str) {
        if let Some((_, cancel, by)) = &self.exports.running
            && by.as_deref() == Some(owner)
        {
            cancel.cancel();
        }
        self.exports
            .grants
            .retain(|g| g.owner.as_deref() != Some(owner));
        self.exports
            .done
            .retain(|(_, _, o)| o.as_deref() != Some(owner));
    }

    /// Ends the running job's wait for slide pictures when its window no longer listens to
    /// `exports`: it will not hear what is asked of it. The missing slides become frames. Called
    /// after every change that ends a subscription.
    pub(crate) fn export_unheard(&self) {
        if let Some((job, _, owner)) = &self.exports.running
            && let Some((of, inbox)) = &self.exports.inbox
            && of == job
            && !self.listens(owner.as_deref(), &Topic::Exports)
        {
            inbox.close();
        }
    }

    /// Checks an `export.run` of the window `owner` and gathers what the writer needs. The
    /// caller marks it running ([`Engine::export_started`]) once the group is saved.
    pub(crate) fn export_prepare(
        &mut self,
        a: ExportRun,
        owner: Option<&str>,
    ) -> Result<Prepared, ApiError> {
        if !writes(a.format) {
            return Err(fail(ErrorCode::NotImplemented, "error.export_format")
                .with_param("format", format!("{:?}", a.format)));
        }
        if a.pages.is_empty() {
            return Err(fail(ErrorCode::BadRequest, "error.export_no_pages"));
        }
        if a.pages.len() > EXPORT_PAGES_MAX {
            return Err(fail(ErrorCode::BadRequest, "error.bad_arguments")
                .with_param("command", "export.run")
                .with_param("reason", "too many pages"));
        }
        let (nb, _) = self.live_section(a.course, a.section)?;
        let numbered: Vec<(DocId, u32)> = Self::live_pages(&nb, a.section)
            .into_iter()
            .map(|(p, _)| p)
            .zip(1u32..)
            .collect();
        let live: BTreeSet<DocId> = numbered.iter().map(|(p, _)| *p).collect();
        let chosen: BTreeSet<DocId> = a.pages.iter().copied().collect();
        if !chosen.is_subset(&live) {
            return Err(fail(ErrorCode::NotFound, "error.page_not_found"));
        }
        if self.exports.running.is_some() {
            return Err(fail(ErrorCode::Conflict, "error.export_running"));
        }
        let (destination, name) = match &a.target {
            ExportTarget::Memory { name } => {
                let name = file_name(name);
                if name.is_empty() || name.chars().count() > EXPORT_NAME_MAX + 16 {
                    return Err(fail(ErrorCode::BadRequest, "error.export_name")
                        .with_param("max", EXPORT_NAME_MAX));
                }
                // A name in memory carries the extension `export.choose` gave it.
                let ext = format!(".{}", a.format.file_extension(chosen.len() as u32));
                if !name.ends_with(&ext) {
                    return Err(fail(ErrorCode::BadRequest, "error.export_name")
                        .with_param("reason", "extension"));
                }
                (Destination::Memory, name)
            }
            ExportTarget::File { token } => {
                // Says nothing about any path or window: granted to the caller or not.
                let i = self
                    .exports
                    .grants
                    .iter()
                    .position(|g| g.token == *token && g.owner.as_deref() == owner)
                    .ok_or_else(|| fail(ErrorCode::NotFound, "error.file_token"))?;
                // A file chosen for one PNG cannot take a zip of several pages, nor one chosen
                // for a PDF an image; the grant stays for the export it was chosen for.
                let g = &self.exports.grants[i];
                if !same_kind(g.format, g.pages, a.format, chosen.len() as u32) {
                    return Err(fail(ErrorCode::BadRequest, "error.export_name")
                        .with_param("reason", "changed"));
                }
                let grant = self.exports.grants.remove(i);
                (Destination::File(grant.path), grant.name)
            }
        };
        let slide_pages = numbered
            .iter()
            .filter(|(page, _)| chosen.contains(page))
            .filter_map(|(page, number)| {
                let bg = paigares_doc::notebook::background(&nb, *page)?;
                Some((*number, (bg.blob, bg.page)))
            })
            .collect();
        let (bundle, ink) = self.export_bundle(&a, &chosen)?;
        let wanted = bundle.slides_wanted();
        let job = JobId(self.new_id());
        let cancel = CancelToken::new();
        Ok(Prepared {
            job,
            format: a.format,
            pages: chosen.len() as u32,
            name,
            bundle,
            ink,
            destination,
            cancel,
            owner: owner.map(str::to_owned),
            slides: Arc::new(SlideInbox::new(&wanted)),
            wanted,
            slide_pages,
            slide_wait: self.exports.slide_wait.unwrap_or(SLIDE_WAIT),
        })
    }

    /// Marks a prepared job of `owner` running; its next export replaces the one it kept.
    pub(crate) fn export_started(
        &mut self,
        job: JobId,
        cancel: CancelToken,
        owner: Option<String>,
        slides: Arc<SlideInbox>,
    ) {
        self.exports.done.retain(|(_, _, o)| *o != owner);
        self.exports.running = Some((job, cancel, owner));
        self.exports.inbox = Some((job, slides));
    }

    /// The slide inbox of the running job `job`, if the window `owner` started it.
    pub(crate) fn export_inbox(&self, job: JobId, owner: Option<&str>) -> Option<Arc<SlideInbox>> {
        let (running, _, by) = self.exports.running.as_ref()?;
        if *running != job || by.as_deref() != owner {
            return None;
        }
        self.exports
            .inbox
            .as_ref()
            .filter(|(j, _)| *j == job)
            .map(|(_, inbox)| inbox.clone())
    }

    /// What the writer of `a.format` draws from, and the ink the job adds to it: the typeset
    /// document of the chosen pages and the strokes of its blocks, or for the handwriting
    /// formats the pages with all their ink.
    fn export_bundle(
        &mut self,
        a: &ExportRun,
        chosen: &BTreeSet<DocId>,
    ) -> Result<(Bundle, Vec<InkWanted>), ApiError> {
        let words = match self.device_prefs.language {
            Language::En => Words::En,
            Language::De | Language::System => Words::De,
        };
        if draws_pages(a.format) {
            return self.export_pages(a, chosen, words);
        }
        let mut doc = self.typeset_get(TypesetGet {
            course: a.course,
            section: a.section,
        })?;
        doc.blocks.retain(|b| chosen.contains(&b.page));
        let mut strokes: BTreeMap<DocId, BTreeSet<StrokeId>> = BTreeMap::new();
        for b in &doc.blocks {
            strokes.entry(b.page).or_default().extend(&b.strokes);
        }
        let (nb, _) = self.live_section(a.course, a.section)?;
        let ink = Self::live_pages(&nb, a.section)
            .into_iter()
            .zip(1u32..)
            .filter(|((id, _), _)| chosen.contains(id))
            .map(|((page, _), number)| InkWanted {
                page,
                at: None,
                blocks: Some(BlocksOf {
                    at: self.made_at(page),
                    number,
                    background: paigares_doc::notebook::background(&nb, page),
                    strokes: strokes.remove(&page).unwrap_or_default(),
                }),
            })
            .collect();
        Ok((
            Bundle {
                doc: Some(doc),
                words,
                ..Bundle::default()
            },
            ink,
        ))
    }

    /// The chosen pages of the section in its order, each with its slide and without its ink,
    /// for the handwriting PDF and the images.
    fn export_pages(
        &mut self,
        a: &ExportRun,
        chosen: &BTreeSet<DocId>,
        words: Words,
    ) -> Result<(Bundle, Vec<InkWanted>), ApiError> {
        let (nb, entry) = self.live_section(a.course, a.section)?;
        let pages: Vec<InkPage> = Self::live_pages(&nb, a.section)
            .into_iter()
            .zip(1u32..)
            .filter(|((id, _), _)| chosen.contains(id))
            .map(|((id, _), number)| InkPage {
                id,
                number,
                ink_bottom: 0.0,
                background: paigares_doc::notebook::background(&nb, id),
                lines: Vec::new(),
            })
            .collect();
        let ink = pages
            .iter()
            .map(|p| InkWanted {
                page: p.id,
                at: None,
                blocks: None,
            })
            .collect();
        let section = section_ref(a.section, &entry);
        let title = format!(
            "{}, {} {}",
            paigares_doc::notebook::title(&nb),
            words.section(section.kind),
            section.number
        );
        Ok((
            Bundle {
                words,
                paper: paigares_doc::notebook::paper(&nb),
                pages,
                title: Some(title),
                ..Bundle::default()
            },
            ink,
        ))
    }

    /// Copies the wanted ink of one page for the running job; `None` when the job has it as it
    /// is now. Blocks that were made before the page changed are made again, so an export never
    /// draws a block without its ink. A page that is not in memory is read and not kept, so an
    /// export of a long lecture does not push out the pages in use.
    pub(crate) fn export_ink(
        &mut self,
        wanted: &mut InkWanted,
    ) -> Result<Option<PageInk>, ApiError> {
        let id = wanted.page;
        // Deleted for good meanwhile: the job was started with it and keeps what it fetched.
        let gone = !self.catalogue.contains_key(&id);
        if wanted.at.is_some() && (gone || self.version_now(id) == wanted.at) {
            return Ok(None);
        }
        let doc = self.peek(id)?;
        let at = Some(doc.oplog_vv());
        let mut blocks = None;
        let strokes = match &mut wanted.blocks {
            None => page::strokes(&doc),
            Some(of) => {
                if of.at != at {
                    let made: Vec<Block> = self
                        .page_blocks(id, of.number, of.background)?
                        .into_iter()
                        .map(|a| a.block)
                        .collect();
                    of.strokes = made.iter().flat_map(|b| &b.strokes).copied().collect();
                    of.at.clone_from(&at);
                    blocks = Some((of.number, made));
                }
                of.strokes
                    .iter()
                    .filter_map(|id| Some((*id, page::stroke(&doc, *id)?)))
                    .collect()
            }
        };
        wanted.at = at;
        Ok(Some(PageInk {
            strokes,
            bottom: self.catalogue.get(&id).map_or(0.0, |m| m.ink_bottom),
            blocks,
        }))
    }

    /// Ends the running job: keeps its bytes for `export.read` when they stay in memory.
    pub(crate) fn export_finished(
        &mut self,
        job: JobId,
        bytes: Option<Arc<Vec<u8>>>,
        owner: Option<String>,
    ) {
        if self
            .exports
            .running
            .as_ref()
            .is_some_and(|(j, _, _)| *j == job)
        {
            self.exports.running = None;
        }
        if self.exports.inbox.as_ref().is_some_and(|(j, _)| *j == job) {
            self.exports.inbox = None;
        }
        if let Some(bytes) = bytes {
            self.exports.done.retain(|(_, _, o)| *o != owner);
            self.exports.done.push((job, bytes, owner));
        }
    }

    /// Hands an event to the subscribers now, outside any group (a job off the lock).
    pub(crate) fn notify(&self, event: Event) {
        self.deliver(std::slice::from_ref(&event));
    }

    /// Cancels the running job, if the window that started it asks.
    pub(crate) fn export_cancel(
        &mut self,
        a: ExportCancel,
        owner: Option<&str>,
    ) -> Result<(), ApiError> {
        if let Some((job, cancel, by)) = &self.exports.running
            && *job == a.job
            && by.as_deref() == owner
        {
            cancel.cancel();
        }
        Ok(())
    }

    pub(crate) fn export_read(
        &mut self,
        a: ExportRead,
        owner: Option<&str>,
    ) -> Result<Binary, ApiError> {
        let Some((_, bytes, _)) = self
            .exports
            .done
            .iter()
            .find(|(job, _, reader)| *job == a.job && reader.as_deref() == owner)
        else {
            return Err(fail(ErrorCode::NotFound, "error.export_not_found"));
        };
        let len = u64::from(a.len).min(u64::from(BLOB_READ_MAX));
        let start = a.offset.min(bytes.len() as u64) as usize;
        let end = (a.offset.saturating_add(len)).min(bytes.len() as u64) as usize;
        Ok(Binary(bytes[start..end].to_vec()))
    }

    /// `export.run` where no thread can run it (the browser core).
    pub(crate) fn export_run(&mut self, _: ExportRun) -> Result<ExportStarted, ApiError> {
        Err(fail(ErrorCode::NotImplemented, "error.export_format"))
    }
}
