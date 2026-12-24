//! The app's program itself, where it ends before a window.
#![cfg(target_os = "linux")]

use std::process::Command;

/// Over SSH there is no display: the app says so in one sentence, where it once ended in a panic
/// of its window library.
#[test]
fn without_a_screen_it_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_paigares-app"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("GDK_BACKEND")
        .env("XDG_RUNTIME_DIR", dir.path())
        .env(paigares_app_lib::DATA_DIR_ENV, dir.path().join("data"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains(paigares_app_lib::NO_SCREEN), "{said}");
    assert!(!said.contains("panicked"), "{said}");
    assert!(!dir.path().join("data").exists());
}
