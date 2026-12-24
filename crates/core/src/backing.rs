//! Where the core keeps its documents: the seam between the engine and the storage.
//!
//! The engine talks to a [`Backing`]: SQLite on devices and the server (`native`), memory for
//! tests and, until OPFS storage exists, for the browser build. Everything one group of commands
//! changes arrives in one [`Backing::apply`] call, which must be atomic: after a crash either
//! all of it is there or none.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use paigares_doc::DocKind;
use paigares_model::{DocId, Hash};

/// A document in the catalogue: everything the lists need without loading the document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DocMeta {
    /// The document.
    pub id: DocId,
    /// Its kind.
    pub kind: DocKind,
    /// A page's course.
    pub parent: Option<DocId>,
    /// Updates stored after the last snapshot.
    pub tail_n: u32,
    /// Their size in bytes.
    pub tail_bytes: u64,
    /// A page's change counter.
    pub rev: u64,
    /// Strokes on a page.
    pub strokes: u32,
    /// The lowest ink point of a page, in page units.
    pub ink_bottom: f32,
    /// Last change, in ms since the Unix epoch.
    pub updated: u64,
    /// The hub's change counter after the document's last change (0 on devices).
    pub hub_seq: u64,
}

/// A stored document: the latest snapshot and the updates after it, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredDoc {
    /// The Loro snapshot, if one was taken.
    pub snapshot: Option<Vec<u8>>,
    /// The updates after it.
    pub updates: Vec<Vec<u8>>,
}

/// One write of a group.
#[derive(Clone, Debug, PartialEq)]
pub enum Write {
    /// Adds a document to the catalogue.
    Create {
        /// The document.
        doc: DocId,
        /// Its kind.
        kind: DocKind,
        /// A page's course.
        parent: Option<DocId>,
        /// Now, in ms since the Unix epoch.
        at: u64,
    },
    /// Appends an update.
    Append {
        /// The document.
        doc: DocId,
        /// The Loro update.
        data: Vec<u8>,
        /// The peer that produced it.
        peer: u64,
        /// Now, in ms since the Unix epoch.
        at: u64,
    },
    /// Sets the summary of a document.
    Summary {
        /// The document.
        doc: DocId,
        /// The change counter.
        rev: u64,
        /// Strokes on the page.
        strokes: u32,
        /// The lowest ink point.
        ink_bottom: f32,
        /// Last change, in ms since the Unix epoch.
        updated: u64,
    },
    /// Sets the hub's change counter of a document.
    HubSeq {
        /// The document.
        doc: DocId,
        /// The counter after its last change.
        seq: u64,
    },
    /// Notes the version vector of a document as it is after every update appended so far,
    /// this group's included: it comes after them. An update appended later without a new
    /// version makes the storage forget it ([`Backing::versions`]).
    Version {
        /// The document.
        doc: DocId,
        /// Its encoded version vector.
        vv: Vec<u8>,
    },
    /// Deletes a document for good.
    Delete {
        /// The document.
        doc: DocId,
    },
    /// Sets a device setting.
    KvPut {
        /// The key.
        key: String,
        /// The value.
        value: Vec<u8>,
    },
    /// Sets what a document contributes to the search index; it no longer waits.
    Index(IndexDoc),
    /// Writes part of a document's entries: its place and the old entries' removal when
    /// `from` is 0, then `count` lines of its PDF page from line `from` on. With `last` it no
    /// longer waits. A page with many lines is so indexed in several short transactions.
    IndexLines {
        /// The document's place and source.
        doc: IndexDoc,
        /// The first line (0 starts over).
        from: u32,
        /// How many lines.
        count: u32,
        /// The document is complete with this part.
        last: bool,
    },
    /// Removes a document from the search index; it no longer waits.
    Unindex {
        /// The document.
        doc: DocId,
    },
    /// Marks a document the search index has not caught up with.
    IndexDirty {
        /// The document.
        doc: DocId,
        /// The document changed, not only the PDF text it shows.
        reload: bool,
    },
    /// Stores the text of PDF pages line by line, in place of what those pages had.
    PdfText {
        /// The PDF's hash.
        pdf: Hash,
        /// Pages (from 1) and their lines.
        pages: Vec<(u32, Vec<PdfLine>)>,
        /// These are all pages of the PDF: the text of any other page goes.
        whole: bool,
    },
    /// Deletes the text of PDFs no indexed page shows (once nothing changed waits), except
    /// that of the PDFs in `keep` (stored blobs a page may show later) that no page showed
    /// before.
    PdfGc {
        /// PDFs whose blob is stored.
        keep: Vec<Hash>,
    },
}

