//! `paigares backup`, `verify` and `restore` (plan "Datenmodell und Speicher", Backup;
//! architecture §5.6). The layout and the reports are in [`paigares_model::backup`]; the storage
//! pieces (the `VACUUM INTO` copy, hashing copies, the blob list, the lock check) in
//! [`paigares_store::backup`].
//!
//! - **Backup** works while the app or the server writes: the database is copied with
//!   `VACUUM INTO`, which reads one consistent snapshot, and the blobs after it. Blobs are
//!   written before any document refers to them and nothing removes a blob yet, so every blob
//!   the snapshot refers to is there when the blobs are copied. Everything goes into a hidden
//!   directory beside the target (`.<name>.partial-…`), the manifest last, and only then is the
//!   directory renamed to the target: a backup that was killed never has the target's name nor
//!   a manifest. A failed run removes its own hidden directory.
//! - **Verify** reads the backup and changes nothing: the manifest, every file's size and BLAKE3
//!   hash, SQLite's `integrity_check`, every document (loaded and checked like the core loads
//!   it), and every blob a page refers to as its background.
//! - **Restore** refuses a data directory that is in use (its database lock is held; the lock
//!   stays held to the end, so nobody opens the old directory meanwhile) or that is not empty,
//!   unless `replace`. It checks the backup, copies it into a hidden directory beside the data
//!   directory (checking every hash again while copying), opens the copy once (the database
//!   migrates and switches to WAL), then moves an earlier directory aside (never deleting it) and
//!   renames the copy into place.
//!
//! A restored device or server needs nothing more for sync: Loro peer ids are random per run,
//! so no counter is reused, and the hub draws a new epoch every time it opens, so devices list
//! again from the start and send what the restored hub lacks.

use std::collections::BTreeSet;
use std::fs;
use std::io;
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
    blob_files, copy_file, create_private_dir, hash_file, hold_lock, snapshot_into, sync_dir,
    write_file,
};
use paigares_store::{Db, SCHEMA_VERSION, StoreError};

use crate::engine::{fail, internal};
use crate::{Core, DATABASE_FILE};

/// The server's identity file in its data directory (`paigares_server::instance::FILE`).
pub const INSTANCE_FILE: &str = "instance-id";

/// The database of the home server in its data directory (architecture §5.1).
pub const HUB_DATABASE_FILE: &str = "paigares.sqlite";

/// The databases a data directory can hold: a device's, a hub's.
const DATABASES: [&str; 2] = [DATABASE_FILE, HUB_DATABASE_FILE];

/// The blob directory beside the database.
const BLOBS: &str = "blobs";

/// The largest manifest read: about 300,000 files.
const MANIFEST_MAX: u64 = 64 << 20;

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

/// The path of `rel` (with `/`) under `dir`.
fn under(dir: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(dir.to_path_buf(), |p, part| p.join(part))
}

/// Creates the hidden directory `.<name>.<tag>-<pid>-<ms>` beside `path` (owner-only on Unix).
/// It fails if it exists, so two runs never share one.
fn hidden_beside(path: &Path, tag: &str) -> Result<PathBuf, ApiError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| fail(ErrorCode::BadRequest, "error.backup_path"))?;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if !parent.is_dir() {
        return Err(fail(ErrorCode::NotFound, "error.backup_parent_missing"));
    }
    let dir = parent.join(format!(".{name}.{tag}-{}-{}", std::process::id(), now_ms()));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir).map_err(io_error)?;
    Ok(dir)
}

fn parent_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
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
    let partial = hidden_beside(target, "partial")?;
    let report = match fill(data, &partial, &databases, step) {
        Ok(report) => report,
        Err(e) => {
            // Our own hidden directory, never the data.
            let _ = fs::remove_dir_all(&partial);
            return Err(e);
        }
    };
    step(Step::Rename);
    if let Err(e) = fs::rename(&partial, target) {
        let _ = fs::remove_dir_all(&partial);
        return Err(io_error(e));
    }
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

/// Reads and parses the manifest, or names why it cannot.
fn read_manifest(dir: &Path) -> Result<Manifest, DefectKind> {
    let path = dir.join(MANIFEST_FILE);
    let meta = match path.symlink_metadata() {
        Ok(m) if m.is_file() => m,
        _ => return Err(DefectKind::ManifestMissing),
    };
    if meta.len() > MANIFEST_MAX {
        return Err(DefectKind::ManifestUnreadable);
    }
    let bytes = fs::read(&path).map_err(|_| DefectKind::ManifestUnreadable)?;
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

/// Whether `path` is one a backup holds, and for a blob the hash its name gives.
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
    let mut report = VerifyReport::default();
    let manifest = match read_manifest(dir) {
        Ok(m) => m,
        Err(kind) => {
            report.defects.push(Defect::new(kind).at(MANIFEST_FILE));
            return Ok(report);
        }
    };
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
    for name in &manifest.databases {
        if !seen.contains(name.as_str()) {
            report
                .defects
                .push(Defect::new(DefectKind::FileMissing).at(name.clone()));
            continue;
        }
        let path = dir.join(name);
        if !path.is_file() {
            continue;
        }
        check_database(&path, name, &manifest, &blobs_there, &mut report);
    }
    report.ok = report.defects.is_empty();
    Ok(report)
}

