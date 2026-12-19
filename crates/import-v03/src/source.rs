//! Reads a 0.3 folder (`~/Paigares`, or the data folder of a 0.3 hub, which has the same layout)
//! without changing anything in it (0.3 `crates/paigares-core/src/store.rs`):
//!
//! ```text
//! <root>/<slug>/notebook.json          title, created, modified, settings, order (page ids)
//! <root>/<slug>/pages/<id>.json        one page: {id, paper, format, bg?, strokes: [...]}
//! <root>/<slug>/pages/.deleted/        removed pages, <id>.json, <id>.2.json, ...
//! <root>/<slug>/pages/.geloescht/      the same under the German version's name
//! <root>/<slug>/files/<sha:20>.pdf     imported PDFs
//! <root>/.trash/<slug>-<date>-<time>/  deleted notebooks (German: .papierkorb)
//! ```
//!
//! A notebook from before one file per page keeps its pages inside `notebook.json` (`pages`);
//! those are read as 0.3 read them. Everything broken is kept as a problem with its position,
//! never with content, so the report can name it.
//!
//! The folder may hold anything, so the reader trusts nothing below it. The folder itself may
//! be a link (`~/Paigares` linked elsewhere); it is resolved once. Below it:
//! - no link is followed, and only regular files are read ([`open_regular`] opens without
//!   following a link or waiting on a pipe, then checks what it opened);
//! - a linked notebook folder, or a link at any folder level inside a notebook (`pages/`, the
//!   removed pages, `files/`), leaves the notebook out ([`DeviationKind::NotebookLinked`]); a
//!   linked trash folder is one such entry; a linked page or PDF counts as unreadable or
//!   missing;
//! - at most [`MAX_JSON_BYTES`] per JSON file, [`MAX_PDF_BYTES`] per PDF and a total
//!   ([`MAX_TOTAL_BYTES`]) are read. A notebook that reaches one of these limits is left out
//!   whole ([`DeviationKind::FileTooLarge`]), so it is neither written nor marked as imported
//!   and a later run can take it; what it had read is given back to the total.
//!
//! Notebooks an earlier run imported are skipped: only their `notebook.json` is read, for 0.3's
//! order, and it does not count towards the total. Each PDF is read once, to hash it; the core
//! reads it again only to store a blob it lacks.

use std::cell::Cell;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use paigares_model::Hash;
use paigares_model::import::DeviationKind;
use serde_json::{Map, Value};

/// Largest JSON file read (`notebook.json`, a page): 64 MiB, far above 0.3's largest pages.
pub const MAX_JSON_BYTES: u64 = 64 << 20;
/// Largest PDF read: 256 MiB.
pub const MAX_PDF_BYTES: u64 = 256 << 20;
/// Most bytes read from one folder, JSON and PDFs together: 4 GiB. What lies beyond is
/// reported as too large.
pub const MAX_TOTAL_BYTES: u64 = 4 << 30;

/// The trash folders of the data folder, English first.
pub const TRASH_DIRS: [&str; 2] = [".trash", ".papierkorb"];
/// The folders of removed pages in `pages/`, English first.
pub const DELETED_DIRS: [&str; 2] = [".deleted", ".geloescht"];

/// A 0.3 data folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Root {
    /// Live notebooks as 0.3 listed them (newest `modified` first, then by folder name), then
    /// the notebooks of the trash by folder name. The report's notebook index is the position
    /// here.
    pub notebooks: Vec<Notebook>,
}

/// One notebook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notebook {
    /// Unique among all notebooks of the folder: the slug, or `.trash/<name>` for one in the
    /// trash. The ids derive from it.
    pub key: String,
    /// The folder.
    pub dir: PathBuf,
    /// In the 0.3 trash.
    pub trashed: bool,
    /// `notebook.json` could not be read; nothing else is set.
    pub unreadable: bool,
    /// An earlier run imported it: only `notebook.json` was read, no pages.
    pub skipped: bool,
    /// Left out by the reader's own rules (a linked folder, a limit reached), with the page
    /// where it happened; no pages are kept.
    pub left_out: Option<(DeviationKind, Option<u32>)>,
    /// The title; the folder name when there is none.
    pub title: String,
    /// `created`, in ms since the Unix epoch, when it parses.
    pub created: Option<u64>,
    /// `modified`, in ms since the Unix epoch, when it parses.
    pub modified: Option<u64>,
    /// `modified` as text, for 0.3's sort order.
    pub modified_text: String,
    /// `settings.paper`, as 0.3 reads it (old German ids mapped).
    pub paper: String,
    /// `settings.format`: `a4` or `endless`.
    pub format: String,
    /// Live pages in order, then removed pages by file name. The report's page index is the
    /// position here.
    pub pages: Vec<Page>,
}

