//! `paigares backup`, `verify` and `restore` (plan "Datenmodell und Speicher", Backup;
//! architecture §5.6). The layout and the reports are in [`paigares_model::backup`]; the storage
//! pieces (the `VACUUM INTO` copy, hashing copies, the blob list, the lock check, the schema) in
//! [`paigares_store::backup`].
//!
//! - **Backup** works while the app or the server writes: the database is copied with
//!   `VACUUM INTO`, which reads one consistent snapshot, and the blobs after it. Blobs are
//!   written before any document refers to them and nothing removes a blob yet, so every blob
//!   the snapshot refers to is there when the blobs are copied (a future blob collector must
//!   keep what a running backup may still copy). Everything goes into a hidden directory beside
//!   the target (`.<name>.partial-…`, marked as ours, locked by a file beside it), the
//!   manifest last, and only then is the directory renamed to the target: a backup that was
//!   killed never has the target's name nor a manifest. A failed run removes its own hidden
//!   directory; the next backup into the same parent removes what killed runs left ([`sweep`]).
//!   That relies on file locks: on an NFS or SMB share whose locks are unreliable it is not
//!   safe, so back up to a local disk.
//! - **Verify** reads the backup and changes nothing: the manifest, every file's size and BLAKE3
//!   hash, the database's schema (exactly what this build's migrations create: no extra or
//!   different table, index, trigger or view, checked before anything else is read, and with
//!   `trusted_schema=OFF`), SQLite's `integrity_check`, every document (loaded and checked like
//!   the core loads it), and every blob a page refers to as its background.
//! - **Restore** treats the backup as untrusted: it may sit on a share someone else can write.
//!   It refuses a data directory that is in use (a writer holds its lock, [`lock_data_dir`];
//!   the restore then holds it alone, and a lock beside the directory, to the end) or that is
//!   not empty, unless `replace`, and `replace` only moves an empty
//!   directory or a Paigares data directory aside, never deleting it. It reads the manifest
//!   once, copies the files that manifest names (only paths a backup can hold) into a hidden
//!   directory beside the data directory, and checks that copy, the one it will use, with the
//!   same manifest. It opens the copy once (the database migrates and switches to WAL), marks it
//!   complete, moves the earlier directory aside and renames the copy into place.
//! - **A restore that stops between those two renames** leaves no data directory but a complete,
//!   marked copy beside it. [`finish_restore`] (run by the next restore and by
//!   [`Core::open`](crate::Core::open) before it would create an empty library) renames that copy
//!   into place. Without a complete mark nothing is renamed: the earlier directory was never
//!   moved.
//!
//! A restored device or server needs nothing more for sync: Loro peer ids are random per run,
//! so no counter is reused, and the hub ([`crate::HubCore`]) draws a new epoch every time it
//! opens, so devices list again from the start and send what the restored hub lacks.
//! [`crate::HubCore::open_dir`] runs [`finish_restore`] like [`Core::open`].

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use paigares_doc::loro::LoroDoc;
use paigares_doc::validate::check_doc;
use paigares_doc::{DocKind, page};
use paigares_model::backup::{
    BackupCreate, BackupReport, BackupRestore, BackupVerify, Defect, DefectKind, FORMAT,
    MANIFEST_FILE, Manifest, ManifestFile, RestoreReport, VerifyReport,
};
use paigares_model::{ApiError, CoreRole, ErrorCode, Hash};
use paigares_store::backup::{
    blob_files, copy_file, create_private_dir, hash_file, hold_lock, open_regular, snapshot_into,
    sync_dir, write_file,
};
use paigares_store::{Db, SCHEMA_VERSION, StoreError, expected_schema};
use serde::{Deserialize, Serialize};

use crate::engine::{fail, internal};
use crate::{Core, DATABASE_FILE};

/// The server's identity file in its data directory (`paigares_server::instance::FILE`).
pub const INSTANCE_FILE: &str = "instance-id";

/// The database of the home server in its data directory (architecture §5.1).
pub const HUB_DATABASE_FILE: &str = crate::hub::HUB_DATABASE_FILE;

/// The databases a data directory can hold: a device's, a hub's.
const DATABASES: [&str; 2] = [DATABASE_FILE, HUB_DATABASE_FILE];

/// The blob directory beside the database.
const BLOBS: &str = "blobs";

/// The largest manifest read: about 300,000 files.
const MANIFEST_MAX: u64 = 64 << 20;

/// Marks a hidden directory of a backup or restore run as ours.
const TEMP_MARK: &str = ".paigares-temp";

/// Ends the name of a run's lock file, beside its hidden directory ([`Hidden`]).
const LOCK_SUFFIX: &str = ".lock";

/// The lock file in a data directory. Every writer holds it shared while it writes: the core of
/// the app, the server and the importer ([`Core::open`], [`crate::HubCore::open_dir`]) and a
/// backup ([`lock_data_dir`]). A restore holds it alone.
const DATA_LOCK: &str = ".paigares-lock";

/// Ends the name of the lock a restore holds beside the data directory it replaces
/// (`.<name>.restoring`).
const GATE_SUFFIX: &str = ".restoring";

/// Marks a restored copy as complete and checked ([`RestoreMark`]).
const RESTORE_MARK: &str = ".paigares-restore";

fn io_error(e: io::Error) -> ApiError {
    if e.kind() == io::ErrorKind::StorageFull {
        ApiError::new(ErrorCode::StorageFull)
    } else {
        internal(e)
    }
}

fn store_error(e: StoreError) -> ApiError {
    if e.is_full() {
        ApiError::new(ErrorCode::StorageFull)
    } else {
        internal(e)
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The relative path of a blob in a backup and in a data directory, with `/`.
fn blob_path(hash: &Hash) -> String {
    let hex = hash.to_string();
    format!("{BLOBS}/{}/{hex}", &hex[..2])
}

/// The path of `rel` (with `/`) under `dir`. Only for paths [`valid_path`] accepted.
fn under(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(dir.to_path_buf(), |p, part| p.join(part))
}

fn parent_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn file_name(path: &Path) -> Result<&str, ApiError> {
    path.file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| fail(ErrorCode::BadRequest, "error.backup_path"))
}

/// A hidden directory of this run beside a target, marked as ours, and the run's lock.
///
/// The lock is a file beside the directory (`<dir>.lock`), never in it: Windows refuses to
/// rename a directory while a file in it is open, and the run keeps its lock across the rename.
struct Hidden {
    dir: PathBuf,
    lock_path: PathBuf,
    lock: File,
}

impl Hidden {
    /// Ends the run: the lock file goes, then the lock. While the directory is still there (a
    /// copy a failed restore leaves, a removal that failed) the lock file stays, free, so a
    /// later [`sweep`] finds the directory. Not a `Drop`: a killed run leaves both, and the
    /// next run's sweep knows it by its free lock.
    fn release(self) {
        if self
            .dir
            .symlink_metadata()
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            let _ = fs::remove_file(&self.lock_path);
        }
        drop(self.lock);
    }
}

/// The lock file of the hidden directory `dir`.
fn lock_of(dir: &Path) -> PathBuf {
    let mut path = dir.as_os_str().to_owned();
    path.push(LOCK_SUFFIX);
    PathBuf::from(path)
}

