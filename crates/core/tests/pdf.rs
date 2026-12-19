//! PDF slides: `pdf.import` turns a PDF into pages with backgrounds, `page.list` names them and
//! `blob.read` hands the PDF to the UI. The PDFs are synthetic (`synth::tiny_pdf`); hostile ones
//! are cut, padded or mutated from it.

mod support;

use std::path::{Path, PathBuf};

use paigares_core::{Core, Request};
use paigares_import_v03::synth::tiny_pdf;
use paigares_model::ops::*;
use paigares_model::pdf::{PDF_BYTES_MAX, PDF_PAGES_MAX, PdfImport, PdfImported};
use paigares_model::{CoreRole, DocId, ErrorCode, Hash, SectionId, SessionId};
use proptest::prelude::*;
use support::{World, key};

const A4: (u32, u32) = (595, 842);
const SLIDE: (u32, u32) = (960, 540);

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn import(
    core: &Core,
    session: SessionId,
    course: DocId,
    section: SectionId,
    path: &Path,
) -> Result<PdfImported, paigares_model::ApiError> {
    core.run(
        &PdfImport {
            session,
            course,
            section,
            new_lecture: false,
            path: path.to_string_lossy().into_owned(),
        },
        None,
    )
}

fn read(
    core: &Core,
    blob: Hash,
    offset: u64,
    len: u32,
) -> Result<Vec<u8>, paigares_model::ApiError> {
    core.request(&Request::json(
        "blob.read",
        serde_json::json!({ "blob": blob, "offset": offset, "len": len }),
    ))
    .map(paigares_core::Reply::into_bytes)
}

fn height(w: u32, h: u32) -> f32 {
    (1000.0 * f64::from(h) / f64::from(w)) as f32
}

#[test]
fn slides_become_pages_with_their_aspect_ratio() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[A4, SLIDE, A4]);
    let path = write(dir.path(), "slides.pdf", &pdf);
    let s = w.session();
    let c = w.course(s, "Algorithmen");

    let done = import(&w.core, s, c.course, c.section, &path).unwrap();
    assert_eq!(done.blob, Hash::of(&pdf));
    assert_eq!(done.pdf_pages, 3);
    assert_eq!(done.pages.len(), 3);
    // The new lecture's empty first page takes the first slide.
    assert_eq!(done.pages[0], c.page);
    assert_eq!(done.created, 2);
    assert!(done.undo.can_undo);

    let list = w.pages(c.course, c.section);
    let ids: Vec<DocId> = list.pages.iter().map(|p| p.id).collect();
    assert_eq!(ids, done.pages);
    for (p, (n, (pw, ph))) in list.pages.iter().zip([(1, A4), (2, SLIDE), (3, A4)]) {
        let bg = p.background.expect("every slide page has its background");
        assert_eq!((bg.blob, bg.page), (done.blob, n));
        assert_eq!((bg.rect.x, bg.rect.y, bg.rect.w), (0.0, 0.0, 1000.0));
        assert!((bg.rect.h - height(pw, ph)).abs() < 1e-3, "{bg:?}");
    }

    // The UI gets the PDF back through `blob.read`, in ranges.
    assert_eq!(read(&w.core, done.blob, 0, u32::MAX).unwrap(), pdf);
    assert_eq!(read(&w.core, done.blob, 9, 7).unwrap(), pdf[9..16]);
    assert!(
        read(&w.core, done.blob, pdf.len() as u64 + 10, 5)
            .unwrap()
            .is_empty()
    );
    let missing = read(&w.core, Hash::of(b"nothing"), 0, 1).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);

    // Ink on a slide page goes there as on any page.
    let mut records = vec![w.stroke(100.0, 100.0)];
    records[0].id = paigares_model::StrokeId(w.id());
    w.add(s, done.pages[1], records).unwrap();
    assert_eq!(w.pages(c.course, c.section).pages[1].strokes, 1);
}