/// One page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// Unique in the notebook: the page id, or `.deleted/<file name>` for a removed page. The
    /// page id derives from it.
    pub key: String,
    /// A removed page (`pages/.deleted`).
    pub removed: bool,
    /// The problem that kept the page from being read (file missing or not an object).
    pub problem: Option<DeviationKind>,
    /// `paper`, as 0.3 reads it; the notebook's when absent.
    pub paper: String,
    /// `format`; the notebook's when absent.
    pub format: String,
    /// The PDF background.
    pub bg: Option<Background>,
    /// A background that is there but broken.
    pub bg_problem: Option<DeviationKind>,
    /// The text lines of the PDF page behind it (`bgIndex`: `{t, bb}`), as 0.3 searched them:
    /// the text and its rectangle in points of the page, rounded.
    pub bg_text: Vec<(String, [i32; 4])>,
    /// The strokes in 0.3's order.
    pub strokes: Vec<Stroke>,
}

/// A page's PDF background: `bg: {file, page, w, h}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    /// The PDF in `files/`.
    pub file: PathBuf,
    /// The PDF's BLAKE3 hash, from reading it.
    pub hash: Hash,
    /// The PDF page, from 1.
    pub page: u32,
    /// The PDF page's size in points; the page keeps its aspect ratio.
    pub w: f64,
    /// See `w`.
    pub h: f64,
}

impl Background {
    /// The height of the background on a page 1000 units wide.
    pub fn height(&self) -> f64 {
        1000.0 * self.h / self.w
    }
}

/// One stroke: `{id, pts: [[x, y, p], ...], t, tool?, color?, width?}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stroke {
    /// `id`; 0 when absent.
    pub id: i64,
    /// The points; a missing pressure is 0.5 (0.3's `widthAt`), anything that is not a number
    /// is NaN.
    pub pts: Vec<[f64; 3]>,
    /// `t`, ms since the Unix epoch; 0 when absent.
    pub t: u64,
    /// `tool`.
    pub tool: Option<String>,
    /// `color`.
    pub color: Option<String>,
    /// `width`; `Some(NaN)` when it is there but not a number.
    pub width: Option<f64>,
}

/// Why the folder could not be read at all.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The folder does not exist or is not readable.
    #[error("cannot read the 0.3 folder: {0}")]
    Io(#[from] std::io::Error),
}

/// `^[a-z0-9][a-z0-9-]{0,63}$`, as 0.3.
fn is_slug(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// `[A-Za-z0-9_-]{1,64}`, as 0.3.
fn is_page_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// The paper id as 0.3's `paperId` reads it.
fn paper_id(v: Option<&Value>, fallback: &str) -> String {
    match v.and_then(Value::as_str) {
        Some("kaestchen") => "grid".into(),
        Some("linien") => "lined".into(),
        Some("punkte") => "dotted".into(),
        Some("blanko") => "blank".into(),
        Some(p @ ("grid" | "lined" | "dotted" | "blank")) => p.into(),
        _ => fallback.into(),
    }
}

fn format_id(v: Option<&Value>, fallback: &str) -> String {
    match v.and_then(Value::as_str) {
        Some(f @ ("a4" | "endless")) => f.into(),
        _ => fallback.into(),
    }
}

/// A link, of any kind.
fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// A directory itself, not a link to one.
fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir())
}

/// Opens a regular file without following a link or waiting on a pipe: on Unix with
/// `O_NOFOLLOW | O_NONBLOCK`, then checks the open file itself, so nothing swapped in after a
/// look can be followed. `InvalidData` for anything that is not a regular file.
pub fn open_regular(path: &Path) -> io::Result<fs::File> {
    let not_regular = || io::Error::new(io::ErrorKind::InvalidData, "not a regular file");
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(not(unix))]
    {
        if !fs::symlink_metadata(path)?.file_type().is_file() {
            return Err(not_regular());
        }
    }
    let file = options.open(path).map_err(|e| {
        // O_NOFOLLOW on a link.
        #[cfg(unix)]
        if e.raw_os_error() == Some(libc::ELOOP) {
            return not_regular();
        }
        e
    })?;
    if !file.metadata()?.file_type().is_file() {
        return Err(not_regular());
    }
    Ok(file)
}

