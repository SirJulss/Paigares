//! The handwriting PDF as an export job, and the slide pictures every export gets from the UI
//! (`docs/api/test3.md` §3 and §4: `export_slides`, `export.slide`): the job names the slides,
//! the window that started it answers with PNGs or JPEGs, a slide that does not come is a labelled frame
//! after the wait, a cancelled job leaves no file, and only the window that started a job can
//! answer it.

mod support;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use paigares_core::{Request, SaveDialog};
use paigares_import_v03::synth::tiny_pdf;
use paigares_model::export::{
    ExportCancel, ExportChoose, ExportChosen, ExportFailure, ExportRun, ExportSlide, ExportStarted,
    ExportTarget, SlideWanted,
};
use paigares_model::ops::*;
use paigares_model::pdf::{PdfImport, PdfPageSize};
use paigares_model::{
    ApiError, DocId, ErrorCode, ExportFormat, Hash, JobId, PaperFormat, PaperPattern,
};
use support::{World, key};

type Seen = Arc<Mutex<Vec<Event>>>;

/// The window the tests act as: the PDF was dropped on it and it exports.
const WINDOW: &str = "main";

fn listen(w: &World) -> Seen {
    listen_as(w, WINDOW).0
}

/// Subscribes the window `owner` to `exports`: what it hears, and the subscription's id.
fn listen_as(w: &World, owner: &str) -> (Seen, u32) {
    let seen: Seen = Arc::default();
    let sink = seen.clone();
    let id = w
        .core
        .subscribe(
            vec![Topic::Exports],
            Some(owner.into()),
            Box::new(move |e| sink.lock().unwrap().push(e.clone())),
        )
        .unwrap();
    (seen, id)
}

