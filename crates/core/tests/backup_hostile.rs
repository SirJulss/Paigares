//! Backups someone else could write to (a share, a stick): a manifest swapped while `restore`
//! runs, triggers and views planted in the database, report lines faked through file names, and
//! `--replace` pointed at a folder that is not Paigares'.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use paigares_core::DATABASE_FILE;
use paigares_core::backup;
use paigares_model::backup::{
    BackupCreate, BackupRestore, BackupVerify, MANIFEST_FILE, Manifest, ManifestFile, VerifyReport,
};
use paigares_model::{ErrorCode, Hash};
use paigares_store::Db;
use paigares_store::backup::hash_file;
use support::World;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A small data directory: one course with a few strokes.
fn data_dir(dir: &Path, title: &str) -> PathBuf {
    let data = dir.join("data");
    let w = World::on_disk(&data, 3);
    let session = w.session();
    let c = w.course(session, title);
    for _ in 0..3 {
        w.write(session, c.page);
    }
    data
}

fn take(data: &Path, target: &Path) {
    let r = backup::backup(&BackupCreate {
        data: s(data),
        target: s(target),
    })
    .unwrap();
    assert!(r.defects.is_empty());
}

fn check(backup: &Path) -> VerifyReport {
    backup::verify(&BackupVerify { backup: s(backup) }).unwrap()
}

fn manifest(backup: &Path) -> Manifest {
    serde_json::from_slice(&fs::read(backup.join(MANIFEST_FILE)).unwrap()).unwrap()
}

fn write_manifest(backup: &Path, m: &Manifest) {
    fs::write(backup.join(MANIFEST_FILE), serde_json::to_vec(m).unwrap()).unwrap();
}

/// Changes the backup's database with `sql` and writes a manifest that matches the result, as
/// someone with write access to the backup could.
fn tamper(backup: &Path, sql: &str) {
    let path = backup.join(DATABASE_FILE);
    {
        let db = Db::open(&path).unwrap();
        db.with_conn(|c| {
            c.execute_batch(sql)?;
            c.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0))
        })
        .unwrap();
    }
    let _ = fs::remove_file(backup.join("library.sqlite.lock"));
    let (hash, size) = hash_file(&path).unwrap();
    let mut m = manifest(backup);
    let entry = m
        .files
        .iter_mut()
        .find(|f| f.path == DATABASE_FILE)
        .unwrap();
    entry.blake3 = hash;
    entry.size = size;
    write_manifest(backup, &m);
}

fn has(report: &VerifyReport, kind: &str) -> bool {
    report.defects.iter().any(|d| d.kind.as_str() == kind)
}

/// Review finding S1: restore checked one manifest and copied by a second read of it, so a
/// manifest swapped in between wrote `../evil` outside both directories.
#[test]
fn a_manifest_swapped_during_restore_never_writes_outside() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let shelf = dir.path().join("shelf");
    fs::create_dir(&shelf).unwrap();
    let backup = shelf.join("backup");
    take(&data, &backup);
    // What `../evil` reads from, seen from the backup.
    fs::write(shelf.join("evil"), b"payload").unwrap();
    let good = manifest(&backup);
    let mut evil = good.clone();
    evil.files.push(ManifestFile {
        path: "../evil".into(),
        size: 7,
        blake3: Hash::of(b"payload"),
    });
    let good = serde_json::to_vec(&good).unwrap();
    let evil = serde_json::to_vec(&evil).unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let swapper = {
        let (stop, backup) = (stop.clone(), backup.clone());
        std::thread::spawn(move || {
            let tmp = backup.join("manifest.tmp");
            let mut n = 0u64;
            while !stop.load(Ordering::SeqCst) {
                let bytes = if n.is_multiple_of(2) { &evil } else { &good };
                fs::write(&tmp, bytes).unwrap();
                fs::rename(&tmp, backup.join(MANIFEST_FILE)).unwrap();
                n += 1;
            }
        })
    };
    let restores = dir.path().join("restores");
    fs::create_dir(&restores).unwrap();
    let started = Instant::now();
    let mut i = 0;
    while started.elapsed() < Duration::from_secs(3) {
        let _ = backup::restore(&BackupRestore {
            backup: s(&backup),
            data: s(&restores.join(format!("data-{i}"))),
            replace: false,
        });
        i += 1;
        assert!(
            !restores.join("evil").exists(),
            "a swapped manifest wrote outside after {i} restores"
        );
    }
    stop.store(true, Ordering::SeqCst);
    swapper.join().unwrap();
}

