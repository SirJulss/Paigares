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
//! Ported from 0.3: `analysis.js` and `vendor/mathboard-geom.js` (MIT, notice kept), in
//! [`segment`]. Shapes, tables and graphs are found and kept whole as sketches; their content
//! types (graph JSON, table cells) come with v0.7, as do `$P` margin symbols and hold-to-snap.
//!
//! With the feature `raster` (native only), [`raster`] draws strokes into pixels for the reader's
//! crops and the PNG export.

#[cfg(feature = "raster")]
pub mod raster;
mod rect;
mod region;
pub mod segment;

use paigares_ink::geom::Affine;
use paigares_model::BlockType;
pub use rect::Rect;
pub use region::{Lang, RegionHash, RegionKind, RegionMember, region_hash};

/// Version of the segmentation kernel. It changes whenever block membership can change. A device
/// with an older kernel than the one seen in a document writes no readings, and the server
/// announces its kernel in `/api/v1/hello`.
///
/// 2: a formula is one block (fractions after "Z =", small fractions, matrices and column
/// vectors, overlines, the limits of a sum), a dot stays with its line, and a formula is no
/// heading for its size alone.
///
/// 3: the writing size is the height of a capital at any size of writing (it was the median
/// glyph, at least 20 units), and a stroke goes to the line whose letters it stands among, by the
/// line's baseline near the stroke: lines closer than their letters are tall stay lines of their
/// own.
///
/// 4: a determinant of three rows or more is one block where its columns stand clearly apart. The
/// bar between two brackets belongs to them and makes no pair with a bar outside.
///
/// 5: a longer line with a sign of a formula and no word in it is a formula, not a line of text.
///
/// 6: the writing size is the measured height of the capitals, also in a hand with small round
/// letters. Lines drawn quickly (a hook where the pen comes down, a sag) are fraction bars,
/// overlines and underlines too, strokes that touch and follow each other are one sign, the top
/// bar of a T or an F is no overline, and a result underlined twice is a formula.
pub const KERNEL: u16 = 6;

/// The crop policy in the region hash: how a region's image is cut for the model. It changes when
/// a crop of the same strokes can look different to the model.
pub const CROP_POLICY: u16 = 1;

/// What a block of this type is read as; `None` for blocks that stay ink (diagrams, sketches,
/// figures, rules, types of a newer version).
pub const fn region_kind(block_type: BlockType) -> Option<RegionKind> {
    match block_type {
        BlockType::Math | BlockType::Derivation | BlockType::Matrix => Some(RegionKind::Math),
        BlockType::Code | BlockType::Pseudocode => Some(RegionKind::Code),
        BlockType::Label => Some(RegionKind::Label),
        BlockType::Heading
        | BlockType::Paragraph
        | BlockType::List
        | BlockType::Frame
        | BlockType::Definition
        | BlockType::Theorem
        | BlockType::Lemma
        | BlockType::Proof
        | BlockType::Example
        | BlockType::Remark
        | BlockType::Grammar
        | BlockType::Table
        | BlockType::TruthTable => Some(RegionKind::Line),
        BlockType::Automaton
        | BlockType::Flowchart
        | BlockType::UmlClass
        | BlockType::Tree
        | BlockType::Graph
        | BlockType::Plot
        | BlockType::Figure
        | BlockType::Sketch
        | BlockType::Rule
        | BlockType::Unknown => None,
    }
}

/// The region hash of a block of this type: its kind ([`region_kind`], a line for blocks that stay
/// ink), the language, [`CROP_POLICY`] and its strokes. The typeset document and the reader's
/// crops both key readings by it.
pub fn block_region(block_type: BlockType, lang: Lang, members: &[RegionMember<'_>]) -> RegionHash {
    region_hash(
        region_kind(block_type).unwrap_or(RegionKind::Line),
        lang,
        CROP_POLICY,
        members,
    )
}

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
