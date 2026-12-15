//! The reader's own limits (recheck of PR 31): notebooks an earlier run imported cost nothing,
//! a notebook that reaches a limit is left out whole and reported as an error, and a file is
//! opened without following a link or waiting on a pipe.

use std::path::Path;

use paigares_import_v03::plan::plan;
use paigares_import_v03::source::{self, read_root, read_root_with};
use paigares_import_v03::synth;
use paigares_model::import::{DeviationKind, Severity};

const NOW: u64 = 1_797_400_000_000;

fn bytes_below(dir: &Path) -> u64 {
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let t = e.file_type().unwrap();
        if t.is_dir() {
            n += bytes_below(&e.path());
        } else if t.is_file() {
            n += e.metadata().unwrap().len();
        }
    }
    n
}

/// Skipped notebooks are not read beyond their `notebook.json` and spend nothing of the total.
#[test]
fn skipped_notebooks_cost_nothing() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let thi = bytes_below(&dir.path().join("thi"));
    // Enough for thi alone.
    let root = read_root_with(dir.path(), thi, &|key| key != "thi").unwrap();
    for nb in &root.notebooks {
        if nb.key == "thi" {
            assert!(!nb.skipped && nb.left_out.is_none(), "thi is read");
            assert_eq!(nb.pages.len(), 6);
        } else if !nb.unreadable {
            assert!(nb.skipped, "{}", nb.key);
            assert!(nb.pages.is_empty(), "{}", nb.key);
        }
    }
    let plan = plan(&root, NOW);
    assert_eq!(plan.notebooks.len(), 1);
    assert!(
        plan.deviations
            .iter()
            .any(|d| d.kind == DeviationKind::NotebookSkipped)
    );
    assert!(
        plan.deviations
            .iter()
            .all(|d| d.severity != Severity::Error)
    );
}

/// A notebook that reaches the total is left out whole, not planned (so neither written nor
/// marked), and reported as an error.
#[test]
fn a_notebook_past_the_total_is_left_out_as_an_error() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let thi = bytes_below(&dir.path().join("thi"));
    let root = read_root_with(dir.path(), thi / 2, &|key| key != "thi").unwrap();
    let nb = root.notebooks.iter().find(|n| n.key == "thi").unwrap();
    assert_eq!(
        nb.left_out.map(|(k, _)| k),
        Some(DeviationKind::FileTooLarge)
    );
    let plan = plan(&root, NOW);
    assert!(plan.notebooks.is_empty());
    let index = root.notebooks.iter().position(|n| n.key == "thi").unwrap() as u32;
    assert!(plan.deviations.iter().any(|d| d.notebook == index
        && d.kind == DeviationKind::FileTooLarge
        && d.severity == Severity::Error));
    // With room, the same folder reads whole.
    let all = read_root(dir.path()).unwrap();
    assert!(all.notebooks.iter().all(|n| n.left_out.is_none()));
}

/// A linked notebook folder is left out as an error: the run cannot say ok without it.
#[cfg(unix)]
#[test]
fn a_linked_notebook_is_an_error() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(
        outside.path().join("notebook.json"),
        br#"{"title": "Elsewhere", "order": []}"#,
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("linked")).unwrap();
    let root = read_root(dir.path()).unwrap();
    let plan = plan(&root, NOW);
    assert!(
        plan.deviations
            .iter()
            .any(|d| d.kind == DeviationKind::NotebookLinked && d.severity == Severity::Error)
    );
}

/// Opening follows no link and does not wait on a pipe, whatever was there when it looked.
#[cfg(unix)]
#[test]
fn opening_follows_no_link_and_waits_on_no_pipe() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.json");
    std::fs::write(&file, b"{}").unwrap();
    let link = dir.path().join("b.json");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    let fifo = dir.path().join("c.json");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    assert!(source::open_regular(&file).is_ok());
    assert!(source::open_regular(&link).is_err());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(source::open_regular(&fifo).is_err());
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .expect("opening a pipe blocked")
    );
}

/// A link at any folder level inside a notebook (`pages/`, the removed pages, `files/`) leaves
/// the notebook out whole as an error (final recheck of PR 31).
#[cfg(unix)]
#[test]
fn a_linked_folder_inside_a_notebook_leaves_it_out() {
    for inner in ["pages", "pages/.deleted", "pages/.geloescht", "files"] {
        let outside = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let nb = dir.path().join("x");
        std::fs::create_dir_all(nb.join("pages")).unwrap();
        std::fs::write(
            nb.join("notebook.json"),
            br#"{"title": "X", "order": ["p1"]}"#,
        )
        .unwrap();
        if inner == "pages" {
            std::fs::remove_dir(nb.join("pages")).unwrap();
        }
        std::fs::write(outside.path().join("p1.json"), br#"{"strokes": []}"#).unwrap();
        std::os::unix::fs::symlink(outside.path(), nb.join(inner)).unwrap();
        let root = read_root(dir.path()).unwrap();
        let plan = plan(&root, NOW);
        assert!(plan.notebooks.is_empty(), "{inner}");
        assert!(
            plan.deviations
                .iter()
                .any(|d| d.kind == DeviationKind::NotebookLinked && d.severity == Severity::Error),
            "{inner}"
        );
    }
}

/// A linked trash folder is reported as an error, once for the folder.
#[cfg(unix)]
#[test]
fn a_linked_trash_folder_is_an_error() {
    for trash in [".trash", ".papierkorb"] {
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(outside.path().join("a-20261101-120000")).unwrap();
        std::fs::write(
            outside.path().join("a-20261101-120000/notebook.json"),
            br#"{"title": "A", "order": []}"#,
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(trash)).unwrap();
        let root = read_root(dir.path()).unwrap();
        let plan = plan(&root, NOW);
        assert!(plan.notebooks.is_empty(), "{trash}");
        let errors: Vec<_> = plan
            .deviations
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert_eq!(errors.len(), 1, "{trash}");
        assert_eq!(errors[0].kind, DeviationKind::NotebookLinked);
    }
}