/// A line of text on a PDF page, with its rectangle (x0, y0, x1, y1 in points of the page as
/// shown, from its top left).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfLine {
    /// The text.
    pub text: String,
    /// Where it is.
    pub rect: [i32; 4],
}

/// What the search index holds, and the documents it has not caught up with (`true`: the
/// document changed; `false`: only the text of the PDF it shows).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexState {
    /// Every indexed document.
    pub docs: Vec<IndexDoc>,
    /// The documents waiting.
    pub dirty: Vec<(DocId, bool)>,
}

/// What a document contributes to the search index: derived from the documents, written in the
/// same group as the change it follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexDoc {
    /// The document: a course, or a page.
    pub owner: DocId,
    /// The course.
    pub course: DocId,
    /// The page.
    pub page: Option<DocId>,
    /// What it contributes.
    pub source: IndexSource,
}

/// The searchable part of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexSource {
    /// A course's title.
    Title(String),
    /// Page `page` (from 1) of the PDF `blob`, shown behind a page; its text comes from
    /// [`Write::PdfText`].
    Pdf {
        /// The PDF's hash.
        blob: Hash,
        /// The PDF page, from 1.
        page: u32,
    },
}

/// A search for the storage.
#[derive(Clone, Copy, Debug)]
pub struct SearchArgs<'a> {
    /// What the person typed.
    pub text: &'a str,
    /// Only this course.
    pub course: Option<DocId>,
    /// Hits to skip.
    pub offset: usize,
    /// Most hits to answer.
    pub limit: usize,
    /// Names searched beside the index, as `(key, course, text)`; one hit per key.
    pub labels: &'a [(u32, DocId, String)],
}

/// What a hit matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitWhat {
    /// A course title.
    Title,
    /// A line of PDF text.
    Pdf,
    /// The label with this key.
    Label(u32),
}

/// Where a hit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitPlace {
    /// The course.
    pub course: DocId,
    /// The page.
    pub page: Option<DocId>,
    /// What matched.
    pub what: HitWhat,
}

/// A hit from the storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundHit {
    /// Where it is.
    pub place: HitPlace,
    /// Its score; higher is better.
    pub score: i64,
    /// The text around the first match.
    pub snippet: String,
    /// The matching words of the snippet, `[start, end)` in UTF-16 code units.
    pub marks: Vec<(u32, u32)>,
    /// The PDF line's rectangle.
    pub rect: Option<[i32; 4]>,
}

/// One page of hits from the storage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundPage {
    /// The hits.
    pub hits: Vec<FoundHit>,
    /// All hits.
    pub total: usize,
}

/// Orders hits of the same score (smaller first) and drops those it answers `None` for.
pub type Rank<'a> = dyn FnMut(&HitPlace) -> Option<[u32; 3]> + 'a;

/// Why the storage failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackingError {
    /// The disk is full.
    Full(String),
    /// This storage cannot do it (search in memory).
    Unsupported,
    /// Anything else.
    Other(String),
}

impl std::fmt::Display for BackingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackingError::Full(m) => write!(f, "storage full: {m}"),
            BackingError::Unsupported => write!(f, "not supported by this storage"),
            BackingError::Other(m) => write!(f, "storage: {m}"),
        }
    }
}

impl std::error::Error for BackingError {}

