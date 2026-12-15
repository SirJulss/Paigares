//! Folders and pages built to break the importer (review of PR 31): whatever they hold, the
//! reader finishes, reads nothing outside the folder, and the plan writes only values a load
//! accepts.

use std::path::Path;
use std::time::{Duration, Instant};

use paigares_import_v03::plan::plan;
use paigares_import_v03::raster::{self, Line};
use paigares_import_v03::source::read_root;
use paigares_import_v03::synth;
use paigares_ink::Tool;
use paigares_model::ops::check_title;

const NOW: u64 = 1_797_400_000_000;

fn write_json(path: &Path, v: &serde_json::Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_vec(v).unwrap()).unwrap();
}

/// A notebook `x` with one page `p1` holding one stroke.
fn one_page(root: &Path) -> std::path::PathBuf {
    let nb = root.join("x");
    write_json(
        &nb.join("notebook.json"),
        &serde_json::json!({"title": "X", "order": ["p1"]}),
    );
    write_json(
        &nb.join("pages/p1.json"),
        &serde_json::json!({"strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}]}),
    );
    nb
}

/// Every title the plan gives is one `course.rename` would accept, whatever the folder is called
/// (finding 2).
#[test]
fn every_planned_title_is_a_valid_title() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    // Names of only blanks or control characters exist only on Unix; Windows refuses them.
    let names: &[&str] = if cfg!(unix) {
        &["   ", "\u{7}", "-"]
    } else {
        &["-", "_"]
    };
    for name in names {
        write_json(
            &dir.path().join(".trash").join(name).join("notebook.json"),
            &serde_json::json!({"order": []}),
        );
    }
    write_json(
        &dir.path().join("blank/notebook.json"),
        &serde_json::json!({"title": " \t ", "order": []}),
    );
    let root = read_root(dir.path()).unwrap();
    let plan = plan(&root, NOW);
    assert!(plan.notebooks.len() >= 8);
    for nb in &plan.notebooks {
        assert_eq!(
            check_title(&nb.title),
            Ok(nb.title.as_str()),
            "{:?}",
            nb.title
        );
    }
}

/// A background the page validator would reject is left out of the plan and reported
/// (finding 1).
#[test]
fn a_background_without_a_valid_rectangle_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let nb = one_page(dir.path());
    write_json(
        &nb.join("pages/p1.json"),
        &serde_json::json!({
            "strokes": [],
            "bg": {"file": "0123456789abcdef0123.pdf", "page": 1, "w": 0.0001, "h": 1000}
        }),
    );
    std::fs::create_dir_all(nb.join("files")).unwrap();
    std::fs::write(nb.join("files/0123456789abcdef0123.pdf"), b"%PDF-1.4").unwrap();
    let root = read_root(dir.path()).unwrap();
    let plan = plan(&root, NOW);
    let page = &plan.notebooks[0].pages[0];
    assert!(page.background.is_none());
    assert!(plan.deviations.iter().any(|d| d.kind
        == paigares_model::import::DeviationKind::BackgroundInvalid
        && d.page == Some(0)));
}

/// Reads the folder on another thread and fails when it takes longer than `limit`.
fn read_within(root: &Path, limit: Duration) -> paigares_import_v03::source::Root {
    let root = root.to_owned();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_root(&root).unwrap());
    });
    rx.recv_timeout(limit)
        .expect("reading the folder did not finish")
}

/// A named pipe where a page should be is skipped, not waited on (finding 4).
#[cfg(unix)]
#[test]
fn a_pipe_among_the_pages_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let nb = one_page(dir.path());
    let deleted = nb.join("pages/.deleted");
    std::fs::create_dir_all(&deleted).unwrap();
    let status = std::process::Command::new("mkfifo")
        .arg(deleted.join("a.json"))
        .status()
        .unwrap();
    assert!(status.success());
    let root = read_within(dir.path(), Duration::from_secs(10));
    let pages = &root.notebooks[0].pages;
    assert_eq!(pages.len(), 2);
    assert!(pages[1].problem.is_some());
    assert!(pages[1].strokes.is_empty());
}

