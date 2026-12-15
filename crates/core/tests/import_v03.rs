//! `import.legacy` end to end on the synthetic 0.3 set (`paigares_import_v03::synth`): the import
//! writes through the core, reads back and compares; running it again imports nothing twice.

use std::sync::Arc;

use paigares_core::{Core, ManualEnv, MemoryBacking, Options};
use paigares_import_v03::synth;
use paigares_model::import::{DeviationKind, ImportReport, ImportV03, Severity};
use paigares_model::ops::*;
use paigares_model::{CoreRole, SessionId};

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

    // Again: nothing new, the same report otherwise.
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
    assert_eq!(again.deviations, first.deviations);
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

/// A blob lost after the import is stored again by the next run.
#[test]
fn a_missing_blob_is_stored_again() {
    let dir = tempfile::tempdir().unwrap();
    synth::write(dir.path(), false).unwrap();
    let backing = MemoryBacking::new();
    let core = core(&backing);
    import(&core, dir.path());
    let pdf = std::fs::read_dir(dir.path().join("thi/files"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    backing.drop_blob(&paigares_model::Hash::of(&std::fs::read(pdf).unwrap()));
    let again = import(&core, dir.path());
    assert_eq!(again.counts.created_blobs, 1);
    assert!(again.ok, "{}", again.text());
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
    assert_eq!(again.counts.strokes_v1, report.counts.strokes_v1);
    assert!(
        again
            .deviations
            .iter()
            .any(|d| d.kind == DeviationKind::PaperDiffers)
    );
}