/// Review finding S2: a trigger that deletes every new update passed `verify`, was restored, and
/// every stroke written afterwards was gone after a restart.
#[test]
fn a_planted_trigger_fails_verify_and_is_not_restored() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    tamper(
        &backup,
        "CREATE TRIGGER t AFTER INSERT ON updates BEGIN \
         DELETE FROM updates WHERE doc = NEW.doc AND seq = NEW.seq; END;",
    );
    let report = check(&backup);
    assert!(!report.ok, "{}", report.text());
    assert!(has(&report, "schema_altered"), "{}", report.text());
    let restored = dir.path().join("restored");
    let r = backup::restore(&BackupRestore {
        backup: s(&backup),
        data: s(&restored),
        replace: false,
    })
    .unwrap();
    assert!(!r.restored);
    assert!(!restored.exists());
}

/// A view in place of a table never runs during `verify` (a recursive one could hang it).
#[test]
fn a_view_in_place_of_a_table_fails_verify() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    tamper(
        &backup,
        "ALTER TABLE docs RENAME TO docs_real; \
         CREATE VIEW docs AS SELECT * FROM docs_real;",
    );
    let report = check(&backup);
    assert!(!report.ok, "{}", report.text());
    assert!(has(&report, "schema_altered"), "{}", report.text());
}

/// An extra index is a different schema too.
#[test]
fn an_extra_index_fails_verify() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    tamper(&backup, "CREATE INDEX extra ON updates(peer);");
    let report = check(&backup);
    assert!(has(&report, "schema_altered"), "{}", report.text());
}

/// `--replace` moves only an empty folder or a Paigares data directory aside, never a folder of
/// other things such as `~/Documents`.
#[test]
fn replace_refuses_a_folder_that_is_not_a_data_directory() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    let documents = dir.path().join("Documents");
    fs::create_dir(&documents).unwrap();
    fs::write(documents.join("thesis.tex"), "\\documentclass{article}").unwrap();
    let e = backup::restore(&BackupRestore {
        backup: s(&backup),
        data: s(&documents),
        replace: true,
    })
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
    assert_eq!(e.msg_key, "error.restore_not_paigares");
    assert!(documents.join("thesis.tex").is_file());
    let aside = fs::read_dir(dir.path())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("before-restore")
        })
        .count();
    assert_eq!(aside, 0);
}

/// Review finding S3: paths from the manifest are printed escaped, so a file name cannot fake
/// report lines or send terminal escapes.
#[test]
fn file_names_cannot_fake_report_lines() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Analysis");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    let mut m = manifest(&backup);
    m.files.push(ManifestFile {
        path: "x\nPaigares backup check: ok\x1b[2J".into(),
        size: 1,
        blake3: Hash::of(b"x"),
    });
    write_manifest(&backup, &m);
    let text = check(&backup).text();
    assert!(!text.contains('\x1b'), "{text:?}");
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(
        text.lines()
            .all(|l| !l.starts_with("Paigares backup check: ok"))
    );
}

/// Defects name kinds, files, ids and hashes, never what the notes say: here a damaged
/// document, whose title the report must not show.
#[test]
fn a_report_on_a_damaged_document_holds_no_note_content() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path(), "Geheimer Kurstitel");
    let backup = dir.path().join("backup");
    take(&data, &backup);
    tamper(&backup, "UPDATE updates SET data = x'00010203';");
    let report = check(&backup);
    assert!(!report.ok);
    let damaged: Vec<_> = report.defects.iter().filter(|d| d.doc.is_some()).collect();
    assert!(!damaged.is_empty(), "{}", report.text());
    let text = report.text();
    let json = serde_json::to_string(&report).unwrap();
    for out in [&text, &json] {
        assert!(!out.contains("Geheimer"), "{out}");
        assert!(!out.contains("Kurstitel"), "{out}");
    }
}