/// Links are not followed: neither a page nor a PDF is read from outside the folder
/// (finding 4).
#[cfg(unix)]
#[test]
fn links_are_not_followed() {
    use std::os::unix::fs::symlink;
    let outside = tempfile::tempdir().unwrap();
    let page = outside.path().join("page.json");
    write_json(
        &page,
        &serde_json::json!({"strokes": [{"id": 9, "pts": [[1, 1, 0.5]]}]}),
    );
    let pdf = outside.path().join("secret.pdf");
    std::fs::write(&pdf, b"%PDF-1.4 not ours").unwrap();

    let dir = tempfile::tempdir().unwrap();
    let nb = one_page(dir.path());
    std::fs::create_dir_all(nb.join("pages/.deleted")).unwrap();
    symlink(&page, nb.join("pages/.deleted/a.json")).unwrap();
    std::fs::create_dir_all(nb.join("files")).unwrap();
    symlink(&pdf, nb.join("files/0123456789abcdef0123.pdf")).unwrap();
    write_json(
        &nb.join("pages/p1.json"),
        &serde_json::json!({
            "strokes": [],
            "bg": {"file": "0123456789abcdef0123.pdf", "page": 1, "w": 595, "h": 842}
        }),
    );
    // A whole notebook behind a link.
    std::fs::create_dir_all(outside.path().join("nb")).unwrap();
    write_json(
        &outside.path().join("nb/notebook.json"),
        &serde_json::json!({"title": "Elsewhere", "order": []}),
    );
    symlink(outside.path().join("nb"), dir.path().join("linked")).unwrap();

    let root = read_within(dir.path(), Duration::from_secs(10));
    // The linked notebook is listed and left out, so the report names it as an error.
    assert_eq!(root.notebooks.len(), 2);
    let by_key = |k: &str| root.notebooks.iter().find(|n| n.key == k).unwrap();
    assert_eq!(
        by_key("linked").left_out,
        Some((paigares_model::import::DeviationKind::NotebookLinked, None))
    );
    let pages = &by_key("x").pages;
    assert!(pages[0].bg.is_none());
    assert!(pages[0].bg_problem.is_some());
    assert_eq!(pages.len(), 2);
    assert!(pages[1].problem.is_some());
    assert!(pages[1].strokes.is_empty());
}

/// A page file beyond the size cap is not read; its notebook is left out whole, naming the
/// page (finding 4; recheck).
#[test]
fn a_page_beyond_the_cap_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let nb = one_page(dir.path());
    let mut big = br#"{"strokes": []}"#.to_vec();
    big.resize(65 * 1024 * 1024, b' ');
    std::fs::create_dir_all(nb.join("pages/.deleted")).unwrap();
    std::fs::write(nb.join("pages/.deleted/big.json"), big).unwrap();
    let root = read_within(dir.path(), Duration::from_secs(30));
    let nb = &root.notebooks[0];
    assert_eq!(
        nb.left_out,
        Some((paigares_model::import::DeviationKind::FileTooLarge, Some(1)))
    );
    assert!(nb.pages.is_empty());
}

/// A zigzag from top to bottom of a tall page is drawn in time proportional to its length, not
/// to its bounding box (finding 5; it took 34 s).
#[test]
fn a_tall_zigzag_is_drawn_quickly() {
    let points: Vec<[f64; 3]> = (0..40)
        .map(|i| {
            if i % 2 == 0 {
                [0.0, 0.0, 0.5]
            } else {
                [999.0, 39_000.0, 0.5]
            }
        })
        .collect();
    let zigzag = Line {
        tool: Tool::Fountain,
        width: 2.0,
        points,
    };
    let start = Instant::now();
    let same = raster::difference(std::slice::from_ref(&zigzag), std::slice::from_ref(&zigzag));
    assert_eq!(same, Some(0), "compared within the budget");
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "took {:?}",
        start.elapsed()
    );
}

/// A data folder reached through a link (`~/Paigares` linked elsewhere) is read whole: the
/// no-links rule holds only below it (recheck of PR 31, finding 1).
#[cfg(unix)]
#[test]
fn a_linked_root_is_read_whole() {
    let real = tempfile::tempdir().unwrap();
    synth::write(real.path(), false).unwrap();
    let holder = tempfile::tempdir().unwrap();
    let link = holder.path().join("Paigares");
    std::os::unix::fs::symlink(real.path(), &link).unwrap();
    let direct = read_root(real.path()).unwrap();
    let linked = read_root(&link).unwrap();
    let keys = |r: &paigares_import_v03::source::Root| {
        r.notebooks
            .iter()
            .map(|n| (n.key.clone(), n.unreadable, n.pages.len()))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&linked), keys(&direct));
    assert!(linked.notebooks.iter().filter(|n| !n.trashed).count() >= 4);
}
