//! Notebooks on disk, one folder each, so the files are easy to find and to back up:
//!
//! ```text
//! ~/Paigares/<slug>/notebook.json           title, settings, nextId, the page order and rev; written last
//!                                         on every save, it is the point where a save counts
//! ~/Paigares/<slug>/pages/<pageId>.json     one page each, exactly as the client sent it
//! ~/Paigares/<slug>/pages/.deleted/         pages taken out of the notebook, kept for recovery
//! ~/Paigares/<slug>/files/<sha256:20>.pdf   imported PDFs, named by their content
//! ~/Paigares/<slug>/<slug>.tex, <slug>.pdf  the LaTeX export and its PDF
//! ~/Paigares/<slug>/<slug>-handwriting.pdf  the pages as written, rendered by the client
//! ~/Paigares/<slug>/notebook.json.bak       a notebook from before one file per page, as it was
//! ```
//!
//! A save rewrites only the pages that changed, so a thick notebook saves as fast as a thin one.
//!
//! Paigares started out in German. Folders and files from then get their English names when the store
//! opens: pages/.geloescht becomes pages/.deleted (also on every save), the trash ~/Paigares/.papierkorb
//! becomes ~/Paigares/.trash, and <slug>-handschrift.pdf becomes <slug>-handwriting.pdf when it is next
//! asked for.
//!
//! Same files, same rules as the Python server (server/store.py) this replaces, so a data folder can
//! move between the two.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::search;

pub type Object = Map<String, Value>;

const DELETED: &str = ".deleted"; // in pages/: removed pages, <id>.json, then <id>.2.json, <id>.3.json, ...
const OLD_DELETED: &str = ".geloescht"; // its name in the German version
pub const TRASH: &str = ".trash"; // in the data folder: deleted notebooks
const OLD_TRASH: &str = ".papierkorb";
const EXPORT: &str = "-handwriting.pdf"; // <slug> + this: the handwriting PDF
const OLD_EXPORT: &str = "-handschrift.pdf";
/// The client cannot set these in meta.
const SERVER_KEYS: [&str; 6] = ["pages", "order", "rev", "created", "modified", "slug"];

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// No such notebook or file (HTTP 404).
    #[error("not found")]
    NotFound,
    /// The client saved on top of a revision it did not load; carries the current one (HTTP 409).
    #[error("This notebook was changed in another window.")]
    Conflict(Value),
    /// Something wrong with what was sent or what is on disk (HTTP 400).
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        StoreError::Invalid(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(StoreError::Invalid(msg.into()))
}

// ------------------------------------------------------------------ names

/// `^[a-z0-9][a-z0-9-]{0,63}$`
pub fn is_slug(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// `[A-Za-z0-9_-]{1,64}`, the whole string.
pub fn is_page_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// `[0-9a-f]{20}\.pdf`
fn is_file_name(s: &str) -> bool {
    s.len() == 24 && s.ends_with(".pdf") && s[..20].bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// `<id>.json` in pages/ -> the id.
fn page_file_id(name: &str) -> Option<&str> {
    name.strip_suffix(".json").filter(|id| is_page_id(id))
}

/// `<id>.json` or `<id>.<n>.json` in pages/.deleted -> (id, n), n = 1 for the first.
fn deleted_file_id(name: &str) -> Option<(&str, u64)> {
    let stem = name.strip_suffix(".json")?;
    if is_page_id(stem) {
        return Some((stem, 1));
    }
    let (id, n) = stem.rsplit_once('.')?;
    if is_page_id(id) && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) {
        return Some((id, n.parse().unwrap_or(u64::MAX)));
    }
    None
}

/// A folder name from a title: umlauts spelled out, accents dropped, everything else a hyphen.
pub fn slugify(title: &str) -> String {
    let mut spelled = String::with_capacity(title.len());
    for c in title.chars() {
        match c {
            'ä' | 'Ä' => spelled.push_str("ae"),
            'ö' | 'Ö' => spelled.push_str("oe"),
            'ü' | 'Ü' => spelled.push_str("ue"),
            'ß' => spelled.push_str("ss"),
            c => spelled.push(c),
        }
    }
    let ascii: String = spelled.nfkd().filter(char::is_ascii).collect::<String>().to_ascii_lowercase();
    let mut s = String::new();
    let mut gap = false;
    for c in ascii.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !s.is_empty() {
                s.push('-');
            }
            gap = false;
            s.push(c);
        } else {
            gap = true;
        }
    }
    s.truncate(48);
    if s.is_empty() { "notes".into() } else { s }
}

// ------------------------------------------------------------------ files

/// Written to a temporary file next to it, synced, then renamed over: never half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut tmp = tempfile::Builder::new().prefix(&format!(".{name}")).suffix(".tmp").tempfile_in(dir)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Compact JSON, keys in the order they came.
pub fn dumps(v: &impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec(v).expect("JSON values always serialize")
}

/// Local time with its offset, like 2026-12-12T19:15:38+0100.
pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%z").to_string()
}

/// What tells a file version apart: inode (files are replaced, never rewritten), mtime and size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FileKey(u64, i128, u64);

fn file_key(m: &fs::Metadata) -> FileKey {
    #[cfg(unix)]
    let ino = std::os::unix::fs::MetadataExt::ino(m);
    #[cfg(not(unix))]
    let ino = 0;
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as i128);
    FileKey(ino, mtime, m.len())
}

