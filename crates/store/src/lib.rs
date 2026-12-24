//! # paigares-store
//!
//! Where a replica keeps its data (plan "Datenmodell und Speicher", architecture §5):
//! - **SQLite**, one file per replica (`library.sqlite` on devices, `paigares.sqlite` on the
//!   server): Loro snapshots and update tails per document, the sync state, blob bookkeeping,
//!   the FTS5 trigram index with the typo-tolerant vocabulary (port of 0.3 `search.rs`), derived
//!   caches, recognition jobs and device-local settings. WAL with `synchronous=FULL` and group
//!   commits within 50 ms: a stroke is on disk 50 ms after pen-up, and `kill -9` loses at most
//!   the last one. The server adds users, devices, invitations, access control and peers.
//! - **Documents** ([`Db::docs`], [`Db::load_doc`], [`Db::apply`], [`Db::compact`]): updates are
//!   only ever appended; [`Db::apply`] writes everything one group of commands changed in one
//!   transaction, and [`Db::compact`] replaces a document's tail by a snapshot (the core asks
//!   for it after 500 updates or 1 MiB).
//! - **Blobs** under their BLAKE3 hash, checked while streaming in ([`FsBlobStore`]).
//! - **Backups** ([`backup`]): a consistent copy of a live database (`VACUUM INTO`), file copies
//!   that hash what they write, the blob files and the lock check; `paigares_core::backup` builds
//!   `paigares backup`, `verify` and `restore` from them.
//!
//! The seams other crates use are the traits [`Store`], [`BlobStore`], [`SearchIndex`] and
//! [`DeviceKv`]. Schema changes go through `PRAGMA user_version` and forward migrations;
//! derived tables are dropped and rebuilt instead of migrated.

pub mod backup;
mod blob;
mod db;
mod docs;
mod search;

use std::io::{Read, Seek};

use paigares_model::{DocId, Hash, UserId};

pub use blob::{Appended, FsBlobStore, PartCaps};
#[cfg(any(test, feature = "testing"))]
pub use db::create_at_schema;
pub use db::{Db, SCHEMA_VERSION, SchemaObject, expected_schema};
pub use docs::{DocRow, Op};
pub use search::{
    INDEX_VERSION, IndexDoc, IndexSource, Label, PDF_PAGE_CHARS, PdfLine, Place, PlaceKind,
    RankKey, SearchHit, SearchPage, SearchQuery, SearchState,
};

/// What anything large that is written beside the notes leaves free on the disk (a model, a
/// PDF in transfer): the ink that is written next must always fit.
pub const DISK_RESERVE: u64 = 256 << 20;

/// Free space said for a directory and everything below it, in place of the system's answer.
static PRETENDED: std::sync::Mutex<Vec<(std::path::PathBuf, u64)>> =
    std::sync::Mutex::new(Vec::new());

/// The bytes this user may still write to the disk `dir` is on; `None` when the system does not
/// say.
pub fn free_space(dir: &std::path::Path) -> Option<u64> {
    let pretended = PRETENDED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, free)) = pretended.iter().find(|(under, _)| dir.starts_with(under)) {
        return Some(*free);
    }
    drop(pretended);
    fs4::available_space(dir).ok()
}

/// For tests of a full disk: [`free_space`] answers `free` for `dir` and everything below it,
/// until `None` gives the question back to the system.
#[doc(hidden)]
pub fn pretend_free_space(dir: &std::path::Path, free: Option<u64>) {
    let mut pretended = PRETENDED.lock().unwrap_or_else(|e| e.into_inner());
    pretended.retain(|(under, _)| under != dir);
    if let Some(free) = free {
        pretended.push((dir.to_owned(), free));
    }
}

/// Position of an update in a document's local log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Seq(pub u64);

/// The server's global change counter; clients page through changes by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct HubSeq(pub u64);

/// A stored document: the latest snapshot and the updates after it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Stored {
    /// The Loro snapshot, if one was taken.
    pub snapshot: Option<Vec<u8>>,
    /// The last update the snapshot contains.
    pub snap_seq: Seq,
    /// Updates after the snapshot, in order.
    pub updates: Vec<(Seq, Vec<u8>)>,
}

/// Bookkeeping for an appended update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateMeta {
    /// The Loro peer that produced it.
    pub peer: u64,
    /// When it was stored, in ms since the Unix epoch.
    pub at_ms: u64,
}

/// One page of a cursor-paginated list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageOf<T> {
    /// The items.
    pub items: Vec<T>,
    /// The cursor for the next page, if there is one.
    pub next: Option<HubSeq>,
}

/// A document changed on the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocChange {
    /// The document.
    pub doc: DocId,
    /// The change counter after the change.
    pub hub_seq: HubSeq,
}

/// A stored blob.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlobMeta {
    /// Its BLAKE3 hash.
    pub hash: Hash,
    /// Its size in bytes.
    pub size: u64,
}

