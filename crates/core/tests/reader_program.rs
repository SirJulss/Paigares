//! A device that has the model but no working `llama-server` says so in `reader.status`
//! (issue 122): the program is missing, or it starts and fails again and again. Both used to look
//! like the choice "Aus". The program here is a script; `crates/testkit/tests/llama.rs` has the
//! supervisor's side with a server that answers.
//!
//! The states are compared in their stored form, as the UI reads them.
#![cfg(unix)]

mod support;
#[path = "../../geom/tests/synth/mod.rs"]
mod synth;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use paigares_core::{Core, ReaderTiming};
use paigares_ink::quant::to_quanta;
use paigares_ink::{Channels, Colour, Point, Stroke, Tool};
use paigares_model::ops::*;
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, Id, ReadingRoute, SectionId};
use paigares_recognize::manifest;
use serde_json::{Value, json};

/// Names the directory of the test to the process that runs it.
const ROOT: &str = "READER_PROGRAM_TEST_ROOT";

/// Runs the test `name` once more in a process of its own, whose `PATH` holds nothing but an
/// empty directory: where a `llama-server` is looked for is decided by the environment, and that
/// of this process belongs to every test in it. Answers the directory in that process.
fn alone(name: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(ROOT) {
        return Some(root.into());
    }
    // The places outside the environment: a machine with a program there finds it, and the test
    // has nothing to say.
    let fixed = [
        "/usr/local/bin/llama-server",
        "/opt/llama.cpp/bin/llama-server",
    ];
    if fixed.iter().any(|p| Path::new(p).exists()) {
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    fs::create_dir(root.join("bin")).unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(ROOT, &root)
        .env("PATH", root.join("bin"))
        .env("HOME", &root)
        .env_remove("XDG_DATA_HOME")
        .env_remove("PAIGARES_LLAMA_SERVER")
        .status()
        .unwrap();
    assert!(status.success(), "{name} failed in its own process");
    None
}

/// A core with the model's files (their right sizes and nothing in them; sparse, so they take no
/// space) and short waits.
fn device(root: &Path) -> Core {
    let data = root.join("data");
    for entry in manifest().default_reader().files() {
        let dir = data.join("models").join(&entry.id);
        fs::create_dir_all(&dir).unwrap();
        let file = fs::File::create(dir.join(&entry.file)).unwrap();
        file.set_len(entry.size).unwrap();
    }
    let core = Core::open(CoreRole::Device, &data).unwrap();
    core.set_reader_timing(ReaderTiming {
        geometry_rest: Duration::from_millis(10),
        read_rest: Duration::from_millis(20),
        ..ReaderTiming::default()
    });
    core.reader_start();
    core
}

/// Puts a `llama-server` on the `PATH` that counts its starts and ends with `code`.
fn install(root: &Path, code: u8) {
    let program = root.join("bin/llama-server");
    let script = format!(
        "#!/bin/sh\necho x >> '{}/starts'\nexit {code}\n",
        root.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

fn starts(root: &Path) -> usize {
    fs::read_to_string(root.join("starts")).map_or(0, |t| t.lines().count())
}

fn status(core: &Core) -> Value {
    core.call("reader.status", &json!({})).unwrap()
}

/// Asks for the state until it is `want`: the way the panel and the settings ask when they open.
fn wait(core: &Core, want: &Value) {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let now = status(core);
        if now == *want {
            return;
        }
        assert!(Instant::now() < until, "{now} instead of {want}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Writes one line, so there is something to read.
fn write_a_line(core: &Core) {
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let course = CourseCreate {
        session,
        id: DocId(Id::v7(support::START_MS, [1; 10])),
        section: SectionId(Id::v7(support::START_MS, [2; 10])),
        title: "Kurs".into(),
    };
    let course = core.run(&course, None).unwrap();
    let fonts = synth::Fonts::load();
    let mut pen = synth::Pen::new(&fonts, 1);
    pen.text("Automaten", 60.0, 40.0, synth::T);
    let record = |s: &synth::Stroke| {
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
    };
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
}

#[test]
fn a_missing_program_is_a_state_of_its_own_and_is_found_once_it_is_there() {
    let name = "a_missing_program_is_a_state_of_its_own_and_is_found_once_it_is_there";
    let Some(root) = alone(name) else { return };
    let core = device(&root);
    let missing = json!({"state": "no_runtime"});
    wait(&core, &missing);

    // "Aus" says only that the person chose it.
    let set = |route| {
        let prefs = PrefsSet {
            reader: Some(route),
            ..PrefsSet::default()
        };
        core.run(&prefs, None).unwrap();
    };
    set(ReadingRoute::Off);
    assert_eq!(status(&core), json!({"state": "off"}));
    set(ReadingRoute::Auto);
    wait(&core, &missing);

    // Installed while the app runs: the next look at the state finds it, without a restart.
    install(&root, 0);
    let ready = json!({
        "state": "ready", "model": manifest().default_reader().id(), "server": false
    });
    wait(&core, &ready);
    // And removed again.
    fs::remove_file(root.join("bin/llama-server")).unwrap();
    wait(&core, &missing);
    assert_eq!(starts(&root), 0, "nothing to read, nothing started");
    core.reader_stop();
}

#[test]
fn a_program_that_keeps_failing_says_how_and_is_tried_again_when_asked() {
    let name = "a_program_that_keeps_failing_says_how_and_is_tried_again_when_asked";
    let Some(root) = alone(name) else { return };
    install(&root, 127);
    let core = device(&root);
    write_a_line(&core);
    let failing = json!({"state": "failing", "reason": {"kind": "exit", "code": 127}});
    wait(&core, &failing);

    // The program is at fault and not the line (issue 143): it is not given up on after three
    // tries, it waits. The program is started again, but less and less often: after half a
    // second, then after five.
    let before = starts(&root);
    assert_eq!(before, 2);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(starts(&root), before);
    let until = Instant::now() + Duration::from_secs(20);
    while starts(&root) < 3 {
        assert!(Instant::now() < until, "nobody starts it any more");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(core.reader_load().jobs, 1, "the line still waits");
    assert_eq!(status(&core), failing, "it stays until something was read");
    let before = starts(&root);

    // Asked again, the line is read from the start, with the program that is there now.
    install(&root, 9);
    assert_eq!(core.call("reader.retry", &json!({})).unwrap(), Value::Null);
    let failing = json!({"state": "failing", "reason": {"kind": "exit", "code": 9}});
    wait(&core, &failing);
    assert!(starts(&root) > before);
    core.reader_stop();
}