fn read_json_with_key(f: &Path) -> io::Result<(FileKey, Vec<u8>)> {
    let fh = fs::File::open(f)?;
    let key = file_key(&fh.metadata()?);
    let mut data = Vec::new();
    io::Read::read_to_end(&mut &fh, &mut data)?;
    Ok((key, data))
}

// ------------------------------------------------------------------ notebooks as JSON

/// A list of page objects (the old single-file form) as page order and pages by id. strict: refuse
/// pages without a usable id; otherwise (old files, imports) such pages get a new one.
pub fn split_pages(pages: &[Value], strict: bool) -> Result<(Vec<String>, Object)> {
    let mut taken: HashSet<String> =
        pages.iter().filter_map(|p| p.get("id").and_then(Value::as_str)).map(str::to_owned).collect();
    let mut order = Vec::new();
    let mut out = Object::new();
    for (i, p) in pages.iter().enumerate() {
        let Some(obj) = p.as_object() else {
            if strict {
                return invalid(format!("page {} is not an object", i + 1));
            }
            continue;
        };
        let given = obj.get("id");
        let pid = match given.and_then(Value::as_str) {
            Some(id) if is_page_id(id) && !out.contains_key(id) => id.to_owned(),
            _ => {
                if strict {
                    return invalid(format!("invalid or duplicate page id: {}", py_repr(given)));
                }
                let mut n = i + 1;
                while taken.contains(&format!("p{n}")) {
                    n += 1;
                }
                let id = format!("p{n}");
                taken.insert(id.clone());
                id
            }
        };
        let mut page = obj.clone();
        if page.get("id").and_then(Value::as_str) != Some(pid.as_str()) {
            page.insert("id".into(), Value::String(pid.clone()));
        }
        order.push(pid.clone());
        out.insert(pid, Value::Object(page));
    }
    Ok((order, out))
}

/// A value the way Python's repr shows it in error messages ('p1', None, ['x']).
fn py_repr(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(Value::String(s)) => format!("'{s}'"),
        Some(v) => v.to_string(),
    }
}

pub fn page_order(meta: &Object) -> Vec<String> {
    match meta.get("order") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).filter(|p| is_page_id(p)).map(str::to_owned).collect(),
        _ => vec![],
    }
}

