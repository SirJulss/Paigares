//! The ink of a page document.
//!
//! ```text
//! ink         StrokeId → bytes (stroke format v1, never changed)
//! ink_author  StrokeId → UserId (text)
//! ink_xf      StrokeId → [1] + six f32 LE (a b c d e f); absent = identity
//! ink_style   StrokeId → [1] + 8 bytes (docs/api/test1.md, "Style override"); absent = the stroke's own
//! meta.bg     {blob, page, rect}: a PDF page as the background (plan: `meta.bg?{blob, page, rect}`)
//! items       ItemId → {kind, x, y, w, h, z, by, at, …}; kind `photo`: {processed, w_px, h_px}
//! readings    "<region hash, 32 hex>/<model id>" → ReadingV1 as a map
//! corrections "<op>:<smallest anchor stroke id>:<correction id>" → {anchor, payload, by, at}
//! ```
//!
//! A stroke is on the page while `ink` holds its id. `ink_xf` and `ink_style` entries without a
//! stroke are leftovers of an undo that another window's change kept from applying in full;
//! readers ignore them, and they apply again if the stroke comes back.
//!
//! Readings and corrections (plan "Datenmodell und Speicher"; architecture §4.5; ADR-0011) are
//! plain map values written as a whole, like every other field. A reading of a format version
//! this build does not know, and a correction with an op it does not know, stay in the document
//! untouched and are left out by [`readings`] and [`corrections`]: additive changes of newer
//! versions never make a page invalid.
//!
//! Items (architecture §4.4; ADR-0051) are plain map values as well, one per item, written as a
//! whole: a move and a scale both change the rectangle, so one value loses nothing a second
//! key would keep. An item of a kind this build does not show (and a `photo` with a quad, filter
//! or mask) stays untouched; [`images`] lists only the images it draws.

use loro::{LoroDoc, LoroValue};
use paigares_model::Hash;
use paigares_model::image::{KIND_PHOTO, PageImage};
use paigares_model::ops::{Matrix, PageBackground, PageRect};
use paigares_model::reading::{
    Anchor, Correction, CorrectionOp, READING_VERSION, ReadingV1, RegionHash, model_id_valid,
};
use paigares_model::wire::{STYLE_LEN, StyleOverride, XF_LEN};
use paigares_model::{CorrectionId, ItemId, StrokeId, UserId};
use serde::{Deserialize, Serialize};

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

/// Root map: what the models read, by region and model.
pub const READINGS: &str = "readings";
/// Root map: what the person corrected.
pub const CORRECTIONS: &str = "corrections";

/// `meta.bg`: the page's PDF background.
pub const BG: &str = "bg";
/// Root map: images and, later, the page's other items.
pub const ITEMS: &str = "items";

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

/// The stored form of an image item.
#[derive(Serialize, Deserialize)]
struct StoredPhoto {
    kind: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    z: String,
    processed: Hash,
    w_px: u32,
    h_px: u32,
    by: String,
    at: u64,
    // A photo of the later photo pipeline: drawn through its quad, filter and mask, which this
    // build does not do, so it is not listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quad: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    filter: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mask: Option<serde_json::Value>,
}

/// The stored form of an image that `by` placed at `at` (ms).
pub fn encode_image(image: &PageImage, by: UserId, at: u64) -> Result<LoroValue, crate::DocError> {
    to_value(&StoredPhoto {
        kind: KIND_PHOTO.to_owned(),
        x: image.rect.x,
        y: image.rect.y,
        w: image.rect.w,
        h: image.rect.h,
        z: image.z.clone(),
        processed: image.blob,
        w_px: image.w_px,
        h_px: image.h_px,
        by: id_key(by.0),
        at,
        quad: None,
        filter: None,
        mask: None,
    })
}

/// An image item under `key`, if it is one this build draws and its fields are valid.
pub fn decode_image(key: &str, value: &LoroValue) -> Option<PageImage> {
    let id = ItemId(parse_id_key(key)?);
    let p = from_value::<StoredPhoto>(value)?;
    if p.kind != KIND_PHOTO || p.quad.is_some() || p.filter.is_some() || p.mask.is_some() {
        return None;
    }
    let image = PageImage {
        id,
        blob: p.processed,
        rect: PageRect {
            x: p.x,
            y: p.y,
            w: p.w,
            h: p.h,
        },
        z: p.z,
        w_px: p.w_px,
        h_px: p.h_px,
    };
    image.is_valid().then_some(image)
}