/// Creates the hidden directory `.<name>.<tag>-<pid>-<ms>-<n>` beside `path` (owner-only on Unix)
/// with its mark, and its lock file beside it, locked for the run. It fails if either exists, so
/// two runs never share one. The lock file is made and locked under `.<name>.new-<tag>-…`, which
/// no sweep looks at, and renamed only then (an open file can be renamed on every system): a
/// sweep never sees it free while the run goes on.
fn hidden_beside(path: &Path, tag: &str) -> Result<Hidden, ApiError> {
    let name = file_name(path)?;
    let parent = parent_of(path);
    if !parent.is_dir() {
        return Err(fail(ErrorCode::NotFound, "error.backup_parent_missing"));
    }
    // The counter keeps two runs of one process in the same millisecond apart.
    static RUNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let run = format!("{}-{}-{n}", std::process::id(), now_ms());
    let fresh = parent.join(format!(".{name}.new-{tag}-{run}{LOCK_SUFFIX}"));
    let dir = parent.join(format!(".{name}.{tag}-{run}"));
    let lock_path = lock_of(&dir);
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(&fresh).map_err(io_error)?;
    let locked = (|| {
        lock.try_lock().map_err(io::Error::other)?;
        if dir.symlink_metadata().is_ok() || lock_path.symlink_metadata().is_ok() {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        fs::rename(&fresh, &lock_path)
    })();
    if let Err(e) = locked {
        let _ = fs::remove_file(&fresh);
        return Err(io_error(e));
    }
    let hidden = Hidden {
        dir,
        lock_path,
        lock,
    };
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(&hidden.dir) {
        // Whatever is under that name is not ours: the lock file goes either way.
        let _ = fs::remove_file(&hidden.lock_path);
        return Err(io_error(e));
    }
    if let Err(e) = write_file(&hidden.dir.join(TEMP_MARK), b"") {
        let _ = fs::remove_dir_all(&hidden.dir);
        hidden.release();
        return Err(io_error(e));
    }
    Ok(hidden)
}

/// The target name in `.<target>.<tag>-<pid>-<ms>-<n>`, the only form in which
/// [`hidden_beside`] names a run's directory; `None` for any other name.
fn run_target<'a>(name: &'a str, tag: &str) -> Option<&'a str> {
    let rest = name.strip_prefix('.')?;
    let marker = format!(".{tag}-");
    let at = rest.rfind(&marker)?;
    let run = &rest[at + marker.len()..];
    let numbers = run.split('-').count() == 3
        && run
            .split('-')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (at > 0 && numbers).then(|| &rest[..at])
}

/// Removes what stopped runs left in `parent`, for run directory names that pass `ours`:
/// - a directory whose lock file is free (marked or not: a run killed before its mark), and
///   the lock file after it;
/// - a marked directory without a lock file (a run that ended and left it);
/// - a free lock file whose directory is gone.
///
/// A run holds its lock file from before its directory exists until after it is gone, so none
/// of these is a running one. Anything else stays: a held lock, a directory with neither mark
/// nor lock file, any other name.
fn sweep(parent: &Path, ours: impl Fn(&str) -> bool) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let mut runs = BTreeSet::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let base = name.strip_suffix(LOCK_SUFFIX).unwrap_or(&name);
        if ours(base) {
            runs.insert(base.to_owned());
        }
    }
    for base in runs {
        let dir = parent.join(&base);
        let lock_path = lock_of(&dir);
        let lock = match open_regular(&lock_path) {
            Ok(lock) => {
                if lock.try_lock().is_err() {
                    continue;
                }
                Some(lock)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => continue,
        };
        match dir.symlink_metadata() {
            Ok(m) if m.is_dir() => {
                let marked = dir
                    .join(TEMP_MARK)
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file());
                if (lock.is_none() && !marked) || fs::remove_dir_all(&dir).is_err() {
                    continue;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => continue,
        }
        if lock.is_some() {
            let _ = fs::remove_file(&lock_path);
        }
    }
}

/// The lock a restore holds beside the data directory `data` while it replaces it. Beside,
/// because on Windows the restore lets go of the lock inside ([`DATA_LOCK`]) before it can move
/// the directory aside.
fn gate_of(data: &Path) -> Result<PathBuf, ApiError> {
    Ok(parent_of(data).join(format!(".{}{GATE_SUFFIX}", file_name(data)?)))
}

/// Opens the lock file at `path`, creating it owner-only.
fn lock_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn restore_running() -> ApiError {
    fail(ErrorCode::Conflict, "error.restore_running")
}

/// Fails with `error.restore_running` while a restore holds the lock beside `data`.
fn check_gate(data: &Path) -> Result<(), ApiError> {
    match open_regular(&gate_of(data)?) {
        Ok(gate) => match gate.try_lock_shared() {
            Ok(()) => Ok(()),
            Err(fs::TryLockError::WouldBlock) => Err(restore_running()),
            Err(fs::TryLockError::Error(e)) => Err(io_error(e)),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_error(e)),
    }
}

/// Takes the data directory lock of a writer ([`DATA_LOCK`], shared) in the existing directory
/// `dir`, before anything is written; held as long as the answer lives. Fails with
/// `error.restore_running` while a restore replaces `dir`.
pub(crate) fn lock_data_dir(dir: &Path) -> Result<File, ApiError> {
    let lock = lock_file(&dir.join(DATA_LOCK)).map_err(io_error)?;
    match lock.try_lock_shared() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Err(restore_running()),
        Err(fs::TryLockError::Error(e)) => return Err(io_error(e)),
    }
    // After the lock: a restore takes the lock beside before it lets go of the one inside, so a
    // writer that got the inner one in between sees it here.
    check_gate(dir)?;
    Ok(lock)
}

/// Takes the data directory lock at `path` alone, for a restore; `error.restore_in_use` while a
/// writer holds it.
fn lock_alone(path: &Path) -> Result<File, ApiError> {
    let lock = lock_file(path).map_err(io_error)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(fs::TryLockError::WouldBlock) => Err(fail(ErrorCode::Conflict, "error.restore_in_use")),
        Err(fs::TryLockError::Error(e)) => Err(io_error(e)),
    }
}

/// The lock a restore holds beside the data directory; it goes when the restore ends.
struct Gate {
    path: PathBuf,
    _lock: File,
}

impl Drop for Gate {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Where a backup run is; tests stop it at each step as a kill would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Database,
    Instance,
    Blob(usize),
    Manifest,
    Rename,
}

/// Takes a backup ([`BackupCreate`]).
pub fn backup(req: &BackupCreate) -> Result<BackupReport, ApiError> {
    backup_with(req, &mut |_| {})
}

pub(crate) fn backup_with(
    req: &BackupCreate,
    step: &mut dyn FnMut(Step),
) -> Result<BackupReport, ApiError> {
    let data = Path::new(&req.data);
    let target = Path::new(&req.target);
    let databases: Vec<&str> = DATABASES
        .into_iter()
        .filter(|name| {
            data.join(name)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file())
        })
        .collect();
    if databases.is_empty() {
        return Err(fail(ErrorCode::NotFound, "error.backup_no_database"));
    }
    if target.symlink_metadata().is_ok() {
        return Err(fail(ErrorCode::Conflict, "error.backup_target_exists"));
    }
    file_name(target)?;
    // Held while the data directory is read: no restore moves it meanwhile.
    let _data_lock = lock_data_dir(data)?;
    // Leftovers of every target: a running backup holds its lock file.
    sweep(&parent_of(target), |n| run_target(n, "partial").is_some());
    let partial = hidden_beside(target, "partial")?;
    let report = match fill(data, &partial.dir, &databases, step) {
        Ok(report) => report,
        Err(e) => {
            // Our own hidden directory, never the data.
            let _ = fs::remove_dir_all(&partial.dir);
            partial.release();
            return Err(e);
        }
    };
    step(Step::Rename);
    if let Err(e) = fs::rename(&partial.dir, target) {
        let _ = fs::remove_dir_all(&partial.dir);
        partial.release();
        return Err(io_error(e));
    }
    // Under the target's name no sweep looks for it any more; the mark is not in the manifest.
    let _ = fs::remove_file(target.join(TEMP_MARK));
    partial.release();
    sync_dir(&parent_of(target)).map_err(io_error)?;
    Ok(report)
}