/// Waits until an event of the job matches `pick`.
fn wait_for<T>(seen: &Seen, pick: impl Fn(&Event) -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(t) = seen.lock().unwrap().iter().find_map(&pick) {
            return t;
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "the event never came"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn ended(seen: &Seen, job: JobId) -> Event {
    wait_for(seen, |e| match e {
        Event::ExportDone { job: j, .. } | Event::ExportFailed { job: j, .. } if *j == job => {
            Some(e.clone())
        }
        _ => None,
    })
}

fn slides_of(seen: &Seen, job: JobId) -> Vec<SlideWanted> {
    wait_for(seen, |e| match e {
        Event::ExportSlides { job: j, slides } if *j == job => Some(slides.clone()),
        _ => None,
    })
}

/// A lecture of two pages: a slide with ink on it, and a page with ink only.
struct Lecture {
    c: CourseCreated,
    blob: Hash,
    pages: Vec<DocId>,
}

fn lecture(w: &World, dir: &Path) -> Lecture {
    let s = w.session();
    let c = w.course(s, "Algorithmen");
    let pdf = tiny_pdf(&[(960, 540)]);
    let path = dir.join("Folien.pdf");
    std::fs::write(&path, &pdf).unwrap();
    let token = w.core.grant_file(path, WINDOW);
    w.core
        .run_as(
            WINDOW,
            &PdfImport {
                session: s,
                course: c.course,
                section: c.section,
                new_lecture: false,
                token,
                pages: vec![PdfPageSize { w: 960.0, h: 540.0 }],
            },
            None,
        )
        .unwrap();
    let pages = w.pages(c.course, c.section).pages;
    // The slide went onto the empty first page; a second page gets ink of its own.
    w.write(s, pages[0].id);
    w.add_to(
        s,
        DocId(w.id()),
        Some(NewPage {
            course: c.course,
            section: c.section,
        }),
        vec![w.stroke(300.0, 300.0)],
    )
    .unwrap();
    let pages: Vec<_> = w
        .pages(c.course, c.section)
        .pages
        .into_iter()
        .map(|p| p.id)
        .collect();
    Lecture {
        c,
        blob: Hash::of(&pdf),
        pages,
    }
}

fn run(w: &World, l: &Lecture, format: ExportFormat, target: ExportTarget) -> JobId {
    let started: ExportStarted = w
        .core
        .run_as(
            WINDOW,
            &ExportRun {
                course: l.c.course,
                section: l.c.section,
                pages: l.pages.clone(),
                format,
                target,
            },
            None,
        )
        .unwrap();
    started.job
}

fn memory(name: &str) -> ExportTarget {
    ExportTarget::Memory { name: name.into() }
}

/// `export.slide` as `owner`, with the picture as the payload.
fn answer(
    w: &World,
    owner: &str,
    job: JobId,
    blob: Hash,
    page: u32,
    png: &[u8],
) -> Result<(), ApiError> {
    w.core
        .request(&Request {
            owner: Some(owner.into()),
            name: "export.slide".into(),
            args: serde_json::to_value(ExportSlide { job, blob, page }).unwrap(),
            payload: png.to_vec(),
        })
        .map(|_| ())
}

fn read_all(w: &World, job: JobId, size: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while (out.len() as u64) < size {
        let mut r = Request::json(
            "export.read",
            serde_json::json!({ "job": job, "offset": out.len(), "len": 1 << 20 }),
        );
        r.owner = Some(WINDOW.into());
        let part = w.core.request(&r).unwrap().into_bytes();
        assert!(!part.is_empty());
        out.extend(part);
    }
    out
}

/// A PNG of `w` × `h` pixels in one colour.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut writer = e.write_header().unwrap();
    let rgb: Vec<u8> = (0..w * h).flat_map(|_| [20, 40, 200]).collect();
    writer.write_image_data(&rgb).unwrap();
    writer.finish().unwrap();
    out
}

/// Whether a PDF carries a picture: krilla and Typst write an image XObject for it, with or
/// without a space after the key.
fn has_image(pdf: &[u8]) -> bool {
    [&b"/Subtype/Image"[..], b"/Subtype /Image"]
        .iter()
        .any(|needle| pdf.windows(needle.len()).any(|w| w == *needle))
}

#[test]
fn a_handwriting_pdf_with_the_slide_the_window_rendered() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let job = run(
        &w,
        &l,
        ExportFormat::InkPdf,
        memory("Algorithmen, Vorlesung 1, Handschrift.pdf"),
    );
    // The job names the slide once, 200 dpi over the full width, in its shape.
    let wanted = slides_of(&seen, job);
    assert_eq!(
        wanted,
        vec![SlideWanted {
            blob: l.blob,
            page: 1,
            width: 1654,
            height: 930,
        }]
    );
    answer(&w, WINDOW, job, l.blob, 1, &png(1654, 930)).unwrap();
    let Event::ExportDone {
        format,
        pages,
        size,
        skipped,
        ..
    } = ended(&seen, job)
    else {
        panic!("the export failed")
    };
    assert_eq!((format, pages, skipped), (ExportFormat::InkPdf, 2, vec![]));
    let pdf = read_all(&w, job, size);
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(has_image(&pdf), "the slide is in the PDF as a picture");
    // Progress counted the pages.
    let progress: Vec<u32> = seen
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            Event::ExportProgress {
                job: j,
                done,
                total,
            } if *j == job => {
                assert_eq!(*total, 2);
                Some(*done)
            }
            _ => None,
        })
        .collect();
    assert_eq!(progress, vec![0, 1, 2]);
}

#[test]
fn a_slide_that_never_comes_is_a_frame_after_the_wait() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_millis(300));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let t0 = Instant::now();
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert_eq!(skipped, vec![1], "page 1 has only the frame of its slide");
    let took = t0.elapsed();
    assert!(took >= Duration::from_millis(300), "{took:?}");
    assert!(took < Duration::from_secs(30), "{took:?}");
    let pdf = read_all(&w, job, size);
    assert!(!has_image(&pdf), "no picture: the frame instead");
    // Too late: the job no longer takes it, and the window hears that it can stop.
    let e = answer(&w, WINDOW, job, l.blob, 1, &png(1654, 930)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.export_not_found")
    );
}

