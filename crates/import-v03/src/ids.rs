//! Deterministic ids for imported data: UUIDv8 from BLAKE3 in key-derivation mode, with one fixed
//! context per kind and length-prefixed parts (see [`paigares_model::Id::derive`]). These
//! derivations are part of the format: once released they never change, or re-imports would
//! duplicate notebooks.

use paigares_model::{DocId, Id, SectionId, StrokeId};

const NOTEBOOK: &str = "paigares v03 import 2026-12 notebook";
const PAGE: &str = "paigares v03 import 2026-12 page";
const STROKE: &str = "paigares v03 import 2026-12 stroke";
const SECTION: &str = "paigares v03 import 2026-12 section";

/// The course document of the 0.3 notebook `slug`.
pub fn notebook(slug: &str) -> DocId {
    DocId(Id::derive(NOTEBOOK, &[slug.as_bytes()]))
}

/// The page document of page `page` in notebook `slug`.
pub fn page(slug: &str, page: &str) -> DocId {
    DocId(Id::derive(PAGE, &[slug.as_bytes(), page.as_bytes()]))
}

/// The one section ("Vorlesung 1") that holds the pages of the 0.3 notebook `slug`.
pub fn section(slug: &str) -> SectionId {
    SectionId(Id::derive(SECTION, &[slug.as_bytes()]))
}

/// Part `part` of the `occurrence`-th stroke with 0.3 id `stroke` (including the negative
/// content-hash ids) on a page; `position` is the place of the part among the v1 strokes the
/// page becomes.
///
/// A page draws its strokes in id order, so the first 48 bits of the id are `position`
/// (big-endian) and the page keeps the order 0.3 drew it in; every UUIDv7 stroke written later
/// sorts after them. The remaining bits are BLAKE3 over slug, page, stroke id, occurrence and
/// part: they are the stroke's identity ([`identity`]), which a re-import of changed 0.3 data
/// uses to skip strokes it already brought over. A 0.3 stroke longer than format v1 allows
/// becomes several v1 strokes (parts 0, 1, ...), each with its own id, or the parts would share
/// one key in the page's ink map and all but one would be lost. `occurrence` keeps two 0.3
/// strokes that share an id apart.
pub fn stroke(
    slug: &str,
    page: &str,
    stroke: i64,
    occurrence: u32,
    part: u32,
    position: u64,
) -> StrokeId {
    let hash = Id::derive(
        STROKE,
        &[
            slug.as_bytes(),
            page.as_bytes(),
            &stroke.to_le_bytes(),
            &occurrence.to_le_bytes(),
            &part.to_le_bytes(),
        ],
    );
    let mut bytes = hash.to_bytes();
    bytes[..6].copy_from_slice(&position.min(POSITION_MAX).to_be_bytes()[2..]);
    StrokeId(Id::v8(bytes))
}

/// The highest position a stroke id can carry (48 bits).
pub const POSITION_MAX: u64 = (1 << 48) - 1;

/// The identity of an imported stroke: its id without the position (the last ten bytes).
pub fn identity(id: StrokeId) -> [u8; 10] {
    let mut out = [0u8; 10];
    out.copy_from_slice(&id.0.as_bytes()[6..]);
    out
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
        assert_ne!(section("thi").0, notebook("thi").0);
        let s = |id, occ, part, pos| stroke("thi", "p1", id, occ, part, pos);
        assert_eq!(s(-42, 0, 0, 0), s(-42, 0, 0, 0));
        assert_ne!(s(-42, 0, 0, 0), s(42, 0, 0, 0));
        assert_ne!(s(7, 0, 0, 0), s(7, 0, 1, 1));
        assert_ne!(identity(s(7, 0, 0, 0)), identity(s(7, 1, 0, 0)));
        assert_eq!(notebook("thi").id().version(), 8);
        assert_eq!(s(7, 0, 0, 3).id().version(), 8);
    }

    /// Ids sort by position, so a page draws imported strokes in 0.3's order, before any stroke
    /// written later (UUIDv7); the identity does not depend on the position.
    #[test]
    fn stroke_ids_sort_by_position() {
        let a = stroke("thi", "p1", 900, 0, 0, 0);
        let b = stroke("thi", "p1", 5, 0, 0, 1);
        let c = stroke("thi", "p1", -3, 0, 0, 2);
        assert!(a < b && b < c);
        assert_eq!(identity(b), identity(stroke("thi", "p1", 5, 0, 0, 77)));
        let later = StrokeId(Id::v7(1_797_400_000_000, [0; 10]));
        assert!(stroke("thi", "p1", 1, 0, 0, 1 << 30) < later);
    }

    /// The derivations are part of the format: if one of these values changes, a re-import of
    /// the same 0.3 data would create duplicates. Change them only with a new import context.
    #[test]
    fn derivations_are_frozen() {
        assert_eq!(notebook("thi").id().to_string(), NOTEBOOK_THI);
        assert_eq!(page("thi", "p1").id().to_string(), PAGE_THI_P1);
        assert_eq!(section("thi").0.to_string(), SECTION_THI);
        assert_eq!(
            stroke("thi", "p1", -42, 0, 0, 0).id().to_string(),
            STROKE_THI_P1_M42_0
        );
        assert_eq!(
            stroke("thi", "p1", -42, 0, 1, 1).id().to_string(),
            STROKE_THI_P1_M42_1
        );
    }

    const NOTEBOOK_THI: &str = "3K6FFRS6F3H95B9JGTSZJRGVH3";
    const PAGE_THI_P1: &str = "4KJMVGXHG7GRWB8YAVSJJPC371";
    const SECTION_THI: &str = "7H0WGXRX46GQM9D4YTV9N6CHDE";
    const STROKE_THI_P1_M42_0: &str = "0000000000H5WSTEZTCQ33FDGC";
    const STROKE_THI_P1_M42_1: &str = "0000000001G5C90PXDNY6YKPD6";
}
