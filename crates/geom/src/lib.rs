//! # paigares-geom
//!
//! The segmentation kernel: it turns strokes into blocks, deterministically and without a model.
//! Blocks are derived and never synced; every device computes the same blocks from the same ink.
//!
//! Responsibilities (plan "Erkennung, Satz und Export" step 1, architecture §8):
//! - the writing size S (median glyph height); every threshold is a multiple of S;
//! - bands cut at blank gaps and cached per band; lines; tables by union-find over rules;
//! - shapes and arrows (rectangles drawn as four strokes are merged before table detection), also
//!   used by hold-to-snap;
//! - graph assembly for automata, flowcharts, UML classes, trees, graphs and plot axes;
//! - `$P` recognition of margin symbols (★ ? ☐);
//! - block typing: formula or text is decided from the strokes (fraction bars, raised and lowered
//!   parts, symbol density), plus the subject profile and templates;
//! - the region hash that keys readings, so two machines never read the same line twice.
//!
//! Determinism rules: integer quanta as input, ids break ties, and only `libm` for transcendental
//! functions, so native and wasm32 builds give identical blocks (a CI golden checks both).
//! Ported from 0.3 later: `analysis.js` and `vendor/mathboard-geom.js` (MIT, notice kept).

#[cfg(feature = "raster")]
pub mod raster;
mod rect;
mod region;

use paigares_ink::geom::Affine;
pub use rect::Rect;
pub use region::{Lang, RegionHash, RegionKind, RegionMember, region_hash};

/// Version of the segmentation kernel. It changes whenever block membership can change. A device
/// with an older kernel than the one seen in a document writes no readings, and the server
/// announces its kernel in `/api/v1/hello`.
pub const KERNEL: u16 = 1;

/// The transform a page stores for a moved stroke (`ink_xf`: version byte 1, then six `f32` in
/// little-endian order, `a b c d e f`), or `None` for another version or a transform that is not
/// finite or not invertible.
pub fn stored_transform(xf: &[u8; 25]) -> Option<Affine> {
    if xf[0] != 1 {
        return None;
    }
    let mut m = [0f32; 6];
    for (v, chunk) in m.iter_mut().zip(xf[1..].chunks_exact(4)) {
        *v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Affine::from_f32(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_transforms_decode() {
        let mut xf = [0u8; 25];
        xf[0] = 1;
        for (i, v) in [2.0f32, 0.0, 0.0, 2.0, 10.0, -5.0].iter().enumerate() {
            xf[1 + 4 * i..5 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        let a = stored_transform(&xf).unwrap();
        assert_eq!((a.a, a.d, a.e, a.f), (2.0, 2.0, 10.0, -5.0));
        let mut v2 = xf;
        v2[0] = 2;
        assert_eq!(stored_transform(&v2), None);
        let mut flat = xf;
        flat[1..5].copy_from_slice(&0f32.to_le_bytes());
        flat[13..17].copy_from_slice(&0f32.to_le_bytes());
        assert_eq!(stored_transform(&flat), None, "not invertible");
    }
}
