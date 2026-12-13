//! The app's Tauri capabilities stay the least-privilege set of architecture §12: `call`,
//! `call_bin`, `subscribe` and `unsubscribe`, dialogs, files from those dialogs, clipboard text,
//! https links and deep links, plus the pen helper's own commands on Linux.
//!
//! Every permission is named on purpose. `core:default` alone would grant menus, the tray, event
//! emit, path resolution, images and the window and webview getters, so no `core:` permission
//! appears without a change to this test that says which command the UI needs.

use std::path::Path;

use serde_json::Value;

/// The permissions a capability may grant, with the reason.
const ALLOWED: &[(&str, &str)] = &[
    ("allow-call", "the core's commands and queries"),
    (
        "allow-call-bin",
        "core operations with bytes: ink batches in and out",
    ),
    ("allow-subscribe", "core events on a channel"),
    ("allow-unsubscribe", "ends a subscription"),
    ("dialog:allow-open", "open a file the person picks"),
    ("dialog:allow-save", "save to a file the person picks"),
    (
        "fs:allow-read-file",
        "read the picked file (scoped to dialog paths)",
    ),
    (
        "fs:allow-write-file",
        "write the picked file (scoped to dialog paths)",
    ),
    (
        "clipboard-manager:allow-write-text",
        "copy a formula or LaTeX",
    ),
    ("opener:allow-open-url", "https links only, scoped below"),
    ("deep-link:default", "the paigares:// pairing link"),
    (
        "paigares-pen:default",
        "Linux: the pen helper's batches, status, clock and switch (capabilities/linux-pen.json)",
    ),
];

fn capabilities() -> Vec<(String, Value)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            assert_eq!(
                path.extension().and_then(|e| e.to_str()),
                Some("json"),
                "{}: capabilities are JSON here, so this test sees all of them",
                path.display()
            );
            let text = std::fs::read_to_string(&path).unwrap();
            (
                path.display().to_string(),
                serde_json::from_str(&text).unwrap(),
            )
        })
        .collect()
}

fn identifier(permission: &Value) -> &str {
    match permission {
        Value::String(id) => id,
        Value::Object(map) => map["identifier"].as_str().unwrap(),
        other => panic!("unexpected permission entry {other}"),
    }
}

#[test]
fn only_the_documented_permissions() {
    let caps = capabilities();
    assert!(!caps.is_empty());
    for (path, cap) in &caps {
        for permission in cap["permissions"].as_array().unwrap() {
            let id = identifier(permission);
            assert!(
                !id.starts_with("core:"),
                "{path}: {id} is wider than the UI needs; name the single core permission and add it to this test"
            );
            assert!(
                ALLOWED.iter().any(|(allowed, _)| *allowed == id),
                "{path}: {id} is not in the least-privilege set of architecture §12"
            );
        }
    }
}

#[test]
fn local_windows_only_and_https_links_only() {
    for (path, cap) in capabilities() {
        assert!(cap.get("remote").is_none(), "{path}: no remote origins");
        assert_eq!(cap["windows"], serde_json::json!(["main"]), "{path}");
        for permission in cap["permissions"].as_array().unwrap() {
            if identifier(permission) != "opener:allow-open-url" {
                continue;
            }
            let scopes = permission["allow"].as_array().unwrap_or_else(|| {
                panic!("{path}: opener:allow-open-url needs an explicit https scope")
            });
            for scope in scopes {
                let url = scope["url"].as_str().unwrap();
                assert!(url.starts_with("https://"), "{path}: {url} is not https");
            }
        }
    }
}