/// The storage of a core.
pub trait Backing: Send {
    /// Every document without its content.
    fn catalogue(&mut self) -> Result<Vec<DocMeta>, BackingError>;
    /// The encoded version vector of every document whose noted version ([`Write::Version`])
    /// still describes what is stored: no update was appended after it. For the others the
    /// caller loads the document. Storage that notes none answers an empty list.
    fn versions(&mut self) -> Result<Vec<(DocId, Vec<u8>)>, BackingError> {
        Ok(Vec::new())
    }
    /// A document's snapshot and updates; `None` when it is not in the catalogue.
    fn load(&mut self, doc: DocId) -> Result<Option<StoredDoc>, BackingError>;
    /// Runs a group of writes atomically and durably: when this returns `Ok` they survive a
    /// crash, on an error none of them happened.
    fn apply(&mut self, writes: Vec<Write>) -> Result<(), BackingError>;
    /// Replaces every stored update of `doc` by `snapshot`, which contains all of them.
    fn compact(&mut self, doc: DocId, snapshot: &[u8]) -> Result<(), BackingError>;
    /// Gives free space back to the file system, if there is enough of it to matter.
    fn tidy(&mut self) -> Result<(), BackingError> {
        Ok(())
    }
    /// A device setting.
    fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, BackingError>;
    /// Stores a blob (a PDF, later photos) under its BLAKE3 hash, durably; storing the same
    /// bytes again changes nothing. A blob is written before the document that names it, so a
    /// crash in between leaves at most an unused blob. Storage without blobs refuses.
    fn blob_put(&mut self, bytes: &[u8]) -> Result<Hash, BackingError> {
        let _ = bytes;
        Err(BackingError::Other("this storage keeps no blobs".into()))
    }
    /// Whether a blob is stored.
    fn blob_has(&mut self, hash: &Hash) -> Result<bool, BackingError> {
        let _ = hash;
        Ok(false)
    }
    /// Up to `len` bytes of a blob from `offset` (fewer at its end, none past it); `None` when
    /// the blob is not stored.
    fn blob_read(
        &mut self,
        hash: &Hash,
        offset: u64,
        len: usize,
    ) -> Result<Option<Vec<u8>>, BackingError> {
        let _ = (hash, offset, len);
        Ok(None)
    }
    /// The blob store as a handle that works without the engine, for storing a large file on
    /// a worker thread; `None` for storage without blobs.
    fn blob_sink(&mut self) -> Option<Arc<dyn BlobSink>> {
        None
    }
    /// What the search index holds and which documents wait for it.
    fn search_state(&mut self) -> Result<IndexState, BackingError> {
        Ok(IndexState::default())
    }
    /// How many lines of a PDF page's text are stored.
    fn pdf_line_count(&mut self, pdf: &Hash, page: u32) -> Result<u32, BackingError> {
        let _ = (pdf, page);
        Ok(0)
    }
    /// PDFs with stored text that no indexed document shows.
    fn pdf_orphans(&mut self) -> Result<Vec<Hash>, BackingError> {
        Ok(Vec::new())
    }
    /// Searches the index. Storage without full-text search refuses.
    fn search(
        &mut self,
        args: &SearchArgs<'_>,
        rank: &mut Rank<'_>,
    ) -> Result<FoundPage, BackingError> {
        let _ = (args, rank);
        Err(BackingError::Unsupported)
    }
}

/// What became of a piece of a blob in transfer ([`BlobSink::part_append`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartAppended {
    /// The transfer holds this many bytes now. When that is not the piece's end, nothing
    /// was written: the piece did not start where the transfer ends.
    Len(u64),
    /// The owner has too many unfinished transfers, or too many bytes in them.
    OverCaps,
}

