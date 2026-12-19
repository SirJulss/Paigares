//! `paigares backup`, `verify` and `restore` on a real data directory: a round trip keeps every
//! document and blob, a backup taken while another thread writes is consistent, every kind of
//! damage makes `verify` name the right defect, and `restore` refuses a directory in use or not
//! empty.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use paigares_core::backup::{self, INSTANCE_FILE};
use paigares_core::{Core, DATABASE_FILE};
use paigares_import_v03::synth;
use paigares_model::backup::{
    BackupCreate, BackupRestore, BackupVerify, DefectKind, MANIFEST_FILE, Manifest, VerifyReport,
};
use paigares_model::import::ImportV03;
use paigares_model::ops::{InkPage, LibraryList};
use paigares_model::{CoreRole, DocId, ErrorCode, Hash};
use paigares_store::backup::blob_files;
use paigares_store::{Db, DocRow, Stored};
use support::World;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A data directory with courses, strokes, PDF backgrounds (blobs) from the synthetic 0.3 set
/// and a server identity file; the app is closed.
fn data_dir(root: &Path) -> PathBuf {
    let data = root.join("data");
    let w = World::on_disk(&data, 1);
    let session = w.session();
    let c = w.course(session, "Analysis");
    for _ in 0..5 {
        w.write(session, c.page);
    }
    let v03 = root.join("v03");
    synth::write(&v03, true).unwrap();
    let report = w
        .core
        .run(
            &ImportV03 {
                session,
                root: s(&v03),
            },
            None,
        )
        .unwrap();
    assert!(report.counts.created_blobs >= 1);
    fs::write(data.join(INSTANCE_FILE), "01JFAKEINSTANCEID000000000\n").unwrap();
    data
}

fn take(data: &Path, target: &Path) {
    let report = backup::backup(&BackupCreate {
        data: s(data),
        target: s(target),
    })
    .unwrap();
    assert!(report.defects.is_empty(), "{}", report.text());
}

fn check(backup: &Path) -> VerifyReport {
    backup::verify(&BackupVerify { backup: s(backup) }).unwrap()
}

fn kinds(report: &VerifyReport) -> Vec<DefectKind> {
    report.defects.iter().map(|d| d.kind).collect()
}

/// Every document's catalogue row and stored bytes.
fn documents(dir: &Path) -> BTreeMap<DocId, (DocRow, Stored)> {
    let db = Db::open(&dir.join(DATABASE_FILE)).unwrap();
    db.docs()
        .unwrap()
        .into_iter()
        .map(|row| (row.id, (row, db.load_doc(row.id).unwrap().unwrap())))
        .collect()
}

fn blobs(dir: &Path) -> BTreeMap<Hash, Vec<u8>> {
    blob_files(&dir.join("blobs"))
        .unwrap()
        .into_iter()
        .map(|(h, p)| (h, fs::read(p).unwrap()))
        .collect()
}

fn manifest(backup: &Path) -> Manifest {
    serde_json::from_slice(&fs::read(backup.join(MANIFEST_FILE)).unwrap()).unwrap()
}

#[test]
fn backup_then_restore_gives_the_same_documents_and_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);

    let report = check(&target);
    assert!(report.ok, "{}", report.text());
    assert!(report.docs >= 8, "{}", report.text());
    assert!(report.blobs >= 1);
    // The backup holds no side files of a live database.
    for side in [
        "library.sqlite-wal",
        "library.sqlite-shm",
        "library.sqlite.lock",
    ] {
        assert!(!target.join(side).exists(), "{side}");
    }

    let restored = dir.path().join("restored");
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&restored),
        replace: false,
    })
    .unwrap();
    assert!(r.restored && r.moved_aside.is_none(), "{}", r.text());

    assert_eq!(documents(&restored), documents(&data));
    assert_eq!(blobs(&restored), blobs(&data));
    assert_eq!(
        fs::read(restored.join(INSTANCE_FILE)).unwrap(),
        fs::read(data.join(INSTANCE_FILE)).unwrap()
    );
    let before = Core::open(CoreRole::Device, &data).unwrap();
    let after = Core::open(CoreRole::Device, &restored).unwrap();
    assert_eq!(
        after.run(&LibraryList {}, None).unwrap(),
        before.run(&LibraryList {}, None).unwrap()
    );
    // Nothing of the restore is left beside the data directory.
    let hidden: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with('.')
        })
        .collect();
    assert!(hidden.is_empty());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&restored), 0o700);
        assert_eq!(mode(&target), 0o700);
        assert_eq!(mode(&restored.join(DATABASE_FILE)), 0o600);
        let (_, blob) = &blob_files(&restored.join("blobs")).unwrap()[0];
        assert_eq!(mode(blob), 0o600);
    }
}