/// Writes the backup into `dir`: databases, identity, blobs, then the manifest.
fn fill(
    data: &Path,
    dir: &Path,
    databases: &[&str],
    step: &mut dyn FnMut(Step),
) -> Result<BackupReport, ApiError> {
    let mut report = BackupReport::default();
    let mut files = Vec::new();
    let add = |files: &mut Vec<ManifestFile>, path: String, size: u64, blake3: Hash| {
        files.push(ManifestFile { path, size, blake3 });
    };
    let mut schema = 0;
    for name in databases {
        step(Step::Database);
        let dst = dir.join(name);
        schema = snapshot_into(&data.join(name), &dst).map_err(store_error)?;
        let (hash, size) = hash_file(&dst).map_err(io_error)?;
        add(&mut files, (*name).to_owned(), size, hash);
    }
    let instance = data.join(INSTANCE_FILE);
    if instance.symlink_metadata().is_ok_and(|m| m.is_file()) {
        step(Step::Instance);
        let (hash, size) = copy_file(&instance, &dir.join(INSTANCE_FILE)).map_err(io_error)?;
        add(&mut files, INSTANCE_FILE.to_owned(), size, hash);
    }
    // After the databases: see the module documentation.
    let blobs = blob_files(&data.join(BLOBS)).map_err(io_error)?;
    let mut dirs = BTreeSet::new();
    let mut blob_count = 0;
    for (i, (name, src)) in blobs.iter().enumerate() {
        step(Step::Blob(i));
        let rel = blob_path(name);
        let dst = under(dir, &rel);
        if let Some(parent) = dst.parent()
            && dirs.insert(parent.to_path_buf())
        {
            create_private_dir(parent).map_err(io_error)?;
        }
        let (hash, size) = copy_file(src, &dst).map_err(io_error)?;
        if hash != *name {
            report.defects.push(Defect {
                blob: Some(*name),
                ..Defect::new(DefectKind::FileHash).at(rel.clone())
            });
        }
        // The manifest keeps the name's hash, so `verify` finds the damage too.
        add(&mut files, rel, size, *name);
        blob_count += 1;
    }
    report.blobs = blob_count;
    report.schema = schema;
    report.files = u32::try_from(files.len()).unwrap_or(u32::MAX);
    report.bytes = files.iter().map(|f| f.size).sum();
    step(Step::Manifest);
    let manifest = Manifest {
        format: FORMAT,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        created_ms: now_ms(),
        schema,
        databases: databases.iter().map(|s| (*s).to_owned()).collect(),
        files,
    };
    let json = serde_json::to_vec_pretty(&manifest).map_err(internal)?;
    write_file(&dir.join(MANIFEST_FILE), &json).map_err(io_error)?;
    for d in &dirs {
        sync_dir(d).map_err(io_error)?;
    }
    if !dirs.is_empty() {
        sync_dir(&dir.join(BLOBS)).map_err(io_error)?;
    }
    sync_dir(dir).map_err(io_error)?;
    Ok(report)
}

/// Reads and parses the manifest, or names why it cannot. It is read through
/// [`open_regular`]: no link is followed and no pipe waited on.
fn read_manifest(dir: &Path) -> Result<Manifest, DefectKind> {
    let file = open_regular(&dir.join(MANIFEST_FILE)).map_err(|_| DefectKind::ManifestMissing)?;
    let mut bytes = Vec::new();
    file.take(MANIFEST_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| DefectKind::ManifestUnreadable)?;
    if bytes.len() as u64 > MANIFEST_MAX {
        return Err(DefectKind::ManifestUnreadable);
    }
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|_| DefectKind::ManifestUnreadable)?;
    if manifest.format != FORMAT {
        return Err(DefectKind::FormatUnknown);
    }
    if manifest.databases.is_empty() {
        return Err(DefectKind::ManifestUnreadable);
    }
    Ok(manifest)
}

/// Whether `path` is one a backup holds, and for a blob the hash its name gives. Nothing else
/// is ever read from or written to: no `..`, no absolute path, no other file name.
fn valid_path(path: &str, databases: &[String]) -> Option<Option<Hash>> {
    if path == INSTANCE_FILE || (DATABASES.contains(&path) && databases.iter().any(|d| d == path)) {
        return Some(None);
    }
    let mut parts = path.split('/');
    let (Some(BLOBS), Some(prefix), Some(name), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let hash = Hash::parse(name).ok()?;
    (hash.to_string() == name && prefix.len() == 2 && name.starts_with(prefix))
        .then_some(Some(hash))
}

/// Checks a backup ([`BackupVerify`]). Answers an error only when it cannot run (the backup
/// directory is missing); every defect is in the report.
pub fn verify(req: &BackupVerify) -> Result<VerifyReport, ApiError> {
    let dir = Path::new(&req.backup);
    if !dir.is_dir() {
        return Err(fail(ErrorCode::NotFound, "error.backup_not_found"));
    }
    match read_manifest(dir) {
        Ok(manifest) => verify_with(dir, &manifest),
        Err(kind) => Ok(VerifyReport {
            defects: vec![Defect::new(kind).at(MANIFEST_FILE)],
            ..VerifyReport::default()
        }),
    }
}

/// Checks the files in `dir` against `manifest`, which was read once by the caller.
fn verify_with(dir: &Path, manifest: &Manifest) -> Result<VerifyReport, ApiError> {
    let mut report = VerifyReport::default();
    if manifest.schema > SCHEMA_VERSION {
        report
            .defects
            .push(Defect::new(DefectKind::SchemaTooNew).at(MANIFEST_FILE));
        return Ok(report);
    }
    report.files = u32::try_from(manifest.files.len()).unwrap_or(u32::MAX);
    // Blobs whose file is there, whole or not.
    let mut blobs_there = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for file in &manifest.files {
        let Some(blob) = valid_path(&file.path, &manifest.databases) else {
            report
                .defects
                .push(Defect::new(DefectKind::PathInvalid).at(file.path.clone()));
            continue;
        };
        if !seen.insert(file.path.as_str()) {
            report
                .defects
                .push(Defect::new(DefectKind::PathInvalid).at(file.path.clone()));
            continue;
        }
        let at = |kind| Defect {
            blob,
            ..Defect::new(kind).at(file.path.clone())
        };
        if let Some(name) = blob {
            report.blobs += 1;
            if name != file.blake3 {
                report.defects.push(at(DefectKind::FileHash));
            }
        }
        match hash_file(&under(dir, &file.path)) {
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.kind() == io::ErrorKind::InvalidInput =>
            {
                report.defects.push(at(DefectKind::FileMissing));
            }
            Err(e) => return Err(io_error(e)),
            Ok((hash, size)) => {
                if let Some(name) = blob {
                    blobs_there.insert(name);
                }
                if size != file.size {
                    report.defects.push(at(DefectKind::FileSize));
                } else if hash != file.blake3 {
                    report.defects.push(at(DefectKind::FileHash));
                }
            }
        }
    }
    let mut databases = BTreeSet::new();
    for name in &manifest.databases {
        if !DATABASES.contains(&name.as_str()) || !databases.insert(name.as_str()) {
            report
                .defects
                .push(Defect::new(DefectKind::PathInvalid).at(name.clone()));
            continue;
        }
        if !seen.contains(name.as_str()) {
            report
                .defects
                .push(Defect::new(DefectKind::FileMissing).at(name.clone()));
            continue;
        }
        let path = dir.join(name);
        if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
            continue;
        }
        check_database(&path, name, manifest, &blobs_there, &mut report);
    }
    report.ok = report.defects.is_empty();
    Ok(report)
}