#[test]
fn a_lecture_with_ink_keeps_its_pages_and_gets_the_slides_after_them() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "s.pdf", &tiny_pdf(&[SLIDE, SLIDE]));
    let s = w.session();
    let c = w.course(s, "Mathe");
    w.write(s, c.page);
    let done = import(&w.core, s, c.course, c.section, &path).unwrap();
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
    let pdf = tiny_pdf(&[A4, A4]);
    let path = write(dir.path(), "a.pdf", &pdf);
    let copy = write(dir.path(), "copy of a.pdf", &pdf);
    let s = w.session();
    let c = w.course(s, "Theo");
    let first = import(&w.core, s, c.course, c.section, &path).unwrap();
    let again = import(&w.core, s, c.course, c.section, &copy).unwrap();
    assert_eq!(again.created, 0);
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
    let third = import(&w.core, s, c.course, c.section, &path).unwrap();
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
    let other = import(&w.core, s, c.course, next.section.id, &path).unwrap();
    assert_eq!(other.blob, first.blob);
    assert_eq!(other.pages.len(), 2);
    assert!(other.pages.iter().all(|p| !first.pages.contains(p)));
}

#[test]
fn undo_takes_the_slides_back_and_they_can_come_again() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[A4, A4, A4]));
    let s = w.session();
    let c = w.course(s, "Netze");
    let first = import(&w.core, s, c.course, c.section, &path).unwrap();
    w.undo(s);
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 1);
    assert!(list.pages[0].background.is_none());
    let again = import(&w.core, s, c.course, c.section, &path).unwrap();
    assert_eq!(
        again.pages, first.pages,
        "the same ids, documents used again"
    );
    assert_eq!(w.pages(c.course, c.section).pages.len(), 3);
}

#[test]
fn slides_survive_a_restart_and_pass_the_validator() {
    let src = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let pdf = tiny_pdf(&[SLIDE, A4]);
    let path = write(src.path(), "a.pdf", &pdf);
    let (course, section, pages) = {
        let core = Core::open(CoreRole::Device, data.path()).unwrap();
        let s = core.run(&SessionOpen {}, None).unwrap().session;
        let ids = paigares_model::IdGenerator::new();
        let mut ids = ids;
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
        let done = import(&core, s, course, section, &path).unwrap();
        (course, section, done.pages)
    };
    std::fs::remove_file(&path).unwrap();
    // Loading a page runs the document validator (`check_doc`) over its `meta.bg`.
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

fn refused(w: &World, path: &Path) -> paigares_model::ApiError {
    let s = w.session();
    let c = w.course(s, "Hostile");
    let err = import(&w.core, s, c.course, c.section, path).unwrap_err();
    // Nothing was written.
    let list = w.pages(c.course, c.section);
    assert_eq!(list.pages.len(), 1);
    assert!(list.pages[0].background.is_none());
    err
}

#[test]
fn broken_and_hostile_files_are_refused_without_a_panic() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let good = tiny_pdf(&[A4, A4]);
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        ("empty", Vec::new(), "error.pdf_invalid"),
        ("text", b"just some notes\n".to_vec(), "error.pdf_invalid"),
        (
            "header only",
            b"%PDF-1.7\n%%EOF\n".to_vec(),
            "error.pdf_invalid",
        ),
        // Cut before the first page object: nothing left to repair.
        ("cut", good[..20].to_vec(), "error.pdf_invalid"),
        ("no pages", tiny_pdf(&[]), "error.pdf_pages"),
        (
            "endless page",
            tiny_pdf(&[(41, 50_000)]),
            "error.pdf_page_size",
        ),
        (
            "self-referencing page tree",
            b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
              2 0 obj << /Type /Pages /Kids [2 0 R] /Count 1 >> endobj\n\
              trailer << /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
            "",
        ),
    ];
    for (name, bytes, want) in cases {
        let path = write(dir.path(), &format!("{name}.pdf"), &bytes);
        let err = refused(&w, &path);
        if !want.is_empty() {
            assert_eq!(key(&err), want, "{name}");
        }
    }
    // A PDF cut in the middle is repaired as far as it goes, like pdf.js does: what imports
    // is valid.
    let s = w.session();
    let c = w.course(s, "Cut");
    let path = write(dir.path(), "half.pdf", &good[..good.len() / 2]);
    if let Ok(done) = import(&w.core, s, c.course, c.section, &path) {
        for p in w.pages(c.course, c.section).pages {
            assert!(paigares_doc::page::background_valid(&p.background.unwrap()));
        }
        assert!(done.pdf_pages <= 2);
    }

    // Not a regular file.
    let err = refused(&w, dir.path());
    assert_eq!(key(&err), "error.pdf_invalid");
    #[cfg(unix)]
    {
        let err = refused(&w, Path::new("/dev/null"));
        assert_eq!(key(&err), "error.pdf_invalid");
    }
    let err = refused(&w, &dir.path().join("gone.pdf"));
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::NotFound, "error.pdf_unreadable")
    );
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
    let err = refused(&w, &big);
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::PayloadTooLarge, "error.pdf_too_large")
    );

    let many = write(
        dir.path(),
        "many.pdf",
        &tiny_pdf(&vec![(100, 100); PDF_PAGES_MAX as usize + 1]),
    );
    let err = refused(&w, &many);
    assert_eq!(
        (err.code, key(&err)),
        (ErrorCode::PayloadTooLarge, "error.pdf_pages")
    );
    // At the cap the PDF passes: `inspect_takes_the_page_cap` in the engine (importing 2000
    // pages here would take the test seconds).
}

