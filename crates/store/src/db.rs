//! The SQLite database of a replica: connection setup, migrations and device settings.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::search::text::Vocab;
use crate::{DeviceKv, StoreError};

/// Forward migrations; entry `i` moves `user_version` from `i` to `i + 1`. Later milestones add
/// the blob, derived and job tables of architecture §5.1.
const MIGRATIONS: &[&str] = &[
    // 1: replica metadata (schema, instance id, device id) and device-local settings.
    "CREATE TABLE meta(k TEXT PRIMARY KEY, v BLOB);
     CREATE TABLE device_kv(k TEXT PRIMARY KEY, v BLOB);",
    // 2: documents and their update tails (architecture §5.1). `seq` is the last sequence
    // number handed out, `tail_n` and `tail_bytes` count the updates after the snapshot, and
    // `rev`, `strokes` and `ink_bottom` are the page summary the lists show without loading
    // the page. The snapshot is the last column, so listing the catalogue never reads it.
    "CREATE TABLE docs(
       id BLOB PRIMARY KEY, kind INT NOT NULL, parent BLOB, owner BLOB,
       schema INT NOT NULL DEFAULT 1, snap_seq INT NOT NULL DEFAULT 0,
       shallow INT NOT NULL DEFAULT 0, bytes INT NOT NULL DEFAULT 0,
       hub_seq INT NOT NULL DEFAULT 0, state INT NOT NULL DEFAULT 0,
       updated INT NOT NULL DEFAULT 0, seq INT NOT NULL DEFAULT 0,
       tail_n INT NOT NULL DEFAULT 0, tail_bytes INT NOT NULL DEFAULT 0,
       rev INT NOT NULL DEFAULT 0, strokes INT NOT NULL DEFAULT 0,
       ink_bottom REAL NOT NULL DEFAULT 0, snapshot BLOB) WITHOUT ROWID;
     CREATE INDEX docs_parent ON docs(parent);
     CREATE TABLE updates(doc BLOB NOT NULL, seq INT NOT NULL, data BLOB NOT NULL,
       peer INT NOT NULL, at INT NOT NULL, PRIMARY KEY(doc, seq)) WITHOUT ROWID;",
    // 3: the search index (architecture §5.3, `crate::search`). `search_doc` is what each
    // document contributes, `pdf_text` the extracted text of PDF pages line by line (source
    // data), `search_src` one entry per title or PDF line with its words in `norm`, `search_fts`
    // the trigram index over `norm`, `search_vocab` the words with their counts, and
    // `search_dirty` the documents the index has not caught up with (`reload`: the document
    // changed, not only its text), and `pdf_gone` the PDFs that lost their last showing page
    // while others waited (their text goes at the next full sweep). Every document is waiting at
    // first, so a database from before the index is indexed in the background, never while it
    // opens.
    "CREATE TABLE search_doc(
       owner BLOB PRIMARY KEY, kind INT NOT NULL, course BLOB NOT NULL, page BLOB,
       title TEXT, pdf BLOB, pdf_page INT) WITHOUT ROWID;
     CREATE INDEX search_doc_pdf ON search_doc(pdf) WHERE pdf IS NOT NULL;
     CREATE TABLE pdf_text(pdf BLOB NOT NULL, page INT NOT NULL, line INT NOT NULL,
       text TEXT NOT NULL, x0 INT NOT NULL, y0 INT NOT NULL, x1 INT NOT NULL, y1 INT NOT NULL,
       PRIMARY KEY(pdf, page, line)) WITHOUT ROWID;
     CREATE TABLE search_src(id INTEGER PRIMARY KEY, owner BLOB NOT NULL, text TEXT NOT NULL,
       norm TEXT NOT NULL, x0 INT, y0 INT, x1 INT, y1 INT);
     CREATE INDEX search_src_owner ON search_src(owner);
     CREATE VIRTUAL TABLE search_fts USING fts5(norm, content='search_src', content_rowid='id',
       tokenize='trigram');
     CREATE TRIGGER search_src_ai AFTER INSERT ON search_src BEGIN
       INSERT INTO search_fts(rowid, norm) VALUES (new.id, new.norm);
     END;
     CREATE TRIGGER search_src_ad AFTER DELETE ON search_src BEGIN
       INSERT INTO search_fts(search_fts, rowid, norm) VALUES ('delete', old.id, old.norm);
     END;
     CREATE TABLE search_vocab(word TEXT PRIMARY KEY, n INT NOT NULL) WITHOUT ROWID;
     CREATE TABLE search_dirty(owner BLOB PRIMARY KEY, reload INT NOT NULL) WITHOUT ROWID;
     CREATE TABLE pdf_gone(pdf BLOB PRIMARY KEY) WITHOUT ROWID;
     INSERT INTO search_dirty(owner, reload) SELECT id, 1 FROM docs;
     INSERT INTO meta(k, v) VALUES ('search.version', 1);",
    // 4: the version vector of each document as of its update `seq`, so a sync connection
    // answers what a document holds without loading it. A row counts only while its `seq` is
    // the document's (`docs.seq`): an update appended without a new version leaves it stale,
    // and the caller works the version out again. A table of its own, because a column behind
    // `docs.snapshot` would make every read of it walk the snapshot.
    "CREATE TABLE doc_vv(doc BLOB PRIMARY KEY, seq INT NOT NULL, vv BLOB NOT NULL)
       WITHOUT ROWID;",
];

