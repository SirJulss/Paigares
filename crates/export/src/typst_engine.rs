//! Typst 0.15.1 in-process (ADR-0015): a [`Typesetter`] that compiles generated source with
//! the embedded fonts on a worker thread of its own, within a deadline.
//!
//! The world has no file system, no packages and no system fonts: the main file and the files
//! the writer made are all it can read. Typst cannot be stopped half-way, so after the deadline
//! or a cancel the caller gets its answer at once and the worker finishes on its own, holding
//! nothing but its copy of the source.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use paigares_model::CancelToken;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{DiagSpan, DiagSpanKind, FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::{EngineId, PdfOptions, TypesetDoc, TypesetError, Typesetter};

/// How long one study PDF may take (plan: "Worker-Thread, 30 s Frist").
pub const DEADLINE: Duration = Duration::from_secs(30);

/// Whether a compile runs, also one whose caller gave up on it.
static COMPILING: AtomicBool = AtomicBool::new(false);

/// Stack of the worker: Typst recurses deeply on nested content.
const STACK: usize = 64 << 20;

/// The fonts of the study PDF (`fonts/README.md`): text, maths, code.
static FONT_FILES: [&[u8]; 7] = [
    include_bytes!("../fonts/LibertinusSerif-Regular.otf"),
    include_bytes!("../fonts/LibertinusSerif-Italic.otf"),
    include_bytes!("../fonts/LibertinusSerif-Bold.otf"),
    include_bytes!("../fonts/LibertinusSerif-BoldItalic.otf"),
    include_bytes!("../fonts/NewCMMath-Book.otf"),
    include_bytes!("../fonts/AtkinsonHyperlegibleMono-Regular.otf"),
    include_bytes!("../fonts/AtkinsonHyperlegibleMono-Bold.otf"),
];

struct Fonts {
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    library: LazyHash<Library>,
}

fn fonts() -> &'static Fonts {
    static FONTS: OnceLock<Fonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let fonts: Vec<Font> = FONT_FILES
            .iter()
            .flat_map(|b| Font::iter(Bytes::new(*b)))
            .collect();
        Fonts {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            library: LazyHash::new(Library::default()),
        }
    })
}

/// The families the embedded fonts provide, for tests.
pub fn font_families() -> Vec<String> {
    fonts()
        .book
        .families()
        .map(|(name, _)| name.to_owned())
        .collect()
}

fn file_id(path: &str) -> Option<FileId> {
    let vpath = VirtualPath::new(path).ok()?;
    Some(RootedPath::new(VirtualRoot::Project, vpath).intern())
}

/// The world of one compile: the generated main file and the files beside it.
struct PaigaresWorld {
    main: Source,
    files: HashMap<FileId, Bytes>,
}

impl PaigaresWorld {
    fn new(doc: &TypesetDoc) -> Option<PaigaresWorld> {
        let main_id = file_id("/main.typ")?;
        let mut files = HashMap::new();
        for (path, bytes) in &doc.files {
            files.insert(file_id(&format!("/{path}"))?, Bytes::new(bytes.clone()));
        }
        Some(PaigaresWorld {
            main: Source::new(main_id, doc.source.clone()),
            files,
        })
    }
}

impl World for PaigaresWorld {
    fn library(&self) -> &LazyHash<Library> {
        &fonts().library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &fonts().book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        fonts().fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

/// The bytes of the main file an error points at.
fn ranges(world: &PaigaresWorld, errors: &[SourceDiagnostic]) -> Vec<Range<usize>> {
    let main = world.main.id();
    let mut out = Vec::new();
    for e in errors {
        let spans = std::iter::once(e.span).chain(e.trace.iter().map(|t| DiagSpan::from(t.span)));
        for span in spans {
            match span.get() {
                DiagSpanKind::Number { id, num, sub_range } if id == main => {
                    out.extend(world.main.range(num, sub_range));
                }
                DiagSpanKind::Range { id, range } if id == main => out.push(range),
                _ => {}
            }
        }
    }
    out
}

fn compile(doc: &TypesetDoc) -> Result<Vec<u8>, TypesetError> {
    let world = PaigaresWorld::new(doc)
        .ok_or_else(|| TypesetError::Rejected("a file name is not a path".into(), Vec::new()))?;
    let compiled = typst::compile::<PagedDocument>(&world);
    let paged = compiled.output.map_err(|errors| {
        let message = errors
            .first()
            .map(|e| e.message.to_string())
            .unwrap_or_default();
        TypesetError::Rejected(message, ranges(&world, &errors))
    })?;
    typst_pdf::pdf(&paged, &typst_pdf::PdfOptions::default()).map_err(|errors| {
        let message = errors
            .first()
            .map(|e| e.message.to_string())
            .unwrap_or_default();
        TypesetError::Rejected(message, ranges(&world, &errors))
    })
}

/// Typst in-process with the embedded fonts.
#[derive(Clone, Copy, Debug)]
pub struct TypstEngine {
    /// How long a document may take.
    pub deadline: Duration,
}

impl Default for TypstEngine {
    fn default() -> TypstEngine {
        TypstEngine { deadline: DEADLINE }
    }
}

impl Typesetter for TypstEngine {
    fn id(&self) -> EngineId {
        EngineId::Typst
    }

    fn render(
        &self,
        doc: &TypesetDoc,
        _opt: &PdfOptions,
        cancel: CancelToken,
    ) -> Result<Vec<u8>, TypesetError> {
        // One compile at a time: one that ran past its deadline or was cancelled still runs
        // (Typst cannot be stopped), and another beside it would only slow both. Waiting for
        // it counts against the deadline.
        let started = Instant::now();
        while COMPILING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            if cancel.is_cancelled() {
                return Err(TypesetError::Cancelled);
            }
            if started.elapsed() >= self.deadline {
                return Err(TypesetError::Busy);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let (tx, rx) = mpsc::channel();
        let job = Arc::new(doc.clone());
        std::thread::Builder::new()
            .name("paigares-typst".into())
            .stack_size(STACK)
            .spawn(move || {
                let result =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compile(&job)))
                        .unwrap_or_else(|_| {
                            Err(TypesetError::Rejected("typst panicked".into(), Vec::new()))
                        });
                // Typst memoizes across compiles; what no later compile reuses is let go, so the
                // app does not grow with every export (as the Typst CLI does after a compile).
                typst::comemo::evict(0);
                COMPILING.store(false, Ordering::SeqCst);
                let _ = tx.send(result);
            })
            .map_err(|_| {
                COMPILING.store(false, Ordering::SeqCst);
                TypesetError::Unavailable
            })?;
        loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(TypesetError::Rejected("typst ended".into(), Vec::new()));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if cancel.is_cancelled() {
                        return Err(TypesetError::Cancelled);
                    }
                    if started.elapsed() >= self.deadline {
                        return Err(TypesetError::Timeout);
                    }
                }
            }
        }
    }
}
