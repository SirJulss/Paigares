//! PDF slides: a dropped file is granted, `pdf.import` turns it into pages with backgrounds
//! from the sizes pdf.js reports, `page.list` names them without loading pages and `blob.read`
//! hands the PDF back. The core never parses a PDF (ADR-0041); hostile files are refused or
//! stored as bytes, never decoded.

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use paigares_core::{Core, CoreHandle, MemoryBacking, Request};
use paigares_import_v03::synth::tiny_pdf;
use paigares_model::ops::*;
use paigares_model::pdf::{
    PDF_BYTES_MAX, PDF_PAGES_MAX, PdfFile, PdfImport, PdfImported, PdfPageSize,
};
use paigares_model::{ApiError, CoreRole, DocId, ErrorCode, Hash, SectionId, SessionId};
use proptest::prelude::*;
use support::{World, key, pdfgen};

const A4: PdfPageSize = PdfPageSize { w: 595.0, h: 842.0 };
const SLIDE: PdfPageSize = PdfPageSize { w: 960.0, h: 540.0 };

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// What the app does on a drop.
fn grant(core: &Core, path: &Path) -> String {
    core.grant_file(path.to_owned(), "main")
}

fn import_args(
    session: SessionId,
    course: DocId,
    section: SectionId,
    token: &str,
    pages: &[PdfPageSize],
) -> PdfImport {
    PdfImport {
        session,
        course,
        section,
        new_lecture: false,
        token: token.to_owned(),
        pages: pages.to_vec(),
    }
}

fn import(
    core: &Core,
    session: SessionId,
    course: DocId,
    section: SectionId,
    token: &str,
    pages: &[PdfPageSize],
) -> Result<PdfImported, ApiError> {
    as_window(core, &import_args(session, course, section, token, pages))
}

/// Runs `op` as the window "main", which the files in these tests were dropped on.
fn as_window<O>(core: &Core, op: &O) -> Result<O::Response, ApiError>
where
    O: paigares_model::ops::Operation,
    O::Response: serde::de::DeserializeOwned,
{
    core.run_as("main", op, None)
}

fn bytes(core: &Core, name: &str, args: serde_json::Value) -> Result<Vec<u8>, ApiError> {
    let mut request = Request::json(name, args);
    request.owner = Some("main".into());
    core.request(&request).map(paigares_core::Reply::into_bytes)
}

fn read(core: &Core, blob: Hash, offset: u64, len: u32) -> Result<Vec<u8>, ApiError> {
    bytes(
        core,
        "blob.read",
        serde_json::json!({ "blob": blob, "offset": offset, "len": len }),
    )
}

fn height(p: PdfPageSize) -> f32 {
    1000.0 * (p.h / p.w)
}

#[test]
fn slides_become_pages_with_their_aspect_ratio() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(595, 842), (960, 540), (595, 842)]);
    let path = write(dir.path(), "Folien 3.pdf", &pdf);
    let token = grant(&w.core, &path);
    let s = w.session();
    let c = w.course(s, "Algorithmen");

    // pdf.js loads the granted file through the core before the import.
    let info = w
        .core
        .run_as(
            "main",
            &PdfFile {
                token: token.clone(),
            },
            None,
        )
        .unwrap();
    assert_eq!(
        (info.name.as_str(), info.size),
        ("Folien 3.pdf", pdf.len() as u64)
    );
    let got = bytes(
        &w.core,
        "pdf.read",
        serde_json::json!({ "token": token, "offset": 0, "len": u32::MAX }),
    )
    .unwrap();
    assert_eq!(got, pdf);

    let sizes = [A4, SLIDE, A4];
    let done = import(&w.core, s, c.course, c.section, &token, &sizes).unwrap();
    assert_eq!(done.blob, Hash::of(&pdf));
    assert_eq!(done.pdf_pages, 3);
    // The new lecture's empty first page takes the first slide.
    assert_eq!(done.pages[0], c.page);
    assert_eq!(done.created, 2);
    assert!(done.undo.can_undo);

    let list = w.pages(c.course, c.section);
    assert_eq!(
        list.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
        done.pages
    );
    for (p, (n, size)) in list.pages.iter().zip([(1, A4), (2, SLIDE), (3, A4)]) {
        let bg = p.background.expect("every slide page has its background");
        assert_eq!((bg.blob, bg.page), (done.blob, n));
        assert_eq!((bg.rect.x, bg.rect.y, bg.rect.w), (0.0, 0.0, 1000.0));
        assert!((bg.rect.h - height(size)).abs() < 1e-3, "{bg:?}");
    }

    // The UI gets the stored PDF back through `blob.read`, in ranges.
    assert_eq!(read(&w.core, done.blob, 0, u32::MAX).unwrap(), pdf);
    assert_eq!(read(&w.core, done.blob, 9, 7).unwrap(), pdf[9..16]);
    assert!(
        read(&w.core, done.blob, pdf.len() as u64 + 10, 5)
            .unwrap()
            .is_empty()
    );
    let missing = read(&w.core, Hash::of(b"nothing"), 0, 1).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);

    // The grant is used up.
    let again = import(&w.core, s, c.course, c.section, &token, &sizes).unwrap_err();
    assert_eq!(key(&again), "error.file_token");

    // Ink on a slide page goes there as on any page.
    w.write(s, done.pages[1]);
    assert_eq!(w.pages(c.course, c.section).pages[1].strokes, 1);
}

#[test]
fn a_lecture_with_ink_keeps_its_pages_and_gets_the_slides_after_them() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "s.pdf", &tiny_pdf(&[(960, 540), (960, 540)]));
    let s = w.session();
    let c = w.course(s, "Mathe");
    w.write(s, c.page);
    let done = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[SLIDE, SLIDE],
    )
    .unwrap();
    assert_eq!(done.created, 2);
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 3);
    assert_eq!(list.pages[0].id, c.page);
    assert!(list.pages[0].background.is_none());
    assert_eq!(list.pages[1].id, done.pages[0]);
    assert_eq!(list.pages[2].id, done.pages[1]);
}

#[test]
fn the_same_pdf_again_adds_nothing_and_another_lecture_shares_the_blob() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(595, 842), (595, 842)]);
    let path = write(dir.path(), "a.pdf", &pdf);
    let copy = write(dir.path(), "copy of a.pdf", &pdf);
    let s = w.session();
    let c = w.course(s, "Theo");
    let first = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[A4, A4],
    )
    .unwrap();
    let again = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &copy),
        &[A4, A4],
    )
    .unwrap();
    assert_eq!(again.created, 0);
    assert!(again.already && !first.already);
    assert_eq!(again.pages, first.pages);
    assert_eq!(again.blob, first.blob);
    assert_eq!(w.pages(c.course, c.section).pages.len(), 2);

    // Still nothing new when a slide page is in the trash.
    w.core
        .run(
            &PageTrash {
                session: s,
                page: first.pages[1],
            },
            None,
        )
        .unwrap();
    let third = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[A4, A4],
    )
    .unwrap();
    assert_eq!((third.created, third.pages), (0, first.pages.clone()));

    let next = w
        .core
        .run(
            &SectionCreate {
                session: s,
                course: c.course,
                id: SectionId(w.id()),
            },
            None,
        )
        .unwrap();
    let other = import(
        &w.core,
        s,
        c.course,
        next.section.id,
        &grant(&w.core, &path),
        &[A4, A4],
    )
    .unwrap();
    assert_eq!(other.blob, first.blob);
    assert_eq!(other.pages.len(), 2);
    assert!(other.pages.iter().all(|p| !first.pages.contains(p)));
    assert_eq!(w.backing.blob_count(), 1);
}