fn without(meta: &Object, keys: &[&str]) -> Object {
    meta.iter().filter(|(k, _)| !keys.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn assemble(slug: &str, meta: &Object, pages: Vec<Value>) -> Value {
    let mut out = Object::new();
    out.insert("slug".into(), Value::String(slug.into()));
    for (k, v) in meta {
        if !matches!(k.as_str(), "order" | "pages" | "slug") {
            out.insert(k.clone(), v.clone());
        }
    }
    out.insert("pages".into(), Value::Array(pages));
    Value::Object(out)
}

/// Python's `==` between two JSON values as far as revisions go: 3 and 3.0 are the same.
fn same_rev(a: &Value, b: Option<&Value>) -> bool {
    match (a, b) {
        (Value::Number(x), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (a, Some(b)) => a == b,
        (Value::Null, None) => true,
        _ => false,
    }
}

// ------------------------------------------------------------------ the store

type MetaHit = (FileKey, String, String, Vec<String>, Arc<search::Indexed>);

#[derive(Default)]
struct SearchCache {
    meta: HashMap<String, MetaHit>, // slug -> (file key, title, modified, order, title index)
    pages: HashMap<(String, String), (FileKey, Arc<search::Indexed>)>, // (slug, page id) -> (file key, index)
    vocab: search::VocabCache,
}

pub struct Store {
    pub root: PathBuf,
    lock: Mutex<()>, // one writer at a time; readers of a whole notebook too
    search: Mutex<SearchCache>,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Store> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        let store = Store { root, lock: Mutex::new(()), search: Mutex::default() };
        for entry in fs::read_dir(&store.root)?.flatten() {
            let name = entry.file_name();
            if is_slug(&name.to_string_lossy()) && entry.path().join("pages").join(OLD_DELETED).is_dir() {
                move_old_deleted(&entry.path().join("pages"));
            }
        }
        store.move_old_trash();
        Ok(store)
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn dir(&self, slug: &str) -> Result<PathBuf> {
        if !is_slug(slug) {
            return Err(StoreError::NotFound);
        }
        Ok(self.root.join(slug))
    }

    /// The folder of a notebook that exists.
    pub fn folder(&self, slug: &str) -> Result<PathBuf> {
        let d = self.dir(slug)?;
        if !d.join("notebook.json").is_file() {
            return Err(StoreError::NotFound);
        }
        Ok(d)
    }

    /// The folder names of all notebooks.
    pub fn slugs(&self) -> io::Result<Vec<String>> {
        Ok(fs::read_dir(&self.root)?
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| is_slug(n) && self.root.join(n).join("notebook.json").is_file())
            .collect())
    }

    // -------------------------------------------------------------- notebooks

    /// Only notebook.json is read: the page count is the length of the page order.
    pub fn list(&self) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.root)?.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let d = entry.path();
            let f = d.join("notebook.json");
            if !(d.is_dir() && is_slug(&name) && f.is_file()) {
                continue;
            }
            let Ok(Value::Object(nb)) = fs::read(&f).map_err(|_| ()).and_then(|b| serde_json::from_slice(&b).map_err(|_| ()))
            else {
                continue;
            };
            let pages = match nb.get("order") {
                Some(Value::Array(a)) => Some(a.len()),
                _ => nb.get("pages").and_then(Value::as_array).map(Vec::len), // not converted yet
            };
            let color = nb.get("settings").and_then(Value::as_object).and_then(|s| s.get("color")).cloned();
            let title = match nb.get("title") {
                Some(t) if truthy(t) => t.clone(),
                _ => Value::String(name.clone()),
            };
            out.push(json!({
                "slug": name,
                "title": title,
                "modified": nb.get("modified").cloned().unwrap_or(Value::String(String::new())),
                "pages": pages.unwrap_or(0),
                "hasPdf": d.join(format!("{name}.pdf")).is_file(),
                "color": color.unwrap_or(Value::Null),
            }));
        }
        out.sort_by(|a, b| sort_key(&b["modified"]).cmp(&sort_key(&a["modified"])));
        Ok(out)
    }

    pub fn create(&self, title: &str, notebook: Option<&Value>) -> Result<Value> {
        let mut meta = Object::new();
        meta.insert("version".into(), json!(1));
        meta.insert("title".into(), json!(if title.trim().is_empty() { "Notes" } else { title.trim() }));
        meta.insert("created".into(), json!(now()));
        meta.insert("modified".into(), json!(now()));
        meta.insert("rev".into(), json!(1));
        // no lang: the client fills it in
        meta.insert("settings".into(), json!({"tableStyle": "booktabs", "pixel": false}));
        let mut pages: &[Value] = &[];
        if let Some(Value::Object(nb)) = notebook {
            for (k, v) in nb {
                if !SERVER_KEYS.contains(&k.as_str()) {
                    meta.insert(k.clone(), v.clone());
                }
            }
            let t = match (title.trim(), nb.get("title")) {
                ("", Some(t)) if truthy(t) => t.clone(),
                ("", _) => json!("Notes"),
                (t, _) => json!(t),
            };
            meta.insert("title".into(), t);
            if let Some(Value::Array(p)) = nb.get("pages") {
                pages = p;
            }
        }
        let (mut order, mut by_id) = split_pages(pages, false)?;
        if order.is_empty() {
            order = vec!["p1".into()];
            by_id.insert(
                "p1".into(),
                json!({"id": "p1", "title": "", "strokes": [], "results": {}, "overrides": {}, "unitTypes": []}),
            );
        }
        let _g = self.guard();
        let base = slugify(title);
        let (mut slug, mut i) = (base.clone(), 2);
        while self.root.join(&slug).exists() {
            slug = format!("{base}-{i}");
            i += 1;
        }
        let d = self.root.join(&slug);
        for pid in &order {
            write_atomic(&d.join("pages").join(format!("{pid}.json")), &dumps(&by_id[pid]))?;
        }
        meta.insert("order".into(), json!(order));
        write_atomic(&d.join("notebook.json"), &dumps(&meta))?;
        Ok(assemble(&slug, &meta, order.iter().map(|p| by_id[p].clone()).collect()))
    }

    /// The whole notebook in one piece, pages in order, as the client knows it.
    pub fn get(&self, slug: &str) -> Result<Value> {
        let _g = self.guard();
        let meta = self.read_meta(slug)?;
        let d = self.dir(slug)?;
        let pages = page_order(&meta).iter().filter_map(|pid| read_page(&d, pid)).collect();
        Ok(assemble(slug, &meta, pages))
    }

    /// notebook.json alone, without the pages.
    pub fn meta(&self, slug: &str) -> Result<Object> {
        let _g = self.guard();
        self.read_meta(slug)
    }

    /// Save the old way: the whole notebook with all its pages.
    pub fn put(&self, slug: &str, nb: &Object, rev: Option<&Value>) -> Result<i64> {
        let Some(Value::Array(list)) = nb.get("pages") else { return invalid("pages missing") };
        let (order, pages) = split_pages(list, true)?;
        let meta = Value::Object(without(nb, &["pages"]));
        let order = Value::Array(order.into_iter().map(Value::String).collect());
        self.save(slug, rev, Some(&meta), Some(&order), Some(&Value::Object(pages)))
    }

    /// Save title, settings and page order (meta, order; None keeps them as they are) and the pages
    /// that changed. rev must be the revision the client loaded, so two windows cannot overwrite each
    /// other. Pages written first, notebook.json last; pages no longer in the order go to
    /// pages/.deleted. Nothing is written if anything is wrong.
    pub fn save(
        &self,
        slug: &str,
        rev: Option<&Value>,
        meta: Option<&Value>,
        order: Option<&Value>,
        pages: Option<&Value>,
    ) -> Result<i64> {
        let empty = Object::new();
        let pages = match pages {
            None | Some(Value::Null) => &empty,
            Some(Value::Object(p)) => p,
            Some(_) => return invalid("pages must be an object {id: page}"),
        };
        let meta = match meta {
            None | Some(Value::Null) => None,
            Some(Value::Object(m)) => Some(m),
            Some(_) => return invalid("meta must be an object"),
        };
        let order: Option<Vec<String>> = match order {
            None | Some(Value::Null) => None,
            Some(Value::Array(a)) => {
                let ids: Vec<String> = a.iter().filter_map(Value::as_str).filter(|p| is_page_id(p)).map(str::to_owned).collect();
                if ids.len() != a.len() {
                    return invalid("order must be a list of valid page ids");
                }
                if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
                    return invalid("order lists a page twice");
                }
                Some(ids)
            }
            Some(_) => return invalid("order must be a list of valid page ids"),
        };
        for (pid, page) in pages {
            if !is_page_id(pid) {
                return invalid(format!("invalid page id: '{pid}'"));
            }
            let Some(p) = page.as_object() else { return invalid(format!("page {pid} is not an object")) };
            if let Some(id) = p.get("id")
                && id.as_str() != Some(pid.as_str())
            {
                return invalid(format!("page {pid} has the id {}", py_repr(Some(id))));
            }
        }
        let rev = rev.filter(|r| !r.is_null());
        let _g = self.guard();
        let cur = self.read_meta(slug)?;
        if let Some(r) = rev
            && !same_rev(r, cur.get("rev"))
        {
            return Err(StoreError::Conflict(cur.get("rev").cloned().unwrap_or(Value::Null)));
        }
        let d = self.dir(slug)?;
        let pdir = d.join("pages");
        let order = order.unwrap_or_else(|| page_order(&cur));
        let listed: HashSet<&str> = order.iter().map(String::as_str).collect();
        let stray: Vec<&str> = pages.keys().map(String::as_str).filter(|p| !listed.contains(p)).collect();
        if !stray.is_empty() {
            return invalid(format!("pages not in order: {}", stray.join(", ")));
        }
        let missing: Vec<&str> = order
            .iter()
            .map(String::as_str)
            .filter(|p| !pages.contains_key(*p) && !pdir.join(format!("{p}.json")).is_file())
            .collect();
        if !missing.is_empty() {
            return invalid(format!("pages missing: {}", missing.join(", ")));
        }
        for (pid, page) in pages {
            write_page(&pdir.join(format!("{pid}.json")), &dumps(page))?;
        }
        let mut new = without(meta.unwrap_or(&cur), &SERVER_KEYS);
        let rev = cur.get("rev").and_then(Value::as_i64).filter(|_| cur["rev"].is_i64() || cur["rev"].is_u64()).unwrap_or(0) + 1;
        new.insert("order".into(), json!(order));
        new.insert(
            "created".into(),
            match cur.get("created") {
                Some(c) if truthy(c) => c.clone(),
                _ => json!(now()),
            },
        );
        new.insert("modified".into(), json!(now()));
        new.insert("rev".into(), json!(rev));
        write_atomic(&d.join("notebook.json"), &dumps(&new))?;
        retire(&pdir, &listed)?;
        Ok(rev)
    }

    /// The exported .tex; extra_files (MinecrafTeX's package and fonts) go next to it once, so the
    /// folder compiles on its own.
    pub fn put_tex(&self, slug: &str, tex: &str, extra_files: &[PathBuf]) -> Result<PathBuf> {
        let d = self.dir(slug)?;
        let p = d.join(format!("{slug}.tex"));
        write_atomic(&p, tex.as_bytes())?;
        for f in extra_files {
            if let Some(name) = f.file_name()
                && !d.join(name).is_file()
            {
                fs::copy(f, d.join(name))?;
            }
        }
        Ok(p)
    }

    /// Deleting moves the folder to ~/Paigares/.trash, so nothing is lost by a wrong click.
    /// -> the name it has in the trash, for [`Store::restore`].
    pub fn trash(&self, slug: &str) -> Result<String> {
        let d = self.dir(slug)?;
        if !d.is_dir() {
            return Err(StoreError::NotFound);
        }
        let bin = self.root.join(TRASH);
        fs::create_dir_all(&bin)?;
        let _g = self.guard();
        let name = format!("{slug}-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        fs::rename(&d, bin.join(&name))?;
        Ok(name)
    }

    /// The notebooks in the trash, newest first: {name, title, pages, deleted}.
    pub fn trashed(&self) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(self.root.join(TRASH)) else { return Ok(out) };
        for entry in rd.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let Ok(meta) = fs::read(entry.path().join("notebook.json")) else { continue };
            let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(&meta) else { continue };
            let deleted = entry.metadata().and_then(|m| m.modified()).ok().map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%dT%H:%M:%S%z").to_string());
            let pages = m.get("order").and_then(Value::as_array).map_or(0, Vec::len);
            out.push(json!({"name": name, "title": m.get("title").cloned().unwrap_or(json!("Notes")), "pages": pages, "deleted": deleted}));
        }
        out.sort_by(|a, b| b["deleted"].as_str().cmp(&a["deleted"].as_str()));
        Ok(out)
    }

    /// Delete a notebook in the trash for good.
    pub fn forget(&self, name: &str) -> Result<()> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Err(StoreError::NotFound);
        }
        let d = self.root.join(TRASH).join(name);
        if !d.join("notebook.json").is_file() {
            return Err(StoreError::NotFound);
        }
        let _g = self.guard();
        fs::remove_dir_all(d)?;
        Ok(())
    }

    /// Bring a notebook back from the trash under its old name (or the next free one) -> its slug.
    pub fn restore(&self, name: &str) -> Result<String> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            return Err(StoreError::NotFound);
        }
        let from = self.root.join(TRASH).join(name);
        if !from.join("notebook.json").is_file() {
            return Err(StoreError::NotFound);
        }
        // "lecture-20261212-153000" was "lecture"
        let base = match name.rsplit_once('-').and_then(|(a, t)| a.rsplit_once('-').map(|(s, d)| (s, d, t))) {
            Some((s, d, t)) if d.len() == 8 && t.len() == 6 && d.bytes().chain(t.bytes()).all(|b| b.is_ascii_digit()) && is_slug(s) => s.to_owned(),
            _ if is_slug(name) => name.to_owned(),
            _ => "notes".to_owned(),
        };
        let _g = self.guard();
        let (mut slug, mut i) = (base.clone(), 2);
        while self.root.join(&slug).exists() {
            slug = format!("{base}-{i}");
            i += 1;
        }
        fs::rename(&from, self.root.join(&slug))?;
        Ok(slug)
    }

    // -------------------------------------------------------------- PDFs

    /// An imported PDF, already received into tmp (in the notebook's files/ folder): kept under the
    /// start of its SHA-256, so the same file twice is stored once. -> (name, size, new)
    pub fn add_file(&self, slug: &str, tmp: &Path, digest: &str) -> Result<(String, u64, bool)> {
        let name = format!("{}.pdf", &digest[..20.min(digest.len())]);
        let target = self.folder(slug)?.join("files").join(&name);
        if target.is_file() {
            let _ = fs::remove_file(tmp);
            return Ok((name, target.metadata()?.len(), false));
        }
        fs::rename(tmp, &target)?;
        Ok((name, target.metadata()?.len(), true))
    }

    pub fn file(&self, slug: &str, name: &str) -> Result<PathBuf> {
        if !is_file_name(name) {
            return Err(StoreError::NotFound);
        }
        let f = self.dir(slug)?.join("files").join(name);
        if !f.is_file() {
            return Err(StoreError::NotFound);
        }
        Ok(f)
    }

    /// <slug>-handwriting.pdf; one exported by the German version (-handschrift.pdf) is renamed first.
    pub fn export_path(&self, slug: &str) -> Result<PathBuf> {
        let d = self.dir(slug)?;
        let (new, old) = (d.join(format!("{slug}{EXPORT}")), d.join(format!("{slug}{OLD_EXPORT}")));
        let old_is_file = fs::symlink_metadata(&old).map(|m| m.is_file()).unwrap_or(false);
        if !new.exists() && old_is_file && fs::rename(&old, &new).is_err() {
            return Ok(old);
        }
        Ok(new)
    }

    /// The handwriting PDF the client rendered, received into tmp next to it; replaces the last one.
    pub fn put_export(&self, slug: &str, tmp: &Path) -> Result<PathBuf> {
        let d = self.dir(slug)?;
        let p = d.join(format!("{slug}{EXPORT}"));
        fs::rename(tmp, &p)?;
        let _ = fs::remove_file(d.join(format!("{slug}{OLD_EXPORT}")));
        Ok(p)
    }

    // -------------------------------------------------------------- search

    /// Hits in titles, handwriting and PDF text; see search.rs. Page files are parsed again only when
    /// they changed (same inode, mtime and size: the cached index entries are used).
    pub fn search(&self, q: &str, slug: Option<&str>, limit: usize) -> Result<Vec<Value>> {
        let slugs = match slug {
            Some(s) => {
                self.folder(s)?;
                vec![s.to_owned()]
            }
            None => self.slugs()?,
        };
        let mut cache = self.search.lock().unwrap_or_else(|e| e.into_inner());
        let mut books = Vec::new();
        let mut seen = HashSet::new();
        for s in &slugs {
            if let Ok(b) = self.search_book(&mut cache, s, &mut seen) {
                books.push(b);
            }
        }
        cache.pages.retain(|k, _| (slug.is_some() && Some(k.0.as_str()) != slug) || seen.contains(k));
        if slug.is_none() {
            let keep: HashSet<&String> = slugs.iter().collect();
            cache.meta.retain(|s, _| keep.contains(s));
        }
        Ok(search::run(q, &books, limit, &mut cache.vocab))
    }

    fn search_book(&self, cache: &mut SearchCache, slug: &str, seen: &mut HashSet<(String, String)>) -> Result<search::Book> {
        let d = self.root.join(slug);
        let f = d.join("notebook.json");
        let (mut key, data) = read_json_with_key(&f)?;
        let hit = cache.meta.get(slug).filter(|h| h.0 == key).cloned();
        let hit = match hit {
            Some(h) => h,
            None => {
                let mut meta: Object = match serde_json::from_slice(&data)? {
                    Value::Object(m) => m,
                    _ => return invalid(slug.to_owned()),
                };
                if meta.get("pages").is_some_and(Value::is_array) {
                    // still one file: convert it first
                    let _g = self.guard();
                    meta = self.read_meta(slug)?;
                    key = file_key(&fs::metadata(&f)?);
                }
                let title = match meta.get("title") {
                    Some(t) if truthy(t) => py_str(t),
                    _ => slug.to_owned(),
                };
                // the same title keeps the same index object, so the merged vocabulary stays cached
                let title_index = match cache.meta.get(slug) {
                    Some(old) if old.1 == title => old.4.clone(),
                    _ => Arc::new(search::index_title(meta.get("title").and_then(Value::as_str))),
                };
                let modified = meta.get("modified").filter(|m| truthy(m)).map(py_str).unwrap_or_default();
                let h = (key, title, modified, page_order(&meta), title_index);
                cache.meta.insert(slug.to_owned(), h.clone());
                h
            }
        };
        let (_, title, modified, order, title_index) = hit;
        let mut pages = Vec::new();
        for (i, pid) in order.iter().enumerate() {
            let k = (slug.to_owned(), pid.clone());
            let got = match read_json_with_key(&d.join("pages").join(format!("{pid}.json"))) {
                Ok((key, data)) => match cache.pages.get(&k) {
                    Some(g) if g.0 == key => g.1.clone(),
                    _ => match serde_json::from_slice::<Value>(&data) {
                        Ok(page) => {
                            let idx = Arc::new(search::index_page(&page));
                            cache.pages.insert(k.clone(), (key, idx.clone()));
                            idx
                        }
                        Err(_) => continue,
                    },
                },
                Err(_) => continue,
            };
            seen.insert(k);
            pages.push((i, pid.clone(), got));
        }
        Ok(search::Book { slug: slug.to_owned(), title, modified, title_index, pages })
    }

    // -------------------------------------------------------------- inside

    /// notebook.json; one still in the old single-file form (all pages inside) is converted first:
    /// pages into pages/, the old file kept as notebook.json.bak. Call with the lock held.
    fn read_meta(&self, slug: &str) -> Result<Object> {
        let d = self.dir(slug)?;
        let f = d.join("notebook.json");
        if !f.is_file() {
            return Err(StoreError::NotFound);
        }
        let Value::Object(nb) = serde_json::from_slice(&fs::read(&f)?)? else {
            return invalid(format!("{} is not a notebook", f.display()));
        };
        if let Some(Value::Array(list)) = nb.get("pages") {
            let (order, pages) = split_pages(list, false)?;
            for pid in &order {
                write_atomic(&d.join("pages").join(format!("{pid}.json")), &dumps(&pages[pid]))?;
            }
            fs::copy(&f, d.join("notebook.json.bak"))?;
            let mut nb = without(&nb, &["pages", "order"]);
            nb.insert("order".into(), json!(order));
            write_atomic(&f, &dumps(&nb))?;
            return Ok(nb);
        }
        Ok(nb)
    }

    /// ~/Paigares/.papierkorb (the German version's trash) becomes ~/Paigares/.trash: renamed if there is no
    /// .trash yet, else its notebooks are moved over; a name taken in .trash stays where it was.
    fn move_old_trash(&self) {
        let (old, new) = (self.root.join(OLD_TRASH), self.root.join(TRASH));
        if !fs::symlink_metadata(&old).map(|m| m.is_dir()).unwrap_or(false) {
            return;
        }
        let r = (|| -> io::Result<()> {
            if !new.exists() {
                return fs::rename(&old, &new);
            }
            for entry in fs::read_dir(&old)?.flatten() {
                if !new.join(entry.file_name()).exists() {
                    fs::rename(entry.path(), new.join(entry.file_name()))?;
                }
            }
            fs::remove_dir(&old)
        })();
        if let Err(e) = r {
            eprintln!("Paigares: could not move {} to {}: {e}", old.display(), new.display());
        }
    }
}

