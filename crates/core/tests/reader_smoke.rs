//! A manual check of the whole read loop with the real model (not part of CI): a core on disk,
//! synthetic handwriting written into a page, llama-server reading it, the readings in
//! `typeset.get`.
//!
//! ```sh
//! paigares models fetch --data ~/paigares-smoke          # once, about 1.6 GB
//! PAIGARES_SMOKE_DATA=~/paigares-smoke PAIGARES_LLAMA_SERVER=/path/to/llama-server \
//!     cargo test --release -p paigares-core --test reader_smoke -- --ignored --nocapture
//! ```
//!
//! With `PAIGARES_SMOKE_RESOURCES=/dir` instead of `PAIGARES_LLAMA_SERVER` it runs
//! `/dir/llama/llama-server`, as the app does with its package: `/dir` is the
//! `usr/lib/Paigares Next` of an unpacked one.
//!
//! It prints every block with its type, status, reading and the model's time, and fails only
//! when the reader does not come up or a block is left waiting.

#[path = "../../geom/tests/synth/mod.rs"]
mod synth;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use paigares_core::Core;
use paigares_doc::loro::LoroDoc;
use paigares_doc::page;
use paigares_ink::quant::to_quanta;
use paigares_ink::{Channels, Colour, Point, Stroke, Tool};
use paigares_model::ast::{BlockStatus, TypesetGet};
use paigares_model::ops::*;
use paigares_model::reading::{ReaderStatus, ReaderStatusGet};
use paigares_model::wire::{InkBatch, InkRecord};
use paigares_model::{CoreRole, DocId, Id, SectionId};
use paigares_sync::{Source, VersionVector};
use synth::{Fonts, M, Pen, T};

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
#[ignore = "needs the model and llama-server; see the file's head"]
fn the_default_model_reads_synthetic_lines() {
    let Some(data) = std::env::var_os("PAIGARES_SMOKE_DATA").map(PathBuf::from) else {
        panic!("set PAIGARES_SMOKE_DATA to a data directory with the model (models fetch)");
    };
    let core = Core::open(CoreRole::Device, &data).unwrap();
    if let Some(resources) = std::env::var_os("PAIGARES_SMOKE_RESOURCES") {
        core.set_resource_dir(resources.into());
    }
    core.reader_start();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let course = core
        .run(
            &CourseCreate {
                session,
                id: DocId(Id::v7(now, [1; 10])),
                section: SectionId(Id::v7(now, [2; 10])),
                title: "Smoke".into(),
            },
            None,
        )
        .unwrap();
    let t0 = Instant::now();
    loop {
        match core.run(&ReaderStatusGet {}, None).unwrap() {
            ReaderStatus::Ready { model, .. } => {
                println!("reader ready with {model}");
                break;
            }
            other if t0.elapsed() > Duration::from_secs(10) => {
                panic!("the reader is not ready: {other:?}")
            }
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }

    let fonts = Fonts::load();
    let mut pen = Pen::new(&fonts, 1);
    pen.text("Endliche Automaten", 60.0, 40.0, T);
    pen.text("Ein DFA ist ein 5-Tupel aus", 60.0, 150.0, T);
    pen.text("Zustaenden und Uebergaengen.", 60.0, 208.0, T);
    pen.text("Die Sprache ist regulaer.", 60.0, 330.0, T);
    pen.text("x = y + 1", 220.0, 470.0, M);
    pen.text("a^2 + b^2 = c^2", 220.0, 600.0, M);
    let batch = InkBatch {
        page: course.page,
        rev: 0,
        records: pen.strokes.iter().map(record).collect(),
    };
    let written = Instant::now();
    core.run(
        &InkAdd {
            session,
            page: course.page,
            new_page: None,
        },
        Some(&batch),
    )
    .unwrap();
    println!(
        "{} strokes written in {:?}",
        pen.strokes.len(),
        written.elapsed()
    );

    let get = TypesetGet {
        course: course.course,
        section: course.section,
    };
    let mut first: Option<Duration> = None;
    loop {
        let doc = core.run(&get, None).unwrap();
        let waiting = doc
            .blocks
            .iter()
            .filter(|b| matches!(b.status, BlockStatus::Unread | BlockStatus::Reading))
            .count();
        if first.is_none() && waiting < doc.blocks.len() {
            first = Some(written.elapsed());
        }
        if waiting == 0 && !doc.blocks.is_empty() {
            break;
        }
        assert!(
            written.elapsed() < Duration::from_secs(900),
            "{waiting} blocks still wait"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let total = written.elapsed();

    let bytes = core
        .replicas()
        .export(course.page, &VersionVector::default())
        .unwrap();
    let stored = LoroDoc::new();
    stored.import(&bytes).unwrap();
    let readings = page::readings(&stored);
    let doc = core.run(&get, None).unwrap();
    let mut times = Vec::new();
    for b in &doc.blocks {
        let r = readings.iter().find(|(h, _)| Some(*h) == b.region);
        let ms = r.map_or(0, |(_, r)| r.ms);
        times.push(ms);
        println!(
            "{:9} {:11} {:5} ms  conf {:3}  {}",
            format!("{:?}", b.block_type),
            format!("{:?}", b.status),
            ms,
            r.map_or(0, |(_, r)| r.conf),
            b.content.source()
        );
    }
    times.sort_unstable();
    println!(
        "{} blocks; first reading after {:?} (rest 1.5 s and model load included), all after \
         {total:?}; model time per block p50 {} ms, max {} ms",
        doc.blocks.len(),
        first.unwrap_or_default(),
        times[times.len() / 2],
        times.last().unwrap()
    );
    assert_eq!(readings.len(), doc.blocks.len());
}