#[test]
fn undo_takes_the_slides_back_and_they_can_come_again() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[(595, 842); 3]));
    let s = w.session();
    let c = w.course(s, "Netze");
    let first = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[A4; 3],
    )
    .unwrap();
    w.undo(s);
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 1);
    assert!(list.pages[0].background.is_none());
    let again = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[A4; 3],
    )
    .unwrap();
    assert_eq!(
        again.pages, first.pages,
        "the same ids, documents used again"
    );
    assert_eq!(w.pages(c.course, c.section).pages.len(), 3);
}

/// A drop in Kurs (or after the course chooser of the library) makes a new lecture; one undo
/// takes the lecture and its slides back.
#[test]
fn a_new_lecture_comes_with_the_slides_in_one_undo_step() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[(960, 540), (595, 842)]));
    let s = w.session();
    let c = w.course(s, "Kurs");
    let lecture = SectionId(w.id());
    let token = grant(&w.core, &path);
    let mut args = import_args(s, c.course, lecture, &token, &[SLIDE, A4]);
    args.new_lecture = true;
    let done = as_window(&w.core, &args).unwrap();
    assert_eq!(done.created, 1);
    assert_eq!(done.pages[0], first_page_id(lecture));
    let course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(course.sections.len(), 2);
    assert_eq!(course.sections[1].number, 2);
    let list = w.pages(c.course, lecture);
    assert_eq!(
        list.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
        done.pages
    );
    assert!(list.pages.iter().all(|p| p.background.is_some()));

    // The same call again (a retry with a new drop) adds nothing.
    args.token = grant(&w.core, &path);
    let again = as_window(&w.core, &args).unwrap();
    assert_eq!((again.created, again.pages), (0, done.pages.clone()));

    w.undo(s);
    let course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(course.sections.len(), 1);
}

/// `page.list` reads the backgrounds from the course, not from every page (review of PR 34,
/// finding 5).
#[test]
fn the_page_list_loads_no_page_documents() {
    let mut w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let n = 300;
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&vec![(960, 540); n]));
    let s = w.session();
    let c = w.course(s, "Viele");
    import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &vec![SLIDE; n],
    )
    .unwrap();
    w.restart();
    w.library();
    let before = w.backing.loads();
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), n);
    assert!(list.pages.iter().all(|p| p.background.is_some()));
    assert!(
        w.backing.loads() - before <= 1,
        "only the course document may load, not its {n} pages"
    );
}

#[test]
fn slides_survive_a_restart_and_pass_the_validator() {
    let src = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (595, 842)]);
    let path = write(src.path(), "a.pdf", &pdf);
    let (course, section, pages) = {
        let core = Core::open(CoreRole::Device, data.path()).unwrap();
        let s = core.run(&SessionOpen {}, None).unwrap().session;
        let mut ids = paigares_model::IdGenerator::new();
        let course = DocId(ids.next(1_797_400_000_000, [1; 10]));
        let section = SectionId(ids.next(1_797_400_000_001, [2; 10]));
        core.run(
            &CourseCreate {
                session: s,
                id: course,
                section,
                title: "Datenbanken".into(),
            },
            None,
        )
        .unwrap();
        let done = import(
            &core,
            s,
            course,
            section,
            &grant(&core, &path),
            &[SLIDE, A4],
        )
        .unwrap();
        (course, section, done.pages)
    };
    std::fs::remove_file(&path).unwrap();
    // Loading a course and a page runs the document validator (`check_doc`) over `backgrounds`
    // and `meta.bg`.
    let core = Core::open(CoreRole::Device, data.path()).unwrap();
    let list = core.run(&PageList { course, section }, None).unwrap();
    assert_eq!(list.pages.iter().map(|p| p.id).collect::<Vec<_>>(), pages);
    for p in &list.pages {
        let bg = p.background.unwrap();
        assert!(paigares_doc::page::background_valid(&bg));
        core.ink(&InkPage { page: p.id }).unwrap();
    }
    assert!((list.pages[0].background.unwrap().rect.h - 562.5).abs() < 1e-3);
    assert_eq!(read(&core, Hash::of(&pdf), 0, u32::MAX).unwrap(), pdf);
}

/// Imports `path` into a fresh course and expects a refusal that stored and wrote nothing.
fn refused(w: &World, path: &Path, pages: &[PdfPageSize]) -> ApiError {
    let s = w.session();
    let c = w.course(s, "Hostile");
    let blobs = w.backing.blob_count();
    let token = grant(&w.core, path);
    let err = import(&w.core, s, c.course, c.section, &token, pages).unwrap_err();
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 1);
    assert!(list.pages[0].background.is_none());
    assert_eq!(
        w.backing.blob_count(),
        blobs,
        "a refused import stores nothing"
    );
    err
}

#[test]
fn broken_and_hostile_files_are_refused_and_store_nothing() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let good = tiny_pdf(&[(595, 842)]);
    for (name, bytes) in [
        ("empty", Vec::new()),
        ("text", b"just some notes\n".to_vec()),
        ("late header", [vec![b' '; 2000], good.clone()].concat()),
    ] {
        let path = write(dir.path(), &format!("{name}.pdf"), &bytes);
        assert_eq!(
            key(&refused(&w, &path, &[A4])),
            "error.pdf_invalid",
            "{name}"
        );
    }
    // Not a regular file.
    assert_eq!(key(&refused(&w, dir.path(), &[A4])), "error.pdf_invalid");
    #[cfg(unix)]
    assert_eq!(
        key(&refused(&w, Path::new("/dev/null"), &[A4])),
        "error.pdf_invalid"
    );
    // Gone since the drop.
    let gone = refused(&w, &dir.path().join("gone.pdf"), &[A4]);
    assert_eq!(
        (gone.code, key(&gone)),
        (ErrorCode::NotFound, "error.pdf_unreadable")
    );
    assert!(
        gone.params.is_empty(),
        "the error says nothing about the path"
    );

    // Sizes pdf.js could never report, checked before the file is read.
    let path = write(dir.path(), "ok.pdf", &good);
    for sizes in [
        vec![PdfPageSize { w: 1.0, h: 1000.0 }],
        vec![PdfPageSize { w: 0.0, h: 0.0 }],
        vec![PdfPageSize {
            w: -595.0,
            h: 842.0,
        }],
        vec![PdfPageSize {
            w: 20_000.0,
            h: 20_000.0,
        }],
    ] {
        assert_eq!(key(&refused(&w, &path, &sizes)), "error.pdf_page_size");
    }
    let err = refused(&w, &path, &[]);
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::BadRequest, "error.pdf_empty")
    );
}