/// Reads a regular file of at most `cap` bytes ([`open_regular`]). `FileTooLarge` (as
/// [`io::ErrorKind::FileTooLarge`]) beyond the cap.
pub fn read_file(path: &Path, cap: u64) -> io::Result<Vec<u8>> {
    let file = open_regular(path)?;
    let len = file.metadata()?.len();
    if len > cap {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(cap + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok(bytes)
}

/// What one read of the folder may still read, and the PDFs it hashed.
struct Reader {
    left: Cell<u64>,
    pdfs: std::cell::RefCell<HashMap<PathBuf, Result<Hash, DeviationKind>>>,
}

impl Reader {
    fn new(total: u64) -> Reader {
        Reader {
            left: Cell::new(total),
            pdfs: Default::default(),
        }
    }

    /// Reads a file within its own cap and what is left of the total.
    fn read(&self, path: &Path, cap: u64) -> io::Result<Vec<u8>> {
        let bytes = read_file(path, cap.min(self.left.get()))?;
        self.left.set(self.left.get() - bytes.len() as u64);
        Ok(bytes)
    }

    /// A JSON object; a file that is missing, not a regular file, too large or not an object
    /// is a problem.
    fn object(&self, path: &Path) -> Result<Map<String, Value>, DeviationKind> {
        let bytes = self
            .read(path, MAX_JSON_BYTES)
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => DeviationKind::PageFileMissing,
                io::ErrorKind::FileTooLarge => DeviationKind::FileTooLarge,
                _ => DeviationKind::PageUnreadable,
            })?;
        match serde_json::from_slice(&bytes) {
            Ok(Value::Object(m)) => Ok(m),
            _ => Err(DeviationKind::PageUnreadable),
        }
    }

    /// The hash of a PDF, read once however many pages show it.
    fn pdf(&self, path: &Path) -> Result<Hash, DeviationKind> {
        if let Some(known) = self.pdfs.borrow().get(path) {
            return *known;
        }
        let hash = match self.read(path, MAX_PDF_BYTES) {
            Ok(bytes) => Ok(Hash::of(&bytes)),
            Err(e) if e.kind() == io::ErrorKind::FileTooLarge => Err(DeviationKind::FileTooLarge),
            Err(_) => Err(DeviationKind::BackgroundFileMissing),
        };
        self.pdfs.borrow_mut().insert(path.to_owned(), hash);
        hash
    }
}

fn sorted_names(dir: &Path) -> Vec<String> {
    if !is_real_dir(dir) {
        return Vec::new();
    }
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Reads the whole folder, within [`MAX_TOTAL_BYTES`].
pub fn read_root(root: &Path) -> Result<Root, ReadError> {
    read_root_with(root, MAX_TOTAL_BYTES, &|_| false)
}

/// Reads the folder within `total` bytes; a notebook whose key `skip` accepts is read only as
/// far as its `notebook.json` and marked skipped.
pub fn read_root_with(
    root: &Path,
    total: u64,
    skip: &dyn Fn(&str) -> bool,
) -> Result<Root, ReadError> {
    // The folder itself may be a link; the rules hold below it. Fails when it is not there.
    let root = fs::canonicalize(root)?;
    let root = root.as_path();
    fs::read_dir(root)?;
    let reader = Reader::new(total);
    let mut live = Vec::new();
    for name in sorted_names(root) {
        let dir = root.join(&name);
        // A linked folder is listed and left out: its notebook would come from elsewhere.
        let linked = fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink());
        if is_slug(&name) && (linked || fs::symlink_metadata(dir.join("notebook.json")).is_ok()) {
            let skipped = skip(&name);
            live.push(read_notebook(&reader, &dir, name, false, skipped));
        }
    }
    // 0.3's list: newest `modified` first (as text, the way 0.3 compares them).
    live.sort_by(|a, b| {
        b.modified_text
            .cmp(&a.modified_text)
            .then(a.key.cmp(&b.key))
    });
    let mut trashed = Vec::new();
    for trash in TRASH_DIRS {
        // A linked trash folder is one entry, left out: its notebooks would come from elsewhere.
        if is_link(&root.join(trash)) {
            trashed.push(Notebook {
                key: trash.to_owned(),
                dir: root.join(trash),
                trashed: true,
                left_out: Some((DeviationKind::NotebookLinked, None)),
                ..Notebook::default()
            });
            continue;
        }
        for name in sorted_names(&root.join(trash)) {
            let dir = root.join(trash).join(&name);
            let kind = fs::symlink_metadata(&dir).map(|m| m.file_type());
            if !name.starts_with('.') && kind.is_ok_and(|k| k.is_dir() || k.is_symlink()) {
                let key = format!("{trash}/{name}");
                let skipped = skip(&key);
                trashed.push(read_notebook(&reader, &dir, key, true, skipped));
            }
        }
    }
    live.extend(trashed);
    Ok(Root { notebooks: live })
}