#[test]
fn a_slide_the_window_cannot_draw_is_a_frame_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let t0 = Instant::now();
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    answer(&w, WINDOW, job, l.blob, 1, &[]).unwrap();
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert_eq!(skipped, vec![1], "page 1 has only the frame of its slide");
    assert!(
        t0.elapsed() < Duration::from_secs(30),
        "no wait for the minute"
    );
    assert!(!has_image(&read_all(&w, job, size)));
}

#[test]
fn only_the_window_that_started_the_job_answers_and_only_what_it_asked() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    let e = answer(&w, "other", job, l.blob, 1, &png(1654, 930)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.export_not_found")
    );
    let e = answer(&w, WINDOW, JobId(w.id()), l.blob, 1, &png(1654, 930)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.export_not_found")
    );
    let e = answer(&w, WINDOW, job, l.blob, 2, &png(1654, 930)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_slide")
    );
    let e = answer(&w, WINDOW, job, Hash::of(b"other"), 1, &png(1654, 930)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_slide")
    );
    // A picture of the wrong shape is refused, and the slide becomes its frame without the
    // wait.
    let e = answer(&w, WINDOW, job, l.blob, 1, &png(1654, 1654)).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_slide")
    );
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert_eq!(skipped, vec![1], "page 1 has only the frame of its slide");
    assert!(!has_image(&read_all(&w, job, size)));
}

struct Dialog(PathBuf);

impl SaveDialog for Dialog {
    fn choose(&self, _name: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

/// Asks where a handwriting PDF of the lecture goes; the dialog answers `path`.
fn choose_file(w: &World, path: &Path) -> ExportTarget {
    w.core.set_save_dialog(Arc::new(Dialog(path.to_owned())));
    let chosen: ExportChosen = w
        .core
        .run_as(
            WINDOW,
            &ExportChoose {
                format: ExportFormat::InkPdf,
                pages: 2,
                name: "Algorithmen, Vorlesung 1, Handschrift".into(),
            },
            None,
        )
        .unwrap();
    let ExportChosen::Target { target, .. } = chosen else {
        panic!("a target")
    };
    target
}

/// A closed or reloaded window left its job waiting for slides nobody could send any more, the
/// next export refused meanwhile, and a file full of frames at the end.
#[test]
fn closing_the_window_ends_its_job_without_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let target = choose_file(&w, &out.path().join("Handschrift.pdf"));
    let seen = listen(&w);
    let (other, _) = listen_as(&w, "other");
    let t0 = Instant::now();
    let job = run(&w, &l, ExportFormat::InkPdf, target);
    slides_of(&seen, job);
    w.core.release(WINDOW);
    let Event::ExportFailed { reason, .. } = ended(&other, job) else {
        panic!("the job went on")
    };
    assert_eq!(reason, ExportFailure::Cancelled);
    assert!(t0.elapsed() < Duration::from_secs(30), "no wait");
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
    // The reloaded window exports again at once.
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    answer(&w, WINDOW, job, l.blob, 1, &png(1654, 930)).unwrap();
    assert!(matches!(ended(&seen, job), Event::ExportDone { .. }));
}

/// The job waited on for a window that no longer listened.
#[test]
fn the_wait_ends_when_the_window_stops_listening() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let (seen, id) = listen_as(&w, WINDOW);
    let (other, others) = listen_as(&w, "other");
    let t0 = Instant::now();
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    w.core.unsubscribe(id);
    let Event::ExportDone { size, .. } = ended(&other, job) else {
        panic!("the export failed")
    };
    assert!(t0.elapsed() < Duration::from_secs(30), "no wait");
    assert!(!has_image(&read_all(&w, job, size)), "the frame instead");
    // The window that listens keeps its pictures when another one stops listening.
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    w.core.unsubscribe(others);
    answer(&w, WINDOW, job, l.blob, 1, &png(1654, 930)).unwrap();
    let Event::ExportDone { size, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert!(has_image(&read_all(&w, job, size)));
}

#[test]
fn a_cancelled_job_leaves_no_file_behind() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let target = out.path().join("Algorithmen, Vorlesung 1, Handschrift.pdf");
    let t = choose_file(&w, &target);
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::InkPdf, t);
    // The job waits for its slide: cancel it there.
    slides_of(&seen, job);
    // Another window cannot cancel it.
    w.core.run_as("other", &ExportCancel { job }, None).unwrap();
    w.core.run_as(WINDOW, &ExportCancel { job }, None).unwrap();
    let Event::ExportFailed { reason, .. } = ended(&seen, job) else {
        panic!("the job went on")
    };
    assert_eq!(reason, ExportFailure::Cancelled);
    let left: Vec<_> = std::fs::read_dir(out.path()).unwrap().collect();
    assert!(left.is_empty(), "nothing is left: {left:?}");

    // The same export again, not cancelled, writes the file.
    let t = choose_file(&w, &target);
    let job = run(&w, &l, ExportFormat::InkPdf, t);
    slides_of(&seen, job);
    answer(&w, WINDOW, job, l.blob, 1, &png(827, 465)).unwrap();
    assert!(matches!(ended(&seen, job), Event::ExportDone { .. }));
    let written = std::fs::read(&target).unwrap();
    assert!(written.starts_with(b"%PDF-") && has_image(&written));
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 1);
}

