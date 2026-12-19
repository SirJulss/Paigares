//! `pdf.import` on any file and any page sizes the UI could send: the core grants the file,
//! checks the sizes, streams the bytes into the blob store and writes the pages, or refuses.
//! It must never panic, never decode the file, and leave a course the page list can read.
//!
//! Input: the first byte is the page count (0 to 63) and whether the drop makes a new lecture;
//! then 8 bytes per page (width and height as little-endian f32); the rest is the file. The seed
//! corpus in `seeds/pdf_import/` (checked in; `corpus/pdf_import/` grows from it) holds PDFs
//! with xref and object streams, flate data and nested dictionaries, prefixed with the sizes
//! their pages have.
#![no_main]

use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use paigares_core::{Core, ManualEnv, MemoryBacking, Options};
use paigares_model::ops::{CourseCreate, PageList, SessionOpen};
use paigares_model::pdf::{PdfImport, PdfPageSize};
use paigares_model::{CoreRole, DocId, IdGenerator, SectionId};

fuzz_target!(|data: &[u8]| {
    let Some((&head, rest)) = data.split_first() else {
        return;
    };
    let count = usize::from(head & 0x3f);
    let new_lecture = head & 0x40 != 0;
    if rest.len() < count * 8 {
        return;
    }
    let (sizes, file) = rest.split_at(count * 8);
    let pages: Vec<PdfPageSize> = sizes
        .chunks_exact(8)
        .map(|c| PdfPageSize {
            w: f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            h: f32::from_le_bytes([c[4], c[5], c[6], c[7]]),
        })
        .collect();

    let dir = std::env::temp_dir().join(format!("paigares-fuzz-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("drop.pdf");
    std::fs::write(&path, file).unwrap();

    let backing = MemoryBacking::new();
    let core = Core::with(
        CoreRole::Device,
        Box::new(backing.clone()),
        Arc::new(ManualEnv::new(7, 1_797_400_000_000)),
        Options::default(),
    )
    .unwrap();
    let session = core.run(&SessionOpen {}, None).unwrap().session;
    let mut ids = IdGenerator::new();
    let course = DocId(ids.next(1_797_400_000_000, [1; 10]));
    let section = SectionId(ids.next(1_797_400_000_001, [2; 10]));
    core.run(
        &CourseCreate {
            session,
            id: course,
            section,
            title: "Fuzz".into(),
        },
        None,
    )
    .unwrap();
    let lecture = if new_lecture {
        SectionId(ids.next(1_797_400_000_002, [3; 10]))
    } else {
        section
    };
    let token = core.grant_file(path, "main");
    let args = PdfImport {
        session,
        course,
        section: lecture,
        new_lecture,
        token,
        pages: pages.clone(),
    };
    // NaN and infinities do not survive JSON; the UI could not send them either.
    if serde_json::to_value(&args).is_err() {
        return;
    }
    match core.run_as("main", &args, None) {
        Ok(done) => {
            assert_eq!(done.pdf_pages as usize, pages.len());
            let list = core.run(&PageList { course, section: lecture }, None).unwrap();
            assert!(list.pages.iter().all(|p| p.background.is_some()));
        }
        Err(_) => {
            assert_eq!(backing.blob_count(), 0, "a refused import stored its file");
            core.run(&PageList { course, section }, None).unwrap();
        }
    }
});