/// Python truthiness for the few places the store relies on it ("title or slug").
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// str(value) as Python would print it, for titles that are not strings.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// The list is sorted by "modified", newest first; non-strings sort as their JSON text.
fn sort_key(v: &Value) -> String {
    py_str(v)
}

fn read_page(d: &Path, pid: &str) -> Option<Value> {
    let f = d.join("pages").join(format!("{pid}.json"));
    let page = fs::read(&f).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()));
    match page {
        Ok(Value::Object(mut p)) => {
            p.insert("id".into(), Value::String(pid.into()));
            Some(Value::Object(p))
        }
        Ok(_) => None,
        Err(e) => {
            eprintln!("Paigares: cannot read page {}, left out: {e}", f.display());
            None
        }
    }
}

/// Atomically, and not at all if the file already holds exactly this.
fn write_page(f: &Path, data: &[u8]) -> io::Result<()> {
    if let Ok(m) = fs::metadata(f)
        && m.len() == data.len() as u64
        && fs::read(f).is_ok_and(|old| old == data)
    {
        return Ok(());
    }
    write_atomic(f, data)
}

/// Page files not in the order go to pages/.deleted; an older copy there is never overwritten.
fn retire(pdir: &Path, keep: &HashSet<&str>) -> io::Result<()> {
    if !pdir.is_dir() {
        return Ok(());
    }
    move_old_deleted(pdir);
    let gone = pdir.join(DELETED);
    for entry in fs::read_dir(pdir)?.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(page_file_id) else { continue };
        if keep.contains(id) || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        fs::create_dir_all(&gone)?;
        fs::rename(entry.path(), free_name(&gone, id))?;
    }
    Ok(())
}

