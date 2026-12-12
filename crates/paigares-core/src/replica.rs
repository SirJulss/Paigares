//! A device's notebooks together with what keeping them in sync needs.
//!
//! Next to the notebook folders, `.sync/` holds one `Doc` per notebook (`books/<id>.json` and a file
//! per page in `books/<id>/`), this device's identity and clock (`me.json`), and the log of ops
//! (`log.jsonl`). The home server logs every op it takes, its own and the devices', so devices can
//! fetch what they miss; a paired device logs only its own, until the server has them.
//!
//! Every write goes through here: the store first, then the doc. A notebook whose files changed
//! without the doc knowing (a crash in between, or a folder copied in) is compared again when the
//! replica opens, and the difference is recorded as a change of this device.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::store::{Object, Result, Store, StoreError, dumps, is_page_id, write_atomic};
use crate::sync::{Clock, Doc, Hlc, ID_STRIDE, Key, MAX_DEVICE, Op, PageDoc, next_stroke_id};

const SYNC: &str = ".sync";
const CACHED_BOOKS: usize = 4;

/// What a replica does with its changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// No sync: nothing is logged.
    #[default]
    Alone,
    /// The home server: logs every change, its own and the devices', for devices to fetch.
    Hub,
    /// A paired device: logs its own changes until the server has them.
    Device,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Me {
    /// This replica's id: a device that finds another id at its server starts over with it.
    id: String,
    #[serde(default)]
    role: Role,
    #[serde(default)]
    dev: u32,
    #[serde(default)]
    clock: Hlc,
    /// The number the next log entry gets.
    #[serde(default = "first_seq")]
    seq: u64,
    /// A device: the server's id and the last of its log entries taken.
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    pulled: u64,
}

fn first_seq() -> u64 {
    1
}

/// A book's id and ops.
pub type BookOps = (String, Vec<Op>);

/// One logged op, numbered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    pub book: String,
    pub op: Op,
}

/// A notebook's sync state: its folder (None while in the trash), the store revision the doc
/// matches, and the doc.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Head {
    slug: Option<String>,
    #[serde(default)]
    rev: Value,
    #[serde(default)]
    doc: Doc,
}

struct Inner {
    me: Me,
    clock: Clock,
    slugs: HashMap<String, String>, // slug -> book id
    cache: HashMap<String, Head>,
    log: Vec<Entry>,
}

type Listener = Box<dyn Fn() + Send + Sync>;

pub struct Replica {
    pub store: Store,
    dir: PathBuf,
    inner: Mutex<Inner>,
    listener: Mutex<Option<Listener>>,
}

/// Book ids are UUIDs, written the usual way.
pub fn is_book_id(s: &str) -> bool {
    s.len() == 36 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'-')
}