/// A token is the only way to name a file, and an unknown one tells nothing.
#[test]
fn only_granted_files_can_be_read() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Tokens");
    for token in ["", "/etc/passwd", "00000000000000000000000000000000"] {
        let err = import(&w.core, s, c.course, c.section, token, &[A4]).unwrap_err();
        assert_eq!(
            (err.code, key(&err)),
            (ErrorCode::NotFound, "error.file_token")
        );
        assert!(err.params.is_empty());
        let err = as_window(
            &w.core,
            &PdfFile {
                token: token.into(),
            },
        )
        .unwrap_err();
        assert_eq!(key(&err), "error.file_token");
    }
    // The oldest of too many grants goes.
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[(595, 842)]));
    let first = grant(&w.core, &path);
    for _ in 0..paigares_model::pdf::FILE_GRANTS_MAX {
        grant(&w.core, &path);
    }
    let err = as_window(&w.core, &PdfFile { token: first }).unwrap_err();
    assert_eq!(key(&err), "error.file_token");
}

/// Security recheck of PR 34: a grant belongs to the window the file was dropped on, ends with
/// it, and is the file as it was at the drop: opened once, never by its path again.
#[test]
fn a_grant_is_the_dropped_file_of_one_window() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Fenster");
    let dir = tempfile::tempdir().unwrap();
    let first = tiny_pdf(&[(595, 842)]);
    let path = write(dir.path(), "a.pdf", &first);

    // Another window cannot use the token.
    let token = grant(&w.core, &path);
    let other = w.core.run_as(
        "editor-2",
        &PdfFile {
            token: token.clone(),
        },
        None,
    );
    assert_eq!(key(&other.unwrap_err()), "error.file_token");
    let args = import_args(s, c.course, c.section, &token, &[A4]);
    assert_eq!(
        key(&w.core.run_as("editor-2", &args, None).unwrap_err()),
        "error.file_token"
    );
    assert_eq!(
        key(&w.core.run(&args, None).unwrap_err()),
        "error.file_token"
    );

    // The file is replaced at its path after the drop: the import stores what was dropped.
    let swapped = write(dir.path(), "b.pdf", &tiny_pdf(&[(960, 540), (960, 540)]));
    std::fs::rename(&swapped, &path).unwrap();
    let info = as_window(
        &w.core,
        &PdfFile {
            token: token.clone(),
        },
    )
    .unwrap();
    assert_eq!(info.size, first.len() as u64);
    let done = as_window(&w.core, &args).unwrap();
    assert_eq!(done.blob, Hash::of(&first));

    // Closing the window ends its grants.
    let token = grant(&w.core, &path);
    w.core.release("main");
    let err = as_window(&w.core, &PdfFile { token }).unwrap_err();
    assert_eq!(key(&err), "error.file_token");
}

/// A link is not followed: the drop names the link, and a link can point anywhere.
#[cfg(unix)]
#[test]
fn a_dropped_link_is_refused() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let target = write(dir.path(), "real.pdf", &tiny_pdf(&[(595, 842)]));
    let link = dir.path().join("link.pdf");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(key(&refused(&w, &link, &[A4])), "error.pdf_invalid");
}

/// A drop reaches the windows as a token and a name, never as a path.
#[test]
fn a_drop_is_announced_with_a_token() {
    let w = World::new();
    let seen: Arc<std::sync::Mutex<Vec<Event>>> = Arc::default();
    let sink: paigares_core::EventSink = {
        let seen = seen.clone();
        Box::new(move |e| seen.lock().unwrap().push(e.clone()))
    };
    w.core
        .subscribe(vec![Topic::Files], Some("editor-2".into()), sink)
        .unwrap();
    // Another window hears nothing of the drop.
    let elsewhere: Arc<std::sync::Mutex<Vec<Event>>> = Arc::default();
    let other: paigares_core::EventSink = {
        let elsewhere = elsewhere.clone();
        Box::new(move |e| elsewhere.lock().unwrap().push(e.clone()))
    };
    w.core
        .subscribe(vec![Topic::Files], Some("main".into()), other)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "Folien.pdf", &tiny_pdf(&[(595, 842)]));
    let token = w.core.grant_file(path.clone(), "editor-2");
    assert_eq!(token.len(), 32);
    let events = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(
        events,
        vec![Event::FileDropped {
            token: token.clone(),
            name: "Folien.pdf".into(),
            window: "editor-2".into(),
        }]
    );
    let json = serde_json::to_string(&events).unwrap();
    assert!(!json.contains(dir.path().to_str().unwrap()));
    assert_ne!(token, w.core.grant_file(path, "editor-2"));
    assert!(elsewhere.lock().unwrap().is_empty());
}

#[test]
fn the_size_and_page_caps_hold() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    // A sparse file one byte over the cap: refused from its size, never read.
    let big = dir.path().join("big.pdf");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(PDF_BYTES_MAX + 1).unwrap();
    drop(f);
    let err = refused(&w, &big, &[A4]);
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::PayloadTooLarge, "error.pdf_too_large")
    );

    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[(100, 100)]));
    let many = vec![PdfPageSize { w: 100.0, h: 100.0 }; PDF_PAGES_MAX as usize + 1];
    let err = refused(&w, &path, &many);
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::PayloadTooLarge, "error.pdf_pages")
    );
}

#[test]
fn a_lecture_in_the_trash_takes_no_slides() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[(595, 842)]));
    let s = w.session();
    let c = w.course(s, "Weg");
    w.core
        .run(
            &CourseTrash {
                session: s,
                course: c.course,
            },
            None,
        )
        .unwrap();
    let err = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[A4],
    )
    .unwrap_err();
    assert_eq!(key(&err), "error.in_trash");
    assert_eq!(w.backing.blob_count(), 0);
}

/// Review of PR 34, finding 1: a flate bomb (an object stream that inflates to 1 GiB, no xref)
/// is stored as its bytes; nothing decodes it. Before, the parser inflated it in full and a
/// larger one aborted the app. `pdf_memory.rs` checks the peak memory.
#[test]
fn a_flate_bomb_is_never_inflated() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let bomb = pdfgen::flate_bomb(1024);
    assert!(bomb.len() < 8 * 1024 * 1024);
    let path = write(dir.path(), "bomb.pdf", &bomb);
    let s = w.session();
    let c = w.course(s, "Bombe");
    let started = Instant::now();
    let done = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[PdfPageSize { w: 100.0, h: 100.0 }],
    )
    .unwrap();
    assert_eq!(done.blob, Hash::of(&bomb));
    assert!(started.elapsed() < Duration::from_secs(10));
}

