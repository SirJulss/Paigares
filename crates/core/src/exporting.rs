//! The export job off the core's lock (`docs/api/test3.md` §3 and §4): `export.choose` with the
//! app's save dialog, and `export.run`, whose writer runs on a thread of its own while the
//! person keeps writing. See `engine/export.rs` for the checks and what the writer gets.

use std::io::Write as _;
use std::sync::{Arc, Mutex};

use paigares_doc::page::StoredStroke;
use paigares_export::bundle::Bundle;
use paigares_export::ink::InkLine;
use paigares_export::typst_engine::TypstEngine;
use paigares_export::{ExportError, TypesetError, images, inkpdf, latex, picture, study, zip};
use paigares_model::export::{
    ExportChoose, ExportChosen, ExportFailure, ExportRun, ExportStarted, ExportTarget,
};
use paigares_model::ops::{Event, Operation, Topic};
use paigares_model::{ApiError, CancelToken, DocId, ErrorCode, ExportFormat, JobId};

use crate::engine::{Destination, Engine, PageInk, Prepared, internal};
use crate::{Core, Reply, Request};

/// Why a job ended without its file.
struct Failed(ExportFailure, ApiError);

fn failed(reason: ExportFailure, key: &str) -> Failed {
    Failed(reason, ApiError::new(ErrorCode::Internal).with_key(key))
}

/// Why a writer that draws pages stopped.
fn drawn(e: ExportError) -> Failed {
    match e {
        ExportError::Cancelled => failed(ExportFailure::Cancelled, "error.cancelled"),
        e => Failed(ExportFailure::Other, internal(e)),
    }
}

/// Writes the file of an export; `progress` hears the pages done where a writer counts them.
fn write(
    format: ExportFormat,
    bundle: &Bundle,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u32),
) -> Result<Vec<u8>, Failed> {
    match format {
        ExportFormat::StudyPdf => match study::study_pdf(bundle, &TypstEngine::default(), cancel) {
            Ok(out) => Ok(out.pdf),
            Err(TypesetError::Cancelled) => {
                Err(failed(ExportFailure::Cancelled, "error.cancelled"))
            }
            Err(e) => Err(Failed(
                ExportFailure::Typeset,
                ApiError::new(ErrorCode::Internal)
                    .with_key("error.export_typeset")
                    .with_param("reason", e.to_string()),
            )),
        },
        ExportFormat::TexZip => zip::stored(&latex::project(bundle).files)
            .map_err(|e| Failed(ExportFailure::Other, internal(e))),
        ExportFormat::InkPdf => inkpdf::ink_pdf(bundle, cancel, progress).map_err(drawn),
        ExportFormat::Png => images::png_export(bundle, cancel, progress).map_err(drawn),
        _ => Err(failed(ExportFailure::Other, "error.export_format")),
    }
}

/// Puts the bytes where they go: a file is written beside its place and moved there, so a
/// failure or a cancel leaves nothing behind.
fn deliver(destination: &Destination, bytes: &[u8], cancel: &CancelToken) -> Result<(), Failed> {
    let Destination::File(path) = destination else {
        return Ok(());
    };
    let write_error = |e: std::io::Error| {
        Failed(
            ExportFailure::Write,
            ApiError::new(ErrorCode::Internal)
                .with_key("error.export_write")
                .with_param("reason", e.kind().to_string()),
        )
    };
    // A new file of our own beside the target: never one that is there already, never through a
    // link someone placed. Only it is removed again.
    let mut created = None;
    let mut last = std::io::Error::other("no name left");
    for attempt in 0..16u32 {
        let mut name = path.clone().into_os_string();
        name.push(format!(
            ".{}-{attempt}.paigares-part",
            std::process::id()
                ^ (std::time::UNIX_EPOCH
                    .elapsed()
                    .map_or(0, |d| d.subsec_nanos()))
        ));
        let candidate = std::path::PathBuf::from(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                created = Some((candidate, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(write_error(e)),
        }
    }
    let Some((part, mut file)) = created else {
        return Err(write_error(last));
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(write_error(e));
    }
    if cancel.is_cancelled() {
        let _ = std::fs::remove_file(&part);
        return Err(failed(ExportFailure::Cancelled, "error.cancelled"));
    }
    std::fs::rename(&part, path).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        write_error(e)
    })
}

