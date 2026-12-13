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

mod rect;
mod region;

pub use rect::Rect;
pub use region::{Lang, RegionHash, RegionKind, RegionMember, region_hash};

/// Version of the segmentation kernel. It changes whenever block membership can change. A device
/// with an older kernel than the one seen in a document writes no readings, and the server
/// announces its kernel in `/api/v1/hello`.
pub const KERNEL: u16 = 1;
