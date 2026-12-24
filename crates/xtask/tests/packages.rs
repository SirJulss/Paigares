//! Every package carries `LICENSE` and `THIRD_PARTY_NOTICES.md`: the licences of what is in it
//! ask for that. These tests read the packaging files; a built package is only there in CI.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const FILES: [&str; 2] = ["LICENSE", "THIRD_PARTY_NOTICES.md"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn json(path: &str) -> Value {
    let text = fs::read_to_string(root().join(path)).expect("the file is there");
    serde_json::from_str(&text).expect("the file is JSON")
}

/// Windows, macOS and Android take the files as resources, next to the app or in its bundle.
#[test]
fn the_app_brings_the_notices_as_resources() {
    let config = json("crates/app/tauri.conf.json");
    for file in FILES {
        let source = format!("../../{file}");
        assert_eq!(config["bundle"]["resources"][&source], file);
        assert!(
            root().join("crates/app").join(&source).is_file(),
            "{source}"
        );
    }
}

/// The Linux packages have places for them, named after the package, so they are no resources.
#[test]
fn the_linux_packages_put_them_where_the_format_wants_them() {
    let name = json("crates/app/tauri.conf.json")["productName"]
        .as_str()
        .expect("a product name")
        .to_lowercase()
        .replace(' ', "-");
    let config = json("crates/app/tauri.linux.conf.json");
    let bundle = config["bundle"].as_object().expect("bundle settings");
    assert_eq!(bundle.get("resources"), Some(&Value::Null));
    for (format, targets) in [
        ("deb", ["doc", "copyright", "doc", FILES[1]]),
        ("rpm", ["licenses", FILES[0], "licenses", FILES[1]]),
        ("pacman", ["licenses", FILES[0], "licenses", FILES[1]]),
    ] {
        let files = &bundle["linux"][format]["files"];
        for (pair, source) in targets.chunks(2).zip(FILES) {
            let target = format!("/usr/share/{}/{name}/{}", pair[0], pair[1]);
            assert_eq!(
                files[&target],
                format!("../../{source}"),
                "{format}: {target}"
            );
        }
    }
}

#[test]
fn the_server_image_has_them() {
    let read = |path: &str| fs::read_to_string(root().join(path)).expect("the file is there");
    let copy = format!(
        "COPY --chmod=0644 {} /usr/share/doc/paigares/",
        FILES.join(" ")
    );
    assert!(read("deploy/Dockerfile").lines().any(|l| l == copy));
    // The build context is a list of what may enter it.
    let context = read("deploy/Dockerfile.dockerignore");
    for file in FILES {
        assert!(context.lines().any(|l| l == format!("!{file}")), "{file}");
    }
}
