//! The SQLite backing of devices and the server (`paigares-store`).

use std::path::{Path, PathBuf};

use paigares_doc::DocKind;
use paigares_model::{DocId, Hash};
use paigares_store::{
    BlobState, BlobStore, Db, DeviceKv, FsBlobStore, Label, Op, Place, PlaceKind, SearchQuery,
    StoreError, UpdateMeta,
};

use crate::backing::{
    Backing, BackingError, DocMeta, FoundHit, FoundPage, HitPlace, HitWhat, IndexDoc, IndexSource,
    IndexState, Rank, SearchArgs, StoredDoc, Write,
};

/// A replica's SQLite database as the core's storage, with its blobs in `blobs/` next to it.
#[derive(Debug)]
pub struct SqliteBacking {
    db: Db,
    blob_dir: PathBuf,
    /// Opened on the first blob, so a data folder without blobs gets no `blobs/`.
    blobs: Option<FsBlobStore>,
    /// The data directory lock of a writer, held as long as the backing
    /// ([`crate::backup::lock_data_dir`]); last, so it goes after the database.
    dir_lock: Option<std::fs::File>,
}

impl SqliteBacking {
    /// Opens or creates the database file. SQLite replays its write-ahead log here, which is
    /// the first half of recovery after a crash; the core does the second when it loads and
    /// checks the documents.
    pub fn open(path: &Path) -> Result<SqliteBacking, BackingError> {
        Ok(SqliteBacking {
            db: Db::open(path).map_err(error)?,
            blob_dir: path.with_file_name("blobs"),
            blobs: None,
            dir_lock: None,
        })
    }

    /// Keeps the data directory lock `lock` as long as this backing.
    pub(crate) fn holding(mut self, lock: std::fs::File) -> SqliteBacking {
        self.dir_lock = Some(lock);
        self
    }

    /// The database, for checks and tools.
    pub fn db(&self) -> &Db {
        &self.db
    }
}

fn error(e: StoreError) -> BackingError {
    if e.is_full() {
        BackingError::Full(e.to_string())
    } else {
        BackingError::Other(e.to_string())
    }
}

const fn kind_code(kind: DocKind) -> u8 {
    match kind {
        DocKind::Library => 1,
        DocKind::Notebook => 2,
        DocKind::Page => 3,
        DocKind::Private => 4,
    }
}

fn to_store(doc: IndexDoc) -> paigares_store::IndexDoc {
    paigares_store::IndexDoc {
        owner: doc.owner,
        course: doc.course,
        page: doc.page,
        source: match doc.source {
            IndexSource::Title(t) => paigares_store::IndexSource::Title(t),
            IndexSource::Pdf { blob, page } => paigares_store::IndexSource::Pdf { blob, page },
        },
    }
}

fn from_store(doc: paigares_store::IndexDoc) -> IndexDoc {
    IndexDoc {
        owner: doc.owner,
        course: doc.course,
        page: doc.page,
        source: match doc.source {
            paigares_store::IndexSource::Title(t) => IndexSource::Title(t),
            paigares_store::IndexSource::Pdf { blob, page } => IndexSource::Pdf { blob, page },
        },
    }
}

pub(crate) fn kind_of(code: u8) -> Option<DocKind> {
    DocKind::ALL.into_iter().find(|k| kind_code(*k) == code)
}

impl Backing for SqliteBacking {
    fn catalogue(&mut self) -> Result<Vec<DocMeta>, BackingError> {
        self.db
            .docs()
            .map_err(error)?
            .into_iter()
            .map(|row| {
                Ok(DocMeta {
                    id: row.id,
                    kind: kind_of(row.kind).ok_or_else(|| {
                        BackingError::Other(format!("document {} has kind {}", row.id, row.kind))
                    })?,
                    parent: row.parent,
                    tail_n: row.tail_n,
                    tail_bytes: row.tail_bytes,
                    rev: row.rev,
                    strokes: row.strokes,
                    ink_bottom: row.ink_bottom,
                    updated: row.updated,
                    hub_seq: row.hub_seq,
                })
            })
            .collect()
    }

    fn load(&mut self, doc: DocId) -> Result<Option<StoredDoc>, BackingError> {
        Ok(self.db.load_doc(doc).map_err(error)?.map(|s| StoredDoc {
            snapshot: s.snapshot,
            updates: s.updates.into_iter().map(|(_, data)| data).collect(),
        }))
    }

