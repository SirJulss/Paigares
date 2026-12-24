//! The export of a lecture through the core (`docs/api/test3.md` §3 and §4): the overview, the
//! target, the job with its events, reading the file kept in memory, and a file the save dialog
//! chose.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use paigares_core::SaveDialog;
use paigares_model::export::{
    ExportChoose, ExportChosen, ExportFailure, ExportInfo, ExportOverview, ExportRead, ExportRun,
    ExportStarted, ExportTarget,
};
use paigares_model::ops::*;
use paigares_model::reading::ReadingCorrect;
use paigares_model::{DocId, ErrorCode, ExportFormat};
use support::{World, key};

type Seen = Arc<Mutex<Vec<Event>>>;

fn listen(w: &World) -> Seen {
    let seen: Seen = Arc::default();
    let sink = seen.clone();
    w.core
        .subscribe(
            vec![Topic::Exports],
            None,
            Box::new(move |e| sink.lock().unwrap().push(e.clone())),
        )
        .unwrap();
    seen
}

/// Waits for the end of a job: its `export_done` or `export_failed`.
fn ended(seen: &Seen, job: paigares_model::JobId) -> Event {
    let start = Instant::now();
    loop {
        if let Some(e) = seen.lock().unwrap().iter().find(|e| {
            matches!(e, Event::ExportDone { job: j, .. } | Event::ExportFailed { job: j, .. } if *j == job)
        }) {
            return e.clone();
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "the job never ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn choose(w: &World, format: ExportFormat, pages: u32, name: &str) -> ExportChosen {
    w.core
        .run(
            &ExportChoose {
                format,
                pages,
                name: name.into(),
            },
            None,
        )
        .unwrap()
}

fn read_all(w: &World, job: paigares_model::JobId, size: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while (out.len() as u64) < size {
        let part = w
            .core
            .request(&paigares_core::Request::json(
                "export.read",
                serde_json::to_value(ExportRead {
                    job,
                    offset: out.len() as u64,
                    len: 1 << 20,
                })
                .unwrap(),
            ))
            .unwrap()
            .into_bytes();
        assert!(!part.is_empty());
        out.extend(part);
    }
    out
}

/// A lecture with a corrected formula and an unread line.
fn lecture(w: &World) -> CourseCreated {
    let s = w.session();
    let c = w.course(s, "Analysis");
    let a = w.write(s, c.page);
    w.core
        .run(
            &paigares_model::reading::ReadingSetType {
                session: s,
                page: c.page,
                anchor: a,
                block_type: paigares_model::BlockType::Math,
            },
            None,
        )
        .unwrap();
    w.core
        .run(
            &ReadingCorrect {
                session: s,
                page: c.page,
                anchor: a,
                text: r"\int_0^1 x^2 \, dx = \frac{1}{3}".into(),
                others: vec![],
            },
            None,
        )
        .unwrap();
    // An unread line further down the page.
    w.add(s, c.page, vec![w.stroke(100.0, 700.0)]).unwrap();
    c
}

#[test]
fn the_overview_names_the_pages_and_the_unchecked_readings() {
    let w = World::new();
    let c = lecture(&w);
    let info: ExportOverview = w
        .core
        .run(
            &ExportInfo {
                course: c.course,
                section: c.section,
            },
            None,
        )
        .unwrap();
    assert_eq!(info.course_title, "Analysis");
    assert_eq!(info.pages.len(), 1);
    assert_eq!(info.section.number, 1);
    assert_eq!(info.unchecked, 0);
}

#[test]
fn choosing_without_a_dialog_keeps_the_file_in_memory() {
    let w = World::new();
    let chosen = choose(&w, ExportFormat::StudyPdf, 3, "Analysis: Vorlesung 1");
    assert_eq!(
        chosen,
        ExportChosen::Target {
            target: ExportTarget::Memory {
                name: "Analysis- Vorlesung 1.pdf".into()
            },
            name: "Analysis- Vorlesung 1.pdf".into()
        }
    );
    let ExportChosen::Target { name, .. } = choose(&w, ExportFormat::Png, 3, "Seiten") else {
        panic!()
    };
    assert_eq!(name, "Seiten.zip");
    let e = w
        .core
        .run(
            &ExportChoose {
                format: ExportFormat::TexZip,
                pages: 1,
                name: "   ".into(),
            },
            None,
        )
        .unwrap_err();
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_name")
    );
}

fn run(w: &World, c: &CourseCreated, format: ExportFormat, target: ExportTarget) -> ExportStarted {
    w.core
        .run(
            &ExportRun {
                course: c.course,
                section: c.section,
                pages: vec![c.page],
                format,
                target,
            },
            None,
        )
        .unwrap()
}

#[test]
fn a_study_pdf_and_a_latex_project_are_written_in_memory() {
    let w = World::new();
    let c = lecture(&w);
    let seen = listen(&w);
    for (format, magic, name) in [
        (
            ExportFormat::StudyPdf,
            &b"%PDF"[..],
            "Analysis, Vorlesung 1.pdf",
        ),
        (
            ExportFormat::TexZip,
            &b"PK"[..],
            "Analysis, Vorlesung 1, LaTeX.zip",
        ),
    ] {
        let started = run(&w, &c, format, ExportTarget::Memory { name: name.into() });
        let Event::ExportDone {
            size,
            name: done_name,
            pages,
            format: f,
            ..
        } = ended(&seen, started.job)
        else {
            panic!("{format:?} failed: {:?}", seen.lock().unwrap())
        };
        assert_eq!((done_name.as_str(), pages, f), (name, 1, format));
        let bytes = read_all(&w, started.job, size);
        assert!(bytes.starts_with(magic), "{format:?}");
        assert!(seen.lock().unwrap().iter().any(|e| matches!(
            e,
            Event::ExportProgress { job, total: 1, .. } if *job == started.job
        )));
    }
}

#[test]
fn a_run_checks_its_request() {
    let w = World::new();
    let c = lecture(&w);
    let call = |pages: Vec<DocId>, format, target| {
        w.core
            .run(
                &ExportRun {
                    course: c.course,
                    section: c.section,
                    pages,
                    format,
                    target,
                },
                None,
            )
            .unwrap_err()
    };
    let memory = || ExportTarget::Memory {
        name: "x.pdf".into(),
    };
    let e = call(vec![], ExportFormat::StudyPdf, memory());
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::BadRequest, "error.export_no_pages")
    );
    let e = call(vec![DocId(w.id())], ExportFormat::StudyPdf, memory());
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotFound, "error.page_not_found")
    );
    let e = call(vec![c.page], ExportFormat::Markdown, memory());
    assert_eq!(
        (e.code, key(&e)),
        (ErrorCode::NotImplemented, "error.export_format")
    );
    let e = call(
        vec![c.page],
        ExportFormat::StudyPdf,
        ExportTarget::File {
            token: "ab".repeat(16),
        },
    );
    assert_eq!((e.code, key(&e)), (ErrorCode::NotFound, "error.file_token"));
    let e = w
        .core
        .request(&paigares_core::Request::json(
            "export.read",
            serde_json::to_value(ExportRead {
                job: paigares_model::JobId(w.id()),
                offset: 0,
                len: 10,
            })
            .unwrap(),
        ))
        .unwrap_err();
    assert_eq!(key(&e), "error.export_not_found");
}

