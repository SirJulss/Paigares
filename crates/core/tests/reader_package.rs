//! A device reads with the llama-server its package brought: the app names its resource
//! directory (`Core::set_resource_dir`), and the first block to read starts the program in it,
//! in its own directory. The program here is a script that says where it ran; the real one is
//! checked in the test build (`.github/scripts/llama-server/check.sh`).
#![cfg(unix)]

mod support;
#[path = "../../geom/tests/synth/mod.rs"]
mod synth;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};

use paigares_core::{Core, ReaderTiming};
use paigares_ink::quant::to_quanta;
use paigares_ink::{Channels, Colour, Point, Stroke, Tool};
use paigares_model::ops::*;
use paigares_model::reading::{ReaderStatus, ReaderStatusGet};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, Id, SectionId};
use paigares_recognize::manifest;

/// The files of the default model with their right sizes and nothing in them: enough for the
/// core to count it as loaded. They are sparse, so they take no space.
fn install_model(data: &Path) {
    for entry in manifest().default_reader().files() {
        let dir = data.join("models").join(&entry.id);
        fs::create_dir_all(&dir).unwrap();
        let file = fs::File::create(dir.join(&entry.file)).unwrap();
        file.set_len(entry.size).unwrap();
    }
}

fn record(s: &synth::Stroke) -> InkRecord {
    let mut stroke = Stroke::new(Tool::Fountain, Colour::default(), 200);
    stroke.channels = Channels {
        pressure: false,
        tilt: false,
        time: false,
    };
    for p in &s.pts {
        stroke.points.push(Point {
            x: to_quanta(p.x).unwrap(),
            y: to_quanta(p.y).unwrap(),
            ..Point::default()
        });
    }
    InkRecord::new(s.id(), paigares_ink::encode(&stroke).unwrap())
}

#[test]
fn the_llama_server_of_the_package_reads() {
    // The variable names another llama-server on purpose and wins (`supervisor.rs` tests the
    // order), so with it set this test has nothing to say.
    if std::env::var_os("PAIGARES_LLAMA_SERVER").is_some() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let data = root.join("data");
    install_model(&data);
    // As in a package: a directory with a space in its name.
    let resources = root.join("lib/Paigares Next");
    let llama = resources.join("llama");
    fs::create_dir_all(&llama).unwrap();
    let program = llama.join("llama-server");
    fs::write(
        &program,
        "#!/bin/sh\necho \"$0\" > ran\npwd >> ran\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let core = Core::open(CoreRole::Device, &data).unwrap();
    core.set_resource_dir(resources);
    core.set_reader_timing(ReaderTiming {
        geometry_rest: Duration::from_millis(10),
        read_rest: Duration::from_millis(20),
        ..ReaderTiming::default()
    });
    core.reader_start();

    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let course = core
        .run(
            &CourseCreate {
                session,
                id: DocId(Id::v7(support::START_MS, [1; 10])),
                section: SectionId(Id::v7(support::START_MS, [2; 10])),
                title: "Paket".into(),
            },
            None,
        )
        .unwrap();
    let fonts = synth::Fonts::load();
    let mut pen = synth::Pen::new(&fonts, 1);
    pen.text("Automaten", 60.0, 40.0, synth::T);
    let batch = InkBatch {
        page: course.page,
        rev: 0,
        records: pen.strokes.iter().map(record).collect(),
    };
    let add = InkAdd {
        session,
        page: course.page,
        new_page: None,
    };
    core.run(&add, Some(&batch)).unwrap();

    let ran = llama.join("ran");
    let expected = format!("{}\n{}\n", program.display(), llama.display());
    let until = Instant::now() + Duration::from_secs(20);
    while fs::read_to_string(&ran).unwrap_or_default() != expected {
        assert!(
            Instant::now() < until,
            "not started: {:?}, state {:?}",
            fs::read_to_string(&ran),
            core.run(&ReaderStatusGet {}, None)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    // It never came up, so nothing is read; the reader stays and says that it cannot.
    let status = core.run(&ReaderStatusGet {}, None).unwrap();
    assert!(
        !matches!(status, ReaderStatus::NoModel { .. }),
        "{status:?}"
    );
    core.reader_stop();
}
