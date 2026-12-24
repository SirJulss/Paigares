//! `import.legacy` end to end on the synthetic 0.3 set (`paigares_import_v03::synth`): the import
//! writes through the core, reads back and compares; running it again skips every notebook it
//! imported.

use std::sync::Arc;

use paigares_core::sync::Imported;
use paigares_core::{Core, ManualEnv, MemoryBacking, Options};
use paigares_import_v03::synth;
use paigares_ink::InkId;
use paigares_model::import::{DeviationKind, ImportReport, ImportV03, Severity};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, ErrorCode, SessionId};
use paigares_sync::{Source, VersionVector};

const START_MS: u64 = 1_797_400_000_000;

fn core(backing: &MemoryBacking) -> Core {
    let env = Arc::new(ManualEnv::new(7, START_MS));
    Core::with(
        CoreRole::Device,
        Box::new(backing.clone()),
        env,
        Options::default(),
    )
    .unwrap()
}

fn session(core: &Core) -> SessionId {
    core.run(&SessionOpen {}, None).unwrap().session
}

fn import(core: &Core, root: &std::path::Path) -> ImportReport {
    let session = session(core);
    core.run(
        &ImportV03 {
            session,
            root: root.to_string_lossy().into_owned(),
        },
        None,
    )
    .unwrap()
}

/// The import takes a path, and a window never names one (ADR-0017): only the command line runs
/// it, whatever the folder is.
#[test]
fn a_window_cannot_import_a_folder_it_names() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), true).unwrap();
    let backing = MemoryBacking::new();
    let core = core(&backing);
    let session = session(&core);
    for root in [dir.path().to_path_buf(), dir.path().join("nothing here")] {
        let refused = core
            .run_as(
                "main",
                &ImportV03 {
                    session,
                    root: root.to_string_lossy().into_owned(),
                },
                None,
            )
            .unwrap_err();
        assert_eq!(refused.code, ErrorCode::Forbidden, "{root:?}");
        assert!(refused.params.is_empty(), "says nothing about the folder");
    }
    let courses = core.run(&LibraryList {}, None).unwrap();
    assert!(courses.courses.is_empty());
}

#[test]
fn the_synthetic_set_imports_without_loss_and_only_once() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), true).unwrap();
    let backing = MemoryBacking::new();
    let core = core(&backing);
    let first = import(&core, dir.path());
    assert!(first.ok, "{}", first.text());
    assert!(
        first
            .deviations
            .iter()
            .all(|d| d.severity != Severity::Error),
        "{}",
        first.text()
    );
    let c = &first.counts;
    // broken-pages, thi, algo, long, legacy and the two trashed ones; zzz-broken is unreadable.
    assert_eq!((c.notebooks, c.notebooks_trashed), (7, 2));
    assert_eq!((c.created_courses, c.created_blobs), (7, 1));
    assert_eq!(c.pages, c.created_pages);
    assert_eq!(
        c.backgrounds, 2,
        "two on thi; the one whose PDF is missing is reported"
    );
    // Every stroke 0.3 could draw is there; the long one as two.
    assert_eq!(c.strokes_v1, c.created_strokes);
    assert_eq!(
        c.strokes_v1,
        c.strokes - 2 + 1,
        "two broken strokes, one split"
    );

    // The library lists the live courses in 0.3's order.
    let library = core.run(&LibraryList {}, None).unwrap();
    let titles: Vec<&str> = library.courses.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Kaputte Seiten",
            "Theoretische Informatik",
            "Algo rithmen",
            "Lang",
            "Old notebook"
        ]
    );
    let trash = core.run(&TrashList {}, None).unwrap();
    let trashed_courses = trash
        .items
        .iter()
        .filter(|i| matches!(i.target, TrashRef::Course { .. }))
        .count();
    assert_eq!(trashed_courses, 2);
    // thi: one lecture with its four live pages; its two removed pages are in the trash.
    let thi = &library.courses[1];
    let course = core.run(&CourseGet { course: thi.id }, None).unwrap();
    assert_eq!(course.sections.len(), 1);
    assert_eq!(course.sections[0].pages, 4);
    let pages = core
        .run(
            &PageList {
                course: thi.id,
                section: course.sections[0].id,
            },
            None,
        )
        .unwrap();
    let strokes: Vec<u32> = pages.pages.iter().map(|p| p.strokes).collect();
    assert_eq!(strokes, [38, 6, 1, 0]);
    let page_trash = trash
        .items
        .iter()
        .filter(|i| matches!(i.target, TrashRef::Page { .. }) && i.course == thi.id)
        .count();
    assert_eq!(page_trash, 2);

    // Again: every notebook was imported, so each is skipped; only the unreadable one is
    // reported again.
    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    let a = &again.counts;
    assert_eq!(
        (
            a.created_courses,
            a.created_pages,
            a.created_strokes,
            a.created_blobs
        ),
        (0, 0, 0, 0)
    );
    assert_eq!((a.notebooks, a.notebooks_skipped, a.strokes), (0, 7, 0));
    let kinds: Vec<DeviationKind> = again.deviations.iter().map(|d| d.kind).collect();
    let mut expected = vec![DeviationKind::NotebookSkipped; 7];
    expected.insert(5, DeviationKind::NotebookUnreadable);
    assert_eq!(kinds, expected);
    assert_eq!(core.run(&LibraryList {}, None).unwrap(), library);

    // A second device imports the same data into the same documents.
    let other = MemoryBacking::new();
    let second = core_with_seed(&other, 99);
    let report = import(&second, dir.path());
    let ids: Vec<_> = second
        .run(&LibraryList {}, None)
        .unwrap()
        .courses
        .iter()
        .map(|c| c.id)
        .collect();
    assert!(report.ok);
    assert_eq!(
        ids,
        library.courses.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    let first_page = pages.pages[0].id;
    // The same strokes under the same ids; only the author is each device's own person.
    let strokes = |c: &Core| -> Vec<_> {
        c.ink(&InkPage { page: first_page })
            .unwrap()
            .records
            .into_iter()
            .map(|r| (r.id, r.stroke))
            .collect()
    };
    assert_eq!(strokes(&core), strokes(&second));
}

