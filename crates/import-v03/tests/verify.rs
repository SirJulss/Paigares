//! The plan and the verification on the synthetic 0.3 set: every deviation class the report
//! knows is produced by a case of its own. The result side is built straight from the plan here
//! (what a perfect import writes) and then broken on purpose; the core's tests run the real
//! import (`crates/core/tests/import_v03.rs`).

use std::collections::HashMap;
use std::path::Path;

use paigares_import_v03::plan::{Plan, plan};
use paigares_import_v03::source::{Root, read_root};
use paigares_import_v03::verify::{ResultCourse, ResultPage, ResultView, verify};
use paigares_import_v03::{ids, synth};
use paigares_model::import::{Deviation, DeviationKind, Severity};

const NOW: u64 = 1_797_400_000_000;

fn fixture(large: bool) -> (tempfile::TempDir, Root, Plan) {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), large).unwrap();
    let root = read_root(dir.path()).unwrap();
    let plan = plan(&root, NOW);
    (dir, root, plan)
}

/// What a perfect import holds.
fn perfect(plan: &Plan) -> ResultView {
    let mut view = ResultView::default();
    let mut live: Vec<_> = plan.notebooks.iter().filter(|n| !n.trashed).collect();
    live.sort_by_key(|n| std::cmp::Reverse(n.updated));
    view.library = live.iter().map(|n| n.course).collect();
    for nb in &plan.notebooks {
        let pages = nb
            .pages
            .iter()
            .map(|p| ResultPage {
                id: p.id,
                trashed: p.removed,
                background: p.background.as_ref().map(|(_, bg)| *bg),
                blob_stored: p.background.is_some(),
                strokes: p.strokes.iter().map(|s| (s.id, s.bytes.clone())).collect(),
            })
            .collect();
        view.courses.insert(
            nb.course,
            ResultCourse {
                title: nb.title.clone(),
                trashed: nb.trashed,
                pages,
            },
        );
    }
    view
}

fn kinds(devs: &[Deviation]) -> Vec<(DeviationKind, u32, Option<u32>, Option<u32>)> {
    let mut out: Vec<_> = devs
        .iter()
        .map(|d| (d.kind, d.notebook, d.page, d.stroke))
        .collect();
    out.sort();
    out
}

/// The notebook index of a folder.
fn index(root: &Root, key: &str) -> u32 {
    root.notebooks.iter().position(|n| n.key == key).unwrap() as u32
}

#[test]
fn the_synthetic_set_reads_in_0_3_order() {
    let (_dir, root, _) = fixture(true);
    let keys: Vec<&str> = root.notebooks.iter().map(|n| n.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "broken-pages",
            "thi",
            "algo",
            "long",
            "legacy",
            "zzz-broken",
            ".trash/ana-20261101-120000",
            ".papierkorb/lin-20261001-090000",
        ]
    );
    let thi = &root.notebooks[1];
    let pages: Vec<&str> = thi.pages.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(
        pages,
        [
            "p1",
            "p2",
            "p3",
            "p4",
            ".deleted/p9.2.json",
            ".deleted/p9.json"
        ]
    );
    let legacy = &root.notebooks[4];
    let pages: Vec<&str> = legacy.pages.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(
        pages,
        ["p1", "p2", "p3"],
        "ids as 0.3's split_pages gives them"
    );
}

