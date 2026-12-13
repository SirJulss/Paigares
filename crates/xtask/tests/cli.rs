//! Runs the built `xtask` binary the way `cargo xtask` does.

use std::process::Command;

fn xtask(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .output()
        .expect("xtask runs")
}

/// Regression: the stubs exited 0, so `cargo xtask licenses` in CI would have passed without
/// checking anything.
#[test]
fn milestone_m1_tasks_fail_until_they_exist() {
    for args in [&["licenses"][..], &["sprite"]] {
        let out = xtask(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr).trim(),
            "not implemented yet (milestone M1)",
            "{args:?}"
        );
    }
}

#[test]
fn themes_check_passes_on_the_repository() {
    let out = xtask(&["themes", "--check"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "themes --check failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("19 variants"), "{stdout}");
    assert!(
        stdout.contains("generated files are up to date"),
        "{stdout}"
    );
}

#[test]
fn unknown_tasks_fail() {
    assert!(!xtask(&["frobnicate"]).status.success());
}

/// `codegen` takes only `--check`; anything else is a usage error, not a silent pass.
#[test]
fn codegen_rejects_unknown_arguments() {
    let out = xtask(&["codegen", "--frobnicate"]);
    assert!(!out.status.success());
    assert_ne!(out.status.code(), Some(0));
}