#[test]
fn a_study_pdf_asks_for_its_slides_too() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::StudyPdf, memory("x.pdf"));
    let wanted = slides_of(&seen, job);
    assert_eq!(wanted.len(), 1);
    assert_eq!((wanted[0].blob, wanted[0].page), (l.blob, 1));
    answer(
        &w,
        WINDOW,
        job,
        l.blob,
        1,
        &png(wanted[0].width, wanted[0].height),
    )
    .unwrap();
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert!(skipped.is_empty(), "{skipped:?}");
    assert!(
        has_image(&read_all(&w, job, size)),
        "the slide as a picture"
    );
    // Without the picture the typeset formats name the page as well.
    for (format, name) in [
        (ExportFormat::StudyPdf, "x.pdf"),
        (ExportFormat::TexZip, "x.zip"),
    ] {
        let job = run(&w, &l, format, memory(name));
        slides_of(&seen, job);
        answer(&w, WINDOW, job, l.blob, 1, &[]).unwrap();
        let Event::ExportDone { skipped, .. } = ended(&seen, job) else {
            panic!("the export failed")
        };
        assert_eq!(skipped, vec![1], "{format:?}");
    }
}

#[test]
fn a_picture_that_does_not_decode_is_a_frame_and_the_export_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    // A right header and broken data: the core looks at the header first, the job decodes it.
    let mut broken = png(1654, 930);
    let n = broken.len();
    broken[n - 40..n - 12].fill(0xAA);
    answer(&w, WINDOW, job, l.blob, 1, &broken).unwrap();
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert_eq!(skipped, vec![1], "page 1 has only the frame of its slide");
    assert!(!has_image(&read_all(&w, job, size)));
}

/// Review of the first build: a job waited the whole minute for slides nobody could render.
#[test]
fn without_a_window_that_listens_the_job_does_not_wait_for_slides() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let t0 = Instant::now();
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    let pdf = loop {
        let mut r = Request::json(
            "export.read",
            serde_json::json!({ "job": job, "offset": 0, "len": 1 << 20 }),
        );
        r.owner = Some(WINDOW.into());
        if let Ok(reply) = w.core.request(&r) {
            break reply.into_bytes();
        }
        assert!(t0.elapsed() < Duration::from_secs(30), "the job waited");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(pdf.starts_with(b"%PDF-") && !has_image(&pdf));
}