/// The plan names what 0.3 lacks (source) and what the mapping changes (info), each at its
/// place, and nothing else.
#[test]
fn the_plan_names_every_source_problem_and_mapping_change() {
    let (_dir, root, plan) = fixture(true);
    let (broken, thi, algo, long, zzz) = (
        index(&root, "broken-pages"),
        index(&root, "thi"),
        index(&root, "algo"),
        index(&root, "long"),
        index(&root, "zzz-broken"),
    );
    use DeviationKind::*;
    let mut expected = vec![
        (BackgroundFileMissing, broken, Some(0), None),
        (PageFileMissing, broken, Some(1), None),
        (PageUnreadable, broken, Some(2), None),
        (BackgroundInvalid, broken, Some(3), None),
        (ColourApproximated, thi, Some(0), Some(35)),
        (WidthDefault, thi, Some(0), Some(36)),
        (TitleChanged, algo, None, None),
        (StrokeEmpty, algo, Some(0), Some(5)),
        (StrokeCoordinate, algo, Some(0), Some(6)),
        (PaperDiffers, algo, Some(1), None),
        (StrokeSplit, long, Some(0), Some(0)),
        (NotebookUnreadable, zzz, None, None),
    ];
    expected.sort();
    assert_eq!(kinds(&plan.deviations), expected);
    assert!(
        plan.deviations
            .iter()
            .all(|d| d.severity != Severity::Error)
    );
    // The split stroke became two v1 strokes with their own ids, in order.
    let long_nb = plan.notebooks.iter().find(|n| n.index == long).unwrap();
    let parts = &long_nb.pages[0].strokes;
    assert_eq!(parts.len(), 2);
    assert!(parts[0].id < parts[1].id);
    // Two strokes with the same 0.3 id (77) on p1 keep apart.
    let thi_nb = plan.notebooks.iter().find(|n| n.index == thi).unwrap();
    let mut seen = std::collections::HashSet::new();
    assert!(thi_nb.pages[0].strokes.iter().all(|s| seen.insert(s.id)));
    // Removed pages follow the live ones and go to the trash.
    let removed: Vec<bool> = thi_nb.pages.iter().map(|p| p.removed).collect();
    assert_eq!(removed, [false, false, false, false, true, true]);
    // The background keeps the PDF page's aspect ratio.
    let bg = thi_nb.pages[2].background.as_ref().unwrap().1;
    assert_eq!((bg.page, bg.rect.w), (2, 1000.0));
    assert!((bg.rect.h - 1000.0 * 595.0 / 842.0).abs() < 1e-3);
}

#[test]
fn a_perfect_result_has_no_deviation() {
    let (_dir, root, plan) = fixture(true);
    assert_eq!(verify(&root, &perfect(&plan)), vec![]);
}

/// Breaks one thing of a perfect result and expects exactly the given deviations.
fn broken(
    change: impl FnOnce(&Root, &Plan, &mut ResultView),
) -> Vec<(DeviationKind, u32, Option<u32>, Option<u32>)> {
    let (_dir, root, plan) = fixture(false);
    let mut view = perfect(&plan);
    change(&root, &plan, &mut view);
    let devs = verify(&root, &view);
    assert!(devs.iter().all(|d| d.severity == Severity::Error));
    kinds(&devs)
}

fn thi_page<'a>(root: &Root, view: &'a mut ResultView, page: usize) -> &'a mut ResultPage {
    let key = &root.notebooks[1].key;
    &mut view.courses.get_mut(&ids::notebook(key)).unwrap().pages[page]
}

fn edit_stroke(
    root: &Root,
    view: &mut ResultView,
    stroke: usize,
    f: impl FnOnce(&mut paigares_ink::Stroke),
) {
    let page = thi_page(root, view, 0);
    let mut s = paigares_ink::decode(&page.strokes[stroke].1).unwrap();
    f(&mut s);
    page.strokes[stroke].1 = paigares_ink::encode(&s).unwrap();
}

use DeviationKind::*;

#[test]
fn a_lost_or_trashed_course_is_named() {
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[1].key);
            v.courses.remove(&id);
            v.library.retain(|c| *c != id);
        }),
        vec![(CourseLost, 1, None, None)]
    );
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[2].key);
            v.library.retain(|c| *c != id);
        }),
        vec![(CourseLost, 2, None, None)]
    );
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[1].key);
            v.courses.get_mut(&id).unwrap().trashed = true;
        }),
        vec![(CourseLost, 1, None, None)]
    );
}

#[test]
fn courses_out_of_order_and_another_title_are_named() {
    assert_eq!(
        broken(|_, _, v| v.library.swap(0, 1)),
        vec![(CourseOrder, 1, None, None)]
    );
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[1].key);
            v.courses.get_mut(&id).unwrap().title = "Anders".into();
        }),
        vec![(TitleDiffers, 1, None, None)]
    );
}