/// The schema, the integrity, the documents and their blobs of one database of a backup. The
/// schema comes first: a planted trigger or a view in place of a table is reported, and nothing
/// that could run it is read.
fn check_database(
    path: &Path,
    name: &str,
    manifest: &Manifest,
    blobs_there: &BTreeSet<Hash>,
    report: &mut VerifyReport,
) {
    let defect = |kind| Defect::new(kind).at(name.to_owned());
    let db = match Db::open_read_only(path) {
        Ok(db) => db,
        Err(StoreError::TooNew { .. }) => {
            report.defects.push(defect(DefectKind::SchemaTooNew));
            return;
        }
        Err(_) => {
            report.defects.push(defect(DefectKind::DatabaseUnreadable));
            return;
        }
    };
    let Ok(version) = db.schema_version() else {
        report.defects.push(defect(DefectKind::DatabaseUnreadable));
        return;
    };
    if version != manifest.schema {
        report.defects.push(defect(DefectKind::SchemaDiffers));
    }
    match (db.schema_objects(), expected_schema(version)) {
        (Ok(found), Ok(expected)) if found == expected => {}
        (Err(_), _) => {
            report.defects.push(defect(DefectKind::DatabaseUnreadable));
            return;
        }
        _ => {
            report.defects.push(defect(DefectKind::SchemaAltered));
            return;
        }
    }
    match db.integrity_check() {
        Ok(lines) if lines == ["ok"] => {}
        Ok(_) => report.defects.push(defect(DefectKind::DatabaseCorrupt)),
        Err(_) => {
            report.defects.push(defect(DefectKind::DatabaseUnreadable));
            return;
        }
    }
    let rows = match db.docs() {
        Ok(rows) => rows,
        Err(_) => {
            report.defects.push(defect(DefectKind::DatabaseCorrupt));
            return;
        }
    };
    // The versions noted for the sync connection (schema 4): only those that still count, a
    // row left behind by a later update is not read by anyone.
    let noted: std::collections::BTreeMap<paigares_model::DocId, Vec<u8>> = if version >= 4 {
        match db.versions() {
            Ok(rows) => rows.into_iter().collect(),
            Err(_) => {
                report.defects.push(defect(DefectKind::DatabaseCorrupt));
                return;
            }
        }
    } else {
        Default::default()
    };
    for row in rows {
        report.docs += 1;
        let at = |kind| Defect {
            doc: Some(row.id),
            ..defect(kind)
        };
        let Some(kind) = crate::native::kind_of(row.kind) else {
            report.defects.push(at(DefectKind::DocInvalid));
            continue;
        };
        let Some(doc) = load(&db, row.id) else {
            report.defects.push(at(DefectKind::DocUnreadable));
            continue;
        };
        if check_doc(&doc, Some(kind)).is_err() {
            report.defects.push(at(DefectKind::DocInvalid));
            continue;
        }
        if let Some(vv) = noted.get(&row.id)
            && paigares_sync::link::decode_vv(vv).as_ref() != Some(&doc.oplog_vv())
        {
            report.defects.push(at(DefectKind::VersionWrong));
        }
        if kind == DocKind::Page
            && let Some(bg) = page::background(&doc)
            && !blobs_there.contains(&bg.blob)
        {
            report.defects.push(Defect {
                blob: Some(bg.blob),
                ..at(DefectKind::BlobMissing)
            });
        }
    }
}

/// A stored document as the core loads it: the snapshot, then the updates, none missing.
fn load(db: &Db, id: paigares_model::DocId) -> Option<LoroDoc> {
    let stored = db.load_doc(id).ok()??;
    let doc = LoroDoc::new();
    if let Some(snapshot) = &stored.snapshot {
        doc.import(snapshot).ok()?;
    }
    if !stored.updates.is_empty() {
        let updates: Vec<Vec<u8>> = stored.updates.into_iter().map(|(_, u)| u).collect();
        let status = doc.import_batch(&updates).ok()?;
        if status.pending.is_some() {
            return None;
        }
    }
    Some(doc)
}

/// The mark of a complete, checked restore copy, waiting to be renamed into place.
#[derive(Debug, Serialize, Deserialize)]
struct RestoreMark {
    /// The data directory's name (beside the copy).
    data: String,
    /// Where the earlier data directory went, by name beside it.
    aside: Option<String>,
    /// When the copy was complete, in ms since the Unix epoch.
    at_ms: u64,
    /// The files of the copy as it stands after its one open (the databases migrated), so
    /// [`finish_restore`] checks it again before adopting it.
    manifest: Manifest,
}

/// How long a marked copy that moved no earlier directory aside (the data directory was empty
/// or missing) counts as a pending restore: later, a missing data directory means the person
/// removed it, and the copy is old.
const PENDING_MS: u64 = 24 * 60 * 60 * 1000;

/// Where a restore run is; tests fail it at each step, or stop it there as a kill would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestoreStep {
    /// The files are copied and checked.
    Checked,
    /// The copy opened.
    Opened,
    /// The copy carries its complete mark.
    Marked,
    /// The earlier directory is gone from its place (moved aside, or removed when empty).
    Cleared,
    /// The copy is in place; what follows only makes it durable.
    Renamed,
}

/// Restores a backup ([`BackupRestore`]).
pub fn restore(req: &BackupRestore) -> Result<RestoreReport, ApiError> {
    restore_with(req, &mut |_| Ok(()))
}

/// Whether a directory holds Paigares data: one of the databases or the server's identity.
fn is_data_dir(dir: &Path) -> bool {
    DATABASES
        .iter()
        .chain([INSTANCE_FILE].iter())
        .any(|name| dir.join(name).symlink_metadata().is_ok_and(|m| m.is_file()))
}