/// A drop in Kurs (or after the course chooser of the library) makes a new lecture; one undo
/// takes the lecture and its slides back.
#[test]
fn a_new_lecture_comes_with_the_slides_in_one_undo_step() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[SLIDE, A4]));
    let s = w.session();
    let c = w.course(s, "Kurs");
    let lecture = SectionId(w.id());
    let args = PdfImport {
        session: s,
        course: c.course,
        section: lecture,
        new_lecture: true,
        path: path.to_string_lossy().into_owned(),
    };
    let done = w.core.run(&args, None).unwrap();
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

    // The same call again (a retry) adds nothing.
    let again = w.core.run(&args, None).unwrap();
    assert_eq!((again.created, again.pages), (0, done.pages.clone()));

    w.undo(s);
    let course = w.core.run(&CourseGet { course: c.course }, None).unwrap();
    assert_eq!(course.sections.len(), 1);
}

#[test]
fn a_lecture_in_the_trash_takes_no_slides() {
    let w = World::new();
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), "a.pdf", &tiny_pdf(&[A4]));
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
    let err = import(&w.core, s, c.course, c.section, &path).unwrap_err();
    assert_eq!(key(&err), "error.in_trash");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any change to a valid PDF either imports or is refused; the core never panics and stays
    /// usable.
    #[test]
    fn mutated_pdfs_never_panic(edits in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..16), cut in any::<prop::sample::Index>()) {
        let w = World::new();
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = tiny_pdf(&[A4, SLIDE]);
        for (at, b) in edits {
            let i = at.index(bytes.len());
            bytes[i] = b;
        }
        let keep = cut.index(bytes.len()).max(bytes.len() / 2);
        bytes.truncate(keep);
        let path = write(dir.path(), "m.pdf", &bytes);
        let s = w.session();
        let c = w.course(s, "Fuzz");
        if let Ok(done) = import(&w.core, s, c.course, c.section, &path) {
            let list = w.pages(c.course, c.section);
            prop_assert_eq!(list.pages.len(), done.pages.len());
            for p in &list.pages {
                prop_assert!(paigares_doc::page::background_valid(&p.background.unwrap()));
            }
        }
        // Still usable.
        w.pages(c.course, c.section);
    }
}