#[test]
fn a_backup_taken_while_another_thread_writes_is_consistent() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let w = World::on_disk(&data, 1);
    let session = w.session();
    let c = w.course(session, "Lineare Algebra");
    let page = c.page;
    let written = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let writer = {
        let (written, stop) = (written.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                w.write(session, page);
                written.fetch_add(1, Ordering::SeqCst);
            }
            w
        })
    };
    while written.load(Ordering::SeqCst) < 20 {
        std::thread::yield_now();
    }
    let mut taken = Vec::new();
    for i in 0..3 {
        let target = dir.path().join(format!("backup-{i}"));
        let low = written.load(Ordering::SeqCst);
        take(&data, &target);
        let high = written.load(Ordering::SeqCst);
        taken.push((target, low, high));
    }
    stop.store(true, Ordering::SeqCst);
    let w = writer.join().unwrap();
    let total = w.ink(page).records.len();
    assert_eq!(total, written.load(Ordering::SeqCst));
    drop(w);

    for (i, (target, low, high)) in taken.into_iter().enumerate() {
        let report = check(&target);
        assert!(report.ok, "{}", report.text());
        let restored = dir.path().join(format!("restored-{i}"));
        let r = backup::restore(&BackupRestore {
            backup: s(&target),
            data: s(&restored),
            replace: false,
        })
        .unwrap();
        assert!(r.restored);
        let core = Core::open(CoreRole::Device, &restored).unwrap();
        let n = core.ink(&InkPage { page }).unwrap().records.len();
        // Every stroke saved before the backup started, at most the one in flight after it.
        assert!(low <= n && n <= high + 1, "{low} <= {n} <= {high} + 1");
    }
}

#[test]
fn a_flipped_byte_in_the_database_is_found() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let db = target.join(DATABASE_FILE);
    let mut bytes = fs::read(&db).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x40;
    fs::write(&db, &bytes).unwrap();
    let report = check(&target);
    assert!(!report.ok);
    assert!(
        report
            .defects
            .iter()
            .any(|d| d.kind == DefectKind::FileHash && d.path.as_deref() == Some(DATABASE_FILE)),
        "{}",
        report.text()
    );
}

/// Damage the hash cannot see (the manifest was written for the damaged file) is still found by
/// SQLite's own check.
#[test]
fn a_damaged_database_with_a_matching_manifest_fails_the_integrity_check() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let db = target.join(DATABASE_FILE);
    // Every page past the first one zeroed: tables and indexes no longer agree.
    let mut bytes = fs::read(&db).unwrap();
    let page = u16::from_be_bytes([bytes[16], bytes[17]]) as usize;
    let page = if page == 1 { 65536 } else { page };
    for b in &mut bytes[page..2 * page] {
        *b = 0;
    }
    fs::write(&db, &bytes).unwrap();
    let mut m = manifest(&target);
    let entry = m
        .files
        .iter_mut()
        .find(|f| f.path == DATABASE_FILE)
        .unwrap();
    entry.blake3 = Hash::of(&bytes);
    fs::remove_file(target.join(MANIFEST_FILE)).unwrap();
    fs::write(target.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
    let report = check(&target);
    let k = kinds(&report);
    assert!(!report.ok);
    assert!(!k.contains(&DefectKind::FileHash), "{}", report.text());
    assert!(
        k.contains(&DefectKind::DatabaseCorrupt) || k.contains(&DefectKind::DatabaseUnreadable),
        "{}",
        report.text()
    );
}

#[test]
fn a_missing_blob_is_found_with_the_page_that_needs_it() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let (hash, path) = blob_files(&target.join("blobs")).unwrap().remove(0);
    fs::remove_file(path).unwrap();
    let report = check(&target);
    assert!(!report.ok);
    let k = kinds(&report);
    assert!(k.contains(&DefectKind::FileMissing), "{}", report.text());
    let missing = report
        .defects
        .iter()
        .find(|d| d.kind == DefectKind::BlobMissing)
        .unwrap_or_else(|| panic!("{}", report.text()));
    assert_eq!(missing.blob, Some(hash));
    assert!(missing.doc.is_some());
}

#[test]
fn a_blob_whose_bytes_changed_has_the_wrong_hash() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let (hash, path) = blob_files(&target.join("blobs")).unwrap().remove(0);
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 1;
    fs::write(&path, &bytes).unwrap();
    let report = check(&target);
    assert!(!report.ok);
    assert_eq!(kinds(&report), [DefectKind::FileHash], "{}", report.text());
    assert_eq!(report.defects[0].blob, Some(hash));
}

