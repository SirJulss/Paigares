//! `paigares import-v03` on the synthetic 0.3 set: it imports, writes the report and exits 0;
//! a second run skips every notebook it imported.

use std::process::Command;

#[test]
fn the_command_imports_and_writes_the_report() {
    let src = tempfile::tempdir().unwrap();
    paigares_import_v03::synth::write(src.path(), false).unwrap();
    let data = tempfile::tempdir().unwrap();
    let report = data.path().join("report.json");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_paigares"))
            .arg("import-v03")
            .arg(src.path())
            .arg("--data")
            .arg(data.path().join("data"))
            .arg("--report")
            .arg(&report)
            .output()
            .unwrap()
    };
    let first = run();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stdout)
    );
    let text = String::from_utf8(first.stdout).unwrap();
    assert!(text.starts_with("Paigares 0.3 import: ok"), "{text}");
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(json["ok"], true);
    assert!(json["counts"]["created_strokes"].as_u64().unwrap() > 40);
    let second = run();
    assert!(second.status.success());
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    assert_eq!(json["counts"]["created_strokes"], 0);
}

#[test]
fn a_missing_folder_exits_2() {
    let data = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_paigares"))
        .args(["import-v03", "/nonexistent/paigares-0.3", "--data"])
        .arg(data.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
