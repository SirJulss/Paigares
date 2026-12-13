//! The SQLite database of a replica: connection setup, migrations and device settings.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

use crate::{DeviceKv, StoreError};

/// Forward migrations; entry `i` moves `user_version` from `i` to `i + 1`. Later milestones add
/// the document, update, blob, search, derived and job tables of architecture §5.1.
const MIGRATIONS: &[&str] = &[
    // 1: replica metadata (schema, instance id, device id) and device-local settings.
    "CREATE TABLE meta(k TEXT PRIMARY KEY, v BLOB);
     CREATE TABLE device_kv(k TEXT PRIMARY KEY, v BLOB);",
];

/// The newest schema version this build knows.
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// A replica's SQLite database.
#[derive(Debug)]
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Opens or creates the database file and migrates it to the current schema.
    pub fn open(path: &Path) -> Result<Db, StoreError> {
        let conn = Connection::open(path)?;
        // WAL survives kill -9; FULL also survives power loss (plan: synchronous=FULL).
        let mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::NoWal(mode));
        }
        Db::init(conn)
    }

    /// An in-memory database, for tests and throwaway replicas.
    pub fn open_in_memory() -> Result<Db, StoreError> {
        Db::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Db, StoreError> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")?;
        migrate(&conn)?;
        Ok(Db {
            conn: Mutex::new(conn),
        })
    }

    /// The connection. A panic while it was held cannot leave a half-applied transaction behind
    /// (SQLite rolls back), so a poisoned lock is safe to reuse.
    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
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

fn user_version(conn: &Connection) -> Result<u32, StoreError> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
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