/// The images of a page, bottom first: by `z`, then by id.
pub fn images(doc: &LoroDoc) -> Vec<PageImage> {
    let mut out: Vec<PageImage> = map_entries(doc, ITEMS)
        .iter()
        .filter_map(|(k, v)| decode_image(k, v))
        .collect();
    out.sort_by(|a, b| a.z.cmp(&b.z).then(a.id.cmp(&b.id)));
    out
}

/// The image `id`, if the page has it.
pub fn image(doc: &LoroDoc, id: ItemId) -> Option<PageImage> {
    map_get(doc, ITEMS, &id_key(id.0)).and_then(|v| decode_image(&id_key(id.0), &v))
}

/// Whether the page has an item under `id`, of any kind.
pub fn has_item(doc: &LoroDoc, id: ItemId) -> bool {
    doc.get_map(ITEMS).get(&id_key(id.0)).is_some()
}

/// How many items the page holds, of every kind.
pub fn item_count(doc: &LoroDoc) -> usize {
    map_len(doc, ITEMS)
}

/// The highest `z` of the page's items, of every kind.
pub fn top_z(doc: &LoroDoc) -> Option<String> {
    map_entries(doc, ITEMS)
        .iter()
        .filter_map(|(_, v)| match v {
            LoroValue::Map(m) => m.get("z").and_then(as_str).map(str::to_owned),
            _ => None,
        })
        .max()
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

// ---------------------------------------------------------------------------------------------
// Readings
// ---------------------------------------------------------------------------------------------

/// Largest stored reading or correction in [`weight`] units (about bytes), whatever its
/// version or op, with every field a newer build may have added. The fields this build knows
/// have their own, tighter limits.
pub const FOREIGN_VALUE_MAX: usize = 256 * 1024;

/// The key of a reading: `"<region hash>/<model id>"`.
pub fn reading_key(region: RegionHash, model: &str) -> String {
    format!("{region}/{model}")
}

/// The region and the model of a reading key; `None` unless it has exactly that form.
pub fn parse_reading_key(key: &str) -> Option<(RegionHash, &str)> {
    let (region, model) = key.split_once('/')?;
    let region = RegionHash::parse(region)?;
    model_id_valid(model).then_some((region, model))
}

/// The stored form of a reading, or what is wrong with it ([`ReadingV1::check`]).
pub fn encode_reading(reading: &ReadingV1) -> Result<LoroValue, crate::DocError> {
    reading
        .check()
        .map_err(|reason| crate::DocError::Encode(reason.to_owned()))?;
    to_value(reading)
}

/// The format version of a stored reading: its `v`, if the value is a map with one.
fn reading_version(value: &LoroValue) -> Option<i64> {
    match value {
        LoroValue::Map(m) => match m.get("v") {
            Some(LoroValue::I64(v)) => Some(*v),
            _ => None,
        },
        _ => None,
    }
}

/// What is wrong with an entry of `readings`, if anything. No reading is larger than
/// [`FOREIGN_VALUE_MAX`]; one of a newer format version passes as long as its key has the form.
pub fn check_reading(key: &str, value: &LoroValue) -> Result<(), &'static str> {
    let (_, model) = parse_reading_key(key).ok_or("the key is not <region hash>/<model id>")?;
    let version = reading_version(value).ok_or("the reading is not a map with a version")?;
    if version < i64::from(READING_VERSION) {
        return Err("the reading has no known version");
    }
    // Every reading, also one of this version: fields this build does not know are ignored
    // when reading, so only their weight keeps them small.
    if weight(value, FOREIGN_VALUE_MAX) > FOREIGN_VALUE_MAX {
        return Err("the reading is too large");
    }
    if version > i64::from(READING_VERSION) {
        return Ok(());
    }
    let reading: ReadingV1 = from_value(value).ok_or("the reading has the wrong shape")?;
    reading.check()?;
    if reading.model != model {
        return Err("the reading names another model than its key");
    }
    Ok(())
}

/// Reads a stored reading; `None` unless it is a valid reading of version 1 under its own key.
pub fn decode_reading(key: &str, value: &LoroValue) -> Option<(RegionHash, ReadingV1)> {
    if reading_version(value) != Some(i64::from(READING_VERSION)) {
        return None;
    }
    check_reading(key, value).ok()?;
    let (region, _) = parse_reading_key(key)?;
    Some((region, from_value(value)?))
}