fn read_notebook(
    reader: &Reader,
    dir: &Path,
    key: String,
    trashed: bool,
    skipped: bool,
) -> Notebook {
    let mut nb = Notebook {
        key: key.clone(),
        dir: dir.to_owned(),
        trashed,
        title: key.rsplit('/').next().unwrap_or(&key).to_owned(),
        paper: "grid".into(),
        format: "a4".into(),
        ..Notebook::default()
    };
    if !is_real_dir(dir) {
        if fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
            nb.left_out = Some((DeviationKind::NotebookLinked, None));
        } else {
            nb.unreadable = true;
        }
        return nb;
    }
    let before = reader.left.get();
    let path = dir.join("notebook.json");
    let meta = if skipped {
        // Only for 0.3's order; it costs nothing of the total.
        read_file(&path, MAX_JSON_BYTES)
            .ok()
            .and_then(|b| match serde_json::from_slice(&b) {
                Ok(Value::Object(m)) => Some(m),
                _ => None,
            })
    } else {
        match reader.object(&path) {
            Ok(m) => Some(m),
            Err(DeviationKind::FileTooLarge) => {
                nb.left_out = Some((DeviationKind::FileTooLarge, None));
                return nb;
            }
            Err(_) => None,
        }
    };
    let Some(meta) = meta else {
        nb.unreadable = !skipped;
        nb.skipped = skipped;
        return nb;
    };
    if let Some(t) = meta.get("title").and_then(Value::as_str)
        && !t.trim().is_empty()
    {
        nb.title = t.to_owned();
    }
    nb.created = meta
        .get("created")
        .and_then(Value::as_str)
        .and_then(parse_time);
    nb.modified_text = meta
        .get("modified")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    nb.modified = parse_time(&nb.modified_text);
    let settings = meta.get("settings").and_then(Value::as_object);
    nb.paper = paper_id(settings.and_then(|s| s.get("paper")), "grid");
    nb.format = format_id(settings.and_then(|s| s.get("format")), "a4");
    if skipped {
        nb.skipped = true;
        return nb;
    }
    // A link at any folder level inside the notebook leaves it out whole.
    let inner = ["pages", "files"]
        .into_iter()
        .map(|d| dir.join(d))
        .chain(DELETED_DIRS.iter().map(|d| dir.join("pages").join(d)));
    if inner.into_iter().any(|p| is_link(&p)) {
        nb.left_out = Some((DeviationKind::NotebookLinked, None));
        return nb;
    }
    read_pages(reader, dir, &meta, &mut nb);
    // A limit of the reader's own: the notebook is left out whole and gives back what it read.
    let limit = nb.pages.iter().position(|p| {
        p.problem == Some(DeviationKind::FileTooLarge)
            || p.bg_problem == Some(DeviationKind::FileTooLarge)
    });
    if let Some(at) = limit {
        nb.left_out = Some((DeviationKind::FileTooLarge, Some(at as u32)));
        nb.pages.clear();
        reader.left.set(before);
    }
    nb
}