/// Review of PR 34, finding 2: a file that took the old parser minutes must not hold the core.
/// While `pdf.import` copies a file on its worker, other calls through the queue answer at once.
#[test]
fn an_import_never_holds_the_queue() {
    let dir = tempfile::tempdir().unwrap();
    // 64 MiB: a PDF header, then the nested dictionaries that made the old parser crawl.
    let mut big = pdfgen::nested_dicts(64 * 1024 * 1024 / 5);
    big.truncate(64 * 1024 * 1024);
    let path = write(dir.path(), "slow.pdf", &big);
    let backing = MemoryBacking::new();
    let core = Arc::new(
        Core::with(
            CoreRole::Device,
            Box::new(backing.clone()),
            Arc::new(paigares_core::ManualEnv::new(7, support::START_MS)),
            paigares_core::Options::default(),
        )
        .unwrap(),
    );
    let handle = CoreHandle::spawn(core.clone());
    let as_main = |name: &str, args: serde_json::Value| {
        let mut request = Request::json(name, args);
        request.owner = Some("main".into());
        request
    };
    let call = |name: &str, args: serde_json::Value| handle.call_blocking(as_main(name, args));
    let s: SessionOpened = serde_json::from_value(
        call("session.open", serde_json::json!({}))
            .unwrap()
            .into_json(),
    )
    .unwrap();
    let w = World::new();
    let course = DocId(w.id());
    let section = SectionId(w.id());
    call(
        "course.create",
        serde_json::json!({"session": s.session, "id": course, "section": section, "title": "Q"}),
    )
    .unwrap();
    let token = core.grant_file(path.clone(), "main");
    let import = handle.call(as_main(
        "pdf.import",
        serde_json::to_value(import_args(s.session, course, section, &token, &[SLIDE])).unwrap(),
    ));
    // Calls behind the import answer while it runs.
    let mut slowest = Duration::ZERO;
    for _ in 0..20 {
        let t = Instant::now();
        call("library.list", serde_json::json!({})).unwrap();
        slowest = slowest.max(t.elapsed());
    }
    let done: PdfImported =
        serde_json::from_value(import.wait().unwrap().unwrap().into_json()).unwrap();
    assert_eq!(done.pdf_pages, 1);
    assert!(
        slowest < Duration::from_millis(500),
        "a call waited {slowest:?}"
    );
}

/// Security recheck of PR 34: one token, many imports at once. Only one may copy the file; the
/// others are refused at once instead of copying 32 MiB each and failing afterwards.
#[test]
fn one_token_is_copied_once_however_many_imports_race() {
    let dir = tempfile::tempdir().unwrap();
    let mut big = tiny_pdf(&[(960, 540)]);
    big.resize(32 * 1024 * 1024, b' ');
    let path = write(dir.path(), "big.pdf", &big);
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Race");
    let token = grant(&w.core, &path);
    let args = import_args(s, c.course, c.section, &token, &[SLIDE]);
    let barrier = std::sync::Barrier::new(8);
    let results: Vec<Result<PdfImported, ApiError>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    as_window(&w.core, &args)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(
        results.iter().filter(|r| r.is_ok()).count(),
        1,
        "{results:?}"
    );
    assert_eq!(
        w.backing.blob_copies(),
        1,
        "the file was copied more than once"
    );
    for err in results.iter().filter_map(|r| r.as_ref().err()) {
        assert_eq!(err.code, ErrorCode::Conflict, "{err:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any bytes, any reported sizes: the import either writes valid backgrounds or refuses
    /// and stores nothing; the core never panics and stays usable. The structures the reviewer
    /// named (xref and object streams, flate, nested dictionaries) are among the seeds; the core
    /// reads none of them, so any bytes stand for any PDF.
    #[test]
    fn any_file_and_any_sizes_import_or_refuse(
        seed in 0usize..5,
        edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..16),
        sizes in prop::collection::vec((-10.0f32..20_000.0, -10.0f32..20_000.0), 0..6),
    ) {
        let w = World::new();
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = match seed {
            0 => tiny_pdf(&[(595, 842), (960, 540)]),
            1 => pdfgen::xref_stream_pdf(),
            2 => pdfgen::flate_bomb(4),
            3 => pdfgen::nested_dicts(1000),
            _ => b"%PDF-1.7\n".to_vec(),
        };
        for (at, b) in edits {
            let i = at.index(bytes.len());
            bytes[i] = b;
        }
        let path = write(dir.path(), "m.pdf", &bytes);
        let pages: Vec<PdfPageSize> = sizes.iter().map(|&(w, h)| PdfPageSize { w, h }).collect();
        let s = w.session();
        let c = w.course(s, "Fuzz");
        match import(&w.core, s, c.course, c.section, &grant(&w.core, &path), &pages) {
            Ok(done) => {
                prop_assert_eq!(done.pdf_pages as usize, pages.len());
                for p in w.pages(c.course, c.section).pages {
                    let bg = p.background.unwrap();
                    prop_assert!(paigares_doc::page::background_valid(&bg));
                    prop_assert!(bg.rect.h >= 125.0 - 1e-3 && bg.rect.h <= 8000.0 + 1e-3);
                }
            }
            Err(_) => prop_assert_eq!(w.backing.blob_count(), 0),
        }
        w.pages(c.course, c.section);
    }
}

/// A stand-in for the app's system file dialog: answers what it was given, after `wait`, and
/// notes the window it was opened over.
struct Dialog {
    answer: Option<PathBuf>,
    wait: Duration,
    windows: std::sync::Mutex<Vec<String>>,
}

impl paigares_core::OpenDialog for Dialog {
    fn choose_pdf(&self, window: &str) -> Option<PathBuf> {
        self.windows.lock().unwrap().push(window.to_owned());
        std::thread::sleep(self.wait);
        self.answer.clone()
    }
}

fn dialog(answer: Option<PathBuf>, wait: Duration) -> Arc<Dialog> {
    Arc::new(Dialog {
        answer,
        wait,
        windows: std::sync::Mutex::default(),
    })
}

fn choose(core: &Core, window: &str) -> Result<paigares_model::pdf::PdfChosen, ApiError> {
    core.run_as(window, &paigares_model::pdf::PdfChoose {}, None)
}

/// "Datei wählen" (ADR-0049): the chosen file is granted to the window that asked, as a drop,
/// and only the answer names it: no `file_dropped`, no path.
#[test]
fn a_chosen_pdf_is_granted_to_the_window_that_asked() {
    use paigares_model::pdf::PdfChosen;
    let w = World::new();
    let seen: Arc<std::sync::Mutex<Vec<Event>>> = Arc::default();
    let sink: paigares_core::EventSink = {
        let seen = seen.clone();
        Box::new(move |e| seen.lock().unwrap().push(e.clone()))
    };
    w.core
        .subscribe(vec![Topic::Files], Some("main".into()), sink)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (960, 540)]);
    let path = write(dir.path(), "Folien VL3.pdf", &pdf);
    let open = dialog(Some(path), Duration::ZERO);
    w.core.set_open_dialog(open.clone());

    let PdfChosen::File { token, name } = choose(&w.core, "main").unwrap() else {
        panic!("a file was chosen");
    };
    assert_eq!(name, "Folien VL3.pdf");
    assert_eq!(*open.windows.lock().unwrap(), vec!["main".to_owned()]);
    assert!(
        seen.lock().unwrap().is_empty(),
        "no file_dropped for a chosen file"
    );
    let answer = serde_json::to_string(&PdfChosen::File {
        token: token.clone(),
        name,
    })
    .unwrap();
    assert!(!answer.contains(dir.path().to_str().unwrap()));
    // Another window cannot use the grant; the window that asked imports it.
    let elsewhere = w
        .core
        .run_as(
            "editor-2",
            &PdfFile {
                token: token.clone(),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&elsewhere), "error.file_token");
    let s = w.session();
    let c = w.course(s, "Algorithmen");
    let done = import(&w.core, s, c.course, c.section, &token, &[SLIDE, SLIDE]).unwrap();
    assert_eq!((done.pdf_pages, done.blob), (2, Hash::of(&pdf)));
}