fn io_err(e: StoreError) -> io::Error {
    match e {
        StoreError::Io(e) => e,
        StoreError::NotFound => io::Error::new(io::ErrorKind::NotFound, "notebook not found"),
        other => io::Error::other(format!("{other:?}")),
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &std::path::Path) -> io::Result<T> {
    serde_json::from_slice(&fs::read(path)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {e}", path.display())))
}

impl Replica {
    /// Open the replica of the notebooks in `store`, taking in any change made while it was closed.
    pub fn open(store: Store) -> io::Result<Replica> {
        let dir = store.root.join(SYNC);
        fs::create_dir_all(dir.join("books"))?;
        let me = match read_json::<Me>(&dir.join("me.json")) {
            Ok(me) => me,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Me {
                id: uuid::Uuid::new_v4().to_string(),
                role: Role::Alone,
                dev: 0,
                clock: Hlc::ZERO,
                seq: 1,
                server: None,
                pulled: 0,
            },
            Err(e) => return Err(e),
        };
        let mut clock = Clock::new(me.dev);
        clock.observe(me.clock);
        let mut log = vec![];
        if let Ok(f) = fs::File::open(dir.join("log.jsonl")) {
            for line in BufReader::new(f).lines() {
                // a line cut off by a crash is the only one that can be broken: it was never sent
                if let Ok(e) = serde_json::from_str::<Entry>(&line?) {
                    log.push(e);
                }
            }
        }
        let mut me = me;
        if let Some(last) = log.last() {
            me.seq = me.seq.max(last.seq + 1);
        }
        let mut slugs = HashMap::new();
        let mut heads = vec![];
        for entry in fs::read_dir(dir.join("books"))?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".json").filter(|id| is_book_id(id)) else { continue };
            let head: Head = read_json(&entry.path())?;
            if let Some(s) = &head.slug {
                slugs.insert(s.clone(), id.to_owned());
            }
            heads.push((id.to_owned(), head.slug, head.rev));
        }
        let r = Replica { store, dir, inner: Mutex::new(Inner { me, clock, slugs, cache: HashMap::new(), log }), listener: Mutex::new(None) };
        {
            let mut g = r.lock();
            for (id, slug, rev) in heads {
                let Some(slug) = slug else { continue };
                match r.store.meta(&slug) {
                    Ok(m) if m.get("rev") == Some(&rev) => {}
                    Ok(_) => r.refresh(&mut g, &id, &slug)?,
                    Err(StoreError::NotFound) => r.gone(&mut g, &id)?,
                    Err(e) => return Err(io_err(e)),
                }
            }
            for slug in r.store.slugs()? {
                if !g.slugs.contains_key(&slug) {
                    r.adopt(&mut g, &slug)?;
                }
            }
            r.write_me(&g)?;
        }
        Ok(r)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn id(&self) -> String {
        self.lock().me.id.clone()
    }

    pub fn role(&self) -> Role {
        self.lock().me.role
    }

    /// This device's number: the last part of its stroke ids. 0 for the home server and for a
    /// device that was never paired.
    pub fn device(&self) -> u32 {
        self.lock().me.dev
    }

    /// The book id of the notebook in folder `slug`.
    pub fn book_of(&self, slug: &str) -> Option<String> {
        self.lock().slugs.get(slug).cloned()
    }

    /// The folder of book `id`, if it is not in the trash.
    pub fn slug_of(&self, id: &str) -> Option<String> {
        let g = self.lock();
        g.slugs.iter().find(|(_, b)| *b == id).map(|(s, _)| s.clone())
    }

    // -------------------------------------------------------------- local changes

    pub fn create(&self, title: &str, notebook: Option<&Value>) -> Result<Value> {
        let mut g = self.lock();
        let nb = self.store.create(title, notebook)?;
        if let Some(slug) = nb["slug"].as_str() {
            self.adopt(&mut g, slug)?;
        }
        Ok(nb)
    }

    /// The notebook, with the id this device's next stroke gets.
    pub fn get(&self, slug: &str) -> Result<Value> {
        let dev = i64::from(self.device());
        let mut nb = self.store.get(slug)?;
        let next = next_stroke_id(nb["pages"].as_array().into_iter().flatten(), dev as u32);
        let kept = nb.get("nextId").and_then(Value::as_i64).filter(|n| n.rem_euclid(ID_STRIDE) == dev && *n >= next);
        nb["nextId"] = json!(kept.unwrap_or(next));
        Ok(nb)
    }

    /// `Store::save`, recording what changed.
    pub fn save(&self, slug: &str, rev: Option<&Value>, meta: Option<&Value>, order: Option<&Value>, pages: Option<&Value>) -> Result<i64> {
        let mut g = self.lock();
        let new_rev = self.store.save(slug, rev, meta, order, pages)?;
        let Some(id) = g.slugs.get(slug).cloned() else {
            self.adopt(&mut g, slug)?;
            return Ok(new_rev);
        };
        let mut head = self.take(&mut g, &id)?;
        let mut changes = vec![];
        if let Some(Value::Object(m)) = meta {
            changes.extend(head.doc.diff_meta(m));
        }
        if let Some(Value::Array(o)) = order {
            let new: Vec<String> = o.iter().filter_map(Value::as_str).map(str::to_owned).collect();
            for p in head.doc.order_view() {
                if !new.contains(&p) {
                    changes.extend(head.doc.diff_page(&p, None));
                }
            }
            changes.extend(head.doc.diff_order(&new));
        }
        if let Some(Value::Object(ps)) = pages {
            for (p, v) in ps {
                changes.extend(head.doc.diff_page(p, Some(v)));
            }
        }
        self.commit(&mut g, &id, &mut head, changes, json!(new_rev))?;
        self.keep(&mut g, &id, head);
        Ok(new_rev)
    }

    /// `Store::put`, the whole notebook at once.
    pub fn put(&self, slug: &str, nb: &Object, rev: Option<&Value>) -> Result<i64> {
        let mut g = self.lock();
        let new_rev = self.store.put(slug, nb, rev)?;
        match g.slugs.get(slug).cloned() {
            Some(id) => self.refresh(&mut g, &id, slug)?,
            None => self.adopt(&mut g, slug)?,
        }
        Ok(new_rev)
    }

    /// -> the name it has in the trash.
    pub fn trash(&self, slug: &str) -> Result<String> {
        let mut g = self.lock();
        let name = self.store.trash(slug)?;
        if let Some(id) = g.slugs.get(slug).cloned() {
            self.gone(&mut g, &id)?;
        }
        Ok(name)
    }

    /// A notebook back from the trash: a new notebook for the other devices too. -> its slug
    pub fn restore(&self, name: &str) -> Result<String> {
        let mut g = self.lock();
        let slug = self.store.restore(name)?;
        self.adopt(&mut g, &slug)?;
        self.write_me(&g)?;
        Ok(slug)
    }

    // -------------------------------------------------------------- sync

    /// Become the home server (device 0) or a device paired under number `dev`. A device that was
    /// alone before queues all its notebooks for the server.
    pub fn set_role(&self, role: Role, dev: u32) -> io::Result<()> {
        let mut g = self.lock();
        let was = g.me.role;
        g.me.role = role;
        g.me.dev = if role == Role::Device { dev.clamp(1, MAX_DEVICE) } else { 0 };
        let last = g.clock.last();
        g.clock = Clock::new(g.me.dev);
        g.clock.observe(last);
        if role == Role::Device && was != Role::Device {
            g.me.server = None;
            g.me.pulled = 0;
            self.requeue(&mut g)?;
        }
        self.write_me(&g)
    }

    /// Call `f` after every local change that was logged (a device syncs soon after).
    pub fn on_change(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
    }

    /// Start over with the server: queue every notebook again and fetch everything.
    pub fn start_over(&self) -> io::Result<()> {
        let mut g = self.lock();
        g.me.server = None;
        g.me.pulled = 0;
        self.requeue(&mut g)?;
        self.write_me(&g)
    }

    /// The server's id and the last of its log entries this device has taken.
    pub fn pulled(&self) -> (Option<String>, u64) {
        let g = self.lock();
        (g.me.server.clone(), g.me.pulled)
    }

    pub fn set_pulled(&self, server: &str, seq: u64) -> io::Result<()> {
        let mut g = self.lock();
        if g.me.server.as_deref() != Some(server) {
            // a server we have not talked to (or one that lost its data) gets everything again
            if g.me.server.is_some() {
                self.requeue(&mut g)?;
            }
            g.me.server = Some(server.to_owned());
        }
        g.me.pulled = seq;
        self.write_me(&g)
    }

    /// Log entries after `since`, at most `limit`, without those device `skip` made; and the seq of
    /// the last entry looked at, which is where the next call starts.
    pub fn log_since(&self, since: u64, skip: Option<u32>, limit: usize) -> (Vec<Entry>, u64) {
        let g = self.lock();
        let start = g.log.partition_point(|e| e.seq <= since);
        let mut out = vec![];
        let mut upto = since;
        let mut looked = 0;
        for e in &g.log[start..] {
            if out.len() >= limit {
                break;
            }
            looked += 1;
            upto = e.seq;
            if Some(e.op.at.dev) != skip {
                out.push(e.clone());
            }
        }
        if start + looked == g.log.len() {
            upto = upto.max(g.me.seq - 1);
        }
        (out, upto)
    }

    /// The seq of the newest log entry.
    pub fn last_seq(&self) -> u64 {
        self.lock().me.seq - 1
    }

    /// The server has the log up to `seq`: a device drops it.
    pub fn ack(&self, seq: u64) -> io::Result<()> {
        let mut g = self.lock();
        g.log.retain(|e| e.seq > seq);
        let mut out = vec![];
        for e in &g.log {
            out.extend(dumps(e));
            out.push(b'\n');
        }
        write_atomic(&self.dir.join("log.jsonl"), &out)?;
        self.write_me(&g)
    }

    /// Every notebook as ops, for a device that starts from nothing, and the log position it covers.
    pub fn snapshot(&self) -> io::Result<(Vec<BookOps>, u64)> {
        let mut g = self.lock();
        let seq = g.me.seq - 1;
        let mut out = vec![];
        for id in self.book_ids()? {
            let head = self.take(&mut g, &id)?;
            out.push((id.clone(), head.doc.ops()));
            self.keep(&mut g, &id, head);
        }
        Ok((out, seq))
    }

    /// Take ops for book `book` from another device; the home server logs those that changed
    /// something. Returns how many did.
    pub fn apply(&self, book: &str, ops: &[Op]) -> Result<usize> {
        if !is_book_id(book) {
            return Err(StoreError::Invalid(format!("not a book id: {book:?}")));
        }
        if let Some(p) = ops.iter().filter_map(|op| op.key.page()).find(|p| !is_page_id(p)) {
            return Err(StoreError::Invalid(format!("invalid page id: {p:?}")));
        }
        let mut g = self.lock();
        for op in ops {
            g.clock.observe(op.at);
        }
        let mut head = match self.take(&mut g, book) {
            Ok(h) => h,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Head::default(),
            Err(e) => return Err(e.into()),
        };
        let mut changed = vec![];
        let mut touched = BTreeSet::new();
        for op in ops {
            if head.doc.apply(op) {
                if let Some(p) = op.key.page() {
                    touched.insert(p.to_owned());
                }
                changed.push(op.clone());
            }
        }
        if !changed.is_empty() {
            self.materialize(&mut g, book, &mut head, &touched)?;
            if g.me.role == Role::Hub {
                self.append(&mut g, book, &changed)?;
            }
            self.write_book(book, &head, touched.iter().map(String::as_str))?;
            self.write_me(&g)?;
        }
        self.keep(&mut g, book, head);
        Ok(changed.len())
    }

    // -------------------------------------------------------------- inside

    /// Write the doc's view of a book into the store: a new folder, changed pages, or the trash.
    fn materialize(&self, g: &mut Inner, id: &str, head: &mut Head, touched: &BTreeSet<String>) -> Result<()> {
        let live = head.doc.live();
        let folder = head.slug.clone().filter(|s| self.store.folder(s).is_ok());
        match (folder, live) {
            (Some(slug), false) => {
                self.store.trash(&slug)?;
                g.slugs.remove(&slug);
                head.slug = None;
            }
            (None, true) => {
                if let Some(old) = head.slug.take() {
                    g.slugs.remove(&old);
                }
                let mut nb = head.doc.meta_view();
                let order = head.doc.order_view();
                nb.insert("pages".into(), order.iter().filter_map(|p| head.doc.page_view(p)).collect());
                let title = nb.get("title").and_then(Value::as_str).unwrap_or("").to_owned();
                let made = self.store.create(&title, Some(&Value::Object(nb)))?;
                let slug = made["slug"].as_str().unwrap_or_default().to_owned();
                g.slugs.insert(slug.clone(), id.to_owned());
                head.slug = Some(slug.clone());
                // the store adds a page to an empty notebook: record it like any change here
                let nb = self.store.get(&slug)?;
                let changes = full_diff(&head.doc, &nb);
                self.commit(g, id, head, changes, nb["rev"].clone())?;
            }
            (Some(slug), true) => {
                let order = head.doc.order_view();
                let pdir = self.store.dir(&slug)?.join("pages");
                let mut pages = Object::new();
                for p in &order {
                    if touched.contains(p) || !pdir.join(format!("{p}.json")).is_file() {
                        pages.extend(head.doc.page_view(p).map(|v| (p.clone(), v)));
                    }
                }
                let mut meta = head.doc.meta_view();
                if let Some(n) = self.store.meta(&slug)?.get("nextId") {
                    meta.insert("nextId".into(), n.clone());
                }
                let rev = self.store.save(&slug, None, Some(&Value::Object(meta)), Some(&json!(order)), Some(&Value::Object(pages)))?;
                head.rev = json!(rev);
            }
            (None, false) => {}
        }
        Ok(())
    }

    /// A notebook folder the replica does not know yet: a new book, all of it a change of this device.
    fn adopt(&self, g: &mut Inner, slug: &str) -> io::Result<()> {
        let nb = self.store.get(slug).map_err(io_err)?;
        let id = uuid::Uuid::new_v4().to_string();
        let mut head = Head { slug: Some(slug.to_owned()), rev: Value::Null, doc: Doc::default() };
        let changes = full_diff(&head.doc, &nb);
        self.commit(g, &id, &mut head, changes, nb["rev"].clone())?;
        g.slugs.insert(slug.to_owned(), id.clone());
        self.keep(g, &id, head);
        Ok(())
    }

    /// Compare a notebook's files with its doc and record the difference.
    fn refresh(&self, g: &mut Inner, id: &str, slug: &str) -> io::Result<()> {
        let nb = match self.store.get(slug) {
            Ok(nb) => nb,
            Err(StoreError::NotFound) => return self.gone(g, id),
            Err(e) => return Err(io_err(e)),
        };
        let mut head = self.take(g, id)?;
        let changes = full_diff(&head.doc, &nb);
        self.commit(g, id, &mut head, changes, nb["rev"].clone())?;
        self.keep(g, id, head);
        Ok(())
    }

    /// A notebook went to the trash here, or its folder disappeared.
    fn gone(&self, g: &mut Inner, id: &str) -> io::Result<()> {
        let mut head = self.take(g, id)?;
        if let Some(slug) = head.slug.take() {
            g.slugs.remove(&slug);
        }
        let changes = if head.doc.live() { vec![(Key::Book, Value::Null)] } else { vec![] };
        self.commit(g, id, &mut head, changes, Value::Null)?;
        self.keep(g, id, head);
        Ok(())
    }

    /// Apply local changes to a book's doc at a new time, log them, and write the doc.
    fn commit(&self, g: &mut Inner, id: &str, head: &mut Head, changes: Vec<(Key, Value)>, rev: Value) -> io::Result<()> {
        let ops = head.doc.record(changes, &mut g.clock);
        if g.me.role != Role::Alone && !ops.is_empty() {
            self.append(g, id, &ops)?;
            if let Some(f) = &*self.listener.lock().unwrap_or_else(|e| e.into_inner()) {
                f();
            }
        }
        head.rev = rev;
        let pages: BTreeSet<&str> = ops.iter().filter_map(|op| op.key.page()).collect();
        self.write_book(id, head, pages.into_iter())?;
        if !ops.is_empty() {
            self.write_me(g)?;
        }
        Ok(())
    }

    fn append(&self, g: &mut Inner, book: &str, ops: &[Op]) -> io::Result<()> {
        let mut buf = vec![];
        let first = g.log.len();
        for op in ops {
            let e = Entry { seq: g.me.seq, book: book.to_owned(), op: op.clone() };
            g.me.seq += 1;
            buf.extend(dumps(&e));
            buf.push(b'\n');
            g.log.push(e);
        }
        let mut f = OpenOptions::new().create(true).append(true).open(self.dir.join("log.jsonl"))?;
        if let Err(e) = f.write_all(&buf).and_then(|()| f.sync_data()) {
            g.me.seq -= (g.log.len() - first) as u64;
            g.log.truncate(first);
            return Err(e);
        }
        Ok(())
    }

    /// Queue every book for the server, as a device's outbox.
    fn requeue(&self, g: &mut Inner) -> io::Result<()> {
        for id in self.book_ids()? {
            let head = self.take(g, &id)?;
            let ops = head.doc.ops();
            self.keep(g, &id, head);
            self.append(g, &id, &ops)?;
        }
        Ok(())
    }

    fn book_ids(&self) -> io::Result<Vec<String>> {
        let mut ids: Vec<String> = fs::read_dir(self.dir.join("books"))?
            .flatten()
            .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).filter(|id| is_book_id(id)).map(str::to_owned))
            .collect();
        ids.sort();
        Ok(ids)
    }

    /// A book's head and pages: from the cache, or read from disk. Put it back with `keep`; a book
    /// not put back (after an error) is read from disk again next time.
    fn take(&self, g: &mut Inner, id: &str) -> io::Result<Head> {
        if let Some(h) = g.cache.remove(id) {
            return Ok(h);
        }
        let mut head: Head = read_json(&self.dir.join("books").join(format!("{id}.json")))?;
        if let Ok(rd) = fs::read_dir(self.dir.join("books").join(id)) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(p) = name.strip_suffix(".json").filter(|p| is_page_id(p)) {
                    head.doc.pages.insert(p.to_owned(), read_json::<PageDoc>(&entry.path())?);
                }
            }
        }
        Ok(head)
    }

    fn keep(&self, g: &mut Inner, id: &str, head: Head) {
        if g.cache.len() >= CACHED_BOOKS && !g.cache.contains_key(id) {
            g.cache.clear();
        }
        g.cache.insert(id.to_owned(), head);
    }

    fn write_book<'a>(&self, id: &str, head: &Head, pages: impl Iterator<Item = &'a str>) -> io::Result<()> {
        let pdir = self.dir.join("books").join(id);
        for p in pages {
            if let Some(pg) = head.doc.pages.get(p) {
                write_atomic(&pdir.join(format!("{p}.json")), &dumps(pg))?;
            }
        }
        write_atomic(&self.dir.join("books").join(format!("{id}.json")), &dumps(head))
    }

    fn write_me(&self, g: &Inner) -> io::Result<()> {
        let mut me = g.me.clone();
        me.clock = g.clock.last();
        write_atomic(&self.dir.join("me.json"), &dumps(&me))
    }
}