#[test]
fn a_wrong_hash_in_the_manifest_is_found() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let mut m = manifest(&target);
    let entry = m
        .files
        .iter_mut()
        .find(|f| f.path == INSTANCE_FILE)
        .unwrap();
    entry.blake3 = Hash::of(b"something else");
    fs::remove_file(target.join(MANIFEST_FILE)).unwrap();
    fs::write(target.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
    let report = check(&target);
    assert_eq!(kinds(&report), [DefectKind::FileHash], "{}", report.text());
    assert_eq!(report.defects[0].path.as_deref(), Some(INSTANCE_FILE));
}

#[test]
fn a_truncated_manifest_is_found() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let path = target.join(MANIFEST_FILE);
    let bytes = fs::read(&path).unwrap();
    for keep in [0, 1, bytes.len() / 2, bytes.len() - 1] {
        fs::remove_file(&path).unwrap();
        fs::write(&path, &bytes[..keep]).unwrap();
        let report = check(&target);
        assert_eq!(
            kinds(&report),
            [DefectKind::ManifestUnreadable],
            "{keep}: {}",
            report.text()
        );
    }
    fs::remove_file(&path).unwrap();
    assert_eq!(kinds(&check(&target)), [DefectKind::ManifestMissing]);
}

#[test]
fn verify_cannot_run_without_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let e = backup::verify(&BackupVerify {
        backup: s(&dir.path().join("none")),
    })
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
}

#[test]
fn backup_refuses_an_existing_target_and_a_directory_without_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    fs::create_dir(&target).unwrap();
    let e = backup::backup(&BackupCreate {
        data: s(&data),
        target: s(&target),
    })
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let e = backup::backup(&BackupCreate {
        data: s(&empty),
        target: s(&dir.path().join("other")),
    })
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound);
    assert!(!dir.path().join("other").exists());
}

#[test]
fn restore_refuses_a_directory_in_use() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let running = Core::open(CoreRole::Device, &data).unwrap();
    for replace in [false, true] {
        let e = backup::restore(&BackupRestore {
            backup: s(&target),
            data: s(&data),
            replace,
        })
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::Conflict);
        assert_eq!(e.msg_key, "error.restore_in_use");
    }
    drop(running);
    // Nothing moved.
    assert!(data.join(DATABASE_FILE).is_file());
    assert_eq!(
        fs::read_dir(dir.path())
            .unwrap()
            .filter(|e| e
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("restore"))
            .count(),
        0
    );
}

#[test]
fn restore_refuses_a_directory_that_is_not_empty_unless_replace_and_keeps_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    // The library changes after the backup.
    {
        let w = World::on_disk(&data, 2);
        let session = w.session();
        w.course(session, "After the backup");
    }
    let changed = documents(&data);
    fs::write(data.join("note-for-later.txt"), "keep me").unwrap();

    let e = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&data),
        replace: false,
    })
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
    assert_eq!(e.msg_key, "error.restore_not_empty");
    assert_eq!(documents(&data), changed);

    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&data),
        replace: true,
    })
    .unwrap();
    assert!(r.restored, "{}", r.text());
    let aside = PathBuf::from(r.moved_aside.unwrap());
    assert!(aside.starts_with(dir.path()));
    // The earlier directory is whole beside the restored one.
    assert_eq!(documents(&aside), changed);
    assert_eq!(
        fs::read_to_string(aside.join("note-for-later.txt")).unwrap(),
        "keep me"
    );
    assert!(!data.join("note-for-later.txt").exists());
    assert_ne!(documents(&data), changed);
    let core = Core::open(CoreRole::Device, &data).unwrap();
    let titles: Vec<String> = core
        .run(&LibraryList {}, None)
        .unwrap()
        .courses
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert!(!titles.iter().any(|t| t == "After the backup"));
    assert!(titles.iter().any(|t| t == "Analysis"));
}

#[test]
fn restore_into_an_empty_directory_needs_no_replace() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&empty),
        replace: false,
    })
    .unwrap();
    assert!(r.restored && r.moved_aside.is_none());
    assert_eq!(documents(&empty), documents(&data));
}

#[test]
fn a_damaged_backup_is_not_restored() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let target = dir.path().join("backup");
    take(&data, &target);
    let (_, path) = blob_files(&target.join("blobs")).unwrap().remove(0);
    fs::remove_file(path).unwrap();
    let restored = dir.path().join("restored");
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&restored),
        replace: true,
    })
    .unwrap();
    assert!(!r.restored);
    assert!(kinds(&r.verify).contains(&DefectKind::BlobMissing));
    assert!(!restored.exists());
}