fn core_with_seed(backing: &MemoryBacking, seed: u64) -> Core {
    let env = Arc::new(ManualEnv::new(seed, START_MS + 5_000));
    Core::with(
        CoreRole::Device,
        Box::new(backing.clone()),
        env,
        Options::default(),
    )
    .unwrap()
}

/// The report names places, never content: no title, folder or file name of the 0.3 data.
#[test]
fn the_report_holds_no_note_content() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let report = import(&core(&MemoryBacking::new()), dir.path());
    let json = serde_json::to_string(&report).unwrap();
    let text = report.text();
    for secret in [
        "Theoretische",
        "Kaputte",
        "Algo",
        "Old notebook",
        "broken-pages",
        "legacy/",
        "p9.json",
        ".pdf",
        "papierkorb",
        dir.path().to_str().unwrap(),
    ] {
        assert!(!json.contains(secret), "{secret} in the JSON report");
        assert!(!text.contains(secret), "{secret} in the text report");
    }
    assert!(text.contains("PageFileMissing") || text.contains("page_file_missing"));
}

/// A notebook an earlier run imported is not read again: its pages and PDFs may change or go
/// without the next run noticing.
#[test]
fn an_imported_notebook_is_not_read_again() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let core = core(&MemoryBacking::new());
    let first = import(&core, dir.path());
    assert!(first.ok, "{}", first.text());
    std::fs::remove_dir_all(dir.path().join("thi/files")).unwrap();
    std::fs::write(dir.path().join("thi/pages/p1.json"), b"not json").unwrap();
    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    assert!(
        again.deviations.iter().all(|d| matches!(
            d.kind,
            DeviationKind::NotebookSkipped | DeviationKind::NotebookUnreadable
        )),
        "{}",
        again.text()
    );
}