/// The newest schema version this build knows.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// A replica's SQLite database.
#[derive(Debug)]
pub struct Db {
    conn: Mutex<Connection>,
    /// The file, for housekeeping beside it; `None` in memory.
    path: Option<PathBuf>,
    /// The search index's words, loaded on the first search and dropped when they change.
    pub(crate) vocab: Mutex<Option<Arc<Vocab>>>,
    /// Holds the lock on `<file>.lock` while the database is open.
    _lock: Option<File>,
}

/// Where a database of an earlier version stands on its way to `auto_vacuum=INCREMENTAL`
/// ([`Db::tidy`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    /// The database gives free pages back already.
    Incremental,
    /// It was rewritten just now.
    Done,
    /// The file system has too little room for the rewrite, or its free space is unknown;
    /// tried again later.
    NoRoom,
    /// The rewrite failed and left the database as it was; tried again later.
    Failed,
    /// An attempt failed less than [`SWITCH_RETRY_S`] ago.
    NotYet,
}

/// How long after a failed or refused switch to `auto_vacuum=INCREMENTAL` the next one waits.
pub const SWITCH_RETRY_S: u64 = 24 * 60 * 60;
/// When the last switch was refused or failed (seconds since 1970, in `device_kv`).
const SWITCH_TRIED: &str = "store.auto_vacuum_tried_at";

/// Opens or creates a file only its owner can read and write, and narrows one that is open to
/// others (a file of an earlier version, or a copy). Other systems keep their defaults: there
/// the profile directory is private already.
pub(crate) fn private(path: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = file.metadata()?.permissions().mode();
        if mode & 0o077 != 0 {
            file.set_permissions(std::fs::Permissions::from_mode(mode & 0o700))?;
        }
    }
    Ok(file)
}