/// Stores blobs from any thread. A read error stores nothing.
pub trait BlobSink: Send + Sync {
    /// Streams `src` into the store under its BLAKE3 hash and answers the hash; storing the
    /// same bytes again changes nothing.
    fn put(&self, src: &mut dyn std::io::Read) -> Result<Hash, BackingError>;
    /// The size of a stored blob; `None` when it is not stored.
    fn size(&self, hash: &Hash) -> Result<Option<u64>, BackingError> {
        let _ = hash;
        Ok(None)
    }
    /// Up to `len` bytes of a stored blob from `offset`; `None` when it is not stored.
    fn read_at(
        &self,
        hash: &Hash,
        offset: u64,
        len: usize,
    ) -> Result<Option<Vec<u8>>, BackingError> {
        let _ = (hash, offset, len);
        Ok(None)
    }
    /// How many bytes of `hash` the `owner` of a transfer has brought so far (a device on the
    /// server, `download` on a device). A file in transfer is no blob: nothing reads it.
    fn part_len(&self, owner: &str, hash: &Hash) -> Result<u64, BackingError> {
        let _ = (owner, hash);
        Ok(0)
    }
    /// Appends a piece at `offset`, which must be the end of what is there; with another
    /// offset nothing is written. `caps` bounds what the owner may leave unfinished: files,
    /// and their bytes together. One piece at a time is measured and written, so the same
    /// piece sent twice at once is appended once. A piece that would leave too little room
    /// on the disk for what is written next is refused with [`BackingError::Full`].
    fn part_append(
        &self,
        owner: &str,
        hash: &Hash,
        offset: u64,
        bytes: &[u8],
        caps: Option<(usize, u64)>,
    ) -> Result<PartAppended, BackingError> {
        let _ = (owner, hash, offset, bytes, caps);
        Err(BackingError::Other("this storage keeps no blobs".into()))
    }
    /// Ends a transfer: the bytes become the blob `hash` when they hash to it, without a
    /// second copy, and are dropped when they do not. Answers whether they matched. After
    /// an error the transfer is still there.
    fn part_finish(&self, owner: &str, hash: &Hash) -> Result<bool, BackingError> {
        let _ = (owner, hash);
        Err(BackingError::Other("this storage keeps no blobs".into()))
    }
    /// Drops what `owner` brought of `hash`.
    fn part_drop(&self, owner: &str, hash: &Hash) -> Result<(), BackingError> {
        let _ = (owner, hash);
        Ok(())
    }
    /// The transfers `owner` left unfinished: how many, and their bytes together.
    fn part_usage(&self, owner: &str) -> Result<(usize, u64), BackingError> {
        let _ = owner;
        Ok((0, 0))
    }
    /// Reads a stored blob again. When its bytes do not hash to its name any more it counts as
    /// missing from then on, so a good copy can take its place. Answers whether the blob is
    /// stored and good.
    fn check(&self, hash: &Hash) -> Result<bool, BackingError> {
        Ok(self.size(hash)?.is_some())
    }
    /// Drops every unfinished transfer nobody added to for `older_than`.
    fn part_sweep(&self, older_than: std::time::Duration) -> Result<usize, BackingError> {
        let _ = older_than;
        Ok(0)
    }
}

#[derive(Clone, Debug, Default)]
struct MemDoc {
    meta: Option<DocMeta>,
    stored: StoredDoc,
    /// The noted version, until the next update.
    vv: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
struct MemState {
    docs: BTreeMap<DocId, MemDoc>,
    kv: BTreeMap<String, Vec<u8>>,
    blobs: BTreeMap<Hash, Vec<u8>>,
    /// Blobs in transfer, by owner and hash.
    parts: BTreeMap<(String, Hash), Vec<u8>>,
    /// The search index's places, without entries (memory storage does not search).
    index: BTreeMap<DocId, IndexDoc>,
    dirty: BTreeMap<DocId, bool>,
    pdf_text: BTreeMap<(Hash, u32), Vec<PdfLine>>,
    applies: u64,
    loads: u64,
    copies: u64,
    /// Copies into the blob store do not end while this is set ([`MemoryBacking::hold_blobs`]).
    blob_hold: bool,
    fail_at: Option<(u64, BackingError)>,
    fail_always: Option<BackingError>,
}

/// Storage in memory. Clones share the same data, so a test "restarts" by opening a new core
/// on a clone, and can make a chosen write fail.
#[derive(Clone, Debug, Default)]
pub struct MemoryBacking(Arc<Mutex<MemState>>);

impl MemoryBacking {
    /// Empty storage.
    pub fn new() -> MemoryBacking {
        MemoryBacking::default()
    }

    /// Storage of its own with the same content: what a second engine does to it stays there.
    pub fn copy(&self) -> MemoryBacking {
        MemoryBacking(Arc::new(Mutex::new(self.state().clone())))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, MemState> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Makes the `n`-th [`Backing::apply`] from now fail with `error` (1 = the next one), once.
    pub fn fail_apply(&self, n: u64, error: BackingError) {
        let mut s = self.state();
        s.fail_at = Some((s.applies + n, error));
    }

    /// Makes every [`Backing::apply`] fail with `error` from now on (a full disk), or no more
    /// with `None`.
    pub fn fail_always(&self, error: Option<BackingError>) {
        self.state().fail_always = error;
    }

    /// How many groups were applied (failed ones included).
    pub fn applies(&self) -> u64 {
        self.state().applies
    }

    /// Forgets every noted version ([`Write::Version`]): the storage as a build before the
    /// versions were noted left it.
    pub fn forget_versions(&self) {
        for d in self.state().docs.values_mut() {
            d.vv = None;
        }
    }

    /// The number of stored updates of a document after its snapshot.
    pub fn tail_len(&self, doc: DocId) -> usize {
        self.state()
            .docs
            .get(&doc)
            .map_or(0, |d| d.stored.updates.len())
    }
}

impl Backing for MemoryBacking {
    fn catalogue(&mut self) -> Result<Vec<DocMeta>, BackingError> {
        Ok(self.state().docs.values().filter_map(|d| d.meta).collect())
    }