#[test]
fn a_missing_folder_is_not_found() {
    let core = core(&MemoryBacking::new());
    let session = session(&core);
    let err = core
        .run(
            &ImportV03 {
                session,
                root: "/nonexistent/paigares-0.3".into(),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, paigares_model::ErrorCode::NotFound);
    assert_eq!(err.msg_key, "error.import_folder");
}

/// On disk: the blobs go to `blobs/` next to the database and everything survives a restart.
#[test]
fn an_import_on_disk_survives_a_restart() {
    let src = tempfile::tempdir().unwrap();
    synth::write(src.path(), false).unwrap();
    let data = tempfile::tempdir().unwrap();
    let report = {
        let core = Core::open(CoreRole::Device, data.path()).unwrap();
        import(&core, src.path())
    };
    assert!(report.ok, "{}", report.text());
    assert!(data.path().join("blobs").is_dir());
    let core = Core::open(CoreRole::Device, data.path()).unwrap();
    let again = import(&core, src.path());
    assert!(again.ok, "{}", again.text());
    assert_eq!(again.counts.created_strokes, 0);
    assert_eq!(again.counts.notebooks_skipped, report.counts.notebooks);
    assert!(
        again
            .deviations
            .iter()
            .any(|d| d.kind == DeviationKind::NotebookSkipped)
    );
}

fn write_json(path: &std::path::Path, v: &serde_json::Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_vec(v).unwrap()).unwrap();
}

/// A background whose size makes no valid page rectangle is left out and reported; the page
/// still loads after a restart (review of PR 31, finding 1).
#[test]
fn an_invalid_background_is_left_out_and_the_page_loads_after_a_restart() {
    let src = tempfile::tempdir().unwrap();
    let nb = src.path().join("x");
    write_json(
        &nb.join("notebook.json"),
        &serde_json::json!({"title": "X", "order": ["p1"]}),
    );
    write_json(
        &nb.join("pages/p1.json"),
        &serde_json::json!({
            "strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}],
            "bg": {"file": "0123456789abcdef0123.pdf", "page": 1, "w": 0.0001, "h": 1000}
        }),
    );
    std::fs::create_dir_all(nb.join("files")).unwrap();
    std::fs::write(
        nb.join("files/0123456789abcdef0123.pdf"),
        synth::tiny_pdf(&[(595, 842)]),
    )
    .unwrap();
    let data = tempfile::tempdir().unwrap();
    let report = {
        let core = Core::open(CoreRole::Device, data.path()).unwrap();
        import(&core, src.path())
    };
    assert!(report.ok, "{}", report.text());
    assert!(
        report
            .deviations
            .iter()
            .any(|d| d.kind == DeviationKind::BackgroundInvalid && d.page == Some(0)),
        "{}",
        report.text()
    );
    let core = Core::open(CoreRole::Device, data.path()).unwrap();
    let page = paigares_import_v03::ids::page("x", "p1");
    let ink = core.ink(&InkPage { page }).unwrap();
    assert_eq!(ink.records.len(), 1);
}

/// A trash folder whose name is no title gets a valid one; the trash still lists after a
/// restart (review of PR 31, finding 2).
#[test]
fn a_blank_trash_folder_gets_a_valid_title() {
    let src = tempfile::tempdir().unwrap();
    // A folder name of blanks exists only on Unix; elsewhere a name with no letter stands in.
    let name = if cfg!(unix) { "   " } else { "-" };
    write_json(
        &src.path().join(".trash").join(name).join("notebook.json"),
        &serde_json::json!({"title": " \t ", "order": []}),
    );
    let data = tempfile::tempdir().unwrap();
    let report = {
        let core = Core::open(CoreRole::Device, data.path()).unwrap();
        import(&core, src.path())
    };
    assert!(report.ok, "{}", report.text());
    let core = Core::open(CoreRole::Device, data.path()).unwrap();
    let trash = core.run(&TrashList {}, None).unwrap();
    assert_eq!(trash.items.len(), 1);
}

