//! A tiny Typst 0.15.1 `World` for the SP-PDF spike.
//!
//! - Fonts come from font files given by the caller (no `typst-assets/fonts`, no system fonts).
//! - Files are read from a project root on disk; any file can be overridden in memory
//!   (`set_source`), which is how the harnesses swap the main file or one page between compiles.
//! - Packages (`@preview/name:version`) resolve to a vendored directory
//!   `<packages>/<namespace>/<name>/<version>/`; there is no network access.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use typst::diag::{FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

pub use typst;

/// Reads every face of the given font files. Panics on unreadable files (spike code).
pub fn load_fonts<P: AsRef<Path>>(paths: &[P]) -> Vec<Font> {
    let mut fonts = Vec::new();
    for p in paths {
        let data = std::fs::read(p.as_ref())
            .unwrap_or_else(|e| panic!("font {}: {e}", p.as_ref().display()));
        let n_before = fonts.len();
        fonts.extend(Font::iter(Bytes::new(data)));
        assert!(fonts.len() > n_before, "no face in {}", p.as_ref().display());
    }
    fonts
}

/// Fonts from in-memory byte slices (used by the size probe, which embeds them).
pub fn fonts_from_static(blobs: &[&'static [u8]]) -> Vec<Font> {
    blobs.iter().flat_map(|b| Font::iter(Bytes::new(*b))).collect()
}

pub struct SpikeWorld {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    main: FileId,
    root: PathBuf,
    packages: Option<PathBuf>,
    /// In-memory sources; they win over files on disk.
    overrides: Mutex<HashMap<FileId, Source>>,
    /// Disk cache (files never change during a run).
    disk: Mutex<HashMap<FileId, FileResult<Bytes>>>,
    disk_sources: Mutex<HashMap<FileId, FileResult<Source>>>,
}

impl SpikeWorld {
    /// `main_vpath` is the path of the main file inside the project root, e.g. "/main.typ".
    pub fn new(root: PathBuf, packages: Option<PathBuf>, fonts: Vec<Font>, main_vpath: &str) -> Self {
        let book = FontBook::from_fonts(&fonts);
        let main = project_file(main_vpath);
        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(book),
            fonts,
            main,
            root,
            packages,
            overrides: Mutex::new(HashMap::new()),
            disk: Mutex::new(HashMap::new()),
            disk_sources: Mutex::new(HashMap::new()),
        }
    }

    pub fn main_id(&self) -> FileId {
        self.main
    }

    /// Sets (or incrementally replaces) the text of a project file held in memory.
    /// Re-using the same `Source` with `replace` keeps span numbers of unchanged parts stable,
    /// like the Typst CLI in watch mode does.
    pub fn set_source(&self, vpath: &str, text: &str) {
        let id = project_file(vpath);
        let mut map = self.overrides.lock().unwrap();
        match map.get_mut(&id) {
            Some(src) => {
                src.replace(text);
            }
            None => {
                map.insert(id, Source::new(id, text.to_string()));
            }
        }
    }

    /// Replaces the source from scratch (no incremental reparse).
    pub fn set_source_fresh(&self, vpath: &str, text: &str) {
        let id = project_file(vpath);
        self.overrides.lock().unwrap().insert(id, Source::new(id, text.to_string()));
    }

    pub fn font_families(&self) -> Vec<String> {
        self.book.families().map(|(name, _)| name.to_string()).collect()
    }

    fn real_path(&self, id: FileId) -> FileResult<PathBuf> {
        let base = match id.root() {
            VirtualRoot::Project => self.root.clone(),
            VirtualRoot::Package(spec) => {
                let Some(dir) = &self.packages else {
                    return Err(FileError::Package(PackageError::NotFound(spec.clone())));
                };
                let p = dir
                    .join(spec.namespace.as_str())
                    .join(spec.name.as_str())
                    .join(spec.version.to_string());
                if !p.is_dir() {
                    return Err(FileError::Package(PackageError::NotFound(spec.clone())));
                }
                p
            }
        };
        id.vpath().realize(&base).map_err(FileError::Realize)
    }

    fn read_disk(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(hit) = self.disk.lock().unwrap().get(&id) {
            return hit.clone();
        }
        let res = self.real_path(id).and_then(|path| {
            std::fs::read(&path).map(Bytes::new).map_err(|e| FileError::from_io(e, &path))
        });
        self.disk.lock().unwrap().insert(id, res.clone());
        res
    }
}

pub fn project_file(vpath: &str) -> FileId {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new(vpath).expect("valid vpath")).intern()
}

impl World for SpikeWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(src) = self.overrides.lock().unwrap().get(&id) {
            return Ok(src.clone());
        }
        if let Some(hit) = self.disk_sources.lock().unwrap().get(&id) {
            return hit.clone();
        }
        let res = self.read_disk(id).and_then(|bytes| {
            let text = std::str::from_utf8(bytes.as_slice()).map_err(|_| FileError::InvalidUtf8)?;
            Ok(Source::new(id, text.to_string()))
        });
        self.disk_sources.lock().unwrap().insert(id, res.clone());
        res
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(src) = self.overrides.lock().unwrap().get(&id) {
            return Ok(Bytes::from_string(src.text().to_string()));
        }
        self.read_disk(id)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        // Fixed date: the spike must be reproducible.
        Datetime::from_ymd(2026, 12, 13)
    }
}
