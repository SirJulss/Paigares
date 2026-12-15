//! The ink of a page document.
//!
//! ```text
//! ink         StrokeId → bytes (stroke format v1, never changed)
//! ink_author  StrokeId → UserId (text)
//! ink_xf      StrokeId → [1] + six f32 LE (a b c d e f); absent = identity
//! ink_style   StrokeId → [1] + 8 bytes (docs/api/test1.md, "Style override"); absent = the stroke's own
//! meta.bg     {blob, page, rect}: a PDF page as the background (plan: `meta.bg?{blob, page, rect}`)
//! ```
//!
//! A stroke is on the page while `ink` holds its id. `ink_xf` and `ink_style` entries without a
//! stroke are leftovers of an undo that another window's change kept from applying in full;
//! readers ignore them, and they apply again if the stroke comes back.

use loro::{LoroDoc, LoroValue};
use paigares_model::ops::{Matrix, PageBackground};
use paigares_model::wire::{STYLE_LEN, StyleOverride, XF_LEN};
use paigares_model::{StrokeId, UserId};

use crate::key;
use crate::value::{
    as_bytes, as_str, from_value, id_key, map_entries, map_get, map_len, parse_id_key, to_value,
};

/// Root map: the strokes.
pub const INK: &str = "ink";
/// Root map: who wrote each stroke.
pub const INK_AUTHOR: &str = "ink_author";
/// Root map: the transform of a stroke.
pub const INK_XF: &str = "ink_xf";
/// Root map: the style override of a stroke.
pub const INK_STYLE: &str = "ink_style";

/// `meta.bg`: the page's PDF background.
pub const BG: &str = "bg";

/// Version byte of an `ink_xf` entry.
pub const XF_VERSION: u8 = 1;
/// Version byte of an `ink_style` entry.
pub const STYLE_VERSION: u8 = 1;

/// A stroke with everything stored next to it.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredStroke {
    /// The stroke in format v1.
    pub stroke: Vec<u8>,
    /// Its transform; `None` is identity.
    pub xf: Option<Matrix>,
    /// Its style override.
    pub style: Option<StyleOverride>,
    /// Who wrote it.
    pub author: Option<UserId>,
}

/// The stored form of a transform: the version byte and six f32.
pub fn encode_xf(m: Matrix) -> LoroValue {
    let mut out = Vec::with_capacity(1 + XF_LEN);
    out.push(XF_VERSION);
    for v in m.0 {
        out.extend_from_slice(&v.to_le_bytes());
    }
    LoroValue::from(out)
}

/// Reads a stored transform; `None` unless it is version 1, 25 bytes and a valid matrix.
pub fn decode_xf(value: &LoroValue) -> Option<Matrix> {
    let bytes = as_bytes(value)?;
    if bytes.len() != 1 + XF_LEN || bytes[0] != XF_VERSION {
        return None;
    }
    let mut m = [0f32; 6];
    for (v, chunk) in m.iter_mut().zip(bytes[1..].chunks_exact(4)) {
        *v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Some(Matrix(m)).filter(|m| m.is_valid())
}

/// The stored form of a style override: the version byte and the 8 bytes of the ink batch.
pub fn encode_style(style: StyleOverride) -> LoroValue {
    let mut out = Vec::with_capacity(1 + STYLE_LEN);
    out.push(STYLE_VERSION);
    out.extend_from_slice(&style.to_bytes());
    LoroValue::from(out)
}

/// Reads a stored style override; `None` unless it is version 1 and valid.
pub fn decode_style(value: &LoroValue) -> Option<StyleOverride> {
    let bytes = as_bytes(value)?;
    if bytes.len() != 1 + STYLE_LEN || bytes[0] != STYLE_VERSION {
        return None;
    }
    let mut body = [0u8; STYLE_LEN];
    body.copy_from_slice(&bytes[1..]);
    StyleOverride::from_bytes(&body)
}

/// The stored form of an author.
pub fn encode_author(user: UserId) -> LoroValue {
    LoroValue::from(user.to_string())
}

/// Reads a stored author.
pub fn decode_author(value: &LoroValue) -> Option<UserId> {
    as_str(value).and_then(parse_id_key).map(UserId)
}

/// Whether a background is usable: a PDF page from 1 and a finite rectangle of positive size
/// within ±1e6 units.
pub fn background_valid(bg: &PageBackground) -> bool {
    let r = bg.rect;
    bg.page >= 1
        && [r.x, r.y, r.w, r.h]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1e6)
        && r.w > 0.0
        && r.h > 0.0
}

/// The stored form of a background.
pub fn encode_background(bg: &PageBackground) -> Result<LoroValue, crate::DocError> {
    to_value(bg)
}

/// The page's background, if it has a valid one.
pub fn background(doc: &LoroDoc) -> Option<PageBackground> {
    map_get(doc, key::META, BG)
        .and_then(|v| from_value::<PageBackground>(&v))
        .filter(background_valid)
}