/// What the user removed after an import stays removed when the import runs again: a notebook
/// is imported once (review of PR 31, finding 3).
#[test]
fn a_second_import_brings_back_nothing_the_user_removed() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let backing = MemoryBacking::new();
    let core = core(&backing);
    let first = import(&core, dir.path());
    assert!(first.ok, "{}", first.text());
    let s = session(&core);
    let library = core.run(&LibraryList {}, None).unwrap();
    let thi = library.courses[1].id;
    let algo = library.courses[2].id;
    let course = core.run(&CourseGet { course: thi }, None).unwrap();
    let pages = core
        .run(
            &PageList {
                course: thi,
                section: course.sections[0].id,
            },
            None,
        )
        .unwrap();
    // Erase the first stroke of page 1, purge page 2, purge the course algo.
    let p1 = pages.pages[0].id;
    let first_stroke = core.ink(&InkPage { page: p1 }).unwrap().records[0].id;
    let batch = InkBatch {
        page: p1,
        rev: 0,
        records: vec![],
    };
    let _: Applied = core
        .run(
            &InkErase {
                session: s,
                page: p1,
                remove: vec![first_stroke],
                parents: vec![],
            },
            Some(&batch),
        )
        .unwrap();
    let p2 = pages.pages[1].id;
    let _: Applied = core
        .run(
            &PageTrash {
                session: s,
                page: p2,
            },
            None,
        )
        .unwrap();
    let _: Applied = core
        .run(
            &CourseTrash {
                session: s,
                course: algo,
            },
            None,
        )
        .unwrap();
    let _: Purged = core
        .run(
            &TrashPurge {
                session: s,
                targets: vec![
                    TrashRef::Page { page: p2 },
                    TrashRef::Course { course: algo },
                ],
            },
            None,
        )
        .unwrap();
    let before = core.run(&LibraryList {}, None).unwrap();
    let ink_before = core.ink(&InkPage { page: p1 }).unwrap().records.len();

    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    let a = &again.counts;
    assert_eq!(
        (
            a.created_courses,
            a.created_pages,
            a.created_strokes,
            a.created_blobs
        ),
        (0, 0, 0, 0)
    );
    assert!(
        again
            .deviations
            .iter()
            .all(|d| d.severity == Severity::Info || first.deviations.contains(d)),
        "{}",
        again.text()
    );
    assert!(
        again
            .deviations
            .iter()
            .any(|d| d.kind == DeviationKind::NotebookSkipped)
    );
    assert_eq!(core.run(&LibraryList {}, None).unwrap(), before);
    let ink = core.ink(&InkPage { page: p1 }).unwrap();
    assert_eq!(ink.records.len(), ink_before);
    assert!(ink.records.iter().all(|r| r.id != first_stroke));
    let course = core.run(&CourseGet { course: thi }, None).unwrap();
    assert_eq!(course.sections[0].pages, 3);
}