/// Stores a reading under its region and model. Storing the value the key already holds
/// records no operation.
pub fn put_reading(
    doc: &LoroDoc,
    region: RegionHash,
    reading: &ReadingV1,
) -> Result<(), crate::DocError> {
    let value = encode_reading(reading)?;
    crate::value::map_set(
        doc,
        READINGS,
        &reading_key(region, &reading.model),
        Some(&value),
    )
}

/// Every reading of the page this build understands, sorted by region, then model.
pub fn readings(doc: &LoroDoc) -> Vec<(RegionHash, ReadingV1)> {
    let mut out: Vec<(RegionHash, ReadingV1)> = map_entries(doc, READINGS)
        .into_iter()
        .filter_map(|(key, value)| decode_reading(&key, &value))
        .collect();
    out.sort_by(|a, b| (a.0, &a.1.model).cmp(&(b.0, &b.1.model)));
    out
}

/// The readings of one region, one per model, sorted by model.
pub fn readings_of(doc: &LoroDoc, region: RegionHash) -> Vec<ReadingV1> {
    readings(doc)
        .into_iter()
        .filter(|(r, _)| *r == region)
        .map(|(_, reading)| reading)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Corrections
// ---------------------------------------------------------------------------------------------

/// A correction as the page holds it: its id and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredCorrection {
    /// The correction's id: the last part of its key.
    pub id: CorrectionId,
    /// The correction.
    pub correction: Correction,
}

/// The stored value of a correction; the op's name is in the key.
#[derive(Serialize, Deserialize)]
struct CorrectionEntry {
    anchor: Anchor,
    #[serde(default)]
    payload: serde_json::Map<String, serde_json::Value>,
    by: UserId,
    at: u64,
}

/// The parts of a correction key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorrectionKey<'a> {
    /// The op's name (`reading`, `type`, `ink_only`, or one of a newer version).
    pub op: &'a str,
    /// The smallest stroke of the anchor.
    pub stroke: StrokeId,
    /// The correction's id.
    pub id: CorrectionId,
}

/// The key of a correction: `"<op>:<smallest anchor stroke id>:<correction id>"`; `None` for
/// an anchor without strokes.
pub fn correction_key(correction: &Correction, id: CorrectionId) -> Option<String> {
    let stroke = correction.anchor.key_stroke()?;
    Some(format!("{}:{stroke}:{id}", correction.op.name()))
}

/// The parts of a correction key; `None` unless it has exactly that form (an op name of 1 to
/// 24 lower-case letters and underscores, two canonical ids).
pub fn parse_correction_key(key: &str) -> Option<CorrectionKey<'_>> {
    let mut parts = key.split(':');
    let (op, stroke, id) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some()
        || op.is_empty()
        || op.len() > 24
        || !op.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
    {
        return None;
    }
    Some(CorrectionKey {
        op,
        stroke: StrokeId(parse_id_key(stroke)?),
        id: CorrectionId(parse_id_key(id)?),
    })
}

/// The stored form of a correction, or what is wrong with it ([`Correction::check`]).
pub fn encode_correction(correction: &Correction) -> Result<LoroValue, crate::DocError> {
    correction
        .check()
        .map_err(|reason| crate::DocError::Encode(reason.to_owned()))?;
    let encode = |e: serde_json::Error| crate::DocError::Encode(e.to_string());
    let mut payload = match serde_json::to_value(&correction.op).map_err(encode)? {
        serde_json::Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    payload.remove("op");
    to_value(&CorrectionEntry {
        anchor: correction.anchor.clone(),
        payload,
        by: correction.by,
        at: correction.at,
    })
}

fn known_op(name: &str) -> bool {
    matches!(name, "reading" | "type" | "ink_only")
}

/// The op of a stored correction with a known name.
fn decode_op(
    name: &str,
    mut payload: serde_json::Map<String, serde_json::Value>,
) -> Option<CorrectionOp> {
    payload.insert("op".to_owned(), serde_json::Value::from(name));
    serde_json::from_value(serde_json::Value::Object(payload)).ok()
}

/// What is wrong with an entry of `corrections`, if anything. A correction with an op this
/// build does not know passes as long as its key has the form, its anchor, author and time are
/// there, and it stays below [`FOREIGN_VALUE_MAX`].
pub fn check_correction(key: &str, value: &LoroValue) -> Result<(), &'static str> {
    let parts =
        parse_correction_key(key).ok_or("the key is not <op>:<stroke id>:<correction id>")?;
    if weight(value, FOREIGN_VALUE_MAX) > FOREIGN_VALUE_MAX {
        return Err("the correction is too large");
    }
    let entry: CorrectionEntry = from_value(value).ok_or("the correction has the wrong shape")?;
    entry.anchor.check()?;
    if entry.anchor.key_stroke() != Some(parts.stroke) {
        return Err("the key does not name the anchor's smallest stroke");
    }
    if known_op(parts.op) {
        let correction = Correction {
            op: decode_op(parts.op, entry.payload).ok_or("the payload does not fit the op")?,
            anchor: entry.anchor,
            by: entry.by,
            at: entry.at,
        };
        correction.check()?;
    }
    Ok(())
}