#[test]
fn lost_and_reordered_pages_are_named() {
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[1].key);
            v.courses.get_mut(&id).unwrap().pages.remove(3);
        }),
        vec![(PageLost, 1, Some(3), None)]
    );
    assert_eq!(
        broken(|root, _, v| thi_page(root, v, 4).trashed = false),
        vec![(PageLost, 1, Some(4), None)]
    );
    assert_eq!(
        broken(|root, _, v| {
            let id = ids::notebook(&root.notebooks[1].key);
            v.courses.get_mut(&id).unwrap().pages.swap(2, 3);
        }),
        vec![(PageOrder, 1, Some(3), None)]
    );
}

#[test]
fn lost_extra_and_reordered_strokes_are_named() {
    // Losing a stroke also changes the picture.
    assert_eq!(
        broken(|root, _, v| {
            thi_page(root, v, 0).strokes.remove(3);
        }),
        vec![
            (StrokeLost, 1, Some(0), Some(3)),
            (ImageDiffers, 1, Some(0), None),
            (ImageDiffers, 1, Some(0), Some(3)),
        ]
    );
    assert_eq!(
        broken(|root, _, v| {
            let page = thi_page(root, v, 0);
            let mut extra = page.strokes[0].clone();
            extra.0 = paigares_model::StrokeId(paigares_model::Id::v7(NOW, [1; 10]));
            page.strokes.push(extra);
        }),
        vec![(StrokeExtra, 1, Some(0), None)],
        "an extra copy on top of a stroke draws the same picture"
    );
    assert_eq!(
        broken(|root, _, v| thi_page(root, v, 0).strokes.swap(0, 1)),
        vec![(StrokeOrder, 1, Some(0), Some(1))]
    );
}

#[test]
fn moved_points_and_changed_pens_are_named() {
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| s.points[5].x += 2)),
        vec![(PointMoved, 1, Some(0), Some(2))],
        "0.1 units: beyond the quantisation, too small for the picture"
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| {
            for p in &mut s.points {
                p.y += 100;
            }
        })),
        vec![
            (PointMoved, 1, Some(0), Some(2)),
            (ImageDiffers, 1, Some(0), None),
            (ImageDiffers, 1, Some(0), Some(2)),
        ]
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| s.points.truncate(3))),
        vec![
            (PointMoved, 1, Some(0), Some(2)),
            (ImageDiffers, 1, Some(0), None),
            (ImageDiffers, 1, Some(0), Some(2)),
        ]
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| s.points[0].pressure += 3)),
        vec![(PressureChanged, 1, Some(0), Some(2))]
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| s.tool = paigares_ink::Tool::Ballpoint)),
        vec![(ToolChanged, 1, Some(0), Some(2))]
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| {
            s.colour = paigares_ink::Colour::Ink(paigares_ink::InkId::Violet);
        })),
        vec![(ColourChanged, 1, Some(0), Some(2))]
    );
    assert_eq!(
        broken(|root, _, v| edit_stroke(root, v, 2, |s| s.width = 900)),
        vec![
            (WidthChanged, 1, Some(0), Some(2)),
            (ImageDiffers, 1, Some(0), None),
            (ImageDiffers, 1, Some(0), Some(2)),
        ]
    );
}

#[test]
fn lost_backgrounds_are_named() {
    assert_eq!(
        broken(|root, _, v| thi_page(root, v, 1).background = None),
        vec![(BackgroundLost, 1, Some(1), None)]
    );
    assert_eq!(
        broken(|root, _, v| thi_page(root, v, 2).blob_stored = false),
        vec![(BackgroundLost, 1, Some(2), None)]
    );
    assert_eq!(
        broken(|root, _, v| {
            let bg = thi_page(root, v, 2).background.as_mut().unwrap();
            bg.page = 1;
        }),
        vec![(BackgroundLost, 1, Some(2), None)]
    );
}

/// The committed set is what the generator writes; `PAIGARES_UPDATE_FIXTURES=1` rewrites it.
#[test]
fn the_committed_fixtures_are_current() {
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v03");
    if std::env::var_os("PAIGARES_UPDATE_FIXTURES").is_some() {
        let _ = std::fs::remove_dir_all(&committed);
        synth::write(&committed, false).unwrap();
    }
    let fresh = tempfile::tempdir().unwrap();
    synth::write(fresh.path(), false).unwrap();
    assert_eq!(
        tree(&committed),
        tree(fresh.path()),
        "run with PAIGARES_UPDATE_FIXTURES=1 to rewrite the fixtures"
    );
}

fn tree(root: &Path) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    out
}