/// A notebook added in 0.3 after an import comes with the next run; the others are skipped.
#[test]
fn a_new_notebook_comes_with_the_next_run() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let core = core(&MemoryBacking::new());
    let first = import(&core, dir.path());
    write_json(
        &dir.path().join("new/notebook.json"),
        &serde_json::json!({"title": "Neu", "modified": "2026-12-14T10:00:00+0100", "order": ["p1"]}),
    );
    write_json(
        &dir.path().join("new/pages/p1.json"),
        &serde_json::json!({"strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}]}),
    );
    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    let a = &again.counts;
    assert_eq!(
        (
            a.notebooks,
            a.notebooks_skipped,
            a.created_courses,
            a.created_strokes
        ),
        (1, first.counts.notebooks, 1, 1)
    );
    let titles: Vec<String> = core
        .run(&LibraryList {}, None)
        .unwrap()
        .courses
        .into_iter()
        .map(|c| c.title)
        .collect();
    assert!(titles.contains(&"Neu".to_owned()));
}

/// A notebook the importer leaves out by its own rule (here a linked folder) makes the run
/// fail and is not marked, so a later run imports it (recheck of PR 31).
#[cfg(unix)]
#[test]
fn a_left_out_notebook_fails_the_run_and_comes_later() {
    let outside = tempfile::tempdir().unwrap();
    write_json(
        &outside.path().join("nb/notebook.json"),
        &serde_json::json!({"title": "Elsewhere", "order": ["p1"]}),
    );
    write_json(
        &outside.path().join("nb/pages/p1.json"),
        &serde_json::json!({"strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}]}),
    );
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    std::os::unix::fs::symlink(outside.path().join("nb"), dir.path().join("linked")).unwrap();
    let core = core(&MemoryBacking::new());
    let first = import(&core, dir.path());
    assert!(!first.ok, "{}", first.text());
    assert!(
        first
            .deviations
            .iter()
            .any(|d| d.severity == Severity::Error && d.page.is_none())
    );
    // The person moves the folder in; the next run imports it.
    std::fs::remove_file(dir.path().join("linked")).unwrap();
    std::fs::rename(outside.path().join("nb"), dir.path().join("linked")).unwrap();
    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    assert_eq!(
        (again.counts.notebooks, again.counts.created_strokes),
        (1, 1)
    );
}

/// A linked `pages/` folder fails the run and leaves the notebook unmarked (final recheck of
/// PR 31).
#[cfg(unix)]
#[test]
fn a_linked_pages_folder_fails_the_run_and_comes_later() {
    let outside = tempfile::tempdir().unwrap();
    write_json(
        &outside.path().join("pages/p1.json"),
        &serde_json::json!({"strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}]}),
    );
    let dir = tempfile::tempdir().unwrap();
    write_json(
        &dir.path().join("x/notebook.json"),
        &serde_json::json!({"title": "X", "order": ["p1"]}),
    );
    std::os::unix::fs::symlink(outside.path().join("pages"), dir.path().join("x/pages")).unwrap();
    let core = core(&MemoryBacking::new());
    let first = import(&core, dir.path());
    assert!(!first.ok, "{}", first.text());
    std::fs::remove_file(dir.path().join("x/pages")).unwrap();
    std::fs::rename(outside.path().join("pages"), dir.path().join("x/pages")).unwrap();
    let again = import(&core, dir.path());
    assert!(again.ok, "{}", again.text());
    assert_eq!(again.counts.created_strokes, 1);
}

/// A stroke that comes back with an import comes back as 0.3 drew it. The course reached this
/// device by sync without the stroke, but with a transform and a colour another window had given
/// it: both can stay behind without their stroke (`docs/core/data-model.md`). They belong to the
/// stroke that went, not to the imported one (#44).
#[test]
fn a_missing_stroke_is_imported_without_a_leftover_transform_or_style() {
    let src = tempfile::tempdir().unwrap();
    write_json(
        &src.path().join("x/notebook.json"),
        &serde_json::json!({"title": "X", "order": ["p1"]}),
    );
    write_json(
        &src.path().join("x/pages/p1.json"),
        &serde_json::json!({"strokes": [{"id": 1, "pts": [[10, 10, 0.5], [20, 20, 0.5]]}]}),
    );
    let page = paigares_import_v03::ids::page("x", "p1");
    let first = core(&MemoryBacking::new());
    assert!(import(&first, src.path()).ok);
    let imported = first.ink(&InkPage { page }).unwrap().records;
    let [stroke] = imported.as_slice() else {
        panic!("{} strokes, not one", imported.len());
    };
    let ids = vec![stroke.id];

    // One window erases the stroke and takes that back, the other moves and recolours it, and
    // the first one's redo erases it again: what the other window wrote stays without it.
    let (a, b) = (session(&first), session(&first));
    let none = InkBatch {
        page,
        rev: 0,
        records: vec![],
    };
    let erase = InkErase {
        session: a,
        page,
        remove: ids.clone(),
        parents: vec![],
    };
    let _: Applied = first.run(&erase, Some(&none)).unwrap();
    assert!(first.run(&Undo { session: a }, None).unwrap().applied);
    let transform = InkTransform {
        session: b,
        page,
        ids: ids.clone(),
        matrix: Matrix([1.0, 0.0, 0.0, 1.0, 50.0, 25.0]),
    };
    let _: Applied = first.run(&transform, None).unwrap();
    let restyle = InkRestyle {
        session: b,
        page,
        ids,
        colour: PenColour::Ink(InkId::Red),
    };
    let _: Applied = first.run(&restyle, None).unwrap();
    assert!(first.run(&Redo { session: a }, None).unwrap().applied);
    assert!(first.ink(&InkPage { page }).unwrap().records.is_empty());

    // The course and its page reach a second device, the library does not: nothing there says
    // that the notebook was imported.
    let second = core_with_seed(&MemoryBacking::new(), 99);
    let course = paigares_import_v03::ids::notebook("x");
    for doc in [course, page] {
        let update = first
            .replicas()
            .export(doc, &VersionVector::default())
            .unwrap();
        assert_eq!(
            second.sync_import(doc, &update),
            Imported::Applied { changed: true }
        );
    }
    let report = import(&second, src.path());
    assert!(report.ok, "{}", report.text());
    assert_eq!(report.counts.created_strokes, 1);
    // The same stroke with nothing next to it; its author is this device's own person.
    let got = second.ink(&InkPage { page }).unwrap().records;
    let plain = |r: &InkRecord| (r.id, r.stroke.clone(), r.xf, r.style);
    assert_eq!(got.iter().map(plain).collect::<Vec<_>>(), [plain(stroke)]);
    assert_eq!((got[0].xf, got[0].style), (None, None));
}