/// pages/.geloescht (the German version's name) becomes pages/.deleted: renamed if there is no
/// .deleted yet, else its pages are moved over one by one under the next free number, oldest first,
/// so nothing is overwritten. If that fails, what is left stays in the old folder.
fn move_old_deleted(pdir: &Path) {
    let (old, new) = (pdir.join(OLD_DELETED), pdir.join(DELETED));
    if !fs::symlink_metadata(&old).map(|m| m.is_dir()).unwrap_or(false) {
        return;
    }
    let r = (|| -> io::Result<()> {
        if !new.exists() {
            return fs::rename(&old, &new);
        }
        let mut found = Vec::new();
        for entry in fs::read_dir(&old)?.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            if let Some((id, n)) = deleted_file_id(&name)
                && entry.file_type().is_ok_and(|t| t.is_file())
            {
                found.push((id.to_owned(), n, entry.path()));
            }
        }
        found.sort();
        for (id, _, path) in found {
            fs::rename(path, free_name(&new, &id))?;
        }
        let _ = fs::remove_dir(&old); // something else is in it: leave it
        Ok(())
    })();
    if let Err(e) = r {
        eprintln!("Paigares: could not move {} to {}: {e}", old.display(), new.display());
    }
}

/// Where a removed page goes in pages/.deleted: <id>.json, or <id>.2.json, <id>.3.json, ... if taken.
fn free_name(folder: &Path, pid: &str) -> PathBuf {
    let mut target = folder.join(format!("{pid}.json"));
    let mut n = 2;
    while target.exists() {
        target = folder.join(format!("{pid}.{n}.json"));
        n += 1;
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::open(tmp.path().join("Paigares")).unwrap();
        (tmp, s)
    }

    fn read(p: &Path) -> Value {
        serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Theoretische Informatik: Übung 3"), "theoretische-informatik-uebung-3");
        assert_eq!(slugify("数学"), "notes", "a title with nothing to make a folder name of");
        assert_eq!(slugify("Algorithms & Data Structures"), "algorithms-data-structures");
        assert_eq!(slugify("  --Café crème--  "), "cafe-creme");
        assert!(is_slug("a-1") && !is_slug("-a") && !is_slug("A") && !is_slug("a\n") && !is_slug(""));
        assert!(is_page_id("p_1-x") && !is_page_id("p3\n") && !is_page_id("a b") && !is_page_id(&"x".repeat(65)));
        assert_eq!(deleted_file_id("a.2.json"), Some(("a", 2)));
        assert_eq!(deleted_file_id("a.json"), Some(("a", 1)));
        assert_eq!(deleted_file_id("notes.txt"), None);
    }

    #[test]
    fn create_save_get() {
        let (_t, s) = store();
        let nb = s.create("Fresh notebook", None).unwrap();
        assert_eq!(nb["settings"], json!({"tableStyle": "booktabs", "pixel": false}));
        assert_eq!(nb["rev"], 1);
        let slug = nb["slug"].as_str().unwrap().to_owned();
        let pages = json!({"a": {"id": "a", "strokes": [1]}, "b": {"strokes": []}});
        let rev = s.save(&slug, Some(&json!(1)), Some(&json!({"title": "T", "own": 1, "rev": 99})), Some(&json!(["a", "b"])), Some(&pages)).unwrap();
        assert_eq!(rev, 2);
        let d = s.root.join(&slug);
        assert!(d.join("pages/.deleted/p1.json").is_file(), "the first page, not in the order: put aside");
        let meta = read(&d.join("notebook.json"));
        assert_eq!((meta["title"].clone(), meta["own"].clone(), meta["order"].clone(), meta["rev"].clone()), (json!("T"), json!(1), json!(["a", "b"]), json!(2)));
        let got = s.get(&slug).unwrap();
        assert_eq!(got["pages"], json!([{"id": "a", "strokes": [1]}, {"strokes": [], "id": "b"}]));
        assert!(got.get("order").is_none());
        match s.save(&slug, Some(&json!(1)), None, None, None) {
            Err(StoreError::Conflict(r)) => assert_eq!(r, 2),
            other => panic!("{other:?}"),
        }
        assert!(matches!(s.save(&slug, Some(&json!(2.0)), None, None, None), Ok(3)), "3.0 is 3");
        for (order, pages) in [
            (json!(["a", "b", "../x"]), json!({"../x": {}})),
            (json!(["a", "new"]), json!({})),
            (json!(["a"]), json!({"b": {}})),
            (json!(["a", "a"]), json!({})),
            (json!(["a", "b"]), json!({"b": {"id": "a"}})),
            (json!(["a", "b"]), json!({"b": [1]})),
            (json!("a"), json!({})),
        ] {
            assert!(matches!(s.save(&slug, None, None, Some(&order), Some(&pages)), Err(StoreError::Invalid(_))), "{order} {pages}");
        }
        assert!(matches!(s.save("nope", None, None, None, None), Err(StoreError::NotFound)));
    }

    #[test]
    fn old_single_file_is_converted() {
        let (_t, s) = store();
        let d = s.root.join("old-notebook");
        fs::create_dir(&d).unwrap();
        let raw = br##"{"version":1,"title":"Old notebook","rev":7,"nextId":5,"settings":{"color":"#c33"},"pages":[{"id":"p1","title":"One"},{"title":"no id"},{"id":"p1","title":"twice"}]}"##;
        fs::write(d.join("notebook.json"), raw).unwrap();
        let l = s.list().unwrap();
        assert_eq!((l[0]["pages"].clone(), l[0]["color"].clone()), (json!(3), json!("#c33")), "listed before conversion");
        let nb = s.get("old-notebook").unwrap();
        let ids: Vec<&str> = nb["pages"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["p1", "p2", "p3"]);
        assert_eq!(fs::read(d.join("notebook.json.bak")).unwrap(), raw);
        assert_eq!(read(&d.join("notebook.json"))["order"], json!(ids));
        assert_eq!(s.get("old-notebook").unwrap(), nb, "converted once");
    }

    #[test]
    fn create_with_notebook() {
        let (_t, s) = store();
        let ex = json!({"title": "Import", "nextId": 3, "settings": {"lang": "en"}, "rev": 99, "order": ["zzz"],
            "pages": [{"id": "x1", "strokes": [{"id": 1}]}, {"strokes": [{"id": 2}]}, "broken", {"id": ["p9"]}]});
        let nb = s.create("Imported", Some(&ex)).unwrap();
        assert_eq!((nb["title"].clone(), nb["rev"].clone(), nb["nextId"].clone()), (json!("Imported"), json!(1), json!(3)));
        let ids: Vec<&str> = nb["pages"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(ids[0], "x1");
        assert_eq!(s.get(nb["slug"].as_str().unwrap()).unwrap(), nb);
        let nb = s.create("", None).unwrap();
        assert_eq!((nb["title"].clone(), nb["slug"].clone()), (json!("Notes"), json!("notes")));
    }

    #[test]
    fn removed_pages_never_overwrite() {
        let (_t, s) = store();
        let slug = s.create("Pages gone", None).unwrap()["slug"].as_str().unwrap().to_owned();
        s.save(&slug, None, None, Some(&json!(["a", "b"])), Some(&json!({"a": {}, "b": {"v": 1}}))).unwrap();
        s.save(&slug, None, None, Some(&json!(["a"])), None).unwrap();
        s.save(&slug, None, None, Some(&json!(["a", "b"])), Some(&json!({"b": {"v": 2}}))).unwrap();
        s.save(&slug, None, None, Some(&json!(["a"])), None).unwrap();
        let gone = s.root.join(&slug).join("pages/.deleted");
        assert_eq!(read(&gone.join("b.json"))["v"], 1);
        assert_eq!(read(&gone.join("b.2.json"))["v"], 2);
    }

    #[test]
    fn trash_and_files() {
        let (_t, s) = store();
        let slug = s.create("Bin", None).unwrap()["slug"].as_str().unwrap().to_owned();
        let tmp = s.root.join(&slug).join("files");
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join(".upload"), b"%PDF-1.4").unwrap();
        let (name, size, new) = s.add_file(&slug, &tmp.join(".upload"), &"ab".repeat(32)).unwrap();
        assert_eq!((name.as_str(), size, new), ("abababababababababab.pdf", 8, true));
        assert!(s.file(&slug, &name).is_ok());
        assert!(matches!(s.file(&slug, "../notebook.json"), Err(StoreError::NotFound)));
        let name = s.trash(&slug).unwrap();
        assert_eq!(s.trashed().unwrap()[0]["name"], json!(name));
        assert!(s.forget("../x").is_err() && s.forget("").is_err());
        assert!(!s.root.join(&slug).exists());
        assert_eq!(fs::read_dir(s.root.join(TRASH)).unwrap().count(), 1);
    }

    #[test]
    fn german_names() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Paigares");
        // pages/.geloescht renamed on start
        let slug = Store::open(&root).unwrap().create("Old pages", None).unwrap()["slug"].as_str().unwrap().to_owned();
        let (old, new) = (root.join(&slug).join("pages/.geloescht"), root.join(&slug).join("pages/.deleted"));
        fs::create_dir(&old).unwrap();
        fs::write(old.join("a.json"), "1").unwrap();
        fs::write(old.join("a.2.json"), "2").unwrap();
        Store::open(&root).unwrap();
        assert!(!old.exists());
        assert_eq!(fs::read_to_string(new.join("a.2.json")).unwrap(), "2");
        // both there: merged on save without overwriting, anything else stays
        fs::create_dir(&old).unwrap();
        for (n, t) in [("a.json", "old 1"), ("a.2.json", "old 2"), ("b.json", "old b"), ("notes.txt", "mine")] {
            fs::write(old.join(n), t).unwrap();
        }
        let s = Store::open(&root).unwrap();
        assert!(old.join("notes.txt").is_file());
        let got: HashMap<String, String> = fs::read_dir(&new)
            .unwrap()
            .flatten()
            .map(|e| (e.file_name().into_string().unwrap(), fs::read_to_string(e.path()).unwrap()))
            .collect();
        assert_eq!(got["a.3.json"], "old 1");
        assert_eq!(got["a.4.json"], "old 2");
        assert_eq!(got["b.json"], "old b");
        // .papierkorb
        fs::create_dir_all(root.join(".papierkorb/old-20260101-120000")).unwrap();
        Store::open(&root).unwrap();
        assert!(root.join(".trash/old-20260101-120000").is_dir() && !root.join(".papierkorb").exists());
        fs::create_dir_all(root.join(".papierkorb/second")).unwrap();
        fs::create_dir_all(root.join(".papierkorb/old-20260101-120000")).unwrap();
        Store::open(&root).unwrap();
        assert!(root.join(".trash/second").is_dir());
        assert!(root.join(".papierkorb/old-20260101-120000").is_dir(), "a name already in .trash stays put");
        // -handschrift.pdf
        let d = root.join(&slug);
        fs::write(d.join(format!("{slug}-handschrift.pdf")), "old").unwrap();
        let p = s.export_path(&slug).unwrap();
        assert_eq!(p.file_name().unwrap().to_str().unwrap(), format!("{slug}-handwriting.pdf"));
        assert_eq!(fs::read_to_string(&p).unwrap(), "old");
    }
}
