//! The SQLite backing of devices and the server (`paigares-store`).

use std::path::Path;

use paigares_doc::DocKind;
use paigares_model::DocId;
use paigares_store::{Db, DeviceKv, Op, StoreError, UpdateMeta};

use crate::backing::{Backing, BackingError, DocMeta, StoredDoc, Write};

/// A replica's SQLite database as the core's storage.
#[derive(Debug)]
pub struct SqliteBacking {
    db: Db,
}

impl SqliteBacking {
    /// Opens or creates the database file. SQLite replays its write-ahead log here, which is
    /// the first half of recovery after a crash; the core does the second when it loads and
    /// checks the documents.
    pub fn open(path: &Path) -> Result<SqliteBacking, BackingError> {
        Ok(SqliteBacking {
            db: Db::open(path).map_err(error)?,
        })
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

fn kind_of(code: u8) -> Option<DocKind> {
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
                Write::Delete { doc } => Op::Delete { doc },
                Write::KvPut { key, value } => Op::KvPut { key, value },
            })
            .collect();
        self.db.apply(&ops).map_err(error)
    }

    fn compact(&mut self, doc: DocId, snapshot: &[u8]) -> Result<(), BackingError> {
        self.db.compact_head(doc, snapshot).map_err(error)
    }

    fn kv_get(&mut self, key: &str) -> Result<Option<Vec<u8>>, BackingError> {
        self.db.get(key).map_err(error)
    }
}