pub(crate) fn restore_with(
    req: &BackupRestore,
    step: &mut dyn FnMut(RestoreStep) -> io::Result<()>,
) -> Result<RestoreReport, ApiError> {
    let backup = Path::new(&req.backup);
    let data = Path::new(&req.data);
    let name = file_name(data)?.to_owned();
    let parent = parent_of(data);
    // A restore that stopped between its renames is finished first.
    finish_restore(data)?;

    // The cheap refusals; the locks stay held until the end.
    let mut held = Vec::new();
    let mut empty = true;
    let exists = match data.symlink_metadata() {
        Ok(m) if m.is_dir() => true,
        Ok(_) => return Err(fail(ErrorCode::Conflict, "error.restore_not_a_directory")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(io_error(e)),
    };
    let mut data_lock = None;
    if exists {
        let inner = data.join(DATA_LOCK);
        if inner.symlink_metadata().is_ok() {
            data_lock = Some(lock_alone(&inner)?);
        }
        for db in DATABASES {
            match hold_lock(&data.join(db)) {
                Ok(Some(lock)) => held.push(lock),
                Ok(None) => {}
                Err(StoreError::Locked) => {
                    return Err(fail(ErrorCode::Conflict, "error.restore_in_use"));
                }
                Err(e) => return Err(store_error(e)),
            }
        }
        empty = fs::read_dir(data).map_err(io_error)?.next().is_none();
        if !empty && !req.replace {
            return Err(fail(ErrorCode::Conflict, "error.restore_not_empty"));
        }
        if !empty && !is_data_dir(data) {
            return Err(fail(ErrorCode::Conflict, "error.restore_not_paigares"));
        }
    }
    if !backup.is_dir() {
        return Err(fail(ErrorCode::NotFound, "error.backup_not_found"));
    }
    // The manifest is read once; everything below uses this copy of it.
    let manifest = match read_manifest(backup) {
        Ok(m) => m,
        Err(kind) => {
            return Ok(RestoreReport {
                verify: VerifyReport {
                    defects: vec![Defect::new(kind).at(MANIFEST_FILE)],
                    ..VerifyReport::default()
                },
                ..RestoreReport::default()
            });
        }
    };
    if exists && !empty && data_lock.is_none() {
        data_lock = Some(lock_alone(&data.join(DATA_LOCK))?);
    }
    if let Some(lock) = data_lock {
        held.push(lock);
    }
    if !exists {
        fs::create_dir_all(&parent).map_err(io_error)?;
    }
    let gate_path = gate_of(data)?;
    let gate = lock_file(&gate_path).map_err(io_error)?;
    if gate.try_lock().is_err() {
        return Err(fail(ErrorCode::Conflict, "error.restore_in_use"));
    }
    let _gate = Gate {
        path: gate_path,
        _lock: gate,
    };
    // Copies a stopped restore left for this directory (finished ones are gone above).
    sweep(&parent, |n| run_target(n, "restore") == Some(name.as_str()));
    let staged = hidden_beside(data, "restore")?;
    let aside = (exists && !empty).then(|| aside_name(data));
    let prepared = prepare(
        backup,
        &staged.dir,
        &name,
        aside.as_deref(),
        &manifest,
        step,
    );
    let checked = match prepared {
        Ok(Ok(report)) => report,
        Ok(Err(report)) => {
            let _ = fs::remove_dir_all(&staged.dir);
            staged.release();
            return Ok(RestoreReport {
                verify: report,
                ..RestoreReport::default()
            });
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&staged.dir);
            staged.release();
            return Err(e);
        }
    };

    // The swap. Until the copy is in place every failure puts things back as they were.
    // Windows refuses to move a directory while a file in it is open, so there the earlier
    // directory's locks go just before it moves. The lock beside it stays: a writer that gets
    // in between stops at it before it writes ([`lock_data_dir`]). Elsewhere the locks inside
    // stay held to the end too.
    #[cfg(windows)]
    held.clear();
    let cleared = match &aside {
        Some(aside) => fs::rename(data, aside),
        None if exists => fs::remove_dir(data),
        None => Ok(()),
    }
    .and_then(|()| step(RestoreStep::Cleared));
    let put_back = || -> io::Result<()> {
        if data.symlink_metadata().is_ok() {
            return Ok(());
        }
        match &aside {
            Some(aside) => fs::rename(aside, data),
            None if exists => create_private_dir(data),
            None => Ok(()),
        }
    };
    if let Err(e) = cleared {
        let answer = match put_back() {
            Ok(()) => {
                let _ = fs::remove_dir_all(&staged.dir);
                Err(io_error(e))
            }
            Err(_) => Err(unfinished(&aside)),
        };
        staged.release();
        return answer;
    }
    let renamed = fs::rename(&staged.dir, data);
    if let Err(e) = renamed {
        // [`finish_restore`] in another process may have done it already.
        let done = !staged.dir.exists() && data.join(RESTORE_MARK).exists();
        if !done {
            let answer = match put_back() {
                Ok(()) => {
                    let _ = fs::remove_dir_all(&staged.dir);
                    Err(io_error(e))
                }
                Err(_) => Err(unfinished(&aside)),
            };
            staged.release();
            return answer;
        }
    }
    // Restored. A failure from here on leaves the restored directory in place.
    staged.release();
    drop(held);
    let unsynced = step(RestoreStep::Renamed)
        .and_then(|()| clear_marks(data))
        .and_then(|()| sync_dir(&parent))
        .is_err();
    Ok(RestoreReport {
        restored: true,
        verify: checked,
        moved_aside: aside.map(|p| p.to_string_lossy().into_owned()),
        unsynced,
    })
}

/// The restore stopped half way and could not put the earlier directory back: the complete copy
/// waits beside the data directory, and the next open of it finishes the restore.
fn unfinished(aside: &Option<PathBuf>) -> ApiError {
    let e = fail(ErrorCode::Internal, "error.restore_unfinished");
    match aside {
        Some(a) => e.with_param("aside", a.to_string_lossy().into_owned()),
        None => e,
    }
}