#[test]
fn images_of_two_pages_are_a_zip_of_pngs_with_the_slide() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    let job = run(
        &w,
        &l,
        ExportFormat::Png,
        memory("Algorithmen, Vorlesung 1, Seiten.zip"),
    );
    let wanted = slides_of(&seen, job);
    answer(
        &w,
        WINDOW,
        job,
        l.blob,
        1,
        &png(wanted[0].width, wanted[0].height),
    )
    .unwrap();
    let Event::ExportDone {
        format,
        pages,
        size,
        ..
    } = ended(&seen, job)
    else {
        panic!("the export failed")
    };
    assert_eq!((format, pages), (ExportFormat::Png, 2));
    let zip = read_all(&w, job, size);
    assert!(zip.starts_with(b"PK\x03\x04"));
    for name in ["Seite 01.png", "Seite 02.png"] {
        let at = zip
            .windows(name.len())
            .position(|x| x == name.as_bytes())
            .unwrap_or_else(|| panic!("{name}"));
        let rest = &zip[at + name.len()..];
        let end = rest
            .windows(8)
            .position(|x| x == b"IEND\xaeB`\x82")
            .unwrap()
            + 8;
        let img = paigares_export::picture::decode(&rest[..end]).unwrap();
        assert_eq!((img.width, img.height), (1654, 2339), "{name}");
        if name == "Seite 01.png" {
            // The slide's blue in the middle of its top half.
            let (x, y) = (827usize, 300usize);
            let i = (y * 1654 + x) * 4;
            assert_eq!(&img.rgba[i..i + 3], &[20, 40, 200], "the slide on page 1");
        }
    }
}

/// The job fetches the ink itself, page by page: every page gets its own strokes, and an endless
/// page is as tall as its ink.
#[test]
fn an_endless_page_is_as_tall_as_its_ink_and_every_page_has_its_own() {
    let w = World::new();
    let s = w.session();
    let c = w.course(s, "Algorithmen");
    w.core
        .run(
            &CourseSetPaper {
                session: s,
                course: c.course,
                paper: Paper {
                    format: PaperFormat::Endless,
                    pattern: PaperPattern::Blank,
                },
            },
            None,
        )
        .unwrap();
    let new_page = || {
        Some(NewPage {
            course: c.course,
            section: c.section,
        })
    };
    // One stroke at the top of the first page, one on the second sheet of the other.
    let (first, second) = (DocId(w.id()), DocId(w.id()));
    w.add_to(s, first, new_page(), vec![w.stroke(200.0, 200.0)])
        .unwrap();
    w.add_to(s, second, new_page(), vec![w.stroke(600.0, 1800.0)])
        .unwrap();
    let seen = listen(&w);
    // An A4 sheet at 200 dpi is 1654 × 2339 pixels for 1000 × 1414 units.
    for (page, height, x, y) in [(first, 2339, 200.0, 200.0), (second, 4677, 600.0, 1800.0)] {
        let started: ExportStarted = w
            .core
            .run_as(
                WINDOW,
                &ExportRun {
                    course: c.course,
                    section: c.section,
                    pages: vec![page],
                    format: ExportFormat::Png,
                    target: memory("Seite.png"),
                },
                None,
            )
            .unwrap();
        let Event::ExportDone { size, .. } = ended(&seen, started.job) else {
            panic!("the export failed")
        };
        let img =
            paigares_export::picture::decode(&read_all(&w, started.job, size)).expect("a picture");
        assert_eq!(img.width, 1654);
        assert!(
            img.height.abs_diff(height) <= 1,
            "{} instead of {height} pixels",
            img.height
        );
        // Dark pixels only around the page's own stroke.
        let (cx, cy) = (x * 1.654, y * 1.654);
        let mut dark = 0;
        for (i, px) in img.rgba.chunks_exact(4).enumerate() {
            if px[0] < 128 {
                let (px, py) = ((i % 1654) as f64, (i / 1654) as f64);
                assert!(
                    (px - cx).abs() < 200.0 && (py - cy).abs() < 200.0,
                    "ink at {px}, {py}"
                );
                dark += 1;
            }
        }
        assert!(dark > 20, "no ink on the page");
    }
}

