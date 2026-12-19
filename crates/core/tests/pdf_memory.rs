//! Review of PR 34, finding 1: no PDF, whatever it holds, makes the core use more than a fixed
//! amount of memory. The peak resident size (Linux: `VmHWM`, reset through `clear_refs`) is
//! measured while a flate bomb (an object stream
//! that inflates to 1 GiB, without an xref, so a parser would repair and decode it) is imported
//! on disk. The core streams the file into the blob store and never inflates anything.

#[path = "support/pdfgen.rs"]
mod pdfgen;

/// A field of `/proc/self/status` in bytes.
fn status_bytes(field: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find(|l| l.starts_with(field))
        .unwrap_or_else(|| panic!("no {field}"));
    let kib: u64 = line
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap();
    kib * 1024
}

#[cfg(target_os = "linux")]
#[test]
fn a_flate_bomb_stays_within_a_fixed_memory_budget() {
    use paigares_core::Core;
    use paigares_model::ops::{CourseCreate, PageList, SessionOpen};
    use paigares_model::pdf::{PdfImport, PdfPageSize};
    use paigares_model::{CoreRole, DocId, IdGenerator, SectionId};

    let src = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let path = src.path().join("bomb.pdf");
    std::fs::write(&path, pdfgen::flate_bomb(1024)).unwrap();
    let core = Core::open(CoreRole::Device, data.path()).unwrap();
    let s = core.run(&SessionOpen {}, None).unwrap().session;
    let mut ids = IdGenerator::new();
    let course = DocId(ids.next(1_797_400_000_000, [1; 10]));
    let section = SectionId(ids.next(1_797_400_000_001, [2; 10]));
    core.run(
        &CourseCreate {
            session: s,
            id: course,
            section,
            title: "Bombe".into(),
        },
        None,
    )
    .unwrap();
    let token = core.grant_file(path, "main");

    // Resets the peak resident size to the current one.
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
    let base = status_bytes("VmRSS:");
    core.run_as(
        "main",
        &PdfImport {
            session: s,
            course,
            section,
            new_lecture: false,
            token,
            pages: vec![PdfPageSize { w: 100.0, h: 100.0 }],
        },
        None,
    )
    .unwrap();
    let peak = status_bytes("VmHWM:").saturating_sub(base);
    eprintln!("pdf import of a 1 GiB flate bomb: resident size grew by {peak} bytes");
    assert_eq!(
        core.run(&PageList { course, section }, None)
            .unwrap()
            .pages
            .len(),
        1
    );
    // The file is 6.8 MB and inflates to 1 GiB; the import may hold neither (the test threads
    // of this binary add a little).
    assert!(peak < 32 * 1024 * 1024, "the import grew by {peak} bytes");
}