/// Reads a stored correction; `None` unless it is valid and its op is one this build knows.
pub fn decode_correction(key: &str, value: &LoroValue) -> Option<StoredCorrection> {
    let parts = parse_correction_key(key)?;
    if !known_op(parts.op) {
        return None;
    }
    check_correction(key, value).ok()?;
    let entry: CorrectionEntry = from_value(value)?;
    Some(StoredCorrection {
        id: parts.id,
        correction: Correction {
            op: decode_op(parts.op, entry.payload)?,
            anchor: entry.anchor,
            by: entry.by,
            at: entry.at,
        },
    })
}

/// The time a new correction of `op` on the anchor stroke `stroke` carries: `now`, or one more
/// than the newest stored correction of that op on that stroke when the clock is not past it.
/// So the correction a person makes last wins on every replica, also from a device whose clock
/// runs behind ([`winning_corrections`] goes by this time). At the latest time there is
/// (`TIME_MAX`) the greater correction id decides, and a new id is the greater one.
pub fn correction_time(doc: &LoroDoc, stroke: StrokeId, op: &CorrectionOp, now: u64) -> u64 {
    corrections(doc)
        .iter()
        .filter(|c| {
            c.correction.op.name() == op.name() && c.correction.anchor.key_stroke() == Some(stroke)
        })
        .map(|c| c.correction.at.saturating_add(1))
        .fold(now, u64::max)
        .min(paigares_model::reading::TIME_MAX)
}

/// Stores a correction under its key and answers the key. The caller sets
/// [`Correction::at`] with [`correction_time`].
pub fn put_correction(
    doc: &LoroDoc,
    id: CorrectionId,
    correction: &Correction,
) -> Result<String, crate::DocError> {
    let value = encode_correction(correction)?;
    let key = correction_key(correction, id)
        .ok_or_else(|| crate::DocError::Encode("the anchor has no strokes".to_owned()))?;
    crate::value::map_set(doc, CORRECTIONS, &key, Some(&value))?;
    Ok(key)
}

/// Removes a correction (the undo of making it); a key that is not there records no operation.
pub fn remove_correction(doc: &LoroDoc, key: &str) -> Result<(), crate::DocError> {
    crate::value::map_set(doc, CORRECTIONS, key, None)
}

/// Every correction of the page this build understands, oldest first (by time, then id).
pub fn corrections(doc: &LoroDoc) -> Vec<StoredCorrection> {
    let mut out: Vec<StoredCorrection> = map_entries(doc, CORRECTIONS)
        .into_iter()
        .filter_map(|(key, value)| decode_correction(&key, &value))
        .collect();
    out.sort_by_key(|c| (c.correction.at, c.id));
    out
}