#[test]
fn a_cancelled_dialog_grants_nothing_and_without_a_dialog_there_is_none() {
    use paigares_model::pdf::PdfChosen;
    let w = World::new();
    // No dialog: a browser, a test.
    let e = choose(&w.core, "main").unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotImplemented, "error.not_implemented")
    );
    w.core.set_open_dialog(dialog(None, Duration::ZERO));
    assert_eq!(choose(&w.core, "main").unwrap(), PdfChosen::Cancelled);
    // A call from no window has nothing to hold a grant.
    let e = w
        .core
        .run(&paigares_model::pdf::PdfChoose {}, None)
        .unwrap_err();
    assert_eq!(key(&e), "error.not_implemented");
}

/// A chosen file that is not a PDF is granted like a dropped one and refused by `pdf.file`.
#[test]
fn a_chosen_file_that_is_no_pdf_is_refused_like_a_drop() {
    use paigares_model::pdf::PdfChosen;
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "Notizen.txt", b"just text, no header");
    w.core.set_open_dialog(dialog(Some(path), Duration::ZERO));
    let PdfChosen::File { token, .. } = choose(&w.core, "main").unwrap() else {
        panic!("a file was chosen");
    };
    let e = as_window(&w.core, &PdfFile { token }).unwrap_err();
    assert_eq!(key(&e), "error.pdf_invalid");
}

/// The dialog stays open as long as the person needs: other calls answer meanwhile, and a
/// second dialog is refused at once.
#[test]
fn an_open_dialog_never_holds_the_queue_and_opens_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "Folien.pdf", &tiny_pdf(&[(960, 540)]));
    let core = Arc::new(Core::new(CoreRole::Device));
    core.set_open_dialog(dialog(Some(path), Duration::from_millis(1500)));
    let handle = CoreHandle::spawn(core.clone());
    let as_main = |name: &str| {
        let mut request = Request::json(name, serde_json::json!({}));
        request.owner = Some("main".into());
        request
    };
    let first = handle.call(as_main("pdf.choose"));
    // Give the dialog a moment to open.
    std::thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    handle.call_blocking(as_main("library.list")).unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "a call waited for the dialog"
    );
    let second = handle.call_blocking(as_main("pdf.choose")).unwrap_err();
    assert_eq!(
        (second.code, key(&second)),
        (ErrorCode::Conflict, "error.dialog_open")
    );
    let chosen: paigares_model::pdf::PdfChosen =
        serde_json::from_value(first.wait().unwrap().unwrap().into_json()).unwrap();
    assert!(matches!(
        chosen,
        paigares_model::pdf::PdfChosen::File { .. }
    ));
}

/// A dialog that tells the test that it is open, and answers its file once the test closes it.
struct Slow {
    opened: std::sync::mpsc::Sender<()>,
    close: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
    path: PathBuf,
}

impl paigares_core::OpenDialog for Slow {
    fn choose_pdf(&self, _window: &str) -> Option<PathBuf> {
        self.opened.send(()).unwrap();
        self.close.lock().unwrap().recv().unwrap();
        Some(self.path.clone())
    }
}

/// As for the save dialog (`export.rs`): a window that closed or reloaded while its dialog was
/// open gets no grant, which nobody would take back.
#[test]
fn a_window_that_closed_while_its_dialog_was_open_gets_no_file() {
    use paigares_model::pdf::PdfChosen;
    let dir = tempfile::tempdir().unwrap();
    let (opened, is_open) = std::sync::mpsc::channel();
    let (close, closed) = std::sync::mpsc::channel();
    let w = World::new();
    w.core.set_open_dialog(Arc::new(Slow {
        opened,
        close: std::sync::Mutex::new(closed),
        path: write(dir.path(), "Folien.pdf", &tiny_pdf(&[(960, 540)])),
    }));
    std::thread::scope(|threads| {
        let asked = threads.spawn(|| choose(&w.core, "main"));
        is_open.recv().unwrap();
        w.core.release("main");
        close.send(()).unwrap();
        assert_eq!(asked.join().unwrap().unwrap(), PdfChosen::Cancelled);

        // Another window that closes takes nothing from this one.
        let asked = threads.spawn(|| choose(&w.core, "main"));
        is_open.recv().unwrap();
        w.core.release("editor-2");
        close.send(()).unwrap();
        assert!(matches!(
            asked.join().unwrap().unwrap(),
            PdfChosen::File { .. }
        ));
    });
}

/// The drop hint: a file dragged over a window is told to that window alone.
#[test]
fn a_file_over_a_window_is_told_to_that_window() {
    let w = World::new();
    let heard = |window: &str| {
        let seen: Arc<std::sync::Mutex<Vec<Event>>> = Arc::default();
        let sink: paigares_core::EventSink = {
            let seen = seen.clone();
            Box::new(move |e| seen.lock().unwrap().push(e.clone()))
        };
        w.core
            .subscribe(vec![Topic::Files], Some(window.into()), sink)
            .unwrap();
        seen
    };
    let main = heard("main");
    let other = heard("editor-2");
    w.core.file_hover("main", true, 0);
    w.core.file_hover("main", false, 2);
    assert_eq!(
        *main.lock().unwrap(),
        vec![
            Event::FileHover {
                window: "main".into(),
                over: true,
                dropped: 0,
            },
            Event::FileHover {
                window: "main".into(),
                over: false,
                dropped: 2,
            },
        ]
    );
    assert!(other.lock().unwrap().is_empty());
}

