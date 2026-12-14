//! # paigares-ink
//!
//! The lowest crate of Paigares. Ink is the source of truth: every other view (typeset blocks,
//! LaTeX, PDF, model crops) is derived from the strokes this crate encodes.
//!
//! What lives here (architecture §3, plan "Architektur"):
//! - **Stroke format v1** ([`encode`], [`decode`]): one immutable binary value per stroke with a
//!   header, uLEB128 times and point count, and columnar zigzag-LEB128 deltas. The decoder rejects
//!   every deviation, so a stroke that decodes re-encodes to the identical bytes. The byte layout
//!   is documented in this crate's `README.md`.
//! - **Quantisation** ([`quant`]): page units to quanta (1 q = 0.05 units, about 0.0105 mm on A4),
//!   pressure to 10 bits, tilt to whole degrees, times to 0.5 ms.
//! - **The render pipeline** ([`pipeline`]) shared by the live layer, tiles, thumbnails, PDFs and
//!   model crops (ADR-0003): quanta, the 1€ filter on the position ([`filter`]), the transform, the
//!   pressure curve and the outline ([`outline`], a port of perfect-freehand), under the render
//!   profile of byte 3 ([`profile`]). Outlines leave the crate as path commands ([`path`]).
//! - **The page index** ([`scene`]): a uniform grid ([`grid`]), the stroke eraser's hit test, the
//!   precise eraser that splits strokes into new strokes ([`erase`]) and the lasso.
//! - **A self test** ([`selftest`]) whose digest must be the same on every platform.
//!
//! The crate is `no_std` with `alloc` and uses only `libm` for maths, so native and wasm32 builds
//! produce the same numbers. The `serde` feature adds serde derives to the id enums; the `ts`
//! feature (host only, needs std) exports them as TypeScript types through ts-rs.
#![cfg_attr(not(feature = "ts"), no_std)]

extern crate alloc;

mod codec;
pub mod erase;
mod error;
pub mod filter;
pub mod geom;
pub mod grid;
pub mod outline;
pub mod path;
pub mod pipeline;
pub mod profile;
pub mod quant;
pub mod scene;
pub mod selftest;
mod stroke;
mod varint;

pub use codec::{decode, encode, encode_into};
pub use error::{DecodeError, EncodeError, ErrorKind};
pub use stroke::{
    Channels, Colour, CustomColour, HighlighterId, InkId, InputKind, MAX_COORD, MAX_DUR_MS,
    MAX_POINTS, MAX_PRESSURE, MAX_STROKE_BYTES, MAX_T0_MS, MAX_TILT, Point, RENDER_PROFILE, Stroke,
    TIME_TOLERANCE, Tone, Tool, VERSION,
};
