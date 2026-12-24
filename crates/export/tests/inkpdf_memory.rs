//! Exports of handwriting PDFs do not add up in memory. krilla keeps the compressed content of
//! every page in comemo's global cache, and three exports of 29.9 MB held 89.6 MB. Alone in its
//! file, so no other test of the binary changes the resident size (Linux: `VmRSS`).
#![cfg(all(feature = "pdf", target_os = "linux"))]

use paigares_export::bundle::Bundle;
use paigares_export::ink::InkLine;
use paigares_export::inkpdf::ink_pdf;
use paigares_export::sheet::InkPage;
use paigares_ink::{Colour, InkId, Point, Stroke, Tool};
use paigares_model::{CancelToken, DocId, Id};

/// The resident size of this process in bytes.
fn resident() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap();
    let kib: usize = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    kib * 1024
}

/// Eight pages of 250 scribbles that no other `seed` has, so nothing comes from the cache.
fn scribbles(seed: u32) -> Bundle {
    let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut random = move |n: u32| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state % n
    };
    let colour = Colour::Ink(InkId::Ink);
    let pages = (1..=8u32)
        .map(|n| InkPage {
            id: DocId(Id::from_u128(u128::from(n))),
            number: n,
            ink_bottom: 1300.0,
            background: None,
            lines: (0..250)
                .map(|_| {
                    let (mut x, mut y) = (1000 + random(16_000), 1000 + random(24_000));
                    let mut stroke = Stroke::new(Tool::Fountain, colour, 400);
                    stroke.points = (0..60)
                        .map(|_| {
                            x += random(60);
                            y = y + random(120) - 60;
                            Point {
                                x: x as i32,
                                y: y as i32,
                                pressure: 200 + random(800) as u16,
                                ..Point::default()
                            }
                        })
                        .collect();
                    InkLine {
                        stroke,
                        xf: None,
                        colour,
                        width: None,
                    }
                })
                .collect(),
        })
        .collect();
    Bundle {
        pages,
        ..Bundle::default()
    }
}

#[test]
fn exports_do_not_add_up_in_memory() {
    let export = |seed| {
        ink_pdf(&scribbles(seed), &CancelToken::new(), &mut |_| {})
            .expect("a PDF")
            .len()
    };
    // The allocator and the thread pool take their share first.
    export(1);
    export(2);
    let before = resident();
    let written: usize = (3..7).map(export).sum();
    // Now and then the allocator holds on to one export's pages until the next one: the least of
    // three looks counts. Exports that add up would show in every one of them.
    let mut least = resident();
    for seed in 7..9 {
        export(seed);
        least = least.min(resident());
    }
    let grown = least.saturating_sub(before);
    eprintln!("four exports of {written} bytes together: resident size grew by {grown} bytes");
    assert!(written > 30 << 20, "too small to show anything: {written}");
    assert!(grown < written / 2, "grew by {grown} of {written} bytes");
}