/// Whether the stroke is on the page.
pub fn has_stroke(doc: &LoroDoc, id: StrokeId) -> bool {
    doc.get_map(INK).get(&id_key(id.0)).is_some()
}

/// The bytes of a stroke on the page.
pub fn stroke_bytes(doc: &LoroDoc, id: StrokeId) -> Option<Vec<u8>> {
    map_get(doc, INK, &id_key(id.0)).and_then(|v| as_bytes(&v).map(<[u8]>::to_vec))
}

/// The transform of a stroke, identity when none is stored.
pub fn stroke_xf(doc: &LoroDoc, id: StrokeId) -> Option<Matrix> {
    map_get(doc, INK_XF, &id_key(id.0)).and_then(|v| decode_xf(&v))
}

/// A stroke on the page with its transform, style and author.
pub fn stroke(doc: &LoroDoc, id: StrokeId) -> Option<StoredStroke> {
    let key = id_key(id.0);
    let stroke = as_bytes(&map_get(doc, INK, &key)?)?.to_vec();
    Some(StoredStroke {
        stroke,
        xf: map_get(doc, INK_XF, &key).and_then(|v| decode_xf(&v)),
        style: map_get(doc, INK_STYLE, &key).and_then(|v| decode_style(&v)),
        author: map_get(doc, INK_AUTHOR, &key).and_then(|v| decode_author(&v)),
    })
}

/// The ids of the strokes on the page, sorted (UUIDv7: in the order they were written).
pub fn stroke_ids(doc: &LoroDoc) -> Vec<StrokeId> {
    let mut ids: Vec<StrokeId> = doc
        .get_map(INK)
        .keys()
        .filter_map(|k| parse_id_key(&k).map(StrokeId))
        .collect();
    ids.sort_unstable();
    ids
}

/// The number of strokes on the page.
pub fn stroke_count(doc: &LoroDoc) -> usize {
    map_len(doc, INK)
}

/// Every stroke on the page, sorted by id.
pub fn strokes(doc: &LoroDoc) -> Vec<(StrokeId, StoredStroke)> {
    let mut out: Vec<(StrokeId, StoredStroke)> = map_entries(doc, INK)
        .into_iter()
        .filter_map(|(key, value)| {
            let id = StrokeId(parse_id_key(&key)?);
            let stroke = as_bytes(&value)?.to_vec();
            Some((
                id,
                StoredStroke {
                    stroke,
                    xf: map_get(doc, INK_XF, &key).and_then(|v| decode_xf(&v)),
                    style: map_get(doc, INK_STYLE, &key).and_then(|v| decode_style(&v)),
                    author: map_get(doc, INK_AUTHOR, &key).and_then(|v| decode_author(&v)),
                },
            ))
        })
        .collect();
    out.sort_unstable_by_key(|(id, _)| *id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, InkId};

    #[test]
    fn transforms_and_styles_round_trip() {
        let m = Matrix([2.0, 0.5, -0.5, 2.0, 10.0, -4.0]);
        assert_eq!(decode_xf(&encode_xf(m)), Some(m));
        assert_eq!(as_bytes(&encode_xf(m)).unwrap().len(), 25);
        let style = StyleOverride {
            colour: Some(Colour::Ink(InkId::Blue)),
            width: None,
        };
        assert_eq!(decode_style(&encode_style(style)), Some(style));
        assert_eq!(as_bytes(&encode_style(style)).unwrap().len(), 9);
    }

    #[test]
    fn backgrounds_round_trip() {
        use paigares_model::Hash;
        use paigares_model::ops::PageRect;
        let doc = crate::new_page(paigares_model::DocId::default()).unwrap();
        assert_eq!(background(&doc), None);
        let bg = PageBackground {
            blob: Hash::of(b"%PDF"),
            page: 2,
            rect: PageRect {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 562.5,
            },
        };
        doc.get_map(key::META)
            .insert(BG, encode_background(&bg).unwrap())
            .unwrap();
        doc.commit();
        assert_eq!(background(&doc), Some(bg));
        assert!(!background_valid(&PageBackground { page: 0, ..bg }));
        let flat = PageRect { h: 0.0, ..bg.rect };
        assert!(!background_valid(&PageBackground { rect: flat, ..bg }));
    }

    #[test]
    fn bad_stored_values_are_none() {
        assert_eq!(decode_xf(&LoroValue::from(vec![1u8; 24])), None, "short");
        assert_eq!(decode_xf(&LoroValue::from(vec![2u8; 25])), None, "version");
        // All zero: not invertible.
        let mut zero = vec![0u8; 25];
        zero[0] = 1;
        assert_eq!(decode_xf(&LoroValue::from(zero)), None);
        assert_eq!(
            decode_style(&LoroValue::from(vec![1u8, 0x80, 0, 0, 0, 0, 0, 0, 0])),
            None
        );
        assert_eq!(decode_author(&LoroValue::from("nobody")), None);
    }
}