impl Db {
    /// Opens or creates the database file and migrates it to the current schema. One process
    /// at a time: a second open of the same file fails with [`StoreError::Locked`], because
    /// the core keeps the document catalogue in memory and two writers would lose updates.
    pub fn open(path: &Path) -> Result<Db, StoreError> {
        let beside = |suffix: &str| {
            let mut p = path.as_os_str().to_owned();
            p.push(suffix);
            std::path::PathBuf::from(p)
        };
        let lock = private(&beside(".lock"))?;
        if lock.try_lock().is_err() {
            return Err(StoreError::Locked);
        }
        // The notes are the owner's alone (plan, threat "Lokale Apps greifen auf Notizen zu"):
        // the database exists with mode 0600 before SQLite opens it, and SQLite gives its log
        // and shared-memory files the mode of the database.
        drop(private(path)?);
        for suffix in ["-wal", "-shm"] {
            let side = beside(suffix);
            if side.exists() {
                drop(private(&side)?);
            }
        }
        // An earlier build probed free space with a file beside the database; a kill while it
        // wrote left the file behind.
        let _ = std::fs::remove_file(beside(".room"));
        let conn = Connection::open(path)?;
        // Free pages go back to the file system at quiet moments ([`Db::tidy`]). A new file
        // gets the mode before its first table. A file of an earlier version is not touched
        // here: opening never fails or waits on housekeeping, and [`Db::convert`] rewrites it
        // once the schema is migrated, when there is room.
        let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
        if pages == 0 {
            conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL")?;
        }
        // WAL survives kill -9; FULL also survives power loss (plan: synchronous=FULL).
        let mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::NoWal(mode));
        }
        let db = Db::init(conn, Some(path.to_owned()), Some(lock))?;
        // A file of an earlier version is switched once, here, before anyone writes: a phone
        // rarely closes cleanly, so no later moment is sure to come. Its result never fails
        // the open ([`Db::convert`]).
        db.convert();
        Ok(db)
    }

    /// Opens an existing database for reading only: no lock, no migration, no side files beyond
    /// what SQLite needs to read. For checking a backup, which must stay as it is; a database
    /// written by a newer Paigares is refused with [`StoreError::TooNew`].
    pub fn open_read_only(path: &Path) -> Result<Db, StoreError> {
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=1;")?;
        let found = user_version(&conn)?;
        if found > SCHEMA_VERSION {
            return Err(StoreError::TooNew {
                found,
                known: SCHEMA_VERSION,
            });
        }
        Ok(Db {
            conn: Mutex::new(conn),
            // No housekeeping on a database opened for reading.
            path: None,
            _lock: None,
            vocab: Mutex::new(None),
        })
    }

    /// SQLite's `integrity_check`: `["ok"]`, or up to 100 lines that name damaged pages,
    /// indexes and rows by number, never their content.
    pub fn integrity_check(&self) -> Result<Vec<String>, StoreError> {
        let conn = self.conn();
        let mut stmt = conn.prepare("PRAGMA integrity_check")?;
        let lines = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(lines)
    }

    /// Every object of the schema (tables, indexes, triggers, views), sorted, read from
    /// `sqlite_schema` without running any of them.
    pub fn schema_objects(&self) -> Result<Vec<SchemaObject>, StoreError> {
        schema_objects(&self.conn())
    }

    /// An in-memory database, for tests and throwaway replicas.
    pub fn open_in_memory() -> Result<Db, StoreError> {
        Db::init(Connection::open_in_memory()?, None, None)
    }

    fn init(conn: Connection, path: Option<PathBuf>, lock: Option<File>) -> Result<Db, StoreError> {
        conn.busy_timeout(Duration::from_secs(5))?;
        // Views and triggers never call functions with side effects, whoever wrote the file.
        conn.execute_batch(
            "PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;",
        )?;
        migrate(&conn)?;
        crate::search::upgrade(&conn)?;
        conn.set_prepared_statement_cache_capacity(64);
        Ok(Db {
            conn: Mutex::new(conn),
            path,
            vocab: Mutex::new(None),
            _lock: lock,
        })
    }

    /// The connection. A panic while it was held cannot leave a half-applied transaction behind
    /// (SQLite rolls back), so a poisoned lock is safe to reuse.
    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives free pages back to the file system once there are at least `min_free` of them
    /// (`incremental_vacuum`); answers how many went. Cheap enough for the pause after a page
    /// switch; it never rewrites the database (a database of an earlier version gives nothing
    /// back until [`Db::convert`] switched it).
    pub fn tidy(&self, min_free: u32) -> Result<u32, StoreError> {
        let conn = self.conn();
        let free: u32 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
        if free < min_free.max(1) {
            return Ok(0);
        }
        // Every step frees one page: step until done.
        let mut stmt = conn.prepare("PRAGMA incremental_vacuum")?;
        let mut rows = stmt.query([])?;
        while rows.next()?.is_some() {}
        drop(rows);
        drop(stmt);
        let left: u32 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
        Ok(free.saturating_sub(left))
    }

    /// Switches a database of an earlier version to `auto_vacuum=INCREMENTAL` (a `VACUUM`
    /// that rewrites the file). It takes as long as writing the database twice; [`Db::open`]
    /// runs it once, before anyone writes (0.14 to 0.25 s for a course of 100 pages, 6.6 MiB,
    /// on R1).
    pub fn convert(&self) -> Switch {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let available = self
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(|dir| {
                if dir.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    dir
                }
            })
            .and_then(crate::free_space);
        self.switch(now, available, |c| {
            c.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM;")
        })
    }

    /// [`Db::convert`] with the time, the free bytes of the file system (`None` when unknown)
    /// and the rewrite given: rewrites only with room for two copies and some to spare, and at
    /// most once in [`SWITCH_RETRY_S`] after a refusal or failure. A failure leaves the
    /// database as it was and logs one line without content.
    pub fn switch(
        &self,
        now_s: u64,
        available: Option<u64>,
        rewrite: impl FnOnce(&Connection) -> rusqlite::Result<()>,
    ) -> Switch {
        let conn = self.conn();
        let mode: i64 = conn
            .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))
            .unwrap_or(0);
        if mode == 2 {
            return Switch::Incremental;
        }
        if self.path.is_none() {
            return Switch::NotYet;
        }
        let tried: Option<Vec<u8>> = conn
            .query_row(
                "SELECT v FROM device_kv WHERE k = ?1",
                [SWITCH_TRIED],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        let tried = tried
            .and_then(|v| <[u8; 8]>::try_from(v).ok())
            .map_or(0, u64::from_le_bytes);
        if tried != 0 && now_s.saturating_sub(tried) < SWITCH_RETRY_S {
            return Switch::NotYet;
        }
        let size: u64 = conn
            .query_row(
                "SELECT page_count * page_size FROM pragma_page_count, pragma_page_size",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_or(0, |n| n.max(0) as u64);
        let outcome = if available.is_none_or(|free| free < 2 * size + ROOM_SPARE) {
            Switch::NoRoom
        } else {
            match rewrite(&conn) {
                Ok(()) => Switch::Done,
                Err(e) => {
                    eprintln!("paigares-store: switching to incremental vacuum failed: {e}");
                    Switch::Failed
                }
            }
        };
        if outcome != Switch::Done {
            let _ = conn.execute(
                "INSERT INTO device_kv(k, v) VALUES (?1, ?2) \
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![SWITCH_TRIED, now_s.to_le_bytes().to_vec()],
            );
        }
        outcome
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        user_version(&self.conn())
    }

    /// Runs `f` with the connection, for queries the typed API does not cover yet.
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        f(&self.conn())
    }
}