    fn apply(&mut self, writes: Vec<Write>) -> Result<(), BackingError> {
        let ops: Vec<Op> = writes
            .into_iter()
            .map(|w| match w {
                Write::Create {
                    doc,
                    kind,
                    parent,
                    at,
                } => Op::Create {
                    doc,
                    kind: kind_code(kind),
                    parent,
                    at,
                },
                Write::Append {
                    doc,
                    data,
                    peer,
                    at,
                } => Op::Append {
                    doc,
                    data,
                    meta: UpdateMeta { peer, at_ms: at },
                },
                Write::Summary {
                    doc,
                    rev,
                    strokes,
                    ink_bottom,
                    updated,
                } => Op::Summary {
                    doc,
                    rev,
                    strokes,
                    ink_bottom,
                    updated,
                },
                Write::HubSeq { doc, seq } => Op::HubSeq { doc, seq },
                Write::Delete { doc } => Op::Delete { doc },
                Write::KvPut { key, value } => Op::KvPut { key, value },
                Write::Index(doc) => Op::Index(to_store(doc)),
                Write::IndexLines {
                    doc,
                    from,
                    count,
                    last,
                } => Op::IndexLines {
                    doc: to_store(doc),
                    from,
                    count,
                    last,
                },
                Write::Unindex { doc } => Op::Unindex { doc },
                Write::IndexDirty { doc, reload } => Op::IndexDirty { doc, reload },
                Write::PdfText { pdf, pages, whole } => Op::PdfText {
                    pdf,
                    pages: pages
                        .into_iter()
                        .map(|(n, lines)| {
                            let lines = lines
                                .into_iter()
                                .map(|l| paigares_store::PdfLine {
                                    text: l.text,
                                    rect: l.rect,
                                })
                                .collect();
                            (n, lines)
                        })
                        .collect(),
                    whole,
                },
                Write::PdfGc { keep } => Op::PdfGc { keep },
            })
            .collect();
        self.db.apply(&ops).map_err(error)
    }

    fn compact(&mut self, doc: DocId, snapshot: &[u8]) -> Result<(), BackingError> {
        self.db.compact_head(doc, snapshot).map_err(error)
    }

    fn tidy(&mut self) -> Result<(), BackingError> {
        // 1 MiB of free pages at SQLite's 4 KiB page size.
        self.db.tidy(256).map(|_| ()).map_err(error)
    }

    fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, BackingError> {
        self.db.get(key).map_err(error)
    }

    fn blob_put(&mut self, bytes: &[u8]) -> Result<Hash, BackingError> {
        if self.blobs.is_none() {
            let store = FsBlobStore::open(&self.blob_dir).map_err(|e| error(e.into()))?;
            self.blobs = Some(store);
        }
        let store = self
            .blobs
            .as_ref()
            .ok_or_else(|| BackingError::Other("no blob store".into()))?;
        store
            .put(None, &mut &bytes[..])
            .map(|meta| meta.hash)
            .map_err(error)
    }

    fn blob_has(&mut self, hash: &Hash) -> Result<bool, BackingError> {
        let store = match &self.blobs {
            Some(s) => s,
            None if self.blob_dir.is_dir() => {
                let store = FsBlobStore::open(&self.blob_dir).map_err(|e| error(e.into()))?;
                self.blobs.insert(store)
            }
            None => return Ok(false),
        };
        Ok(store.state(hash) == BlobState::Present)
    }

    fn search_state(&mut self) -> Result<IndexState, BackingError> {
        let state = self.db.search_state().map_err(error)?;
        Ok(IndexState {
            docs: state.docs.into_iter().map(from_store).collect(),
            dirty: state.dirty,
        })
    }

    fn pdf_line_count(&mut self, pdf: &Hash, page: u32) -> Result<u32, BackingError> {
        self.db.pdf_line_count(*pdf, page).map_err(error)
    }

    fn pdf_orphans(&mut self) -> Result<Vec<Hash>, BackingError> {
        self.db.pdf_orphans().map_err(error)
    }

    fn search(
        &mut self,
        args: &SearchArgs<'_>,
        rank: &mut Rank<'_>,
    ) -> Result<FoundPage, BackingError> {
        let labels: Vec<Label> = args
            .labels
            .iter()
            .map(|(key, course, text)| Label {
                key: *key,
                course: *course,
                text: text.clone(),
            })
            .collect();
        let query = SearchQuery {
            text: args.text,
            course: args.course,
            offset: args.offset,
            limit: args.limit,
            labels: &labels,
        };
        let place = |p: &Place| HitPlace {
            course: p.course,
            page: p.page,
            what: match p.kind {
                PlaceKind::Title => HitWhat::Title,
                PlaceKind::Pdf => HitWhat::Pdf,
                PlaceKind::Label(key) => HitWhat::Label(key),
            },
        };
        let found = self
            .db
            .search(&query, &mut |p: &Place| rank(&place(p)))
            .map_err(error)?;
        Ok(FoundPage {
            total: found.total,
            hits: found
                .hits
                .into_iter()
                .map(|h| FoundHit {
                    place: place(&h.place),
                    score: h.score,
                    snippet: h.snippet,
                    marks: h.marks,
                    rect: h.rect,
                })
                .collect(),
        })
    }
}