/// The home server's data directory holds `paigares.sqlite` and its identity; both come back.
#[test]
fn a_hub_data_directory_round_trips() {
    use paigares_store::DeviceKv;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("hub");
    fs::create_dir(&data).unwrap();
    {
        let db = Db::open(&data.join(backup::HUB_DATABASE_FILE)).unwrap();
        db.put("hub.k", b"v").unwrap();
    }
    fs::write(data.join(INSTANCE_FILE), "01JFAKEINSTANCEID000000000\n").unwrap();
    let target = dir.path().join("backup");
    take(&data, &target);
    assert_eq!(manifest(&target).databases, [backup::HUB_DATABASE_FILE]);
    assert!(check(&target).ok);
    let restored = dir.path().join("restored");
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&restored),
        replace: false,
    })
    .unwrap();
    assert!(r.restored);
    assert!(
        !restored.join(DATABASE_FILE).exists(),
        "no device database appears"
    );
    let db = Db::open(&restored.join(backup::HUB_DATABASE_FILE)).unwrap();
    assert_eq!(db.get("hub.k").unwrap().as_deref(), Some(&b"v"[..]));
}

/// A home server's data directory after sync (PR #32): `paigares.sqlite` with the documents
/// of a device. It backs up, verifies and restores, the restored hub holds the same documents
/// and change counter, and it opens with a new epoch, so devices list again.
#[test]
fn a_synced_hub_backs_up_restores_and_opens_with_a_new_epoch() {
    use paigares_core::HubCore;
    use paigares_sync::{Author, HubStore, Imported, Source, VersionVector};

    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    let session = w.session();
    let c = w.course(session, "Analysis");
    for _ in 0..3 {
        w.write(session, c.page);
    }
    let hub_dir = dir.path().join("hub");
    let author = Author {
        user: w.core.account().user,
        device: paigares_model::DeviceId(paigares_model::Id::from_u128(1)),
    };
    let (held, head, first_epoch) = {
        let mut hub = HubCore::open_dir(&hub_dir).unwrap();
        let mut device = w.core.replicas();
        let mut docs = paigares_sync::Replicas::held(&mut device);
        docs.sort_unstable();
        for doc in docs {
            let bytes = device.export(doc, &VersionVector::default()).unwrap();
            let imported = hub.import(doc, &bytes, &author);
            assert!(matches!(imported, Imported::Applied { .. }), "{imported:?}");
        }
        (hub.held(), hub.head(), hub.epoch())
    };
    assert!(held.len() >= 4 && head > 0);
    fs::write(hub_dir.join(INSTANCE_FILE), "01JFAKEINSTANCEID000000000\n").unwrap();

    let target = dir.path().join("backup");
    take(&hub_dir, &target);
    assert_eq!(manifest(&target).databases, [backup::HUB_DATABASE_FILE]);
    let report = check(&target);
    assert!(report.ok, "{}", report.text());
    assert_eq!(report.docs as usize, held.len());
    let restored = dir.path().join("restored");
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&restored),
        replace: false,
    })
    .unwrap();
    assert!(r.restored, "{}", r.text());
    let mut hub = HubCore::open_dir(&restored).unwrap();
    assert_eq!(hub.held(), held);
    assert_eq!(hub.head(), head);
    assert_ne!(
        hub.epoch(),
        first_epoch,
        "a new epoch, so devices list again"
    );
    assert!(
        !restored.join(DATABASE_FILE).exists(),
        "no device database appears"
    );
}

/// A hub restore stopped between its renames is finished by the next start of the server.
#[test]
fn the_hub_finishes_an_interrupted_restore() {
    use paigares_core::HubCore;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    drop(HubCore::open_dir(&source).unwrap());
    fs::write(source.join(INSTANCE_FILE), "NEW").unwrap();
    let target = dir.path().join("backup");
    take(&source, &target);
    // An interrupted restore: the checked, marked copy waits and the data directory is gone.
    let hub_dir = dir.path().join("hub");
    let r = backup::restore(&BackupRestore {
        backup: s(&target),
        data: s(&hub_dir),
        replace: false,
    })
    .unwrap();
    assert!(r.restored);
    let copy = dir.path().join(".hub.restore-interrupted");
    fs::rename(&hub_dir, &copy).unwrap();
    fs::write(
        copy.join(".paigares-restore"),
        format!(
            "{{\"data\":\"hub\",\"aside\":null,\"at_ms\":{},\"manifest\":{}}}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
            serde_json::to_string(&opened_manifest(&copy, &manifest(&target))).unwrap()
        ),
    )
    .unwrap();
    drop(HubCore::open_dir(&hub_dir).unwrap());
    assert_eq!(
        fs::read_to_string(hub_dir.join(INSTANCE_FILE)).unwrap(),
        "NEW"
    );
    assert!(!copy.exists());
}

/// `m` with the databases as they are in `dir` now.
fn opened_manifest(dir: &Path, m: &Manifest) -> Manifest {
    let mut m = m.clone();
    for f in &mut m.files {
        if m.databases.contains(&f.path) {
            let (h, size) = paigares_store::backup::hash_file(&dir.join(&f.path)).unwrap();
            f.blake3 = h;
            f.size = size;
        }
    }
    m
}