fn clear_marks(data: &Path) -> io::Result<()> {
    for mark in [RESTORE_MARK, TEMP_MARK] {
        match fs::remove_file(data.join(mark)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Copies the files `manifest` names into `dir`, checks the copy with the same manifest, opens
/// it once and marks it complete. Answers the check, or its defects when the copy is not good.
fn prepare(
    backup: &Path,
    dir: &Path,
    name: &str,
    aside: Option<&Path>,
    manifest: &Manifest,
    step: &mut dyn FnMut(RestoreStep) -> io::Result<()>,
) -> Result<Result<VerifyReport, VerifyReport>, ApiError> {
    let mut dirs = BTreeSet::new();
    let mut copied = BTreeSet::new();
    for file in &manifest.files {
        // Only paths a backup holds, each once; the check below reports the others.
        if valid_path(&file.path, &manifest.databases).is_none()
            || !copied.insert(file.path.as_str())
        {
            continue;
        }
        let dst = under(dir, &file.path);
        if let Some(parent) = dst.parent()
            && parent != dir
            && dirs.insert(parent.to_path_buf())
        {
            create_private_dir(parent).map_err(io_error)?;
        }
        match copy_file(&under(backup, &file.path), &dst) {
            Ok(_) => {}
            // Missing or not a regular file: the check names it.
            Err(e)
                if e.kind() == io::ErrorKind::NotFound
                    || e.kind() == io::ErrorKind::InvalidInput => {}
            Err(e) => return Err(io_error(e)),
        }
    }
    // What is checked is the copy this restore will use, not the backup, which may change.
    let report = verify_with(dir, manifest)?;
    if !report.ok {
        return Ok(Err(report));
    }
    step(RestoreStep::Checked).map_err(io_error)?;
    for d in dirs.iter().rev() {
        sync_dir(d).map_err(io_error)?;
    }
    // Opened once here, so the result is known to open before it replaces anything: the
    // database migrates to this build's schema and switches to WAL.
    for db in &manifest.databases {
        if db == DATABASE_FILE {
            drop(Core::open(CoreRole::Device, dir)?);
        } else if db == HUB_DATABASE_FILE {
            drop(crate::HubCore::open_dir(dir)?);
        }
    }
    step(RestoreStep::Opened).map_err(io_error)?;
    let mut opened = manifest.clone();
    opened.schema = SCHEMA_VERSION;
    for file in &mut opened.files {
        if manifest.databases.contains(&file.path) {
            let (hash, size) = hash_file(&dir.join(&file.path)).map_err(io_error)?;
            file.blake3 = hash;
            file.size = size;
        }
    }
    let mark = RestoreMark {
        data: name.to_owned(),
        aside: aside
            .and_then(|a| a.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        at_ms: now_ms(),
        manifest: opened,
    };
    let json = serde_json::to_vec(&mark).map_err(internal)?;
    write_file(&dir.join(RESTORE_MARK), &json).map_err(io_error)?;
    sync_dir(dir).map_err(io_error)?;
    step(RestoreStep::Marked).map_err(io_error)?;
    Ok(Ok(report))
}

/// `<data>.before-restore-<ms>`, with a counter if that exists.
fn aside_name(data: &Path) -> PathBuf {
    let base = format!(
        "{}.before-restore-{}",
        data.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        now_ms()
    );
    let parent = parent_of(data);
    let mut candidate = parent.join(&base);
    let mut n = 1;
    while candidate.symlink_metadata().is_ok() {
        candidate = parent.join(format!("{base}-{n}"));
        n += 1;
    }
    candidate
}

/// Finishes a restore that stopped between moving the earlier directory away and renaming the
/// checked copy into place. When `data` is missing, it looks for marked copies for it beside
/// it and adopts the newest *pending* one, after checking it again like `verify` (files,
/// schema, integrity, documents, blobs) against the manifest in its mark:
///
/// - pending means the restore had moved the earlier directory aside (that directory exists),
///   or, when there was none to move, the mark is less than [`PENDING_MS`] old;
/// - any other marked copy is stale (a restore killed before it cleared the way): it stays
///   where it is, a line on stderr names it, and nothing is adopted;
/// - a pending copy that fails the check stays where it is too, and the answer is an error, so
///   no empty library is created in its place.
///
/// When `data` exists, only the marks a restore left in it are removed. Cheap when there is
/// nothing to do: one look at `data`. [`Core::open`](crate::Core::open) runs this first.
pub fn finish_restore(data: &Path) -> Result<(), ApiError> {
    match data.symlink_metadata() {
        Ok(_) => {
            if data.join(RESTORE_MARK).symlink_metadata().is_ok() {
                clear_marks(data).map_err(io_error)?;
            }
            return Ok(());
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_error(e)),
    }
    let Some(name) = data.file_name().and_then(|n| n.to_str()) else {
        return Ok(());
    };
    // A restore that is still running puts its copy in place itself.
    check_gate(data)?;
    let parent = parent_of(data);
    let prefix = format!(".{name}.restore-");
    let Ok(entries) = fs::read_dir(&parent) else {
        return Ok(());
    };
    let now = now_ms();
    let mut best: Option<(RestoreMark, PathBuf)> = None;
    for entry in entries.flatten() {
        let Some(n) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !n.starts_with(&prefix) {
            continue;
        }
        let dir = entry.path();
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let Some(mark) = read_mark(&dir) else {
            continue;
        };
        if mark.data != name {
            continue;
        }
        let pending = match &mark.aside {
            Some(aside) => valid_name(aside) && parent.join(aside).is_dir(),
            None => now.saturating_sub(mark.at_ms) < PENDING_MS,
        };
        if !pending {
            eprintln!(
                "paigares: an old restore copy {} is not used; remove it when it is not needed",
                paigares_model::backup::escape(&dir.to_string_lossy())
            );
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| mark.at_ms > b.at_ms) {
            best = Some((mark, dir));
        }
    }
    let Some((mark, dir)) = best else {
        return Ok(());
    };
    let report = verify_with(&dir, &mark.manifest)?;
    if !report.ok {
        return Err(fail(ErrorCode::Conflict, "error.restore_copy_defective")
            .with_param("copy", dir.to_string_lossy().into_owned()));
    }
    fs::rename(&dir, data).map_err(io_error)?;
    // The lock file of the restore that made the copy, unless that restore still runs.
    let lock_path = lock_of(&dir);
    if let Ok(lock) = open_regular(&lock_path)
        && lock.try_lock().is_ok()
    {
        let _ = fs::remove_file(&lock_path);
    }
    clear_marks(data).map_err(io_error)?;
    sync_dir(&parent).map_err(io_error)?;
    Ok(())
}

/// A single file name, no path.
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}

fn read_mark(dir: &Path) -> Option<RestoreMark> {
    let file = open_regular(&dir.join(RESTORE_MARK)).ok()?;
    let mut bytes = Vec::new();
    file.take(MANIFEST_MAX + 64 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_model::ErrorCode;

    /// A backup stopped at any step, as by `kill -9` (no clean-up runs), leaves no directory
    /// under the target's name; what it left is under a hidden name and has no manifest until
    /// the last step, the rename.
    #[test]
    fn a_backup_killed_at_any_step_never_looks_complete() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        {
            let core = Core::open(CoreRole::Device, &data).unwrap();
            drop(core);
            let blobs = paigares_store::FsBlobStore::open(data.join(BLOBS)).unwrap();
            use paigares_store::BlobStore;
            for i in 0..3u8 {
                blobs.put(None, &mut &[i; 100][..]).unwrap();
            }
            std::fs::write(data.join(INSTANCE_FILE), "id\n").unwrap();
        }
        let mut steps = Vec::new();
        let target = dir.path().join("first");
        backup_with(
            &BackupCreate {
                data: data.to_string_lossy().into_owned(),
                target: target.to_string_lossy().into_owned(),
            },
            &mut |s| steps.push(s),
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                Step::Database,
                Step::Instance,
                Step::Blob(0),
                Step::Blob(1),
                Step::Blob(2),
                Step::Manifest,
                Step::Rename
            ]
        );
        for (n, stop) in steps.iter().enumerate() {
            let target = dir.path().join(format!("killed-{n}"));
            let req = BackupCreate {
                data: data.to_string_lossy().into_owned(),
                target: target.to_string_lossy().into_owned(),
            };
            let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                backup_with(&req, &mut |s| {
                    if s == *stop {
                        panic!("killed");
                    }
                })
            }));
            assert!(killed.is_err());
            assert!(!target.exists(), "stopped at {stop:?}");
            let left: Vec<PathBuf> = fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| {
                    p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(&format!(".killed-{n}.partial-"))
                        && p.is_dir()
                })
                .collect();
            assert_eq!(left.len(), 1, "stopped at {stop:?}");
            // Its lock file stays beside it, free, so the next backup's sweep can take both.
            let lock = File::open(lock_of(&left[0])).unwrap();
            lock.try_lock().unwrap();
            drop(lock);
            let report = verify(&BackupVerify {
                backup: left[0].to_string_lossy().into_owned(),
            })
            .unwrap();
            if *stop == Step::Rename {
                // Whole, but only under the hidden name.
                assert!(report.ok, "{}", report.text());
            } else {
                assert!(!left[0].join(MANIFEST_FILE).exists(), "stopped at {stop:?}");
                assert!(!report.ok);
                assert_eq!(report.defects[0].kind, DefectKind::ManifestMissing);
            }
        }
    }

    #[test]
    fn paths_a_backup_holds() {
        let dbs = vec![DATABASE_FILE.to_owned()];
        let h = Hash::of(b"x");
        assert_eq!(valid_path(DATABASE_FILE, &dbs), Some(None));
        assert_eq!(valid_path(INSTANCE_FILE, &dbs), Some(None));
        assert_eq!(valid_path(&blob_path(&h), &dbs), Some(Some(h)));
        for bad in [
            HUB_DATABASE_FILE,
            "../library.sqlite",
            "/etc/passwd",
            "blobs/../../x",
            "blobs/zz/00",
            "manifest.json",
            "",
        ] {
            assert_eq!(valid_path(bad, &dbs), None, "{bad}");
        }
        let hex = h.to_string();
        let other = if hex.starts_with("00") { "01" } else { "00" };
        assert_eq!(valid_path(&format!("blobs/{other}/{hex}"), &dbs), None);
        assert_eq!(
            valid_path(&format!("blobs/{}/{}", &hex[..2], hex.to_uppercase()), &dbs),
            None
        );
    }

    fn s(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    /// A data directory the core opened, told apart by its identity file.
    fn data_dir(dir: &Path, id: &str) {
        drop(Core::open(CoreRole::Device, dir).unwrap());
        fs::write(dir.join(INSTANCE_FILE), id).unwrap();
    }

    fn hidden(parent: &Path) -> Vec<String> {
        fs::read_dir(parent)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect()
    }

    /// Review finding C3 and the rechecks of PR 35: a backup removes what killed backups left
    /// in its parent, for any target (a dated nightly name never comes back): a directory with
    /// a free lock file, marked or not (killed before the mark), and a marked one whose lock
    /// file is gone. A run that still holds its lock, a directory without mark or lock file and
    /// names a backup never makes stay.
    #[test]
    fn the_next_backup_removes_what_killed_runs_left() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        data_dir(&data, "id");
        let shelf = dir.path().join("shelf");
        fs::create_dir(&shelf).unwrap();
        let req = |name: &str| BackupCreate {
            data: s(&data),
            target: s(&shelf.join(name)),
        };
        let kill = |name: &str| {
            let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                backup_with(&req(name), &mut |s| {
                    if s == Step::Manifest {
                        panic!("killed");
                    }
                })
            }));
            assert!(killed.is_err());
        };
        kill("a");
        kill("nightly-2026-12-18");
        // The second backup already took what the first left: one directory and its lock file.
        let killed = hidden(&shelf);
        assert_eq!(killed.len(), 2);
        assert!(
            killed
                .iter()
                .all(|n| n.starts_with(".nightly-2026-12-18.partial-"))
        );
        // Killed after the directory was made, before its mark: empty, lock file free.
        fs::create_dir(shelf.join(".b.partial-11-22-3")).unwrap();
        fs::write(shelf.join(".b.partial-11-22-3.lock"), "").unwrap();
        // Marked, its lock file gone (a copy a failed run left behind).
        fs::create_dir(shelf.join(".c.partial-11-22-4")).unwrap();
        fs::write(shelf.join(".c.partial-11-22-4").join(TEMP_MARK), "").unwrap();
        // A lock file whose directory is gone.
        fs::write(shelf.join(".f.partial-11-22-6.lock"), "").unwrap();
        // Stays: a run that is still going, a directory with neither mark nor lock file, and
        // names that are not a run's.
        let running = hidden_beside(&shelf.join("g"), "partial").unwrap();
        fs::create_dir(shelf.join(".d.partial-11-22-5")).unwrap();
        for foreign in [".a.partial-1-2", ".a.partial-x-1-2", ".h.partial-1-2-3-4"] {
            fs::create_dir(shelf.join(foreign)).unwrap();
            fs::write(shelf.join(foreign).join(TEMP_MARK), "").unwrap();
        }
        backup(&req("a")).unwrap();
        let mut left = hidden(&shelf);
        left.sort();
        let running_name = running
            .dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut want = vec![
            format!("{running_name}{LOCK_SUFFIX}"),
            running_name,
            ".d.partial-11-22-5".to_owned(),
            ".a.partial-1-2".to_owned(),
            ".a.partial-x-1-2".to_owned(),
            ".h.partial-1-2-3-4".to_owned(),
        ];
        want.sort();
        assert_eq!(left, want);
        assert!(!shelf.join("a").join(TEMP_MARK).exists(), "the mark leaves");
        assert!(
            verify(&BackupVerify {
                backup: s(&shelf.join("a"))
            })
            .unwrap()
            .ok
        );
    }

    /// Recheck of PR 35: a run that ends while its directory is still there (a copy a failed
    /// restore leaves, a removal that failed) keeps the lock file, free, so a later sweep finds
    /// the directory; a run whose directory is gone takes its lock file along.
    #[test]
    fn a_run_leaves_its_lock_file_while_its_directory_stays() {
        let dir = tempfile::tempdir().unwrap();
        let kept = hidden_beside(&dir.path().join("a"), "restore").unwrap();
        let (kept_dir, kept_lock) = (kept.dir.clone(), kept.lock_path.clone());
        kept.release();
        assert!(kept_dir.is_dir());
        let lock = File::open(&kept_lock).unwrap();
        lock.try_lock().unwrap();
        drop(lock);
        let gone = hidden_beside(&dir.path().join("b"), "partial").unwrap();
        let gone_lock = gone.lock_path.clone();
        fs::remove_dir_all(&gone.dir).unwrap();
        gone.release();
        assert!(!gone_lock.exists());
    }

    /// Recheck of PR 35: while a restore runs, nothing writes into the data directory it is
    /// replacing. The core of the app, the server or the importer, the hub and a backup all
    /// stop with `error.restore_running`: here once inside the restore, and once against the
    /// lock a restore keeps beside the directory (on Windows the only one while the directory
    /// moves aside).
    #[test]
    fn nothing_writes_into_a_data_directory_a_restore_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        data_dir(&source, "NEW");
        let backup_dir = dir.path().join("backup");
        backup(&BackupCreate {
            data: s(&source),
            target: s(&backup_dir),
        })
        .unwrap();
        let data = dir.path().join("data");
        data_dir(&data, "OLD");
        let running = |e: ApiError| assert_eq!(e.msg_key, "error.restore_running", "{e:?}");
        let mut checked = false;
        let r = restore_with(
            &BackupRestore {
                backup: s(&backup_dir),
                data: s(&data),
                replace: true,
            },
            &mut |at| {
                if at == RestoreStep::Marked {
                    running(Core::open(CoreRole::Device, &data).unwrap_err());
                    running(crate::HubCore::open_dir(&data).map(drop).unwrap_err());
                    running(
                        backup(&BackupCreate {
                            data: s(&data),
                            target: s(&data.with_file_name("during")),
                        })
                        .unwrap_err(),
                    );
                    checked = true;
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(r.restored && checked);
        assert!(
            !hidden(dir.path()).iter().any(|n| n.starts_with(".data.")),
            "the restore leaves nothing beside the data directory"
        );

        // The lock beside the directory alone, as a restore holds it on Windows.
        let gate = dir.path().join(".data.restoring");
        let held = File::create(&gate).unwrap();
        held.try_lock().unwrap();
        running(Core::open(CoreRole::Device, &data).unwrap_err());
        running(crate::HubCore::open_dir(&data).map(drop).unwrap_err());
        running(
            backup(&BackupCreate {
                data: s(&data),
                target: s(&dir.path().join("during")),
            })
            .unwrap_err(),
        );
        drop(held);
        // A lock file a killed restore left is free and stops nobody.
        drop(Core::open(CoreRole::Device, &data).unwrap());
        drop(crate::HubCore::open_dir(&data).unwrap());
    }

    /// Recheck finding: a marked copy left by a restore killed before it moved the earlier
    /// directory is not a pending restore. When the data directory goes missing later, opening
    /// it must not bring that old copy back; the copy stays where it is.
    #[test]
    fn a_stale_marked_copy_is_not_adopted() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        data_dir(&source, "NEW");
        let backup_dir = dir.path().join("backup");
        backup(&BackupCreate {
            data: s(&source),
            target: s(&backup_dir),
        })
        .unwrap();
        let data = dir.path().join("data");
        data_dir(&data, "OLD");
        let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            restore_with(
                &BackupRestore {
                    backup: s(&backup_dir),
                    data: s(&data),
                    replace: true,
                },
                &mut |s| {
                    if s == RestoreStep::Marked {
                        panic!("killed");
                    }
                    Ok(())
                },
            )
        }));
        assert!(killed.is_err());
        // Later the person moves the data directory away themselves.
        fs::rename(&data, dir.path().join("moved")).unwrap();
        drop(Core::open(CoreRole::Device, &data).unwrap());
        assert!(!data.join(INSTANCE_FILE).exists(), "the old copy came back");
        assert_eq!(
            hidden(dir.path())
                .iter()
                .filter(|n| n.starts_with(".data.restore-") && !n.ends_with(LOCK_SUFFIX))
                .count(),
            1,
            "the copy stays in place"
        );
    }

    /// Recheck finding: a pending copy is checked before it is adopted; one changed after the
    /// restore checked it (here a planted trigger) is left in place and opening reports it.
    #[test]
    fn a_pending_copy_that_fails_the_check_is_not_adopted() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        data_dir(&source, "NEW");
        let backup_dir = dir.path().join("backup");
        backup(&BackupCreate {
            data: s(&source),
            target: s(&backup_dir),
        })
        .unwrap();
        let data = dir.path().join("data");
        data_dir(&data, "OLD");
        let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            restore_with(
                &BackupRestore {
                    backup: s(&backup_dir),
                    data: s(&data),
                    replace: true,
                },
                &mut |s| {
                    if s == RestoreStep::Cleared {
                        panic!("killed");
                    }
                    Ok(())
                },
            )
        }));
        assert!(killed.is_err());
        let copy = hidden(dir.path())
            .into_iter()
            .find(|n| n.starts_with(".data.restore-") && !n.ends_with(LOCK_SUFFIX))
            .unwrap();
        let copy = dir.path().join(copy);
        {
            let db = Db::open(&copy.join(DATABASE_FILE)).unwrap();
            db.with_conn(|c| {
                c.execute_batch(
                    "CREATE TRIGGER t AFTER INSERT ON updates BEGIN \
                     DELETE FROM updates WHERE doc = NEW.doc AND seq = NEW.seq; END;",
                )
            })
            .unwrap();
        }
        assert!(Core::open(CoreRole::Device, &data).is_err());
        assert!(!data.exists(), "no empty library in its place");
        assert!(copy.is_dir(), "the copy stays in place");
    }

    /// Review finding C2: a restore that fails at any step before the copy is in place leaves
    /// the data directory as it was and no hidden copy; one that fails after it (a sync)
    /// reports the restore with `unsynced`.
    #[test]
    fn a_failed_restore_changes_nothing_and_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        data_dir(&source, "NEW");
        let backup_dir = dir.path().join("backup");
        backup(&BackupCreate {
            data: s(&source),
            target: s(&backup_dir),
        })
        .unwrap();
        for stop in [
            RestoreStep::Checked,
            RestoreStep::Opened,
            RestoreStep::Marked,
            RestoreStep::Cleared,
        ] {
            for (case, old) in [("full", Some("OLD")), ("empty", None), ("missing", None)] {
                let parent = dir.path().join(format!("{stop:?}-{case}"));
                fs::create_dir(&parent).unwrap();
                let data = parent.join("data");
                match (case, old) {
                    (_, Some(id)) => data_dir(&data, id),
                    ("empty", _) => fs::create_dir(&data).unwrap(),
                    _ => {}
                }
                let e = restore_with(
                    &BackupRestore {
                        backup: s(&backup_dir),
                        data: s(&data),
                        replace: true,
                    },
                    &mut |s| {
                        if s == stop {
                            Err(io::Error::other("injected"))
                        } else {
                            Ok(())
                        }
                    },
                )
                .unwrap_err();
                assert_eq!(e.code, ErrorCode::Internal, "{stop:?} {case}");
                assert_eq!(hidden(&parent), Vec::<String>::new(), "{stop:?} {case}");
                match (case, old) {
                    (_, Some(id)) => {
                        assert_eq!(fs::read_to_string(data.join(INSTANCE_FILE)).unwrap(), id);
                        assert_eq!(fs::read_dir(&parent).unwrap().count(), 1, "nothing aside");
                    }
                    ("empty", _) => assert_eq!(fs::read_dir(&data).unwrap().count(), 0),
                    _ => assert!(!data.exists()),
                }
            }
        }
        let data = dir.path().join("synced").join("data");
        let r = restore_with(
            &BackupRestore {
                backup: s(&backup_dir),
                data: s(&data),
                replace: false,
            },
            &mut |s| {
                if s == RestoreStep::Renamed {
                    Err(io::Error::other("injected"))
                } else {
                    Ok(())
                }
            },
        );
        let r = r.unwrap();
        assert!(r.restored && r.unsynced);
        assert!(r.text().contains("did not confirm"));
        assert_eq!(fs::read_to_string(data.join(INSTANCE_FILE)).unwrap(), "NEW");
    }

    /// Review finding C1: a restore killed at any step leaves either the earlier data directory
    /// or, once the earlier one is out of the way, a marked copy that the next open puts in
    /// place, never an empty library. The earlier directory is never lost.
    #[test]
    fn a_restore_killed_at_any_step_opens_on_the_old_or_the_restored_data() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        data_dir(&source, "NEW");
        let backup_dir = dir.path().join("backup");
        backup(&BackupCreate {
            data: s(&source),
            target: s(&backup_dir),
        })
        .unwrap();
        for stop in [
            RestoreStep::Checked,
            RestoreStep::Opened,
            RestoreStep::Marked,
            RestoreStep::Cleared,
            RestoreStep::Renamed,
        ] {
            for old in [Some("OLD"), None] {
                let parent = dir.path().join(format!("{stop:?}-{}", old.is_some()));
                fs::create_dir(&parent).unwrap();
                let data = parent.join("data");
                if let Some(id) = old {
                    data_dir(&data, id);
                }
                let req = BackupRestore {
                    backup: s(&backup_dir),
                    data: s(&data),
                    replace: true,
                };
                let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    restore_with(&req, &mut |s| {
                        if s == stop {
                            panic!("killed");
                        }
                        Ok(())
                    })
                }));
                assert!(killed.is_err());
                let restored = !matches!(stop, RestoreStep::Checked | RestoreStep::Opened)
                    && (old.is_none() || stop != RestoreStep::Marked);
                // The next start of the app.
                drop(Core::open(CoreRole::Device, &data).unwrap());
                let id = fs::read_to_string(data.join(INSTANCE_FILE)).ok();
                let want = if restored { Some("NEW") } else { old };
                assert_eq!(id.as_deref(), want, "{stop:?} {old:?}");
                assert!(!data.join(RESTORE_MARK).exists());
                if restored && old.is_some() {
                    let aside: Vec<_> = fs::read_dir(&parent)
                        .unwrap()
                        .map(|e| e.unwrap().path())
                        .filter(|p| p.to_string_lossy().contains("before-restore"))
                        .collect();
                    assert_eq!(aside.len(), 1, "{stop:?}");
                    assert_eq!(
                        fs::read_to_string(aside[0].join(INSTANCE_FILE)).unwrap(),
                        "OLD"
                    );
                }
                // A later restore cleans up what is left and works.
                let again = restore_with(&req, &mut |_| Ok(())).unwrap();
                assert!(again.restored, "{stop:?} {old:?}");
                assert!(
                    hidden(&parent).is_empty(),
                    "{stop:?} {old:?}: {:?}",
                    hidden(&parent)
                );
            }
        }
    }
}