struct Dialog(Option<PathBuf>);

impl SaveDialog for Dialog {
    fn choose(&self, _name: &str) -> Option<PathBuf> {
        self.0.clone()
    }
}

#[test]
fn the_save_dialog_grants_a_file_once() {
    let dir = tempfile::tempdir().unwrap();
    let w = World::new();
    let c = lecture(&w);
    w.core.set_save_dialog(Arc::new(Dialog(None)));
    assert_eq!(
        choose(&w, ExportFormat::TexZip, 1, "Analysis"),
        ExportChosen::Cancelled
    );
    let path = dir.path().join("Analysis-LaTeX.zip");
    // Security review: a file beside the target that is there already is never touched.
    let squatter = dir.path().join("Analysis-LaTeX.zip.paigares-part");
    std::fs::write(&squatter, b"mine").unwrap();
    w.core.set_save_dialog(Arc::new(Dialog(Some(path.clone()))));
    let ExportChosen::Target {
        target: target @ ExportTarget::File { .. },
        name,
    } = choose(&w, ExportFormat::TexZip, 1, "Analysis")
    else {
        panic!("a file")
    };
    assert_eq!(name, "Analysis-LaTeX.zip");
    let seen = listen(&w);
    let started = run(&w, &c, ExportFormat::TexZip, target.clone());
    let Event::ExportDone { size, .. } = ended(&seen, started.job) else {
        panic!("{:?}", seen.lock().unwrap())
    };
    let written = std::fs::read(&path).unwrap();
    assert_eq!(written.len() as u64, size);
    assert!(written.starts_with(b"PK"));
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(left.len(), 2, "nothing but the file and what was there");
    assert_eq!(std::fs::read(&squatter).unwrap(), b"mine");
    // The grant was used.
    let e = w
        .core
        .run(
            &ExportRun {
                course: c.course,
                section: c.section,
                pages: vec![c.page],
                format: ExportFormat::TexZip,
                target,
            },
            None,
        )
        .unwrap_err();
    assert_eq!(key(&e), "error.file_token");
    // A file in a folder that is not there fails with `write`, and leaves nothing.
    w.core.set_save_dialog(Arc::new(Dialog(Some(
        dir.path().join("missing").join("x.zip"),
    ))));
    let ExportChosen::Target { target, .. } = choose(&w, ExportFormat::TexZip, 1, "x") else {
        panic!()
    };
    let started = run(&w, &c, ExportFormat::TexZip, target);
    let Event::ExportFailed { reason, .. } = ended(&seen, started.job) else {
        panic!()
    };
    assert_eq!(reason, ExportFailure::Write);
}