/// Several files dropped at once: none is granted, and the window hears how many came, so it
/// can say "one at a time" (pdf-import.md, `drop.rejected`).
#[test]
fn a_drop_of_several_files_grants_none() {
    let dir = tempfile::tempdir().unwrap();
    let a = write(dir.path(), "a.pdf", &tiny_pdf(&[(960, 540)]));
    let b = write(dir.path(), "b.pdf", &tiny_pdf(&[(960, 540)]));
    let core = Arc::new(Core::new(CoreRole::Device));
    let handle = CoreHandle::spawn(core.clone());
    let (tx, rx) = std::sync::mpsc::channel::<Event>();
    let sink: paigares_core::EventSink = Box::new(move |e| {
        let _ = tx.send(e.clone());
    });
    handle
        .subscribe(vec![Topic::Files], Some("main".into()), sink)
        .wait()
        .unwrap()
        .unwrap();
    handle.drop_files(&[a, b], "main");
    let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        first,
        Event::FileHover {
            window: "main".into(),
            over: false,
            dropped: 2,
        }
    );
    assert!(
        rx.recv_timeout(Duration::from_millis(500)).is_err(),
        "nothing was granted"
    );
    // One file is granted as before.
    let one = write(dir.path(), "c.pdf", &tiny_pdf(&[(960, 540)]));
    handle.drop_files(&[one], "main");
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::FileHover { dropped: 1, .. }
    ));
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        Event::FileDropped { .. }
    ));
}

/// A core on its queue, as the app runs it, with storage the test can slow down.
struct Queued {
    w: World,
    backing: MemoryBacking,
    core: Arc<Core>,
    handle: CoreHandle,
    session: SessionId,
    course: DocId,
    section: SectionId,
    page: DocId,
}

impl Queued {
    fn new() -> Queued {
        let backing = MemoryBacking::new();
        let core = Arc::new(
            Core::with(
                CoreRole::Device,
                Box::new(backing.clone()),
                Arc::new(paigares_core::ManualEnv::new(7, support::START_MS)),
                paigares_core::Options::default(),
            )
            .unwrap(),
        );
        let handle = CoreHandle::spawn(core.clone());
        let w = World::new();
        let opened: SessionOpened = serde_json::from_value(
            handle
                .call_blocking(Queued::request("session.open", serde_json::json!({})))
                .unwrap()
                .into_json(),
        )
        .unwrap();
        let (course, section) = (DocId(w.id()), SectionId(w.id()));
        let made: CourseCreated = serde_json::from_value(
            handle
                .call_blocking(Queued::request(
                    "course.create",
                    serde_json::json!({
                        "session": opened.session, "id": course, "section": section, "title": "Q",
                    }),
                ))
                .unwrap()
                .into_json(),
        )
        .unwrap();
        Queued {
            w,
            backing,
            core,
            handle,
            session: opened.session,
            course,
            section,
            page: made.page,
        }
    }

    fn request(name: &str, args: serde_json::Value) -> Request {
        let mut request = Request::json(name, args);
        request.owner = Some("main".into());
        request
    }

    /// One fresh stroke on `page`, through the queue, until the core answered: it is saved.
    fn write(&self, page: DocId) -> Duration {
        let batch = paigares_model::wire::InkBatch {
            page,
            rev: 0,
            records: vec![self.w.stroke(100.0, 200.0)],
        };
        let mut request = Queued::request(
            "ink.add",
            serde_json::json!({ "session": self.session, "page": page }),
        );
        request.payload = batch.encode();
        let t = Instant::now();
        self.handle.call_blocking(request).unwrap();
        t.elapsed()
    }

    fn pages(&self) -> Pages {
        serde_json::from_value(
            self.handle
                .call_blocking(Queued::request(
                    "page.list",
                    serde_json::json!({ "course": self.course, "section": self.section }),
                ))
                .unwrap()
                .into_json(),
        )
        .unwrap()
    }

    fn import_request(&self, token: &str, pages: &[PdfPageSize]) -> Request {
        Queued::request(
            "pdf.import",
            serde_json::to_value(import_args(
                self.session,
                self.course,
                self.section,
                token,
                pages,
            ))
            .unwrap(),
        )
    }

    /// Waits until a copy into the blob store is under way.
    fn copying(&self, copies: u64) {
        let t = Instant::now();
        while self.backing.blob_copies() < copies {
            assert!(t.elapsed() < Duration::from_secs(10), "no copy started");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// The save budget (docs/budgets.md, row 9): 50 ms at p95 after pen-up. Of twenty strokes the
/// slowest but one has to make it, and none may wait for the copy.
fn within_the_save_budget(mut waits: Vec<Duration>, what: &str) {
    waits.sort();
    let p95 = waits[waits.len() * 95 / 100 - 1];
    assert!(
        p95 <= Duration::from_millis(50),
        "{what}: a stroke waited {p95:?} at p95"
    );
    let slowest = waits[waits.len() - 1];
    assert!(
        slowest < Duration::from_millis(500),
        "{what}: a stroke waited {slowest:?}"
    );
}

/// Review of PR 100, finding 1 (P0): while a PDF of any size is copied, hashed and synced,
/// every stroke reaches the core and is saved. The blob store does not answer here for as long
/// as the test holds it; `ink.add` answers meanwhile, for the copy ahead (`pdf.store`) and for
/// an import that copies itself.
#[test]
fn strokes_are_saved_while_the_blob_store_copies_a_pdf() {
    let q = Queued::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (960, 540)]);
    let path = write(dir.path(), "Folien.pdf", &pdf);
    let token = q.core.grant_file(path, "main");

    q.backing.hold_blobs(true);
    let store = q.handle.call(Queued::request(
        "pdf.store",
        serde_json::json!({ "token": token }),
    ));
    q.copying(1);
    let waits: Vec<Duration> = (0..20).map(|_| q.write(q.page)).collect();
    assert_eq!(
        q.pages().pages[0].strokes,
        20,
        "the strokes are in the core"
    );
    // The copy still has not ended: nothing of the import is in the lecture.
    assert_eq!(q.pages().pages.len(), 1);
    assert!(q.pages().pages[0].background.is_none());
    // Another copy or import meanwhile is refused at once, without waiting.
    let second = q
        .handle
        .call_blocking(q.import_request(&token, &[SLIDE, SLIDE]))
        .unwrap_err();
    assert_eq!(second.code, ErrorCode::Conflict, "{second:?}");
    q.backing.hold_blobs(false);
    let stored: paigares_model::pdf::PdfStored =
        serde_json::from_value(store.wait().unwrap().unwrap().into_json()).unwrap();
    assert_eq!(stored.blob, Hash::of(&pdf));
    within_the_save_budget(waits, "pdf.store");

    // The commit is short and copies nothing again, even with the blob store slow.
    q.backing.hold_blobs(true);
    let t = Instant::now();
    let done: PdfImported = serde_json::from_value(
        q.handle
            .call_blocking(q.import_request(&token, &[SLIDE, SLIDE]))
            .unwrap()
            .into_json(),
    )
    .unwrap();
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "{:?}",
        t.elapsed()
    );
    assert_eq!(q.backing.blob_copies(), 1, "the file was copied again");
    q.backing.hold_blobs(false);
    // The strokes written during the copy kept their page: it took no slide, the slides
    // follow it.
    assert_eq!((done.created, done.pages.len()), (2, 2));
    let list = q.pages();
    assert_eq!(list.pages.len(), 3);
    assert_eq!((list.pages[0].id, list.pages[0].strokes), (q.page, 20));
    assert!(list.pages[0].background.is_none());
    assert_eq!(list.pages[1].background.unwrap().blob, stored.blob);

