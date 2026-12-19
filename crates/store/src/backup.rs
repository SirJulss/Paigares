//! The storage half of `paigares backup`, `verify` and `restore` (plan "Datenmodell und
//! Speicher", Backup; architecture §5.6): a consistent copy of a live database, file copies that
//! hash what they write, the list of blob files, and the lock check of a data directory. The
//! core puts them together (`paigares_core::backup`).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use paigares_model::Hash;
use rusqlite::{Connection, OpenFlags};

use crate::StoreError;
use crate::db::{SCHEMA_VERSION, private, user_version};

pub use crate::blob::create_private_dir;

/// Copies the database at `src` into the new file `dst` while other connections may write to
/// it: `VACUUM INTO` reads one snapshot, so the copy holds every transaction committed before
/// it started and none after (never a plain copy of a WAL database, whose last commits may
/// still be in the log). The copy uses a rollback journal, so it opens read-only without side
/// files, is synced to disk and is the owner's alone (0600 on Unix). Answers the schema version.
///
/// `src` must exist; it is never created. A database written by a newer Paigares is refused
/// with [`StoreError::TooNew`].
pub fn snapshot_into(src: &Path, dst: &Path) -> Result<u32, StoreError> {
    if !src.symlink_metadata()?.is_file() {
        return Err(
            io::Error::new(io::ErrorKind::InvalidInput, "the database is not a file").into(),
        );
    }
    let conn = Connection::open_with_flags(
        src,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(5))?;
    let schema = user_version(&conn)?;
    if schema > SCHEMA_VERSION {
        return Err(StoreError::TooNew {
            found: schema,
            known: SCHEMA_VERSION,
        });
    }
    // `VACUUM INTO` takes an empty file: created here, so it is private from the start.
    drop(private(dst)?);
    let target = dst.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "the backup path is not UTF-8")
    })?;
    conn.execute("VACUUM INTO ?1", [target])?;
    drop(conn);
    let out = Connection::open_with_flags(dst, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let mode: String = out.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("delete") {
        return Err(StoreError::NoWal(mode));
    }
    drop(out);
    // SQLite does not sync the output of `VACUUM INTO`. Windows flushes a file only through a
    // handle that may write to it.
    File::options().write(true).open(dst)?.sync_all()?;
    Ok(schema)
}

/// Opens a regular file for reading without following a link or waiting on a pipe: on Unix
/// with `O_NOFOLLOW | O_NONBLOCK`, then checks the open file itself, so nothing swapped in after
/// a look is followed or blocks (ADR-0044; the same as `paigares_import_v03::source`, which the
/// crate graph does not let the store use). Anything that is not a regular file is
/// [`io::ErrorKind::InvalidInput`].
pub fn open_regular(path: &Path) -> io::Result<File> {
    let not_regular = || io::Error::new(io::ErrorKind::InvalidInput, "not a regular file");
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(not(unix))]
    {
        if !path.symlink_metadata()?.is_file() {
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
    if !file.metadata()?.is_file() {
        return Err(not_regular());
    }
    Ok(file)
}

/// Streams `src` into `sink`, hashing it on the way.
fn pump(
    mut src: impl Read,
    mut sink: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(Hash, u64)> {
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut size = 0u64;
    loop {
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buf[..n]);
        sink(&buf[..n])?;
        size += n as u64;
    }
    Ok((hasher.finalize().into(), size))
}

/// The BLAKE3 hash and size of a regular file. Links and other kinds of file are refused
/// ([`io::ErrorKind::InvalidInput`]).
pub fn hash_file(path: &Path) -> io::Result<(Hash, u64)> {
    pump(open_regular(path)?, |_| Ok(()))
}

/// Copies the regular file `src` to the new file `dst` (owner-only on Unix), syncs it and
/// answers the hash and size of the bytes written. `dst` must not exist.
pub fn copy_file(src: &Path, dst: &Path) -> io::Result<(Hash, u64)> {
    let input = open_regular(src)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(dst)?;
    let result = pump(input, |chunk| out.write_all(chunk))?;
    out.sync_all()?;
    Ok(result)
}

/// Writes `bytes` to the new file `path` (owner-only on Unix) and syncs it.
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(path)?;
    out.write_all(bytes)?;
    out.sync_all()
}

/// Makes the entries of `dir` durable (a rename into it, a new file). Only Unix syncs a
/// directory: Windows cannot open one as a file (`File::open` answers "Access is denied") and
/// has no call that syncs a directory's entries, so there it does nothing.
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