/// One stored stroke as the writers draw it; `None` for one this build cannot read.
fn line(stored: StoredStroke) -> Option<InkLine> {
    let stroke = paigares_ink::decode(&stored.stroke).ok()?;
    let style = stored.style.unwrap_or_default();
    Some(InkLine {
        colour: style.colour.unwrap_or(stroke.colour),
        width: style.width,
        xf: stored.xf,
        stroke,
    })
}

/// Most times the pages are gone through for their ink. One time is enough unless someone
/// writes meanwhile, and each further one fetches only the pages that changed.
const FETCHES_MAX: u32 = 8;

/// Fetches the ink of an export, page by page. The lock is held to copy the strokes of one
/// page; they are decoded off it, so a stroke that is saved meanwhile waits for one page at
/// most and not for the whole lecture.
///
/// Pages that changed since they were fetched are fetched again, until none did: the file then
/// shows the lecture as it was at one moment, and a stroke moved from page to page meanwhile is
/// in it once.
fn fetch_ink(engine: &Mutex<Engine>, job: &mut Prepared) -> Result<(), Failed> {
    let mut wanted = std::mem::take(&mut job.ink);
    for _ in 0..FETCHES_MAX {
        let mut changed = false;
        for page in &mut wanted {
            if job.cancel.is_cancelled() {
                return Err(failed(ExportFailure::Cancelled, "error.cancelled"));
            }
            let ink = engine
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .export_ink(page)
                .map_err(|e| Failed(ExportFailure::Other, e))?;
            if let Some(ink) = ink {
                changed = true;
                put_ink(&mut job.bundle, page.page, ink);
            }
        }
        if !changed {
            break;
        }
    }
    Ok(())
}

/// Puts the ink of one page into what the writer draws from, in place of what is there.
fn put_ink(bundle: &mut Bundle, id: DocId, ink: PageInk) {
    let lines = ink
        .strokes
        .into_iter()
        .filter_map(|(stroke, stored)| Some((stroke, line(stored)?)));
    if let Some(page) = bundle.pages.iter_mut().find(|p| p.id == id) {
        page.ink_bottom = ink.bottom;
        page.lines = lines.map(|(_, line)| line).collect();
        return;
    }
    bundle
        .ink
        .extend(lines.map(|(stroke, line)| ((id, stroke), line)));
    if let (Some((number, made)), Some(doc)) = (ink.blocks, &mut bundle.doc) {
        doc.blocks.retain(|b| b.page != id);
        let at = doc
            .blocks
            .iter()
            .position(|b| b.page_number > number)
            .unwrap_or(doc.blocks.len());
        doc.blocks.splice(at..at, made);
    }
}

/// The job: fetch the ink, write, deliver, report. Runs on its own thread; takes the lock only
/// to copy one page's ink at a time and to report.
fn run_job(engine: Arc<Mutex<Engine>>, mut job: Prepared) {
    let lock = || engine.lock().unwrap_or_else(|e| e.into_inner());
    lock().notify(Event::ExportProgress {
        job: job.job,
        done: 0,
        total: job.pages,
    });
    let (id, total) = (job.job, job.pages);
    let mut progress = |done: u32| {
        // The last step is announced with the file.
        if done < total {
            lock().notify(Event::ExportProgress {
                job: id,
                done,
                total,
            });
        }
    };
    // A panic in a writer, or in the slides before it, ends the job like any failure, so the
    // next export can run.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Slides first: the window renders them with pdf.js (`engine/slides.rs`). What does not
        // come in time is drawn as a labelled frame. Only a window that listens can render them;
        // without one the job does not wait. The lock is held to ask, never while waiting.
        let asked = !job.wanted.is_empty() && {
            let engine = lock();
            let listening = engine.listens(job.owner.as_deref(), &Topic::Exports);
            if listening {
                engine.notify(Event::ExportSlides {
                    job: job.job,
                    slides: std::mem::take(&mut job.wanted),
                });
            }
            listening
        };
        // While the window draws the slides.
        fetch_ink(&engine, &mut job)?;
        if asked {
            // The core looked only at each header; whatever does not decode as a whole (it came
            // over IPC) becomes a frame here, off the lock, before a writer trips over it.
            job.bundle.slides = job
                .slides
                .wait(&job.cancel, job.slide_wait)
                .into_iter()
                .filter(|(_, bytes)| !job.cancel.is_cancelled() && picture::decode(bytes).is_some())
                .collect();
        } else {
            job.slides.close();
        }
        if job.cancel.is_cancelled() {
            return Err(failed(ExportFailure::Cancelled, "error.cancelled"));
        }
        write(job.format, &job.bundle, &job.cancel, &mut progress).and_then(|bytes| {
            if job.cancel.is_cancelled() {
                return Err(failed(ExportFailure::Cancelled, "error.cancelled"));
            }
            deliver(&job.destination, &bytes, &job.cancel)?;
            Ok(bytes)
        })
    }))
    .unwrap_or_else(|_| Err(failed(ExportFailure::Other, "error.export_panicked")));
    // The pages whose slide is only its frame, so the window can say so.
    let skipped: Vec<u32> = job
        .slide_pages
        .iter()
        .filter(|(_, slide)| !job.bundle.slides.contains_key(slide))
        .map(|(number, _)| *number)
        .collect();
    let mut engine = lock();
    // A cancel that came while the last bytes were made: a file is already in its place, but
    // nothing in memory is kept for a window that gave the export up or closed.
    let outcome = match (outcome, &job.destination) {
        (Ok(_), Destination::Memory) if job.cancel.is_cancelled() => {
            Err(failed(ExportFailure::Cancelled, "error.cancelled"))
        }
        (outcome, _) => outcome,
    };
    match outcome {
        Ok(bytes) => {
            let size = bytes.len() as u64;
            let kept = matches!(job.destination, Destination::Memory).then(|| Arc::new(bytes));
            engine.export_finished(job.job, kept, job.owner.clone());
            engine.notify(Event::ExportProgress {
                job: job.job,
                done: job.pages,
                total: job.pages,
            });
            engine.notify(Event::ExportDone {
                job: job.job,
                format: job.format,
                name: job.name.clone(),
                pages: job.pages,
                skipped,
                size,
            });
        }
        Err(Failed(reason, error)) => {
            engine.export_finished(job.job, None, None);
            engine.notify(Event::ExportFailed {
                job: job.job,
                format: job.format,
                reason,
                error,
            });
        }
    }
}