/// The integrity, the documents and their blobs of one database of a backup.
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
    match db.integrity_check() {
        Ok(lines) if lines == ["ok"] => {}
        Ok(_) => report.defects.push(defect(DefectKind::DatabaseCorrupt)),
        Err(_) => {
            report.defects.push(defect(DefectKind::DatabaseUnreadable));
            return;
        }
    }
    match db.schema_version() {
        Ok(v) if v == manifest.schema => {}
        _ => report.defects.push(defect(DefectKind::SchemaDiffers)),
    }
    let rows = match db.docs() {
        Ok(rows) => rows,
        Err(_) => {
            report.defects.push(defect(DefectKind::DatabaseCorrupt));
            return;
        }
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

/// Restores a backup ([`BackupRestore`]).
pub fn restore(req: &BackupRestore) -> Result<RestoreReport, ApiError> {
    let backup = Path::new(&req.backup);
    let data = Path::new(&req.data);
    // The cheap refusals first; the locks stay held until the end.
    let mut held = Vec::new();
    let mut empty = true;
    let exists = match data.symlink_metadata() {
        Ok(m) if m.is_dir() => true,
        Ok(_) => return Err(fail(ErrorCode::Conflict, "error.restore_not_a_directory")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(io_error(e)),
    };
    if exists {
        for name in DATABASES {
            match hold_lock(&data.join(name)) {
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
    }
    let checked = verify(&BackupVerify {
        backup: req.backup.clone(),
    })?;
    if !checked.ok {
        return Ok(RestoreReport {
            restored: false,
            verify: checked,
            moved_aside: None,
        });
    }
    let manifest = read_manifest(backup)
        .map_err(|kind| internal(format!("the manifest changed: {}", kind.as_str())))?;
    if !exists {
        fs::create_dir_all(parent_of(data)).map_err(io_error)?;
    }
    let staged = hidden_beside(data, "restore")?;
    if let Err(e) = stage(backup, &staged, &manifest) {
        // Our own hidden directory, never the data.
        let _ = fs::remove_dir_all(&staged);
        return Err(e);
    }
    let moved_aside = if !exists {
        None
    } else if empty {
        fs::remove_dir(data).map_err(io_error)?;
        None
    } else {
        let aside = aside_name(data);
        fs::rename(data, &aside).map_err(io_error)?;
        Some(aside)
    };
    if let Err(e) = fs::rename(&staged, data) {
        // Put the earlier directory back; the copy stays beside it.
        if let Some(aside) = &moved_aside {
            let _ = fs::rename(aside, data);
        }
        return Err(io_error(e));
    }
    sync_dir(&parent_of(data)).map_err(io_error)?;
    drop(held);
    Ok(RestoreReport {
        restored: true,
        verify: checked,
        moved_aside: moved_aside.map(|p| p.to_string_lossy().into_owned()),
    })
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

/// Copies the files of the backup into `dir`, checking each hash again, and opens the result
/// once.
fn stage(backup: &Path, dir: &Path, manifest: &Manifest) -> Result<(), ApiError> {
    let mut dirs = BTreeSet::new();
    for file in &manifest.files {
        let dst = under(dir, &file.path);
        if let Some(parent) = dst.parent()
            && parent != dir
            && dirs.insert(parent.to_path_buf())
        {
            create_private_dir(parent).map_err(io_error)?;
        }
        let (hash, size) = copy_file(&under(backup, &file.path), &dst).map_err(io_error)?;
        if hash != file.blake3 || size != file.size {
            return Err(fail(ErrorCode::Conflict, "error.backup_changed")
                .with_param("file", file.path.clone()));
        }
    }
    for d in dirs.iter().rev() {
        sync_dir(d).map_err(io_error)?;
    }
    // Opened once here, so the result is known to open before it replaces anything: the
    // database migrates to this build's schema and switches to WAL.
    for name in &manifest.databases {
        if name == DATABASE_FILE {
            drop(Core::open(CoreRole::Device, dir)?);
        } else {
            drop(Db::open(&dir.join(name)).map_err(store_error)?);
        }
    }
    sync_dir(dir).map_err(io_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
                })
                .collect();
            assert_eq!(left.len(), 1, "stopped at {stop:?}");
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
}