    fn versions(&mut self) -> Result<Vec<(DocId, Vec<u8>)>, BackingError> {
        let s = self.state();
        Ok(s.docs
            .iter()
            .filter_map(|(id, d)| Some((*id, d.vv.clone()?)))
            .collect())
    }

    fn load(&mut self, doc: DocId) -> Result<Option<StoredDoc>, BackingError> {
        let mut s = self.state();
        s.loads += 1;
        Ok(s.docs.get(&doc).map(|d| d.stored.clone()))
    }

    fn apply(&mut self, writes: Vec<Write>) -> Result<(), BackingError> {
        let mut s = self.state();
        s.applies += 1;
        if let Some(error) = s.fail_always.clone() {
            return Err(error);
        }
        if let Some((at, error)) = s.fail_at.clone()
            && at == s.applies
        {
            s.fail_at = None;
            return Err(error);
        }
        // Check first, so a group is applied in full or not at all.
        let mut known: std::collections::BTreeSet<DocId> = s.docs.keys().copied().collect();
        for w in &writes {
            match w {
                Write::Create { doc, .. } => {
                    known.insert(*doc);
                }
                Write::Delete { doc } => {
                    known.remove(doc);
                }
                Write::Append { doc, .. }
                | Write::Summary { doc, .. }
                | Write::Version { doc, .. }
                | Write::HubSeq { doc, .. } => {
                    if !known.contains(doc) {
                        return Err(BackingError::Other(format!("unknown document {doc}")));
                    }
                }
                Write::KvPut { .. }
                | Write::Index(_)
                | Write::IndexLines { .. }
                | Write::Unindex { .. }
                | Write::IndexDirty { .. }
                | Write::PdfText { .. }
                | Write::PdfGc { .. } => {}
            }
        }
        for w in writes {
            match w {
                Write::Create {
                    doc,
                    kind,
                    parent,
                    at,
                } => {
                    s.docs.entry(doc).or_insert_with(|| MemDoc {
                        meta: Some(DocMeta {
                            id: doc,
                            kind,
                            parent,
                            tail_n: 0,
                            tail_bytes: 0,
                            rev: 0,
                            strokes: 0,
                            ink_bottom: 0.0,
                            updated: at,
                            hub_seq: 0,
                        }),
                        stored: StoredDoc::default(),
                        vv: None,
                    });
                }
                Write::Append { doc, data, .. } => {
                    if let Some(d) = s.docs.get_mut(&doc) {
                        if let Some(m) = d.meta.as_mut() {
                            m.tail_n += 1;
                            m.tail_bytes += data.len() as u64;
                        }
                        d.stored.updates.push(data);
                        d.vv = None;
                    }
                }
                Write::Version { doc, vv } => {
                    if let Some(d) = s.docs.get_mut(&doc) {
                        d.vv = Some(vv);
                    }
                }
                Write::Summary {
                    doc,
                    rev,
                    strokes,
                    ink_bottom,
                    updated,
                } => {
                    if let Some(m) = s.docs.get_mut(&doc).and_then(|d| d.meta.as_mut()) {
                        m.rev = rev;
                        m.strokes = strokes;
                        m.ink_bottom = ink_bottom;
                        m.updated = updated;
                    }
                }
                Write::HubSeq { doc, seq } => {
                    if let Some(m) = s.docs.get_mut(&doc).and_then(|d| d.meta.as_mut()) {
                        m.hub_seq = seq;
                    }
                }
                Write::Delete { doc } => {
                    s.docs.remove(&doc);
                    s.index.remove(&doc);
                    s.dirty.remove(&doc);
                }
                Write::KvPut { key, value } => {
                    s.kv.insert(key, value);
                }
                Write::Index(d) => {
                    s.dirty.remove(&d.owner);
                    s.index.insert(d.owner, d);
                }
                Write::IndexLines {
                    doc, from, last, ..
                } => {
                    if last {
                        s.dirty.remove(&doc.owner);
                    }
                    if from == 0 || last {
                        s.index.insert(doc.owner, doc);
                    }
                }
                Write::Unindex { doc } => {
                    s.index.remove(&doc);
                    s.dirty.remove(&doc);
                }
                Write::IndexDirty { doc, reload } => {
                    let r = s.dirty.entry(doc).or_insert(reload);
                    *r |= reload;
                }
                Write::PdfText { pdf, pages, whole } => {
                    if whole {
                        s.pdf_text.retain(|(p, _), _| *p != pdf);
                    }
                    for (page, lines) in pages {
                        s.pdf_text.insert((pdf, page), lines);
                    }
                }
                Write::PdfGc { keep } => {
                    if !s.dirty.values().any(|&r| r) {
                        let shown: std::collections::BTreeSet<Hash> = s
                            .index
                            .values()
                            .filter_map(|d| match d.source {
                                IndexSource::Pdf { blob, .. } => Some(blob),
                                IndexSource::Title(_) => None,
                            })
                            .collect();
                        s.pdf_text
                            .retain(|(p, _), _| shown.contains(p) || keep.contains(p));
                    }
                }
            }
        }
        Ok(())
    }