/// Where a blob is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobState {
    /// Complete and verified.
    Present,
    /// Partly downloaded or uploaded, up to this offset.
    Partial(u64),
    /// Known, but only on the server.
    Remote,
    /// Unknown.
    Missing,
}

/// A readable, seekable blob.
pub trait ReadSeek: Read + Seek + Send {}

impl<T: Read + Seek + Send> ReadSeek for T {}

/// Errors of the storage layer.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite failed.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The file system failed.
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    /// A blob's bytes do not match the hash it was announced with.
    #[error("blob hash mismatch: expected {expected}, got {actual}")]
    HashMismatch {
        /// The announced hash.
        expected: Hash,
        /// The hash of the received bytes.
        actual: Hash,
    },
    /// Writing would leave less than [`DISK_RESERVE`] free on the disk.
    #[error("the disk is nearly full: {free} bytes free")]
    NoRoom {
        /// The bytes free now.
        free: u64,
    },
    /// SQLite could not switch the database to WAL (for example on a network file system), so
    /// a crash could lose more than the last stroke.
    #[error("the database cannot use WAL journaling (journal mode {0})")]
    NoWal(String),
    /// Another process has the database open.
    #[error("the database is open in another process")]
    Locked,
    /// An update or summary names a document that was never created.
    #[error("unknown document {0}")]
    UnknownDoc(DocId),
    /// The database was written by a newer version of Paigares.
    #[error("database schema {found} is newer than this build ({known})")]
    TooNew {
        /// `user_version` found.
        found: u32,
        /// The newest version this build knows.
        known: u32,
    },
}

impl StoreError {
    /// Whether the disk (or the database's size limit) is full: the UI then says so instead of
    /// "something went wrong".
    pub fn is_full(&self) -> bool {
        match self {
            StoreError::Sqlite(e) => {
                e.sqlite_error_code() == Some(rusqlite::ffi::ErrorCode::DiskFull)
            }
            StoreError::Io(e) => e.kind() == std::io::ErrorKind::StorageFull,
            StoreError::NoRoom { .. } => true,
            _ => false,
        }
    }
}

/// The storage of one replica.
pub trait Store: Send + Sync + 'static {
    /// The snapshot and update tail of a document.
    fn load(&self, doc: DocId) -> Result<Option<Stored>, StoreError>;
    /// Appends an update; it is durable when this returns (group commit within 50 ms).
    fn append(&self, doc: DocId, update: &[u8], meta: UpdateMeta) -> Result<Seq, StoreError>;
    /// Replaces updates up to `through` by a snapshot (`shallow` on phones: 30 days of history).
    fn compact(
        &self,
        doc: DocId,
        snapshot: &[u8],
        shallow: bool,
        through: Seq,
    ) -> Result<(), StoreError>;
    /// Documents readable by `user` that changed after `cursor` (server).
    fn changed_since(
        &self,
        user: UserId,
        cursor: HubSeq,
        limit: u32,
    ) -> Result<PageOf<DocChange>, StoreError>;
    /// The blob store.
    fn blobs(&self) -> &dyn BlobStore;
    /// The search index.
    fn search(&self) -> &dyn SearchIndex;
    /// Device-local settings.
    fn kv(&self) -> &dyn DeviceKv;
}

/// Content-addressed file storage.
pub trait BlobStore: Send + Sync {
    /// Stores the bytes of `src`, hashing while it streams. With `expect`, a different hash is an
    /// error and nothing is stored.
    fn put(&self, expect: Option<Hash>, src: &mut dyn Read) -> Result<BlobMeta, StoreError>;
    /// Opens a blob for reading.
    fn open(&self, hash: &Hash) -> Result<Option<Box<dyn ReadSeek>>, StoreError>;
    /// Where the blob is.
    fn state(&self, hash: &Hash) -> BlobState;
}

/// Full-text search over titles and PDF text (FTS5 trigram); readings, typed text and cards
/// follow with Test 3.
pub trait SearchIndex: Send + Sync {
    /// The hits for `query`; `rank` orders hits of the same score and drops some.
    fn query(
        &self,
        query: &SearchQuery<'_>,
        rank: &mut dyn FnMut(&Place) -> Option<RankKey>,
    ) -> Result<SearchPage, StoreError>;
}

impl SearchIndex for Db {
    fn query(
        &self,
        query: &SearchQuery<'_>,
        rank: &mut dyn FnMut(&Place) -> Option<RankKey>,
    ) -> Result<SearchPage, StoreError> {
        self.search(query, rank)
    }
}

/// Settings that belong to this device and never sync: UI language, where handwriting is read,
/// installed models, pressure calibration, server URL and token, cache caps.
pub trait DeviceKv: Send + Sync {
    /// The value for `key`.
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;
    /// Sets `key`.
    fn put(&self, key: &str, value: &[u8]) -> Result<(), StoreError>;
    /// Removes `key`.
    fn delete(&self, key: &str) -> Result<(), StoreError>;
}
