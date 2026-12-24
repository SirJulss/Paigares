//! The app's Tauri capabilities stay the least-privilege set: what the UI of this release calls
//! and nothing else. For Test 1 that is `call`, `call_bin`, `subscribe` and `unsubscribe`, plus
//! the pen helper's own commands on Linux, and closing the window once every stroke is saved. Architecture §12 lists more (file dialogs, files from
//! those dialogs, clipboard text, https links, deep links); each of them comes back here in the
//! pull request whose feature calls it (export, copy LaTeX, pairing), not before: a permission
//! nobody uses is only a way out for script that should not be there.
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
    (
        "core:window:allow-destroy",
        "the page closes its window once every stroke is saved (packages/ui/src/lib/closing.svelte.ts)",
    ),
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
                !id.starts_with("core:") || !id.ends_with(":default"),
                "{path}: {id} is wider than the UI needs; name the single core permission and add it to this test"
            );
            assert!(
                ALLOWED.iter().any(|(allowed, _)| *allowed == id),
                "{path}: {id} is not in the least-privilege set of architecture §12"
            );
        }
    }
}

/// What the UI calls is granted: without `core:window:allow-destroy` a window that waited for its
/// strokes would never close (issue 19).
#[test]
fn every_documented_permission_is_granted() {
    let caps = capabilities();
    for (allowed, reason) in ALLOWED {
        assert!(
            caps.iter().any(|(_, cap)| {
                let permissions = cap["permissions"].as_array().unwrap();
                permissions.iter().any(|p| identifier(p) == *allowed)
            }),
            "{allowed} is granted nowhere ({reason})"
        );
    }
}

/// The UI packages import nothing of Tauri but `@tauri-apps/api/core` (invoke and channels), so
/// a plugin permission in a capability would be one no code of ours uses. A command of Tauri's own
/// is invoked by its name (`plugin:window|destroy`).
#[test]
fn no_plugin_permission_without_a_caller() {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let mut imports: Vec<String> = Vec::new();
    let mut invoked: Vec<String> = Vec::new();
    let mut dirs = vec![packages];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !matches!(
                    name.as_str(),
                    "node_modules" | "dist" | "generated" | "wasm"
                ) {
                    dirs.push(path);
                }
            } else if name.ends_with(".ts") || name.ends_with(".svelte") {
                let text = std::fs::read_to_string(&path).unwrap();
                imports.extend(
                    text.split(['\'', '"'])
                        .filter(|part| part.starts_with("@tauri-apps/plugin-"))
                        .map(str::to_owned),
                );
                invoked.extend(
                    text.split(['\'', '"'])
                        .filter(|part| part.starts_with("plugin:"))
                        .map(str::to_owned),
                );
            }
        }
    }
    for (path, cap) in capabilities() {
        for permission in cap["permissions"].as_array().unwrap() {
            let id = identifier(permission);
            let Some((plugin, _)) = id.split_once(':') else {
                continue;
            };
            // Our own pen helper is called through `invoke` in packages/ink/src/input/.
            if plugin == "paigares-pen" {
                continue;
            }
            if plugin == "core" {
                let command = id["core:".len()..].replacen(":allow-", "|", 1);
                assert!(
                    invoked.contains(&format!("plugin:{}", command.replace('-', "_"))),
                    "{path}: {id} is granted, but no UI package invokes plugin:{command}"
                );
                continue;
            }
            assert!(
                imports.contains(&format!("@tauri-apps/plugin-{plugin}")),
                "{path}: {id} is granted, but no UI package imports @tauri-apps/plugin-{plugin}"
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