/// One row of `sqlite_schema`: type, name, table and the SQL that created it.
pub type SchemaObject = (String, String, String, Option<String>);

fn schema_objects(conn: &Connection) -> Result<Vec<SchemaObject>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name, tbl_name",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// The schema objects of a database this build's migrations brought to `version`: what a backup
/// of that version must hold, nothing more and nothing different.
pub fn expected_schema(version: u32) -> Result<Vec<SchemaObject>, StoreError> {
    if version > SCHEMA_VERSION {
        return Err(StoreError::TooNew {
            found: version,
            known: SCHEMA_VERSION,
        });
    }
    let conn = Connection::open_in_memory()?;
    for sql in MIGRATIONS.iter().take(version as usize) {
        conn.execute_batch(sql)?;
    }
    schema_objects(&conn)
}

pub(crate) fn user_version(conn: &Connection) -> Result<u32, StoreError> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Creates a database file with the schema of an earlier version (`version` migrations), for
/// tests that open what an older build left. Only with the feature `testing`.
#[cfg(any(test, feature = "testing"))]
pub fn create_at_schema(path: &Path, version: u32) -> Result<(), StoreError> {
    let conn = Connection::open(path)?;
    let mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StoreError::NoWal(mode));
    }
    for (v, sql) in (1u32..).zip(MIGRATIONS).take(version as usize) {
        let tx = Transaction::new_unchecked(&conn, TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", v)?;
        tx.commit()?;
    }
    Ok(())
}