/// A dialog that stays open until the test closes it.
struct Open(Mutex<std::sync::mpsc::Receiver<()>>);

impl SaveDialog for Open {
    fn choose(&self, _name: &str) -> Option<PathBuf> {
        let _ = self.0.lock().unwrap().recv();
        None
    }
}

/// Review of the first build: `export.choose` ran on the thread that reads slide PDFs, so an
/// open save dialog held up every `pdf.read`.
#[test]
fn an_open_save_dialog_does_not_hold_up_reading_slides() {
    use paigares_core::{Core, Request};
    let (close, closed) = std::sync::mpsc::channel();
    let core = Core::new(paigares_model::CoreRole::Device);
    core.set_save_dialog(Arc::new(Open(Mutex::new(closed))));
    let handle = core.spawn();
    let choosing = handle.call(Request::json(
        "export.choose",
        serde_json::json!({"format": "study_pdf", "pages": 1, "name": "Analysis"}),
    ));
    // Give the dialog time to open.
    std::thread::sleep(Duration::from_millis(100));
    // Security review: one dialog at a time.
    let second = handle.call_blocking(Request::json(
        "export.choose",
        serde_json::json!({"format": "study_pdf", "pages": 1, "name": "Analysis"}),
    ));
    assert_eq!(key(&second.unwrap_err()), "error.export_running");
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = handle.clone();
    std::thread::spawn(move || {
        let answer = reader.call_blocking(Request::json(
            "pdf.read",
            serde_json::json!({"token": "ab".repeat(16), "offset": 0, "len": 1}),
        ));
        let _ = tx.send(answer);
    });
    let read = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("pdf.read answers while the dialog is open");
    assert_eq!(key(&read.unwrap_err()), "error.file_token");
    close.send(()).unwrap();
    let chosen = choosing.wait().unwrap().unwrap().into_json();
    assert_eq!(chosen, serde_json::json!({"choice": "cancelled"}));
}

/// Security review: the export kept in memory belongs to the window that started it.
#[test]
fn only_the_window_that_exported_reads_the_file() {
    let w = World::new();
    let c = lecture(&w);
    let seen = listen(&w);
    let started: ExportStarted = w
        .core
        .run_as(
            "window-a",
            &ExportRun {
                course: c.course,
                section: c.section,
                pages: vec![c.page],
                format: ExportFormat::TexZip,
                target: ExportTarget::Memory {
                    name: "a.zip".into(),
                },
            },
            None,
        )
        .unwrap();
    let Event::ExportDone { .. } = ended(&seen, started.job) else {
        panic!()
    };
    let read = |owner: &str| {
        let mut r = paigares_core::Request::json(
            "export.read",
            serde_json::to_value(ExportRead {
                job: started.job,
                offset: 0,
                len: 2,
            })
            .unwrap(),
        );
        r.owner = Some(owner.to_owned());
        w.core.request(&r)
    };
    assert_eq!(
        key(&read("window-b").unwrap_err()),
        "error.export_not_found"
    );
    assert_eq!(read("window-a").unwrap().into_bytes(), b"PK");
    w.core.release("window-a");
    assert_eq!(
        key(&read("window-a").unwrap_err()),
        "error.export_not_found"
    );
}