/// Clears the flag of an open save dialog when it closes, also by a panic.
struct Choosing<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for Choosing<'_> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Core {
    /// Runs the save dialog; while one is open another is refused at once.
    fn choosing<T>(&self, dialog: impl FnOnce() -> T) -> Result<T, ApiError> {
        use std::sync::atomic::Ordering;
        if self
            .choosing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ApiError::new(ErrorCode::Conflict).with_key("error.export_running"));
        }
        let _open = Choosing(&self.choosing);
        Ok(dialog())
    }

    /// `export.run`: checks and gathers all but the ink under the lock, then fetches the ink and
    /// writes on a thread of its own and answers at once.
    pub(crate) fn export_run(&self, request: &Request) -> Result<Reply, ApiError> {
        let args: ExportRun = serde_json::from_value(request.args.clone()).map_err(|e| {
            paigares_model::ops::CallError::Args(e.to_string()).into_api_error(ExportRun::NAME)
        })?;
        let prepared = {
            let mut engine = self.engine.lock().unwrap_or_else(|e| e.into_inner());
            engine.begin();
            let owner = request.owner.as_deref();
            let prepared = engine.exec_with(ExportRun::NAME, |e| e.export_prepare(args, owner));
            engine.end()?;
            let prepared = prepared?;
            // Running only once the group is saved: a failed save leaves no job behind.
            engine.export_started(
                prepared.job,
                prepared.cancel.clone(),
                prepared.owner.clone(),
                prepared.slides.clone(),
            );
            prepared
        };
        let job: JobId = prepared.job;
        let engine = self.engine.clone();
        let spawned = std::thread::Builder::new()
            .name("paigares-export".into())
            .spawn(move || run_job(engine, prepared));
        if spawned.is_err() {
            let mut engine = self.engine.lock().unwrap_or_else(|e| e.into_inner());
            engine.export_finished(job, None, None);
            return Err(ApiError::new(ErrorCode::Unavailable).with_key("error.unavailable"));
        }
        serde_json::to_value(ExportStarted { job })
            .map(Reply::Json)
            .map_err(internal)
    }

    /// `export.choose`: the app's save dialog where there is one, else a file in memory.
    pub(crate) fn export_choose(&self, request: &Request) -> Result<Reply, ApiError> {
        let args: ExportChoose = serde_json::from_value(request.args.clone()).map_err(|e| {
            paigares_model::ops::CallError::Args(e.to_string()).into_api_error(ExportChoose::NAME)
        })?;
        let name = Engine::export_name(&args)?;
        let dialog = self
            .save_dialog
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let chosen = match dialog {
            None => ExportChosen::Target {
                target: ExportTarget::Memory { name: name.clone() },
                name,
            },
            // The dialog may stay open a long while: the lock is not held meanwhile, and one
            // dialog at a time is open.
            Some(dialog) => {
                let owner = request.owner.as_deref();
                let (path, waits) = self.choosing(|| {
                    let waits = owner.map(|o| self.engine().dialog_opened(o));
                    (dialog.choose(&name), waits)
                })?;
                let mut engine = self.engine();
                // A window that closed or reloaded while the dialog was open gets no grant.
                let there = waits.is_none_or(|w| engine.dialog_closed(w));
                match path.filter(|_| there) {
                    None => ExportChosen::Cancelled,
                    Some(path) => {
                        let shown = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or(name);
                        let token =
                            engine.grant_save(path, shown.clone(), request.owner.clone(), &args);
                        ExportChosen::Target {
                            target: ExportTarget::File { token },
                            name: shown,
                        }
                    }
                }
            }
        };
        serde_json::to_value(chosen)
            .map(Reply::Json)
            .map_err(internal)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use paigares_model::ops::{
        Applied, CourseCreate, InkAdd, InkErase, InkMoveToPage, InkTransform, Matrix, NewPage,
        PageTrash, Purged, SessionOpen, TrashPurge, TrashRef,
    };
    use paigares_model::wire::{InkBatch, InkRecord};
    use paigares_model::{CoreRole, Id, IdGenerator, SectionId, SessionId, StrokeId};
    use paigares_testkit::{Rng, synth};

    use super::*;
    use crate::{ManualEnv, MemoryBacking, Options};

    const START_MS: u64 = 1_797_400_000_000;

    fn next_id(ids: &RefCell<(IdGenerator, Rng)>) -> Id {
        let (ids, rng) = &mut *ids.borrow_mut();
        ids.next(START_MS, rng.id_bytes())
    }

    /// A lecture of two pages with three strokes in a line on each.
    struct Lecture {
        core: Core,
        session: SessionId,
        course: DocId,
        section: SectionId,
        pages: [DocId; 2],
        strokes: [Vec<StrokeId>; 2],
        ids: RefCell<(IdGenerator, Rng)>,
    }

    impl Lecture {
        fn new() -> Lecture {
            let core = Core::with(
                CoreRole::Device,
                Box::new(MemoryBacking::new()),
                Arc::new(ManualEnv::new(7, START_MS)),
                Options::default(),
            )
            .unwrap();
            let session = core.run(&SessionOpen {}, None).unwrap().session;
            let ids = RefCell::new((IdGenerator::new(), Rng::new(5)));
            let id = || next_id(&ids);
            let created = core
                .run(
                    &CourseCreate {
                        session,
                        id: DocId(id()),
                        section: SectionId(id()),
                        title: "Analysis".into(),
                    },
                    None,
                )
                .unwrap();
            let pages = [DocId(id()), DocId(id())];
            let mut l = Lecture {
                core,
                session,
                course: created.course,
                section: created.section,
                pages,
                strokes: [Vec::new(), Vec::new()],
                ids,
            };
            for i in 0..2 {
                l.strokes[i] = l.write(l.pages[i], 200.0, true);
            }
            l
        }

        fn write(&self, page: DocId, y: f64, new: bool) -> Vec<StrokeId> {
            let mut rng = Rng::new(3);
            let records: Vec<InkRecord> = [200.0, 230.0, 260.0]
                .into_iter()
                .map(|x| {
                    let stroke = synth::stroke(&mut rng, x, y, 12.0, START_MS);
                    InkRecord::new(
                        StrokeId(next_id(&self.ids)),
                        paigares_ink::encode(&stroke).unwrap(),
                    )
                })
                .collect();
            let ids = records.iter().map(|r| r.id).collect();
            let _: Applied = self
                .core
                .run(
                    &InkAdd {
                        session: self.session,
                        page,
                        new_page: new.then_some(NewPage {
                            course: self.course,
                            section: self.section,
                        }),
                    },
                    Some(&InkBatch {
                        page,
                        rev: 0,
                        records,
                    }),
                )
                .unwrap();
            ids
        }

        /// The job as `export.run` hands it to its thread.
        fn prepare(&self, format: ExportFormat, name: &str) -> Prepared {
            let mut engine = self.core.engine();
            engine.begin();
            let prepared = engine.export_prepare(
                ExportRun {
                    course: self.course,
                    section: self.section,
                    pages: self.pages.to_vec(),
                    format,
                    target: ExportTarget::Memory { name: name.into() },
                },
                None,
            );
            engine.end().unwrap();
            prepared.unwrap()
        }

        fn fetch(&self, job: &mut Prepared) {
            assert!(fetch_ink(&self.core.engine, job).is_ok());
        }
    }

    /// The typeset document dates from the start of the job and the ink from a moment later: a
    /// page that changed in between comes with the blocks of its new ink. A frame without ink,
    /// or ink in no block, would be a line missing from the file.
    #[test]
    fn a_page_that_changes_before_its_ink_is_fetched_is_exported_whole() {
        let l = Lecture::new();
        let mut job = l.prepare(ExportFormat::TexZip, "Analysis.zip");
        // The line of page 1 moves down, one stroke of page 2 gives way to a new line.
        let _: Applied = l
            .core
            .run(
                &InkTransform {
                    session: l.session,
                    page: l.pages[0],
                    ids: l.strokes[0].clone(),
                    matrix: Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 600.0]),
                },
                None,
            )
            .unwrap();
        let _: Applied = l
            .core
            .run(
                &InkErase {
                    session: l.session,
                    page: l.pages[1],
                    remove: vec![l.strokes[1][2]],
                    parents: Vec::new(),
                },
                Some(&InkBatch {
                    page: l.pages[1],
                    rev: 0,
                    records: Vec::new(),
                }),
            )
            .unwrap();
        let fresh = l.write(l.pages[1], 500.0, false);
        l.fetch(&mut job);

        let doc = job.bundle.doc.as_ref().unwrap();
        let numbers: Vec<u32> = doc.blocks.iter().map(|b| b.page_number).collect();
        assert!(numbers.is_sorted(), "{numbers:?}");
        let moved = doc.blocks.iter().find(|b| b.page == l.pages[0]).unwrap();
        assert!(moved.bbox.y > 700.0, "the frame is where the ink is now");
        let mut drawn: Vec<StrokeId> = Vec::new();
        for b in &doc.blocks {
            for s in &b.strokes {
                let ink = job.bundle.ink.get(&(b.page, *s)).expect("ink of the block");
                assert_eq!(ink.xf.is_some(), b.page == l.pages[0]);
                drawn.push(*s);
            }
        }
        drawn.sort_unstable();
        let mut there = [&l.strokes[0][..], &l.strokes[1][..2], &fresh[..]].concat();
        there.sort_unstable();
        assert_eq!(drawn, there);
    }

    /// A stroke that moves to a page fetched already is in the file once.
    #[test]
    fn a_stroke_that_changes_pages_during_the_fetch_is_exported_once() {
        let l = Lecture::new();
        let mut job = l.prepare(ExportFormat::InkPdf, "Analysis.pdf");
        // The job got as far as page 1 when page 2 gives it a stroke.
        let page = job.ink[0].page;
        let ink = l
            .core
            .engine()
            .export_ink(&mut job.ink[0])
            .unwrap()
            .unwrap();
        put_ink(&mut job.bundle, page, ink);
        assert_eq!(page, l.pages[0]);
        let _: Applied = l
            .core
            .run(
                &InkMoveToPage {
                    session: l.session,
                    from: l.pages[1],
                    to: l.pages[0],
                    ids: vec![l.strokes[1][0]],
                    matrix: Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
                },
                None,
            )
            .unwrap();
        l.fetch(&mut job);
        let lines: Vec<usize> = job.bundle.pages.iter().map(|p| p.lines.len()).collect();
        assert_eq!(lines, [4, 2]);
    }

    /// Regression (review of #165): the second look at the pages found one deleted for good, and
    /// the export ended without a file.
    #[test]
    fn a_page_deleted_for_good_during_the_fetch_stays_in_the_file() {
        let l = Lecture::new();
        let mut job = l.prepare(ExportFormat::InkPdf, "Analysis.pdf");
        for i in 0..2 {
            let page = job.ink[i].page;
            let ink = l.core.engine().export_ink(&mut job.ink[i]).unwrap();
            put_ink(&mut job.bundle, page, ink.unwrap());
        }
        let (session, page) = (l.session, l.pages[1]);
        let _: Applied = l.core.run(&PageTrash { session, page }, None).unwrap();
        let targets = vec![TrashRef::Page { page }];
        let _: Purged = l.core.run(&TrashPurge { session, targets }, None).unwrap();
        l.fetch(&mut job);
        let lines: Vec<usize> = job.bundle.pages.iter().map(|p| p.lines.len()).collect();
        assert_eq!(lines, [3, 3]);
    }
}