fn migrate(conn: &Connection) -> Result<(), StoreError> {
    let found = user_version(conn)?;
    if found > SCHEMA_VERSION {
        return Err(StoreError::TooNew {
            found,
            known: SCHEMA_VERSION,
        });
    }
    for (version, sql) in (1u32..).zip(MIGRATIONS).skip(found as usize) {
        // Dropping the transaction on an error rolls the step back.
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

/// Room beyond two copies of the database that a switch to incremental vacuum leaves free.
const ROOM_SPARE: u64 = 64 << 20;

impl DeviceKv for Db {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self
            .conn()
            .query_row("SELECT v FROM device_kv WHERE k = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    fn put(&self, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.conn().execute(
            "INSERT INTO device_kv(k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v = excluded.v",
            params![key, value],
        )?;
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.conn()
            .execute("DELETE FROM device_kv WHERE k = ?1", [key])?;
        Ok(())
    }
}

#[cfg(test)]
mod tidy_tests {
    use super::*;

    /// A database as an earlier version left it: no auto_vacuum, WAL, a migrated schema, and
    /// optionally a switch that failed at `failed_at`.
    fn old_database(path: &Path, failed_at: Option<u64>) {
        let c = Connection::open(path).unwrap();
        c.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
        migrate(&c).unwrap();
        if let Some(at) = failed_at {
            c.execute(
                "INSERT INTO device_kv(k, v) VALUES (?1, ?2)",
                params![SWITCH_TRIED, at.to_le_bytes().to_vec()],
            )
            .unwrap();
        }
    }

    fn now_s() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// Review of #39: the switch after the last session closed almost never ran on Android,
    /// where the process ends without a clean close. It runs once at open, and needs no close.
    #[test]
    fn an_old_database_is_switched_at_open_without_a_clean_close() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        old_database(&path, None);
        Connection::open(&path)
            .unwrap()
            .execute("INSERT INTO device_kv(k, v) VALUES ('a', x'01')", [])
            .unwrap();
        let db = Db::open(&path).unwrap();
        let mode: i64 = db
            .with_conn(|c| c.query_row("PRAGMA auto_vacuum", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(mode, 2, "switched while opening");
        assert_eq!(db.get("a").unwrap(), Some(vec![1]));
    }

    /// Review finding: opening ran `VACUUM` and returned its error, so on a nearly full disk
    /// the app never started after the update. A failed or refused switch leaves the database
    /// working and waits a day.
    #[test]
    fn an_old_database_opens_untouched_and_a_failed_switch_leaves_it_working() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        let t0 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        {
            // A database as an earlier version left it: no auto_vacuum, WAL, a migrated schema,
            // and a switch that failed a minute ago.
            let c = Connection::open(&path).unwrap();
            c.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
            migrate(&c).unwrap();
            c.execute("INSERT INTO device_kv(k, v) VALUES ('a', x'01')", [])
                .unwrap();
            c.execute(
                "INSERT INTO device_kv(k, v) VALUES (?1, ?2)",
                params![SWITCH_TRIED, (t0 - 60).to_le_bytes().to_vec()],
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let mode = |db: &Db| -> i64 {
            db.with_conn(|c| c.query_row("PRAGMA auto_vacuum", [], |r| r.get(0)))
                .unwrap()
        };
        assert_eq!(mode(&db), 0, "a recent failure: opening leaves it as it is");
        assert_eq!(db.get("a").unwrap(), Some(vec![1]));
        // The switch fails (a full disk in the middle of the rewrite).
        let day = SWITCH_RETRY_S;
        let failed = db.switch(t0 + day, Some(u64::MAX), |_| {
            Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                None,
            ))
        });
        assert_eq!(failed, Switch::Failed);
        assert_eq!(mode(&db), 0);
        db.put("b", &[2]).unwrap();
        assert_eq!(db.get("b").unwrap(), Some(vec![2]));
        // Not again at once, nor at the next open.
        assert_eq!(
            db.switch(t0 + day + 60, Some(u64::MAX), |_| unreachable!()),
            Switch::NotYet
        );
        drop(db);
        let db = Db::open(&path).unwrap();
        assert_eq!(
            db.switch(t0 + day + 120, Some(u64::MAX), |_| unreachable!()),
            Switch::NotYet
        );
        assert_eq!(db.tidy(1).unwrap(), 0, "tidy does not try again either");
        assert_eq!(mode(&db), 0);
        // A day later it is tried again, and works.
        let done = db.switch(t0 + 2 * day, Some(u64::MAX), |c| {
            c.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; VACUUM;")
        });
        assert_eq!(done, Switch::Done);
        assert_eq!(mode(&db), 2);
        assert_eq!(db.get("b").unwrap(), Some(vec![2]));
    }

    /// With too little room for the rewrite, or free space unknown, it is not tried at all.
    #[test]
    fn no_room_means_no_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        let t0 = now_s();
        // A switch failed a minute ago, so opening leaves the file as it is.
        old_database(&path, Some(t0 - 60));
        let db = Db::open(&path).unwrap();
        assert_eq!(
            db.switch(t0 + SWITCH_RETRY_S, Some(1 << 20), |_| unreachable!()),
            Switch::NoRoom
        );
        assert_eq!(
            db.switch(t0 + 2 * SWITCH_RETRY_S, None, |_| unreachable!()),
            Switch::NoRoom
        );
        // On this machine there is room, and the real query finds it.
        assert!(fs4::available_space(dir.path()).unwrap() > 0);
    }

    /// Review finding: the probe file of an earlier build stays behind when the app is killed
    /// while it writes; opening removes it.
    #[test]
    fn a_stale_probe_file_is_removed_at_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite");
        std::fs::write(dir.path().join("t.sqlite.room"), vec![0u8; 4096]).unwrap();
        drop(Db::open(&path).unwrap());
        assert!(!dir.path().join("t.sqlite.room").exists());
    }

    /// Review finding: `tidy` runs right after `position.set`, before the next stroke; it only
    /// gives free pages back and never rewrites the database.
    #[test]
    fn tidy_never_rewrites_an_old_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        // A switch failed a minute ago, so opening leaves the file as it is.
        let failed = (now_s() - 60).to_le_bytes().to_vec();
        old_database(&path, Some(now_s() - 60));
        let db = Db::open(&path).unwrap();
        assert_eq!(db.tidy(1).unwrap(), 0);
        let mode: i64 = db
            .with_conn(|c| c.query_row("PRAGMA auto_vacuum", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(mode, 0);
        assert_eq!(
            db.get(SWITCH_TRIED).unwrap(),
            Some(failed),
            "not even tried"
        );
    }

    #[test]
    fn free_pages_go_back_to_the_file_system() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.sqlite");
        let db = Db::open(&path).unwrap();
        let auto: i64 = db
            .with_conn(|c| c.query_row("PRAGMA auto_vacuum", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(auto, 2, "incremental");
        db.with_conn(|c| {
            c.execute_batch("CREATE TABLE big(b BLOB)")?;
            for _ in 0..200 {
                c.execute("INSERT INTO big VALUES (zeroblob(16384))", [])?;
            }
            c.execute_batch("DELETE FROM big; PRAGMA wal_checkpoint(TRUNCATE);")
        })
        .unwrap();
        let pages = |db: &Db| -> u32 {
            db.with_conn(|c| c.query_row("PRAGMA page_count", [], |r| r.get(0)))
                .unwrap()
        };
        let before = pages(&db);
        assert_eq!(
            db.tidy(u32::MAX).unwrap(),
            0,
            "below the threshold nothing happens"
        );
        let freed = db.tidy(16).unwrap();
        assert!(freed > 500, "{freed}");
        assert!(pages(&db) + 500 < before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_settings_round_trip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get("ui.lang").unwrap(), None);
        db.put("ui.lang", b"de").unwrap();
        db.put("ui.lang", b"en").unwrap();
        assert_eq!(db.get("ui.lang").unwrap().as_deref(), Some(&b"en"[..]));
        db.delete("ui.lang").unwrap();
        assert_eq!(db.get("ui.lang").unwrap(), None);
    }

    #[test]
    fn a_file_database_uses_wal_and_full_sync() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let db = Db::open(&path).unwrap();
        let (mode, sync): (String, i64) = db
            .with_conn(|c| {
                let mode = c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
                let sync = c.query_row("PRAGMA synchronous", [], |r| r.get(0))?;
                Ok((mode, sync))
            })
            .unwrap();
        assert_eq!(mode, "wal");
        assert_eq!(sync, 2, "FULL");
        db.put("k", b"v").unwrap();
        drop(db);
        let again = Db::open(&path).unwrap();
        assert_eq!(again.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(again.get("k").unwrap().as_deref(), Some(&b"v"[..]));
    }

    /// A database this build made has exactly the expected schema, and views and triggers in
    /// it never call untrusted functions.
    #[test]
    fn the_schema_is_what_the_migrations_make() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("library.sqlite")).unwrap();
        let found = db.schema_objects().unwrap();
        assert_eq!(found, expected_schema(SCHEMA_VERSION).unwrap());
        assert!(found.iter().any(|o| o.0 == "table" && o.1 == "updates"));
        assert!(expected_schema(SCHEMA_VERSION + 1).is_err());
        let trusted: i64 = db
            .with_conn(|c| c.query_row("PRAGMA trusted_schema", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(trusted, 0);
        db.with_conn(|c| {
            c.execute_batch("CREATE TRIGGER t AFTER INSERT ON meta BEGIN SELECT 1; END;")
        })
        .unwrap();
        assert_ne!(
            db.schema_objects().unwrap(),
            expected_schema(SCHEMA_VERSION).unwrap()
        );
    }

    #[test]
    fn one_process_per_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let first = Db::open(&path).unwrap();
        assert!(matches!(Db::open(&path), Err(StoreError::Locked)));
        drop(first);
        assert!(Db::open(&path).is_ok());
    }

    #[test]
    fn refuses_a_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        drop(Db::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA user_version = {}", SCHEMA_VERSION + 1))
            .unwrap();
        drop(conn);
        assert!(matches!(Db::open(&path), Err(StoreError::TooNew { .. })));
    }
}