    fn compact(&mut self, doc: DocId, snapshot: &[u8]) -> Result<(), BackingError> {
        let mut s = self.state();
        let d = s
            .docs
            .get_mut(&doc)
            .ok_or_else(|| BackingError::Other(format!("unknown document {doc}")))?;
        d.stored = StoredDoc {
            snapshot: Some(snapshot.to_vec()),
            updates: Vec::new(),
        };
        if let Some(m) = d.meta.as_mut() {
            m.tail_n = 0;
            m.tail_bytes = 0;
        }
        Ok(())
    }

    fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, BackingError> {
        Ok(self.state().kv.get(key).cloned())
    }

    fn blob_put(&mut self, bytes: &[u8]) -> Result<Hash, BackingError> {
        let hash = Hash::of(bytes);
        self.state()
            .blobs
            .entry(hash)
            .or_insert_with(|| bytes.to_vec());
        Ok(hash)
    }

    fn blob_has(&mut self, hash: &Hash) -> Result<bool, BackingError> {
        Ok(self.state().blobs.contains_key(hash))
    }

    fn blob_sink(&mut self) -> Option<Arc<dyn BlobSink>> {
        Some(Arc::new(self.clone()))
    }

    fn blob_read(
        &mut self,
        hash: &Hash,
        offset: u64,
        len: usize,
    ) -> Result<Option<Vec<u8>>, BackingError> {
        Ok(self.state().blobs.get(hash).map(|b| {
            let start = usize::try_from(offset).unwrap_or(usize::MAX).min(b.len());
            b[start..start.saturating_add(len).min(b.len())].to_vec()
        }))
    }

    fn pdf_line_count(&mut self, pdf: &Hash, page: u32) -> Result<u32, BackingError> {
        let s = self.state();
        Ok(s.pdf_text.get(&(*pdf, page)).map_or(0, |l| l.len() as u32))
    }

    fn pdf_orphans(&mut self) -> Result<Vec<Hash>, BackingError> {
        let s = self.state();
        let shown: std::collections::BTreeSet<Hash> = s
            .index
            .values()
            .filter_map(|d| match d.source {
                IndexSource::Pdf { blob, .. } => Some(blob),
                IndexSource::Title(_) => None,
            })
            .collect();
        let mut out: Vec<Hash> = s
            .pdf_text
            .keys()
            .map(|(p, _)| *p)
            .filter(|p| !shown.contains(p))
            .collect();
        out.dedup();
        Ok(out)
    }

    fn search_state(&mut self) -> Result<IndexState, BackingError> {
        let s = self.state();
        Ok(IndexState {
            docs: s.index.values().cloned().collect(),
            dirty: s.dirty.iter().map(|(d, r)| (*d, *r)).collect(),
        })
    }
}

impl BlobSink for MemoryBacking {
    fn put(&self, src: &mut dyn std::io::Read) -> Result<Hash, BackingError> {
        self.state().copies += 1;
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)
            .map_err(|e| BackingError::Other(e.to_string()))?;
        let hash = Hash::of(&bytes);
        self.state().blobs.entry(hash).or_insert(bytes);
        // A slow disk, for tests: the bytes are written, the copy has not answered yet.
        while self.state().blob_hold {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        Ok(hash)
    }