fn read_pages(reader: &Reader, dir: &Path, meta: &Map<String, Value>, nb: &mut Notebook) {
    let files = dir.join("files");
    match meta.get("pages").and_then(Value::as_array) {
        // From before one file per page: the pages are inside, ids as 0.3's split_pages gives
        // them.
        Some(inline) if !meta.get("order").is_some_and(Value::is_array) => {
            let mut taken: Vec<String> = inline
                .iter()
                .filter_map(|p| p.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect();
            let mut used: Vec<String> = Vec::new();
            for (i, p) in inline.iter().enumerate() {
                let Some(obj) = p.as_object() else { continue };
                let id = match obj.get("id").and_then(Value::as_str) {
                    Some(id) if is_page_id(id) && !used.iter().any(|u| u == id) => id.to_owned(),
                    _ => {
                        let mut n = i + 1;
                        while taken.contains(&format!("p{n}")) {
                            n += 1;
                        }
                        taken.push(format!("p{n}"));
                        format!("p{n}")
                    }
                };
                used.push(id.clone());
                nb.pages.push(page_from(reader, obj, id, false, nb, &files));
            }
        }
        _ => {
            let order: Vec<String> = meta
                .get("order")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter(|p| is_page_id(p))
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let mut seen: Vec<&str> = Vec::new();
            for id in &order {
                if seen.contains(&id.as_str()) {
                    continue;
                }
                seen.push(id);
                let pages = dir.join("pages");
                let read = match is_real_dir(&pages) {
                    true => reader.object(&pages.join(format!("{id}.json"))),
                    false => Err(DeviationKind::PageFileMissing),
                };
                let page = match read {
                    Ok(obj) => page_from(reader, &obj, id.clone(), false, nb, &files),
                    Err(problem) => problem_page(id.clone(), false, problem, nb),
                };
                nb.pages.push(page);
            }
        }
    }
    for deleted in DELETED_DIRS {
        let folder = dir.join("pages").join(deleted);
        for name in sorted_names(&folder) {
            if !name.ends_with(".json") || name.starts_with('.') {
                continue;
            }
            let key = format!("{deleted}/{name}");
            let page = match reader.object(&folder.join(&name)) {
                Ok(obj) => page_from(reader, &obj, key, true, nb, &files),
                Err(problem) => problem_page(key, true, problem, nb),
            };
            nb.pages.push(page);
        }
    }
}

fn problem_page(key: String, removed: bool, problem: DeviationKind, nb: &Notebook) -> Page {
    Page {
        key,
        removed,
        problem: Some(problem),
        paper: nb.paper.clone(),
        format: nb.format.clone(),
        ..Page::default()
    }
}

fn page_from(
    reader: &Reader,
    obj: &Map<String, Value>,
    key: String,
    removed: bool,
    nb: &Notebook,
    files: &Path,
) -> Page {
    let mut page = Page {
        key,
        removed,
        paper: paper_id(obj.get("paper"), &nb.paper),
        format: format_id(obj.get("format"), &nb.format),
        ..Page::default()
    };
    if let Some(bg) = obj.get("bg").filter(|v| !v.is_null()) {
        match background(reader, bg, files) {
            Ok(b) => {
                page.bg = Some(b);
                page.bg_text = bg_text(obj.get("bgIndex"));
            }
            Err(kind) => page.bg_problem = Some(kind),
        }
    }
    page.strokes = obj
        .get("strokes")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(stroke_from).collect())
        .unwrap_or_default();
    page
}

/// Most text lines taken from one page's `bgIndex`.
pub const BG_LINES_MAX: usize = 2_000;

/// The lines of a `bgIndex`: entries without text are left out, a rectangle that is not four
/// finite numbers becomes empty (the line stays searchable).
fn bg_text(v: Option<&Value>) -> Vec<(String, [i32; 4])> {
    let Some(items) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_object)
        .filter_map(|it| {
            let t = it.get("t").and_then(Value::as_str)?.trim();
            if t.is_empty() {
                return None;
            }
            let bb: Vec<f64> = it
                .get("bb")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
                .unwrap_or_default();
            let rect = match bb[..] {
                [a, b, c, d] if bb.iter().all(|v| v.is_finite() && v.abs() < 1e6) => {
                    [a, b, c, d].map(|v| v.round() as i32)
                }
                _ => [0; 4],
            };
            Some((t.to_owned(), rect))
        })
        .take(BG_LINES_MAX)
        .collect()
}