    // An import that copies the file itself holds no stroke either.
    let other = write(dir.path(), "b.pdf", &tiny_pdf(&[(595, 842)]));
    let token = q.core.grant_file(other, "main");
    q.backing.hold_blobs(true);
    let import = q.handle.call(q.import_request(&token, &[A4]));
    q.copying(2);
    let waits: Vec<Duration> = (0..20).map(|_| q.write(q.page)).collect();
    assert_eq!(q.pages().pages.len(), 3);
    q.backing.hold_blobs(false);
    import.wait().unwrap().unwrap();
    within_the_save_budget(waits, "pdf.import");
    assert_eq!(q.pages().pages[0].strokes, 40);
    assert_eq!(q.pages().pages.len(), 4);
}

fn store(core: &Core, token: &str) -> Result<paigares_model::pdf::PdfStored, ApiError> {
    as_window(
        core,
        &paigares_model::pdf::PdfStore {
            token: token.to_owned(),
        },
    )
}

/// Which page is the lecture's blank first page is read when the pages are written, not
/// before the copy: without a stroke in between the first slide goes onto it, with one the
/// page keeps its ink and no slide.
#[test]
fn the_blank_first_page_is_decided_when_the_pages_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (960, 540)]);
    for stroke in [false, true] {
        let w = World::new();
        let s = w.session();
        let c = w.course(s, "Analysis");
        let token = grant(&w.core, &write(dir.path(), "s.pdf", &pdf));
        let blob = store(&w.core, &token).unwrap().blob;
        assert_eq!(w.pages(c.course, c.section).pages.len(), 1);
        if stroke {
            w.write(s, c.page);
        }
        let done = import(&w.core, s, c.course, c.section, &token, &[SLIDE, SLIDE]).unwrap();
        assert_eq!(w.backing.blob_copies(), 1);
        let list = w.pages(c.course, c.section);
        if stroke {
            assert_eq!((done.created, list.pages.len()), (2, 3));
            assert!(list.pages[0].background.is_none());
            assert_eq!(list.pages[0].strokes, 1);
        } else {
            assert_eq!((done.created, list.pages.len()), (1, 2));
            assert_eq!(done.pages[0], c.page);
            assert_eq!(list.pages[0].background.unwrap().blob, blob);
        }
        // The grant is used up.
        assert_eq!(
            key(&store(&w.core, &token).unwrap_err()),
            "error.file_token"
        );
    }
}

/// `pdf.store` takes only a granted file of the caller's window, stores nothing of a refused
/// one, and a failed copy leaves the grant usable.
#[test]
fn a_copy_ahead_needs_the_grant_and_leaves_it_usable() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let token = grant(
        &w.core,
        &write(dir.path(), "s.pdf", &tiny_pdf(&[(960, 540)])),
    );
    assert_eq!(
        key(&store(&w.core, "no such token").unwrap_err()),
        "error.file_token"
    );
    let elsewhere = w
        .core
        .run_as(
            "editor-2",
            &paigares_model::pdf::PdfStore {
                token: token.clone(),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&elsewhere), "error.file_token");
    let text = grant(&w.core, &write(dir.path(), "n.txt", b"no header"));
    assert_eq!(
        key(&store(&w.core, &text).unwrap_err()),
        "error.pdf_invalid"
    );
    assert_eq!(w.backing.blob_count(), 0);
    // Twice is the same blob; the import after it writes the pages.
    let blob = store(&w.core, &token).unwrap().blob;
    assert_eq!(store(&w.core, &token).unwrap().blob, blob);
    let s = w.session();
    let c = w.course(s, "Q");
    let done = import(&w.core, s, c.course, c.section, &token, &[SLIDE]).unwrap();
    assert_eq!(done.blob, blob);
    // A stored blob that is gone again (a restore, a cleanup) is copied by the import.
    let token = grant(
        &w.core,
        &write(dir.path(), "t.pdf", &tiny_pdf(&[(595, 842)])),
    );
    let blob = store(&w.core, &token).unwrap().blob;
    w.backing.drop_blob(&blob);
    let other = w.course(s, "R");
    let done = import(&w.core, s, other.course, other.section, &token, &[A4]).unwrap();
    assert_eq!(done.blob, blob);
    assert!(read(&w.core, blob, 0, 5).unwrap().starts_with(b"%PDF-"));
}

/// A crash between the copy and the commit leaves nothing half: the lecture is as it was, no
/// page names a file, and the copied blob is an unused blob as after any broken import.
#[test]
fn a_crash_between_the_copy_and_the_commit_adds_nothing() {
    let mut w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (960, 540)]);
    let path = write(dir.path(), "s.pdf", &pdf);
    let s = w.session();
    let c = w.course(s, "Analysis");
    let stroke = w.write(s, c.page);
    let token = grant(&w.core, &path);
    store(&w.core, &token).unwrap();
    w.restart();
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 1);
    assert!(list.pages[0].background.is_none());
    assert_eq!(w.ids_on(c.page), vec![stroke]);
    assert_eq!(w.backing.blob_count(), 1);
    // The grant died with the process; the file imports again, onto the same blob.
    let s = w.session();
    assert_eq!(
        key(&import(&w.core, s, c.course, c.section, &token, &[SLIDE, SLIDE]).unwrap_err()),
        "error.file_token"
    );
    let done = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[SLIDE, SLIDE],
    )
    .unwrap();
    assert_eq!((done.blob, done.created), (Hash::of(&pdf), 2));
    assert_eq!(w.backing.blob_count(), 1);
}

fn remove(
    w: &World,
    session: SessionId,
    course: DocId,
    section: SectionId,
    blob: Hash,
    lecture: bool,
) -> paigares_model::pdf::PdfRemoved {
    w.core
        .run(
            &paigares_model::pdf::PdfRemove {
                session,
                course,
                section,
                blob,
                lecture,
            },
            None,
        )
        .unwrap()
}

/// Review of PR 100, finding 2: taking an import back never puts a page in the trash that was
/// there before the import or that holds ink. Such a page only loses the slide behind it.
#[test]
fn taking_slides_back_keeps_the_pages_that_were_there_and_the_pages_with_ink() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "s.pdf", &tiny_pdf(&[(960, 540); 4]));
    let s = w.session();
    let c = w.course(s, "Analysis");
    // The first slide goes onto the lecture's blank first page.
    let done = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[SLIDE; 4],
    )
    .unwrap();
    assert_eq!((done.pages[0], done.created), (c.page, 3));
    // Written since: a stroke on the first page and one on the third slide.
    let own = w.write(s, c.page);
    let on_slide = w.write(s, done.pages[2]);

    let gone = remove(&w, s, c.course, c.section, done.blob, false);
    assert_eq!(gone.kept, vec![c.page, done.pages[2]]);
    assert_eq!(gone.trashed, vec![done.pages[1], done.pages[3]]);
    assert!(!gone.lecture_trashed);
    let list = w.pages(c.course, c.section);
    assert_eq!(
        list.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![c.page, done.pages[2]]
    );
    assert!(list.pages.iter().all(|p| p.background.is_none()));
    assert_eq!(w.ids_on(c.page), vec![own]);
    assert_eq!(w.ids_on(done.pages[2]), vec![on_slide]);
    assert_eq!(w.trash().items.len(), 2);
    // Again: nothing shows the PDF any more, nothing changes.
    let again = remove(&w, s, c.course, c.section, done.blob, false);
    assert!(again.kept.is_empty() && again.trashed.is_empty());
    // One step: an undo brings every slide back, behind the ink.
    assert!(w.undo(s).applied);
    let list = w.pages(c.course, c.section);
    assert_eq!(
        list.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
        done.pages
    );
    assert!(list.pages.iter().all(|p| p.background.is_some()));
    assert!(w.trash().items.is_empty());
    assert_eq!(w.ids_on(c.page), vec![own]);
}

