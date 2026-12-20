//! The segmentation golden as a WebAssembly module (ADR-0014: "a CI golden test runs native and
//! wasm32 on the same fixtures and requires identical output").
//!
//! [`digest`] cuts the full sample pages of `crates/geom/tests/synth` and hashes the blocks the
//! same way `crates/geom/tests/segment.rs` does. The native test and `check.mjs` (which runs this
//! crate built for wasm32) compare against the one file `crates/geom/tests/golden/segment-digests.txt`.
#![allow(unsafe_code)]

#[path = "../../tests/synth/mod.rs"]
mod synth;

use paigares_geom::KERNEL;
use paigares_geom::segment::segment;

/// The digest of the blocks of the full sample page of `seed`: the first 8 bytes of a BLAKE3 hash
/// over the type, the paragraph flag, the member ids and the exact bits of every box.
pub fn digest(seed: u32) -> u64 {
    let fonts = synth::Fonts::load();
    let strokes = synth::full_page(&fonts, seed);
    let blocks = segment(&synth::views(&strokes), KERNEL);
    let mut h = blake3::Hasher::new();
    for b in &blocks {
        h.update(&[b.block_type as u8, u8::from(b.starts_paragraph)]);
        for s in &b.strokes {
            h.update(s.0.as_bytes());
        }
        for v in [b.bbox.x0, b.bbox.y0, b.bbox.x1, b.bbox.y1] {
            h.update(&v.to_bits().to_le_bytes());
        }
    }
    let mut first = [0u8; 8];
    first.copy_from_slice(&h.finalize().as_bytes()[..8]);
    u64::from_be_bytes(first)
}

/// [`digest`] for JavaScript (a `BigInt`).
#[unsafe(no_mangle)]
pub extern "C" fn pg_geom_digest(seed: u32) -> u64 {
    digest(seed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_native_digests_match_the_golden_file() {
        let want = include_str!("../../tests/golden/segment-digests.txt");
        for line in want.lines() {
            let (seed, hex) = line.split_once(' ').unwrap();
            assert_eq!(
                format!("{:016x}", super::digest(seed.parse().unwrap())),
                hex
            );
        }
    }
}
