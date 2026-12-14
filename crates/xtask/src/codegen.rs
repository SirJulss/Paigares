//! `cargo xtask codegen`: the TypeScript of the API contract.
//!
//! 1. Runs `paigares-model`'s example `codegen` with the `ts` feature. It writes the ts-rs
//!    declarations and the `Api` map of the `api!` list into a scratch directory. It runs as its
//!    own cargo build because the `ts` feature must not leak into the normal workspace build
//!    (feature unification would compile ts-rs into every `cargo test`).
//! 2. Formats each file with the workspace's pinned Prettier (`node_modules/.bin/prettier`), so
//!    the generated code passes `pnpm run lint` like hand-written code.
//! 3. Writes `packages/api/src/generated/`, or with `--check` compares and fails on any
//!    difference, missing file or extra file.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where the generated files live, relative to the repository root.
pub const GENERATED: &str = "packages/api/src/generated";

/// Options of the task.
pub struct Options {
    /// Compare instead of writing.
    pub check: bool,
}

/// Runs the task.
pub fn run(root: &Path, opts: &Options) -> Result<(), String> {
    let scratch = scratch_dir()?;
    let result = generate(root, &scratch).and_then(|files| apply(root, &files, opts));
    let _ = fs::remove_dir_all(&scratch);
    result
}

fn scratch_dir() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("paigares-codegen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// The formatted files: name and content.
fn generate(root: &Path, scratch: &Path) -> Result<Vec<(String, String)>, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(root)
        .args([
            "run",
            "--quiet",
            "--package",
            "paigares-model",
            "--features",
            "ts",
            "--example",
            "codegen",
            "--",
        ])
        .arg(scratch)
        .status()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("the codegen example failed ({status})"));
    }
    let prettier = root.join("node_modules/.bin/prettier");
    if !prettier.exists() {
        return Err(format!(
            "{} is missing: run `pnpm install` first",
            prettier.display()
        ));
    }
    let mut names: Vec<String> = fs::read_dir(scratch)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut files = Vec::new();
    for name in names {
        let raw = fs::read_to_string(scratch.join(&name)).map_err(|e| e.to_string())?;
        let target = format!("{GENERATED}/{name}");
        files.push((name, format(&prettier, root, &target, &raw)?));
    }
    Ok(files)
}

/// Runs Prettier on `text` as if it were the file `target`, with the repository's config.
pub fn format(prettier: &Path, root: &Path, target: &str, text: &str) -> Result<String, String> {
    let mut child = Command::new(prettier)
        .current_dir(root)
        .args(["--stdin-filepath", target])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run prettier: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("prettier has no stdin")?
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "prettier failed on {target}: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

/// Writes the files, or compares them with `--check`.
pub fn apply(root: &Path, files: &[(String, String)], opts: &Options) -> Result<(), String> {
    let dir = root.join(GENERATED);
    let wanted: BTreeSet<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    let existing: BTreeSet<String> = fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let extra: Vec<&String> = existing
        .iter()
        .filter(|n| !wanted.contains(n.as_str()))
        .collect();
    let stale: Vec<&str> = files
        .iter()
        .filter(|(n, text)| fs::read_to_string(dir.join(n)).ok().as_deref() != Some(text))
        .map(|(n, _)| n.as_str())
        .collect();

    if opts.check {
        if stale.is_empty() && extra.is_empty() {
            println!("{GENERATED}: {} files up to date", files.len());
            return Ok(());
        }
        let mut msg = format!("{GENERATED} is stale; run `cargo xtask codegen`.");
        for n in &stale {
            msg.push_str(&format!("\n  differs or missing: {n}"));
        }
        for n in &extra {
            msg.push_str(&format!("\n  not generated: {n}"));
        }
        return Err(msg);
    }

    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for (name, text) in files {
        if stale.contains(&name.as_str()) {
            fs::write(dir.join(name), text).map_err(|e| e.to_string())?;
            println!("wrote {GENERATED}/{name}");
        }
    }
    for name in extra {
        fs::remove_file(dir.join(name)).map_err(|e| e.to_string())?;
        println!("removed {GENERATED}/{name}");
    }
    println!("{GENERATED}: {} files up to date", files.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-codegen-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(GENERATED)).unwrap();
        root
    }

    #[test]
    fn check_finds_stale_missing_and_extra_files_and_write_fixes_them() {
        let root = temp_root("apply");
        let dir = root.join(GENERATED);
        fs::write(dir.join("a.ts"), "old\n").unwrap();
        fs::write(dir.join("gone.ts"), "x\n").unwrap();
        let files = vec![
            ("a.ts".to_owned(), "new\n".to_owned()),
            ("b.ts".to_owned(), "b\n".to_owned()),
        ];
        let err = apply(&root, &files, &Options { check: true }).unwrap_err();
        assert!(err.contains("differs or missing: a.ts"), "{err}");
        assert!(err.contains("differs or missing: b.ts"), "{err}");
        assert!(err.contains("not generated: gone.ts"), "{err}");
        // --check writes nothing.
        assert_eq!(fs::read_to_string(dir.join("a.ts")).unwrap(), "old\n");

        apply(&root, &files, &Options { check: false }).unwrap();
        assert_eq!(fs::read_to_string(dir.join("a.ts")).unwrap(), "new\n");
        assert!(!dir.join("gone.ts").exists());
        apply(&root, &files, &Options { check: true }).unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