fn background(reader: &Reader, v: &Value, files: &Path) -> Result<Background, DeviationKind> {
    let o = v.as_object().ok_or(DeviationKind::BackgroundInvalid)?;
    let file = o
        .get("file")
        .and_then(Value::as_str)
        .ok_or(DeviationKind::BackgroundInvalid)?;
    // 0.3 names its files `[0-9a-f]{20}.pdf`; anything else could leave `files/`.
    let valid_name = file.len() == 24
        && file.ends_with(".pdf")
        && file[..20]
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
    if !valid_name {
        return Err(DeviationKind::BackgroundInvalid);
    }
    let page = o
        .get("page")
        .and_then(Value::as_u64)
        .filter(|p| (1..=u64::from(u32::MAX)).contains(p))
        .ok_or(DeviationKind::BackgroundInvalid)? as u32;
    let size = |k: &str| {
        o.get(k)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0 && *v < 1e6)
    };
    // 0.3 falls back to A4 in points when the size is missing.
    let (w, h) = (size("w").unwrap_or(595.0), size("h").unwrap_or(842.0));
    if !is_real_dir(files) {
        return Err(DeviationKind::BackgroundFileMissing);
    }
    let path = files.join(file);
    let hash = reader.pdf(&path)?;
    Ok(Background {
        file: path,
        hash,
        page,
        w,
        h,
    })
}

fn number(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn stroke_from(v: &Value) -> Stroke {
    let Some(o) = v.as_object() else {
        return Stroke::default();
    };
    let pts = o
        .get("pts")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|p| {
                    let p = p.as_array();
                    let at = |i: usize| p.and_then(|p| p.get(i));
                    let pressure = at(2).and_then(Value::as_f64).unwrap_or(0.5);
                    [number(at(0)), number(at(1)), pressure]
                })
                .collect()
        })
        .unwrap_or_default();
    Stroke {
        id: o
            .get("id")
            .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
            .unwrap_or(0),
        pts,
        t: o.get("t")
            .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
            .unwrap_or(0),
        tool: o.get("tool").and_then(Value::as_str).map(str::to_owned),
        color: o.get("color").and_then(Value::as_str).map(str::to_owned),
        width: o
            .get("width")
            .filter(|v| !v.is_null())
            .map(|v| v.as_f64().unwrap_or(f64::NAN)),
    }
}

/// Parses 0.3's times, `2026-12-12T19:15:38+0100` (also `+01:00`, `Z`, fractions of a second
/// or no offset, read as UTC) into ms since the Unix epoch.
pub fn parse_time(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let s = text.get(r)?;
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())
            .flatten()
    };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, s) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let mut rest = &text[19..];
    let mut ms = 0i64;
    if let Some(frac) = rest.strip_prefix('.') {
        let digits: String = frac.chars().take_while(char::is_ascii_digit).collect();
        rest = &frac[digits.len()..];
        let three: String = digits.chars().chain("000".chars()).take(3).collect();
        ms = three.parse().ok()?;
    }
    let offset_min = match rest {
        "" | "Z" => 0,
        _ => {
            let sign = match rest.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let digits: String = rest[1..].chars().filter(|c| *c != ':').collect();
            if digits.len() != 4 || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            sign * (digits[..2].parse::<i64>().ok()? * 60 + digits[2..].parse::<i64>().ok()?)
        }
    };
    // Days from the civil date (Howard Hinnant's algorithm).
    let yy = if mo <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3600 + mi * 60 + s - offset_min * 60;
    u64::try_from(secs * 1000 + ms).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_parse() {
        assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_time("1970-01-01T01:00:00+0100"), Some(0));
        assert_eq!(parse_time("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(
            parse_time("2026-12-12T19:15:38+0100"),
            Some(1_797_099_338_000)
        );
        assert_eq!(
            parse_time("2026-12-12T18:15:38.250"),
            Some(1_797_099_338_250)
        );
        assert_eq!(parse_time("gestern"), None);
        assert_eq!(parse_time("2026-13-12T19:15:38"), None);
    }

    #[test]
    fn names() {
        assert!(is_slug("thi-2"));
        assert!(!is_slug(".trash"));
        assert!(is_page_id("p1_x-Y"));
        assert!(!is_page_id("p/1"));
        assert_eq!(paper_id(Some(&Value::from("linien")), "grid"), "lined");
        assert_eq!(paper_id(None, "dotted"), "dotted");
    }
}