/// A scan or a photo comes as a JPEG: every format takes it, the PDFs and the LaTeX project as it
/// is.
#[test]
fn a_slide_that_comes_as_a_jpeg_is_in_every_format() {
    // 96 × 54 pixels in the slide's shape: blue, white, red and black quarters.
    let jpeg = include_bytes!("../../export/tests/fixtures/slides/canvas.jpg");
    let holds = |file: &[u8], part: &[u8]| file.windows(part.len()).any(|x| x == part);
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    w.core.set_export_slide_wait(Duration::from_secs(60));
    let l = lecture(&w, dir.path());
    let seen = listen(&w);
    for (format, name) in [
        (ExportFormat::InkPdf, "x.pdf"),
        (ExportFormat::StudyPdf, "x.pdf"),
        (ExportFormat::TexZip, "x.zip"),
        (ExportFormat::Png, "x.zip"),
    ] {
        let job = run(&w, &l, format, memory(name));
        slides_of(&seen, job);
        answer(&w, WINDOW, job, l.blob, 1, jpeg).unwrap();
        let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
            panic!("the export failed")
        };
        assert!(skipped.is_empty(), "{format:?}: {skipped:?}");
        let file = read_all(&w, job, size);
        match format {
            ExportFormat::InkPdf | ExportFormat::StudyPdf => {
                assert!(
                    holds(&file, jpeg) && holds(&file, b"/DCTDecode"),
                    "{format:?}"
                );
            }
            ExportFormat::TexZip => assert!(holds(&file, b".jpg"), "{format:?}"),
            _ => {
                let start = file.windows(4).position(|x| x == b"\x89PNG").unwrap();
                let img = paigares_export::picture::decode(&file[start..]).unwrap();
                let at = (140 * 1654 + 330) * 4;
                let [r, _, b] = img.rgba[at..at + 3] else {
                    panic!("a pixel")
                };
                assert!(b > 190 && r < 30, "the slide's blue quarter: {r} {b}");
            }
        }
    }
    // Its header is right, but the tables its data needs are gone: the job notices.
    let mut broken = jpeg.to_vec();
    let table = broken.windows(2).position(|x| x == [0xFF, 0xDB]).unwrap();
    broken.drain(table..table + 69);
    let job = run(&w, &l, ExportFormat::InkPdf, memory("x.pdf"));
    slides_of(&seen, job);
    answer(&w, WINDOW, job, l.blob, 1, &broken).unwrap();
    let Event::ExportDone { size, skipped, .. } = ended(&seen, job) else {
        panic!("the export failed")
    };
    assert_eq!(skipped, vec![1], "page 1 has only the frame of its slide");
    assert!(!has_image(&read_all(&w, job, size)));
}

/// Review of the images export: a file chosen for one PNG got a zip of two pages.
#[test]
fn a_file_chosen_for_one_png_takes_no_zip_and_one_for_a_pdf_no_image() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let w = World::new();
    let l = lecture(&w, dir.path());
    w.core
        .set_save_dialog(Arc::new(Dialog(out.path().join("Seite 1.png"))));
    let choose = |format, pages| -> ExportTarget {
        let chosen: ExportChosen = w
            .core
            .run_as(
                WINDOW,
                &ExportChoose {
                    format,
                    pages,
                    name: "Algorithmen, Vorlesung 1, Seite 1".into(),
                },
                None,
            )
            .unwrap();
        let ExportChosen::Target { target, .. } = chosen else {
            panic!("a target")
        };
        target
    };
    let run_on = |pages: Vec<DocId>, format, target| {
        w.core.run_as(
            WINDOW,
            &ExportRun {
                course: l.c.course,
                section: l.c.section,
                pages,
                format,
                target,
            },
            None,
        )
    };
    let one = choose(ExportFormat::Png, 1);
    let e = run_on(l.pages.clone(), ExportFormat::Png, one.clone()).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_name")
    );
    let e = run_on(vec![l.pages[1]], ExportFormat::InkPdf, one.clone()).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_name")
    );
    // A name in memory carries its extension the same way.
    let e = run_on(l.pages.clone(), ExportFormat::Png, memory("x.png")).unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_name")
    );
    // The grant stays for the export it was chosen for.
    run_on(vec![l.pages[1]], ExportFormat::Png, one).unwrap();
}