/// A dialog that tells the test that it is open, and answers a file once the test closes it.
struct Slow {
    opened: std::sync::mpsc::Sender<()>,
    close: Mutex<std::sync::mpsc::Receiver<()>>,
    path: PathBuf,
}

impl SaveDialog for Slow {
    fn choose(&self, _name: &str) -> Option<PathBuf> {
        self.opened.send(()).unwrap();
        self.close.lock().unwrap().recv().unwrap();
        Some(self.path.clone())
    }
}

/// Review of the panel, finding 26: a window that closed while its dialog was open still got a
/// grant, which nobody took back.
#[test]
fn a_window_that_closed_while_its_save_dialog_was_open_gets_no_grant() {
    let (opened, is_open) = std::sync::mpsc::channel();
    let (close, closed) = std::sync::mpsc::channel();
    let w = World::new();
    w.core.set_save_dialog(Arc::new(Slow {
        opened,
        close: Mutex::new(closed),
        path: PathBuf::from("/nowhere/Analysis.pdf"),
    }));
    let ask = || {
        w.core.run_as::<ExportChoose>(
            "window-a",
            &ExportChoose {
                format: ExportFormat::StudyPdf,
                pages: 1,
                name: "Analysis".into(),
            },
            None,
        )
    };
    std::thread::scope(|threads| {
        let asked = threads.spawn(ask);
        is_open.recv().unwrap();
        w.core.release("window-a");
        close.send(()).unwrap();
        assert_eq!(asked.join().unwrap().unwrap(), ExportChosen::Cancelled);

        // Another window that closes takes nothing from this one; the window under the same
        // name that opened since asks for itself.
        let asked = threads.spawn(ask);
        is_open.recv().unwrap();
        w.core.release("window-b");
        close.send(()).unwrap();
        assert!(matches!(
            asked.join().unwrap().unwrap(),
            ExportChosen::Target {
                target: ExportTarget::File { .. },
                ..
            }
        ));
    });
}

/// Review of the panel, finding 4: a correction without a text was stored as confirmed, and the
/// handwriting was missing from both exports. The core refuses such a text now; one that is
/// stored already (an older version, another client) exports as its handwriting.
#[test]
fn a_correction_without_a_text_exports_as_the_handwriting() {
    use paigares_model::reading::CorrectionOp;

    // `$ $` is a formula with nothing in it: just as empty on the page.
    for op in [
        CorrectionOp::Reading { text: " \n".into() },
        CorrectionOp::Reading { text: "$ $".into() },
        CorrectionOp::InkOnly,
    ] {
        let w = World::new();
        let s = w.session();
        let c = w.course(s, "Analysis");
        w.write(s, c.page);
        let seen = listen(&w);
        let written = |(format, name): (ExportFormat, &str)| {
            let target = ExportTarget::Memory { name: name.into() };
            let started = run(&w, &c, format, target);
            let Event::ExportDone { size, .. } = ended(&seen, started.job) else {
                panic!("{:?}", seen.lock().unwrap())
            };
            read_all(&w, started.job, size)
        };
        let formats = [
            (ExportFormat::StudyPdf, "a.pdf"),
            (ExportFormat::TexZip, "a.zip"),
        ];
        // Before any reading a line goes in as its ink; so it must with this correction.
        let ink = formats.map(written);
        let figure = b"figures/ink-0.pdf";
        assert!(ink[1].windows(figure.len()).any(|part| part == figure));
        support::correct_elsewhere(&w, c.course, c.section, op.clone());
        assert!(
            formats.map(written) == ink,
            "{op:?} changes what is exported"
        );
    }
}
