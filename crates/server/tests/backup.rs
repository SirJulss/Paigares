//! `paigares backup`, `verify` and `restore` as commands: exit codes, and a backup killed with
//! SIGKILL at any moment never leaves a complete-looking backup.

use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use paigares_core::{Backing, Core, DATABASE_FILE, SqliteBacking};
use paigares_model::CoreRole;

fn paigares(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_paigares"))
        .args(args)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// A data directory with the synthetic 0.3 notes (one PDF background) and a server identity.
fn data_dir(root: &Path) -> std::path::PathBuf {
    let src = root.join("v03");
    paigares_import_v03::synth::write(&src, false).unwrap();
    let data = root.join("data");
    let out = Command::new(env!("CARGO_BIN_EXE_paigares"))
        .arg("import-v03")
        .arg(&src)
        .arg("--data")
        .arg(&data)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    paigares_server::instance::load_or_create(&data).unwrap();
    data
}

#[test]
fn backup_verify_and_restore_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(dir.path());
    let backup = dir.path().join("backup");
    let restored = dir.path().join("restored");
    let b = |s: &str| Path::new(s).to_path_buf();

    let out = paigares(&[&b("backup"), &data, &backup]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        text(&out).starts_with("Paigares backup: ok"),
        "{}",
        text(&out)
    );
    // The target exists now.
    assert_eq!(
        paigares(&[&b("backup"), &data, &backup]).status.code(),
        Some(2)
    );

    let out = paigares(&[&b("verify"), &backup]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).starts_with("Paigares backup check: ok"));

    let out = paigares(&[&b("restore"), &backup, &restored]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(Core::open(CoreRole::Device, &restored).is_ok());
    assert_eq!(
        std::fs::read(restored.join(paigares_server::instance::FILE)).unwrap(),
        std::fs::read(data.join(paigares_server::instance::FILE)).unwrap(),
        "the server keeps its identity"
    );
    // Not empty now; with --replace it is moved aside.
    let out = paigares(&[&b("restore"), &backup, &restored]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("--replace"), "{}", text(&out));
    let out = paigares(&[&b("restore"), &backup, &restored, &b("--replace")]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("before-restore"), "{}", text(&out));
    // In use.
    let open = Core::open(CoreRole::Device, &restored).unwrap();
    let out = paigares(&[&b("restore"), &backup, &restored, &b("--replace")]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("in use"), "{}", text(&out));
    drop(open);

    // A defect: exit 1, and restore changes nothing.
    let db = backup.join(DATABASE_FILE);
    let mut bytes = std::fs::read(&db).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 1;
    std::fs::write(&db, bytes).unwrap();
    let out = paigares(&[&b("verify"), &backup]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains("defect file_hash file library.sqlite"),
        "{}",
        text(&out)
    );
    let fresh = dir.path().join("fresh");
    let out = paigares(&[&b("restore"), &backup, &fresh]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(!fresh.exists());

    // Cannot run.
    let out = paigares(&[&b("verify"), &dir.path().join("none")]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
}

/// The real thing: `kill -9` at different moments. Whatever is left, the target either does not
/// exist or is a complete backup that verifies.
#[test]
fn a_killed_backup_never_looks_complete() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    drop(Core::open(CoreRole::Device, &data).unwrap());
    {
        let mut backing = SqliteBacking::open(&data.join(DATABASE_FILE)).unwrap();
        for i in 0u32..1500 {
            let mut blob = vec![0u8; 8 * 1024];
            blob[..4].copy_from_slice(&i.to_le_bytes());
            backing.blob_put(&blob).unwrap();
        }
    }
    let (mut complete, mut unfinished) = (0, 0);
    // `None`: no kill, the run ends by itself; so at least one backup is complete.
    let delays = [
        Some(0u64),
        Some(2),
        Some(5),
        Some(10),
        Some(20),
        Some(40),
        Some(80),
        None,
    ];
    for (n, delay_ms) in delays.into_iter().enumerate() {
        let target = dir.path().join(format!("backup-{n}"));
        let mut child = Command::new(env!("CARGO_BIN_EXE_paigares"))
            .arg("backup")
            .arg(&data)
            .arg(&target)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        if let Some(ms) = delay_ms {
            std::thread::sleep(Duration::from_millis(ms));
            // SIGKILL on Unix: no clean-up runs.
            let _ = child.kill();
        }
        let status = child.wait().unwrap();
        if delay_ms.is_none() {
            assert!(status.success());
        }
        if target.exists() {
            complete += 1;
            let out = paigares(&[Path::new("verify"), &target]);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{delay_ms:?} ms: {}",
                text(&out)
            );
        } else {
            unfinished += 1;
        }
    }
    // A kill after 0 ms always lands before the end; the run without a kill always finishes.
    assert!(unfinished >= 1, "no kill landed before the end");
    assert!(complete >= 1, "no backup finished");
}

#[test]
fn the_backup_knows_the_servers_identity_file() {
    assert_eq!(
        paigares_core::backup::INSTANCE_FILE,
        paigares_server::instance::FILE
    );
}