/// What turns `doc` into the notebook `nb` as `Store::get` gives it.
fn full_diff(doc: &Doc, nb: &Value) -> Vec<(Key, Value)> {
    let empty = Object::new();
    let obj = nb.as_object().unwrap_or(&empty);
    let pages: &[Value] = nb["pages"].as_array().map_or(&[], Vec::as_slice);
    let order: Vec<String> = pages.iter().filter_map(|p| p["id"].as_str()).map(str::to_owned).collect();
    let mut changes = vec![];
    if !doc.live() {
        changes.push((Key::Book, Value::Bool(true)));
    }
    changes.extend(doc.diff_meta(obj));
    for p in doc.order_view() {
        if !order.contains(&p) {
            changes.extend(doc.diff_page(&p, None));
        }
    }
    changes.extend(doc.diff_order(&order));
    for (p, pg) in order.iter().zip(pages) {
        changes.extend(doc.diff_page(p, Some(pg)));
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::stroke_id;

    fn open(dir: &std::path::Path) -> Replica {
        Replica::open(Store::open(dir).unwrap()).unwrap()
    }

    fn stroke(id: i64) -> Value {
        json!({"id": id, "pts": [[1, 2, 0.5], [3, 4, 0.5]]})
    }

    /// Save page `p` of `slug` with `strokes` the way the client does.
    fn draw(r: &Replica, slug: &str, p: &str, strokes: &[i64]) {
        let nb = r.get(slug).unwrap();
        let mut page = nb["pages"].as_array().unwrap().iter().find(|pg| pg["id"] == p).cloned().unwrap_or(json!({"id": p, "results": {}, "overrides": {}}));
        page["strokes"] = strokes.iter().map(|i| stroke(*i)).collect();
        let mut order: Vec<Value> = nb["pages"].as_array().unwrap().iter().map(|pg| pg["id"].clone()).collect();
        if !order.contains(&json!(p)) {
            order.push(json!(p));
        }
        r.save(slug, Some(&nb["rev"]), None, Some(&json!(order)), Some(&json!({ p: page }))).unwrap();
    }

    fn ids(r: &Replica, slug: &str, p: &str) -> Vec<i64> {
        let nb = r.store.get(slug).unwrap();
        let page = nb["pages"].as_array().unwrap().iter().find(|pg| pg["id"] == p).cloned().unwrap();
        page["strokes"].as_array().unwrap().iter().map(stroke_id).collect()
    }

    /// Everything one side logged after `since` goes to the other side.
    fn pass(from: &Replica, to: &Replica, since: u64) -> u64 {
        let (entries, upto) = from.log_since(since, None, usize::MAX);
        let mut by_book: Vec<(String, Vec<Op>)> = vec![];
        for e in entries {
            match by_book.last_mut() {
                Some((b, ops)) if *b == e.book => ops.push(e.op),
                _ => by_book.push((e.book, vec![e.op])),
            }
        }
        for (b, ops) in by_book {
            to.apply(&b, &ops).unwrap();
        }
        upto
    }

    #[test]
    fn two_devices_and_a_hub() {
        let tmp = tempfile::tempdir().unwrap();
        let (hub, a, b) = (open(&tmp.path().join("hub")), open(&tmp.path().join("a")), open(&tmp.path().join("b")));
        hub.set_role(Role::Hub, 0).unwrap();
        // a had a notebook before it was paired: pairing queues it
        let nb = a.create("Theory", None).unwrap();
        let slug = nb["slug"].as_str().unwrap().to_owned();
        draw(&a, &slug, "p1", &[1, 2]);
        a.set_role(Role::Device, 1).unwrap();
        b.set_role(Role::Device, 2).unwrap();
        assert_eq!(a.get(&slug).unwrap()["nextId"], json!(ID_STRIDE + 1));
        let sent = pass(&a, &hub, 0);
        a.ack(sent).unwrap();
        let mut b_at = pass(&hub, &b, 0);
        assert_eq!(b.store.list().unwrap().len(), 1);
        let book = a.book_of(&slug).unwrap();
        let bslug = b.slug_of(&book).unwrap();
        assert_eq!(ids(&b, &bslug, "p1"), vec![1, 2]);

        // both draw offline on p1; b also adds a page
        let na = a.get(&slug).unwrap()["nextId"].as_i64().unwrap();
        let nb_ = b.get(&bslug).unwrap()["nextId"].as_i64().unwrap();
        assert_eq!((na % ID_STRIDE, nb_ % ID_STRIDE), (1, 2));
        draw(&a, &slug, "p1", &[1, na]);
        draw(&b, &bslug, "p1", &[1, 2, nb_]);
        draw(&b, &bslug, "p2", &[nb_ + ID_STRIDE]);

        let a_sent = pass(&a, &hub, 0);
        a.ack(a_sent).unwrap();
        let b_sent = pass(&b, &hub, 0);
        b.ack(b_sent).unwrap();
        pass(&hub, &a, 0);
        b_at = pass(&hub, &b, b_at);
        assert!(b_at > 0);

        for (r, s) in [(&a, &slug), (&b, &bslug), (&hub, &hub.slug_of(&book).unwrap())] {
            assert_eq!(ids(r, s, "p1"), vec![1, na, nb_], "stroke 2 erased on a, both new strokes kept");
            assert_eq!(ids(r, s, "p2"), vec![nb_ + ID_STRIDE]);
        }
        assert!(a.log_since(0, None, 10).0.is_empty(), "a's outbox is empty once acknowledged");

        // the replica survives a restart and takes in a change made while it was closed
        drop(a);
        let pfile = tmp.path().join("a").join(&slug).join("pages").join("p2.json");
        let mut p2: Value = serde_json::from_slice(&fs::read(&pfile).unwrap()).unwrap();
        p2["paper"] = json!("dots");
        fs::write(&pfile, dumps(&p2)).unwrap();
        let mut m: Value = serde_json::from_slice(&fs::read(tmp.path().join("a").join(&slug).join("notebook.json")).unwrap()).unwrap();
        m["rev"] = json!(m["rev"].as_i64().unwrap() + 1);
        fs::write(tmp.path().join("a").join(&slug).join("notebook.json"), dumps(&m)).unwrap();
        let a = open(&tmp.path().join("a"));
        assert_eq!(a.device(), 1);
        let (out, _) = a.log_since(0, None, 10);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].op.key, Key::Field { p: "p2".into(), f: "paper".into() });

        // trashing on the hub reaches the devices
        hub.trash(&hub.slug_of(&book).unwrap()).unwrap();
        pass(&hub, &b, b_at);
        assert!(b.store.list().unwrap().is_empty() && b.slug_of(&book).is_none());
    }

    #[test]
    fn hub_log_skips_the_asking_device() {
        let tmp = tempfile::tempdir().unwrap();
        let (hub, a) = (open(&tmp.path().join("hub")), open(&tmp.path().join("a")));
        hub.set_role(Role::Hub, 0).unwrap();
        a.set_role(Role::Device, 5).unwrap();
        let slug = a.create("Notes", None).unwrap()["slug"].as_str().unwrap().to_owned();
        draw(&a, &slug, "p1", &[ID_STRIDE + 5]);
        pass(&a, &hub, 0);
        let (all, upto) = hub.log_since(0, None, usize::MAX);
        let (mine, upto2) = hub.log_since(0, Some(5), usize::MAX);
        assert!(!all.is_empty() && mine.is_empty());
        assert_eq!(upto, upto2);
        assert_eq!(upto, hub.last_seq());
        let (some, at) = hub.log_since(0, None, 2);
        assert_eq!((some.len(), at), (2, all[1].seq));
        assert!(hub.apply("../etc", &[]).is_err());
        let bad = Op { at: Hlc { ms: 1, n: 0, dev: 5 }, key: Key::Page { p: "../x".into() }, v: json!(true) };
        assert!(hub.apply(&a.book_of(&slug).unwrap(), &[bad]).is_err());
    }
}
