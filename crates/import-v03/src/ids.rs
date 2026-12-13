//! Deterministic ids for imported data: UUIDv8 from BLAKE3 in key-derivation mode, with one fixed
//! context per kind and length-prefixed parts (see [`paigares_model::Id::derive`]). These
//! derivations are part of the format: once released they never change, or re-imports would
//! duplicate notebooks.

use paigares_model::{DocId, Id, StrokeId};

const NOTEBOOK: &str = "paigares v03 import 2026-12 notebook";
const PAGE: &str = "paigares v03 import 2026-12 page";
const STROKE: &str = "paigares v03 import 2026-12 stroke";

/// The course document of the 0.3 notebook `slug`.
pub fn notebook(slug: &str) -> DocId {
    DocId(Id::derive(NOTEBOOK, &[slug.as_bytes()]))
}

/// The page document of page `page` in notebook `slug`.
pub fn page(slug: &str, page: &str) -> DocId {
    DocId(Id::derive(PAGE, &[slug.as_bytes(), page.as_bytes()]))
}

/// Part `part` of the stroke with 0.3 id `stroke` (including the negative content-hash ids) on a
/// page. A 0.3 stroke longer than format v1 allows becomes several v1 strokes (parts 0, 1, ...);
/// each needs its own id, or the parts would share one key in the page's ink map and all but
/// one would be lost.
pub fn stroke(slug: &str, page: &str, stroke: i64, part: u32) -> StrokeId {
    StrokeId(Id::derive(
        STROKE,
        &[
            slug.as_bytes(),
            page.as_bytes(),
            &stroke.to_le_bytes(),
            &part.to_le_bytes(),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_distinct() {
        assert_eq!(notebook("thi"), notebook("thi"));
        assert_ne!(notebook("thi"), notebook("algo"));
        assert_ne!(page("thi", "p1"), page("thi", "p2"));
        assert_ne!(page("th", "ip1"), page("thi", "p1"));
        assert_eq!(stroke("thi", "p1", -42, 0), stroke("thi", "p1", -42, 0));
        assert_ne!(stroke("thi", "p1", -42, 0), stroke("thi", "p1", 42, 0));
        assert_ne!(stroke("thi", "p1", 7, 0), stroke("thi", "p1", 7, 1));
        assert_eq!(notebook("thi").id().version(), 8);
    }

    /// The derivations are part of the format: if one of these values changes, a re-import of
    /// the same 0.3 data would create duplicates. Change them only with a new import context.
    #[test]
    fn derivations_are_frozen() {
        assert_eq!(notebook("thi").id().to_string(), NOTEBOOK_THI);
        assert_eq!(page("thi", "p1").id().to_string(), PAGE_THI_P1);
        assert_eq!(
            stroke("thi", "p1", -42, 0).id().to_string(),
            STROKE_THI_P1_M42_0
        );
        assert_eq!(
            stroke("thi", "p1", -42, 1).id().to_string(),
            STROKE_THI_P1_M42_1
        );
    }

    const NOTEBOOK_THI: &str = "3K6FFRS6F3H95B9JGTSZJRGVH3";
    const PAGE_THI_P1: &str = "4KJMVGXHG7GRWB8YAVSJJPC371";
    const STROKE_THI_P1_M42_0: &str = "1675TKZ962H1591XPM5E3FHM9Z";
    const STROKE_THI_P1_M42_1: &str = "0W61RXRPD8HX0B6M6V4ZP66FTX";
}