/// The corrections that count: of several with the same op on the same anchor stroke only the
/// newest (by time, then the greater id). Sorted by anchor stroke, then op.
pub fn winning_corrections(doc: &LoroDoc) -> Vec<StoredCorrection> {
    let mut newest: std::collections::BTreeMap<(StrokeId, &'static str), StoredCorrection> =
        std::collections::BTreeMap::new();
    // Oldest first, so a later one replaces an earlier one.
    for c in corrections(doc) {
        if let Some(stroke) = c.correction.anchor.key_stroke() {
            newest.insert((stroke, c.correction.op.name()), c);
        }
    }
    newest.into_values().collect()
}

/// The rough size of a plain value: bytes of its texts, binaries and keys, 8 per number and
/// container. Stops counting once it is above `stop`, so a huge value costs no more than a
/// large one.
pub fn weight(value: &LoroValue, stop: usize) -> usize {
    fn walk(value: &LoroValue, total: &mut usize, stop: usize) {
        if *total > stop {
            return;
        }
        *total += 8;
        match value {
            LoroValue::String(s) => *total += s.len(),
            LoroValue::Binary(b) => *total += b.len(),
            LoroValue::List(items) => {
                for item in items.iter() {
                    walk(item, total, stop);
                }
            }
            LoroValue::Map(map) => {
                for (key, item) in map.iter() {
                    *total += key.len();
                    walk(item, total, stop);
                }
            }
            _ => {}
        }
    }
    let mut total = 0;
    walk(value, &mut total, stop);
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, InkId};

    fn photo(n: u128, z: &str) -> PageImage {
        PageImage {
            id: ItemId(paigares_model::Id::from_u128(n)),
            blob: Hash::of(b"png"),
            rect: PageRect {
                x: 100.0,
                y: 200.0,
                w: 400.0,
                h: 300.0,
            },
            z: z.to_owned(),
            w_px: 800,
            h_px: 600,
        }
    }

    #[test]
    fn images_round_trip_in_drawing_order_and_other_items_stay_unlisted() {
        let doc = LoroDoc::new();
        let items = doc.get_map(ITEMS);
        let by = UserId(paigares_model::Id::from_u128(9));
        for p in [photo(1, "0000000000002"), photo(2, "0000000000001")] {
            items
                .insert(&id_key(p.id.0), encode_image(&p, by, 5).unwrap())
                .unwrap();
        }
        // A later kind, and a photo of the later pipeline with a quad: kept, not listed.
        let mut text = loro::LoroMapValue::default();
        text.make_mut().insert("kind".into(), "text".into());
        items
            .insert(&id_key(paigares_model::Id::from_u128(3)), LoroValue::Map(text))
            .unwrap();
        let LoroValue::Map(mut quad) = encode_image(&photo(4, "0000000000003"), by, 5).unwrap()
        else {
            panic!("an image is a map");
        };
        quad.make_mut().insert("quad".into(), LoroValue::List(vec![LoroValue::Double(0.0)].into()));
        items
            .insert(&id_key(paigares_model::Id::from_u128(4)), LoroValue::Map(quad))
            .unwrap();
        let listed = images(&doc);
        assert_eq!(listed, vec![photo(2, "0000000000001"), photo(1, "0000000000002")]);
        assert_eq!(image(&doc, photo(1, "").id).map(|p| p.blob), Some(Hash::of(b"png")));
        assert_eq!(item_count(&doc), 4);
        assert!(has_item(&doc, ItemId(paigares_model::Id::from_u128(3))));
        assert_eq!(top_z(&doc).as_deref(), Some("0000000000003"));
    }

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

    fn sid(n: u128) -> StrokeId {
        StrokeId(paigares_model::Id::from_u128(n))
    }

    fn reading(model: &str, text: &str) -> ReadingV1 {
        use paigares_model::reading::{Alt, ReadBy};
        use paigares_model::{Lang, RegionKind};
        ReadingV1 {
            v: READING_VERSION,
            text: text.to_owned(),
            conf: 88,
            tok: vec![97, 70, 96],
            alts: vec![Alt {
                text: "x^3".to_owned(),
                conf: 12,
            }],
            model: model.to_owned(),
            prompt: 2,
            kernel: 1,
            kind: RegionKind::Math,
            lang: Lang::DeEn,
            by: ReadBy::Server,
            at: 1_797_400_000_000,
            ms: 1500,
        }
    }

    fn correction(op: CorrectionOp, first: u128, at: u64) -> Correction {
        use paigares_model::ops::PageRect;
        Correction {
            op,
            anchor: Anchor {
                strokes: vec![sid(first), sid(first + 1)],
                bbox: PageRect {
                    x: 80.0,
                    y: 100.0,
                    w: 300.0,
                    h: 42.5,
                },
                hash: RegionHash([3; 16]),
            },
            by: UserId(paigares_model::Id::from_u128(1)),
            at,
        }
    }

    fn cid(n: u128) -> CorrectionId {
        CorrectionId(paigares_model::Id::from_u128(n))
    }

    #[test]
    fn readings_round_trip_through_a_page() {
        let doc = crate::new_page(paigares_model::DocId::default()).unwrap();
        let region = RegionHash([0xa1; 16]);
        let other = RegionHash([0x02; 16]);
        let small = reading("qwen3.5-0.8b-q4_k_m", "x^2");
        let large = reading("qwen3.5-2b-q8_0", r"x^{2}");
        put_reading(&doc, region, &large).unwrap();
        put_reading(&doc, region, &small).unwrap();
        put_reading(&doc, other, &small).unwrap();
        doc.commit();
        assert_eq!(map_len(&doc, READINGS), 3);
        assert_eq!(
            readings(&doc),
            [
                (other, small.clone()),
                (region, small.clone()),
                (region, large.clone())
            ]
        );
        assert_eq!(readings_of(&doc, region), [small.clone(), large.clone()]);
        assert_eq!(
            reading_key(region, &large.model),
            format!("{}/qwen3.5-2b-q8_0", "a1".repeat(16))
        );
        // The same reading again records nothing.
        let before = doc.oplog_vv();
        put_reading(&doc, region, &large).unwrap();
        doc.commit();
        assert_eq!(doc.oplog_vv(), before);
        assert!(crate::validate::check_doc(&doc, Some(crate::DocKind::Page)).is_ok());
        // A reading that breaks its limits is never stored.
        let mut bad = large;
        bad.conf = 101;
        assert!(put_reading(&doc, region, &bad).is_err());
    }

    #[test]
    fn reading_entries_are_checked() {
        let good = encode_reading(&reading("m-1", "x")).unwrap();
        let key = reading_key(RegionHash([1; 16]), "m-1");
        assert_eq!(check_reading(&key, &good), Ok(()));
        for bad_key in [
            "m-1",
            "0101/m-1",
            &format!("{}/M-1", "01".repeat(16)),
            &format!("{}/", "01".repeat(16)),
            &format!("{}/a/b", "01".repeat(16)),
            &format!("{}/m-1", "0G".repeat(16)),
        ] {
            assert!(check_reading(bad_key, &good).is_err(), "{bad_key}");
            assert_eq!(decode_reading(bad_key, &good), None);
        }
        // The key and the value name the same model.
        let other = reading_key(RegionHash([1; 16]), "m-2");
        assert!(check_reading(&other, &good).is_err());
        assert!(check_reading(&key, &LoroValue::from("text")).is_err());
        assert!(check_reading(&key, &LoroValue::from(vec![1u8, 2, 3])).is_err());

        let with = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut v = serde_json::to_value(reading("m-1", "x")).unwrap();
            edit(&mut v);
            LoroValue::from(v)
        };
        assert!(check_reading(&key, &with(&|v| v["conf"] = 300.into())).is_err());
        assert!(check_reading(&key, &with(&|v| v["kind"] = "chart".into())).is_err());
        assert!(check_reading(&key, &with(&|v| v["v"] = 0.into())).is_err());
        assert!(check_reading(&key, &with(&|v| v["v"] = "1".into())).is_err());
        // A field of a newer build is fine.
        let extra = with(&|v| v["spans"] = serde_json::json!([[0, 2]]));
        assert_eq!(check_reading(&key, &extra), Ok(()));
        assert!(decode_reading(&key, &extra).is_some());
        // A newer format version stays, unread, while it is not huge.
        let newer = with(&|v| {
            v["v"] = 2.into();
            v["kind"] = "chart".into();
        });
        assert_eq!(check_reading(&key, &newer), Ok(()));
        assert_eq!(decode_reading(&key, &newer), None);
        let huge = with(&|v| {
            v["v"] = 2.into();
            v["text"] = "x".repeat(FOREIGN_VALUE_MAX).into();
        });
        assert!(check_reading(&key, &huge).is_err());
    }

    #[test]
    fn corrections_round_trip_through_a_page() {
        use paigares_model::BlockType;
        let doc = crate::new_page(paigares_model::DocId::default()).unwrap();
        let fix = correction(
            CorrectionOp::Reading {
                text: r"\alpha + \beta".to_owned(),
            },
            10,
            2000,
        );
        let ty = correction(
            CorrectionOp::Type {
                block_type: BlockType::Code,
            },
            10,
            1000,
        );
        let ink = correction(CorrectionOp::InkOnly, 20, 3000);
        let key = put_correction(&doc, cid(1), &fix).unwrap();
        assert_eq!(key, format!("reading:{}:{}", sid(10), cid(1)));
        assert_eq!(
            put_correction(&doc, cid(2), &ty).unwrap(),
            format!("type:{}:{}", sid(10), cid(2))
        );
        assert_eq!(
            put_correction(&doc, cid(3), &ink).unwrap(),
            format!("ink_only:{}:{}", sid(20), cid(3))
        );
        doc.commit();
        let stored = |id: u128, c: &Correction| StoredCorrection {
            id: cid(id),
            correction: c.clone(),
        };
        assert_eq!(
            corrections(&doc),
            [stored(2, &ty), stored(1, &fix), stored(3, &ink)],
            "oldest first"
        );
        // The stored value keeps the op in the key and its fields in `payload`.
        let raw = map_get(&doc, CORRECTIONS, &key).unwrap();
        let raw = serde_json::Value::from(raw);
        assert_eq!(
            raw["payload"],
            serde_json::json!({"text": r"\alpha + \beta"})
        );
        assert!(raw.get("op").is_none());
        assert_eq!(raw["anchor"]["hash"], "03".repeat(16));
        assert!(crate::validate::check_doc(&doc, Some(crate::DocKind::Page)).is_ok());

        // A second correction of the same block: both stay, the newer one counts.
        let again = correction(
            CorrectionOp::Reading {
                text: r"\alpha".to_owned(),
            },
            10,
            2500,
        );
        put_correction(&doc, cid(4), &again).unwrap();
        doc.commit();
        assert_eq!(corrections(&doc).len(), 4);
        assert_eq!(
            winning_corrections(&doc),
            [stored(4, &again), stored(2, &ty), stored(3, &ink)]
        );
        // Undo of the newer one brings the earlier one back.
        remove_correction(&doc, &correction_key(&again, cid(4)).unwrap()).unwrap();
        doc.commit();
        assert_eq!(winning_corrections(&doc)[0], stored(1, &fix));
    }

    #[test]
    fn correction_entries_are_checked() {
        let fix = correction(
            CorrectionOp::Reading {
                text: "x".to_owned(),
            },
            10,
            1,
        );
        let good = encode_correction(&fix).unwrap();
        let key = correction_key(&fix, cid(1)).unwrap();
        assert_eq!(check_correction(&key, &good), Ok(()));
        for bad_key in [
            format!("reading:{}", sid(10)),
            format!("reading:{}:{}:x", sid(10), cid(1)),
            format!("Reading:{}:{}", sid(10), cid(1)),
            format!(":{}:{}", sid(10), cid(1)),
            format!("reading:{}:{}", sid(10).to_string().to_lowercase(), cid(1)),
            // Not the anchor's smallest stroke.
            format!("reading:{}:{}", sid(11), cid(1)),
            // The payload of another op.
            format!("type:{}:{}", sid(10), cid(1)),
        ] {
            assert!(check_correction(&bad_key, &good).is_err(), "{bad_key}");
            assert_eq!(decode_correction(&bad_key, &good), None);
        }
        let with = |edit: &dyn Fn(&mut serde_json::Value)| {
            let mut v = serde_json::Value::from(good.clone());
            edit(&mut v);
            LoroValue::from(v)
        };
        assert!(check_correction(&key, &with(&|v| v["by"] = "nobody".into())).is_err());
        assert!(check_correction(&key, &with(&|v| v["at"] = (-1).into())).is_err());
        let no_strokes = with(&|v| v["anchor"]["strokes"] = serde_json::json!([]));
        assert!(check_correction(&key, &no_strokes).is_err());
        let no_text = with(&|v| v["payload"] = serde_json::json!({}));
        assert!(check_correction(&key, &no_text).is_err());
        let long = with(&|v| {
            v["payload"]["text"] = "x"
                .repeat(paigares_model::reading::READING_TEXT_MAX + 1)
                .into();
        });
        assert!(check_correction(&key, &long).is_err());
        // A correction that breaks its limits is never stored.
        let mut unsorted = fix.clone();
        unsorted.anchor.strokes.reverse();
        assert!(encode_correction(&unsorted).is_err());

        // An op of a newer build stays, unread.
        let later = format!("split:{}:{}", sid(10), cid(1));
        let split = with(&|v| v["payload"] = serde_json::json!({"at": 4}));
        assert_eq!(check_correction(&later, &split), Ok(()));
        assert_eq!(decode_correction(&later, &split), None);
        let huge =
            with(&|v| v["payload"] = serde_json::json!({"x": "y".repeat(FOREIGN_VALUE_MAX)}));
        assert!(check_correction(&later, &huge).is_err());
        // An ink-only correction needs no payload at all.
        let ink = correction(CorrectionOp::InkOnly, 10, 1);
        let ink_key = correction_key(&ink, cid(2)).unwrap();
        let bare = with(&|v| {
            v.as_object_mut().unwrap().remove("payload");
        });
        assert_eq!(check_correction(&ink_key, &bare), Ok(()));
        assert_eq!(decode_correction(&ink_key, &bare).unwrap().correction, ink);
    }

    /// Review of PR 49: the winner went by the wall clock of the device alone, so a correction
    /// made later on a device whose clock runs behind lost to the one it was meant to replace.
    #[test]
    fn a_later_correction_wins_whatever_the_clock_says() {
        let doc = crate::new_page(paigares_model::DocId::default()).unwrap();
        let text = |t: &str| CorrectionOp::Reading { text: t.to_owned() };
        // The tablet's clock runs ten minutes fast.
        let on_tablet = correction(text("a + b"), 10, 600_000);
        put_correction(&doc, cid(2), &on_tablet).unwrap();
        doc.commit();
        // Five minutes later, on the laptop, whose clock is right.
        let now = 300_000;
        let at = correction_time(&doc, sid(10), &text(""), now);
        assert_eq!(at, 600_001, "past the correction it replaces");
        let on_laptop = correction(text("a + b^2"), 10, at);
        // A smaller id, so only the time can make it win.
        put_correction(&doc, cid(1), &on_laptop).unwrap();
        doc.commit();
        let winner = winning_corrections(&doc);
        assert_eq!(winner.len(), 1);
        assert_eq!(winner[0].correction, on_laptop);

        // Other ops and other blocks do not push the time.
        let ty = CorrectionOp::Type {
            block_type: paigares_model::BlockType::Code,
        };
        assert_eq!(correction_time(&doc, sid(10), &ty, now), now);
        assert_eq!(correction_time(&doc, sid(20), &text(""), now), now);
        // A clock that is ahead stays as it is.
        assert_eq!(correction_time(&doc, sid(10), &text(""), 900_000), 900_000);
        // Times end at 2^53 - 1: a later one is never stored, and the id decides from there.
        let max = paigares_model::reading::TIME_MAX;
        assert!(put_correction(&doc, cid(3), &correction(text("x"), 30, max + 1)).is_err());
        put_correction(&doc, cid(3), &correction(text("x"), 30, max)).unwrap();
        doc.commit();
        assert_eq!(correction_time(&doc, sid(30), &text(""), now), max);
        let last = correction(text("y"), 30, max);
        put_correction(&doc, cid(4), &last).unwrap();
        doc.commit();
        assert_eq!(winning_corrections(&doc).last().unwrap().correction, last);
    }

    /// Review of PR 49: a reading of version 1 was not weighed, so fields this build ignores
    /// could make it as large as a whole sync batch.
    #[test]
    fn a_known_reading_with_a_huge_unknown_field_is_rejected() {
        let key = reading_key(RegionHash([1; 16]), "m-1");
        let mut v = serde_json::to_value(reading("m-1", "x")).unwrap();
        v["junk"] = "x".repeat(FOREIGN_VALUE_MAX).into();
        let huge = LoroValue::from(v);
        assert_eq!(check_reading(&key, &huge), Err("the reading is too large"));
        assert_eq!(decode_reading(&key, &huge), None);
        // The largest reading the limits allow still fits.
        let mut full = reading(
            "m-1",
            &"x".repeat(paigares_model::reading::READING_TEXT_MAX),
        );
        full.tok = vec![50; paigares_model::reading::TOKENS_MAX];
        full.alts = vec![
            paigares_model::reading::Alt {
                text: "y".repeat(paigares_model::reading::READING_TEXT_MAX),
                conf: 1,
            };
            paigares_model::reading::ALTS_MAX
        ];
        assert_eq!(check_reading(&key, &encode_reading(&full).unwrap()), Ok(()));
    }

    #[test]
    fn weight_stops_counting() {
        let big = LoroValue::from(vec![LoroValue::from("x".repeat(1000)); 100]);
        assert!(weight(&big, usize::MAX) > 100_000);
        let stopped = weight(&big, 5000);
        assert!(stopped > 5000 && stopped < 8000, "{stopped}");
        assert_eq!(weight(&LoroValue::from(7), 100), 8);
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