/// A lecture the import made goes to the trash as a whole only while nothing was written in
/// it; with ink it stays, and its inked pages keep their place without the slide.
#[test]
fn taking_back_a_new_lecture_keeps_it_once_it_holds_ink() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "s.pdf", &tiny_pdf(&[(960, 540); 3]));
    let s = w.session();
    let c = w.course(s, "Analysis");
    let lecture = |section: SectionId| {
        let mut args = import_args(s, c.course, section, &grant(&w.core, &path), &[SLIDE; 3]);
        args.new_lecture = true;
        as_window(&w.core, &args).unwrap()
    };
    // Untouched: the lecture goes, as one entry of the trash.
    let empty = SectionId(w.id());
    let done = lecture(empty);
    let gone = remove(&w, s, c.course, empty, done.blob, true);
    assert!(gone.lecture_trashed);
    assert!(gone.trashed.is_empty() && gone.kept.is_empty());
    assert_eq!(w.trash().items.len(), 1);
    let e = w
        .core
        .run(
            &PageList {
                course: c.course,
                section: empty,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.in_trash");

    // Written in: the lecture stays with the page that has the ink.
    let used = SectionId(w.id());
    let done = lecture(used);
    let stroke = w.write(s, done.pages[1]);
    let gone = remove(&w, s, c.course, used, done.blob, true);
    assert!(!gone.lecture_trashed);
    // The lecture's own first page is no page the import derived: it stays, empty.
    assert_eq!(gone.kept, vec![done.pages[0], done.pages[1]]);
    assert_eq!(gone.trashed, vec![done.pages[2]]);
    let list = w.pages(c.course, used);
    assert_eq!(list.pages.len(), 2);
    assert!(list.pages.iter().all(|p| p.background.is_none()));
    assert_eq!(w.ids_on(done.pages[1]), vec![stroke]);
}

/// Review of PR 100, finding 18: the answer says whether anything was added. A PDF of one page
/// that goes onto the blank first page creates no page and is an import all the same, with its
/// undo step; the same PDF again is none.
#[test]
fn one_slide_on_the_blank_first_page_is_an_import_and_again_is_none() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "one.pdf", &tiny_pdf(&[(960, 540)]));
    let s = w.session();
    let c = w.course(s, "Analysis");
    let done = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[SLIDE],
    )
    .unwrap();
    assert_eq!((done.created, done.already), (0, false));
    assert_eq!(done.pages, vec![c.page]);
    let again = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &[SLIDE],
    )
    .unwrap();
    assert_eq!((again.created, again.already), (0, true));
    // The undo takes the slide of the first call back.
    assert!(w.undo(s).applied);
    assert!(w.pages(c.course, c.section).pages[0].background.is_none());
}

/// A page the course lists whose document has not arrived on this device may hold ink from
/// another one. Taking slides back never counts it as empty: it stays as it is, and the lecture
/// the import made does not go to the trash with it. The import, too, lays no slide behind a
/// first page it does not know.
#[test]
fn a_page_whose_document_is_not_here_is_never_taken_for_empty() {
    let mut w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "s.pdf", &tiny_pdf(&[(960, 540); 3]));
    let s = w.session();
    let c = w.course(s, "Analysis");
    let lecture = SectionId(w.id());
    let mut args = import_args(s, c.course, lecture, &grant(&w.core, &path), &[SLIDE; 3]);
    args.new_lecture = true;
    let done = as_window(&w.core, &args).unwrap();
    // As after a sync that brought the course before the page: the second slide page is
    // listed, its document is not there.
    let away = done.pages[1];
    w.backing.drop_doc(away);
    w.restart();
    let s = w.session();
    let gone = remove(&w, s, c.course, lecture, done.blob, true);
    assert!(
        !gone.lecture_trashed,
        "the lecture went with an unknown page"
    );
    assert_eq!(gone.kept, vec![done.pages[0]]);
    assert_eq!(gone.trashed, vec![done.pages[2]]);
    let list = w.pages(c.course, lecture);
    assert_eq!(
        list.pages.iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![done.pages[0], away]
    );
    // The unknown page keeps its slide: nothing was written to a document that is not here.
    assert!(list.pages[0].background.is_none());
    assert_eq!(list.pages[1].background.unwrap().blob, done.blob);

    // The import: a lecture whose only page is unknown takes no slide on that page.
    let other = w.course(s, "Algebra");
    w.backing.drop_doc(other.page);
    w.restart();
    let s = w.session();
    let done = import(
        &w.core,
        s,
        other.course,
        other.section,
        &grant(&w.core, &path),
        &[SLIDE; 3],
    )
    .unwrap();
    assert_eq!(done.created, 3);
    assert!(!done.pages.contains(&other.page));
    let list = w.pages(other.course, other.section);
    assert_eq!(list.pages[0].id, other.page);
    assert!(list.pages[0].background.is_none());
}

/// Pairing writes the device's documents again under the account: the slides stay on their pages.
#[test]
fn pairing_keeps_the_slides() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[(960, 540), (960, 540)]);
    let path = write(dir.path(), "a.pdf", &pdf);
    let s = w.session();
    let c = w.course(s, "Theo");
    let sizes = [SLIDE, SLIDE];
    let first = import(
        &w.core,
        s,
        c.course,
        c.section,
        &grant(&w.core, &path),
        &sizes,
    )
    .unwrap();
    let slides = |w: &World| -> Vec<_> {
        let pages = w.pages(c.course, c.section).pages;
        pages.into_iter().map(|p| (p.id, p.background)).collect()
    };
    let before = slides(&w);
    assert!(before.iter().all(|(_, bg)| bg.is_some()));

    let id = |n| paigares_model::Id::from_u128(n);
    let account = paigares_core::Account {
        user: paigares_model::UserId(id(77)),
        library: DocId(id(78)),
        private: DocId(id(79)),
    };
    assert!(w.core.adopt_account(account).unwrap());

    assert_eq!(slides(&w), before);
    // The same PDF is still known here: nothing new, and no conflict over the page ids.
    let again = import(
        &w.core,
        w.session(),
        c.course,
        c.section,
        &grant(&w.core, &path),
        &sizes,
    )
    .unwrap();
    assert!(again.already);
    assert_eq!(again.pages, first.pages);
}