    fn size(&self, hash: &Hash) -> Result<Option<u64>, BackingError> {
        Ok(self.state().blobs.get(hash).map(|b| b.len() as u64))
    }

    fn read_at(
        &self,
        hash: &Hash,
        offset: u64,
        len: usize,
    ) -> Result<Option<Vec<u8>>, BackingError> {
        Ok(self.state().blobs.get(hash).map(|b| {
            let start = usize::try_from(offset).unwrap_or(usize::MAX).min(b.len());
            b[start..start.saturating_add(len).min(b.len())].to_vec()
        }))
    }

    fn part_len(&self, owner: &str, hash: &Hash) -> Result<u64, BackingError> {
        let key = (owner.to_owned(), *hash);
        Ok(self.state().parts.get(&key).map_or(0, |b| b.len() as u64))
    }

    fn part_append(
        &self,
        owner: &str,
        hash: &Hash,
        offset: u64,
        bytes: &[u8],
        caps: Option<(usize, u64)>,
    ) -> Result<PartAppended, BackingError> {
        let mut state = self.state();
        let key = (owner.to_owned(), *hash);
        let have = state.parts.get(&key).map_or(0, |b| b.len() as u64);
        if have != offset {
            return Ok(PartAppended::Len(have));
        }
        if let Some((files, size)) = caps {
            let mine = state.parts.iter().filter(|((o, _), _)| o == owner);
            let (n, held) = mine.fold((0, 0), |(n, s), (_, b)| (n + 1, s + b.len() as u64));
            let starts = !state.parts.contains_key(&key);
            if (starts && n >= files) || held + bytes.len() as u64 > size {
                return Ok(PartAppended::OverCaps);
            }
        }
        let part = state.parts.entry(key).or_default();
        part.extend_from_slice(bytes);
        Ok(PartAppended::Len(part.len() as u64))
    }

    fn part_finish(&self, owner: &str, hash: &Hash) -> Result<bool, BackingError> {
        let mut state = self.state();
        let Some(bytes) = state.parts.remove(&(owner.to_owned(), *hash)) else {
            return Err(BackingError::Other("no such transfer".into()));
        };
        if Hash::of(&bytes) != *hash {
            return Ok(false);
        }
        state.blobs.entry(*hash).or_insert(bytes);
        Ok(true)
    }

    fn part_drop(&self, owner: &str, hash: &Hash) -> Result<(), BackingError> {
        self.state().parts.remove(&(owner.to_owned(), *hash));
        Ok(())
    }

    fn part_usage(&self, owner: &str) -> Result<(usize, u64), BackingError> {
        let state = self.state();
        let mine = state.parts.iter().filter(|((o, _), _)| o == owner);
        Ok(mine.fold((0, 0), |(n, size), (_, b)| (n + 1, size + b.len() as u64)))
    }
}

impl MemoryBacking {
    /// A slow blob store, for tests: while `hold` is set, no copy into the blob store
    /// ([`BlobSink::put`]) ends. Its bytes are stored, its caller still waits.
    pub fn hold_blobs(&self, hold: bool) {
        self.state().blob_hold = hold;
    }

    /// How many copies into the blob store ([`BlobSink::put`]) started so far, for tests.
    pub fn blob_copies(&self) -> u64 {
        self.state().copies
    }

    /// How many documents were loaded so far, for tests of what a query reads.
    pub fn loads(&self) -> u64 {
        self.state().loads
    }

    /// How many blobs are stored, for tests.
    pub fn blob_count(&self) -> usize {
        self.state().blobs.len()
    }

    /// The lines stored for a PDF page, for tests.
    pub fn pdf_text(&self, pdf: &Hash, page: u32) -> Option<Vec<PdfLine>> {
        self.state().pdf_text.get(&(*pdf, page)).cloned()
    }

    /// Drops a stored document, for tests of a page a course lists whose document has not
    /// arrived (another device made it, sync brought the course first).
    pub fn drop_doc(&self, doc: DocId) {
        self.state().docs.remove(&doc);
    }

    /// Drops a stored blob, for tests of a lost blob.
    pub fn drop_blob(&self, hash: &Hash) {
        self.state().blobs.remove(hash);
    }
}