/// Every blob file under the blob directory `root` ([`crate::FsBlobStore`]): the hash its name
/// gives and its path, sorted by hash. Only `<2 hex digits>/<64 hex digits>` with the same first
/// two digits counts; `.tmp/`, links and anything else are skipped. A missing `root` has none.
pub fn blob_files(root: &Path) -> io::Result<Vec<(Hash, PathBuf)>> {
    let mut out = Vec::new();
    let dirs = match fs::read_dir(root) {
        Ok(d) => d,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for dir in dirs {
        let dir = dir?;
        let prefix = dir.file_name();
        let Some(prefix) = prefix.to_str() else {
            continue;
        };
        if prefix.len() != 2 || !dir.file_type()?.is_dir() {
            continue;
        }
        for file in fs::read_dir(dir.path())? {
            let file = file?;
            let name = file.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Ok(hash) = Hash::parse(name) else {
                continue;
            };
            if hash.to_string() != name || !name.starts_with(prefix) || !file.file_type()?.is_file()
            {
                continue;
            }
            out.push((hash, file.path()));
        }
    }
    out.sort_unstable_by_key(|(h, _)| *h.as_bytes());
    Ok(out)
}

/// Whether the database at `db` is open in a process ([`crate::Db::open`] holds `<db>.lock`).
/// When it is not and the lock file exists, answers the file with the lock held: nobody can open
/// the database until it is dropped. A missing lock file means the database was never opened.
pub fn hold_lock(db: &Path) -> Result<Option<File>, StoreError> {
    let mut path = db.as_os_str().to_owned();
    path.push(".lock");
    let path = PathBuf::from(path);
    match path.symlink_metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the lock file is not a regular file",
            )
            .into());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    }
    let file = File::options().write(true).open(&path)?;
    if file.try_lock().is_err() {
        return Err(StoreError::Locked);
    }
    Ok(Some(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Db;
    use crate::DeviceKv;

    #[test]
    fn a_snapshot_holds_what_was_committed_and_opens_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("library.sqlite");
        let db = Db::open(&src).unwrap();
        db.put("k", b"v").unwrap();
        let dst = dir.path().join("copy.sqlite");
        assert_eq!(snapshot_into(&src, &dst).unwrap(), SCHEMA_VERSION);
        // The live database stays open and usable.
        db.put("k2", b"w").unwrap();
        let copy = Db::open_read_only(&dst).unwrap();
        assert_eq!(copy.get("k").unwrap().as_deref(), Some(&b"v"[..]));
        assert_eq!(copy.get("k2").unwrap(), None);
        assert_eq!(copy.integrity_check().unwrap(), vec!["ok".to_owned()]);
        assert!(!dir.path().join("copy.sqlite-wal").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&dst).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn a_missing_database_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("library.sqlite");
        assert!(snapshot_into(&src, &dir.path().join("copy.sqlite")).is_err());
        assert!(!src.exists());
    }

    #[test]
    fn a_held_lock_means_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        assert!(hold_lock(&path).unwrap().is_none(), "never opened");
        let db = Db::open(&path).unwrap();
        assert!(matches!(hold_lock(&path), Err(StoreError::Locked)));
        drop(db);
        let held = hold_lock(&path).unwrap();
        assert!(held.is_some());
        assert!(matches!(Db::open(&path), Err(StoreError::Locked)));
    }

    #[cfg(unix)]
    #[test]
    fn blob_files_skips_what_is_not_a_blob() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::FsBlobStore::open(dir.path()).unwrap();
        use crate::BlobStore;
        let a = store.put(None, &mut &b"a"[..]).unwrap().hash;
        let b = store.put(None, &mut &b"b"[..]).unwrap().hash;
        fs::write(dir.path().join(".tmp").join("1-0"), b"half").unwrap();
        fs::write(dir.path().join("stray"), b"x").unwrap();
        let hex = Hash::of(b"c").to_string();
        let wrong_dir = dir
            .path()
            .join(if hex.starts_with("00") { "01" } else { "00" });
        fs::create_dir(&wrong_dir).unwrap();
        fs::write(wrong_dir.join(&hex), b"c").unwrap();
        // A link named like a blob is not one.
        fs::create_dir_all(dir.path().join(&hex[..2])).unwrap();
        std::os::unix::fs::symlink(store.path(&a), dir.path().join(&hex[..2]).join(&hex)).unwrap();
        let mut want = vec![a, b];
        want.sort_unstable_by_key(|h| *h.as_bytes());
        let found: Vec<Hash> = blob_files(dir.path())
            .unwrap()
            .into_iter()
            .map(|(h, _)| h)
            .collect();
        assert_eq!(found, want);
        assert!(blob_files(&dir.path().join("none")).unwrap().is_empty());
    }
}
