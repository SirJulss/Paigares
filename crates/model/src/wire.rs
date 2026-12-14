//! Bytes between the UI and the core: the call frame that carries a binary call over Tauri IPC,
//! and the ink batch v1 that carries strokes both ways. `docs/api/test1.md` specifies both byte
//! by byte; `packages/api/src/wire.ts` is the TypeScript twin, and both test suites check the
//! shared vectors in `docs/api/test1-vectors.json`.
//!
//! All integers are little-endian. Ids are their 16 UUID bytes.

use core::fmt;

use paigares_ink::{Colour, CustomColour, HighlighterId, InkId, Tone};

use crate::api::{ApiError, ErrorCode};
use crate::id::{DocId, Id, StrokeId, UserId};
use crate::ops::{IDS_MAX, Matrix};

/// An ink batch as the answer of a `query_bin` operation. Never JSON: TypeScript sees a
/// `Uint8Array`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(type = "Uint8Array"))]
pub struct Binary(pub Vec<u8>);

// ---------------------------------------------------------------------------------------------
// Call frame
// ---------------------------------------------------------------------------------------------

/// Magic of a call frame.
pub const FRAME_MAGIC: [u8; 4] = *b"PGC1";

/// Longest operation name in a frame.
pub const NAME_MAX: usize = 64;

/// Most bytes of JSON arguments in a frame: 1 MiB. The longest arguments of the contract are
/// two lists of [`IDS_MAX`] ids (`ink.erase`), about 0.6 MiB.
pub const ARGS_MAX: usize = 1024 * 1024;

/// Most bytes after the arguments: an ink batch stays under the size of an update batch
/// (`Limits::update_batch`, 4 MiB).
pub const PAYLOAD_MAX: usize = 4 * 1024 * 1024;

/// Most bytes of a whole frame. A receiver checks the length before it copies or reads
/// anything.
pub const FRAME_MAX: usize = 4 + 2 + NAME_MAX + 4 + ARGS_MAX + PAYLOAD_MAX;

/// A binary call: operation name, JSON arguments and the bytes that go with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFrame<'a> {
    /// The operation's wire name.
    pub name: &'a str,
    /// The arguments as JSON text (UTF-8).
    pub args: &'a [u8],
    /// The ink batch of a `command_bin`; empty for a `query_bin`.
    pub payload: &'a [u8],
}

impl<'a> CallFrame<'a> {
    /// Encodes the frame: magic, u16 name length, name, u32 args length, args, payload.
    pub fn encode(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity(10 + self.name.len() + self.args.len() + self.payload.len());
        out.extend_from_slice(&FRAME_MAGIC);
        out.extend_from_slice(&(self.name.len() as u16).to_le_bytes());
        out.extend_from_slice(self.name.as_bytes());
        out.extend_from_slice(&(self.args.len() as u32).to_le_bytes());
        out.extend_from_slice(self.args);
        out.extend_from_slice(self.payload);
        out
    }

    /// Decodes a frame. The payload is everything after the arguments.
    pub fn decode(bytes: &'a [u8]) -> Result<CallFrame<'a>, WireError> {
        let mut r = Reader::new(bytes);
        if bytes.len() > FRAME_MAX {
            return Err(r.err(WireErrorKind::TooLarge));
        }
        if r.take(4)? != FRAME_MAGIC {
            return Err(r.err(WireErrorKind::Magic));
        }
        let name_len = usize::from(r.u16()?);
        if name_len == 0 || name_len > NAME_MAX {
            return Err(r.err(WireErrorKind::Name));
        }
        let name = core::str::from_utf8(r.take(name_len)?)
            .ok()
            .filter(|n| {
                n.bytes()
                    .all(|c| c.is_ascii_lowercase() || c == b'.' || c == b'_')
            })
            .ok_or_else(|| r.err(WireErrorKind::Name))?;
        let args_len = r.u32()? as usize;
        if args_len > ARGS_MAX {
            return Err(r.err(WireErrorKind::TooLarge));
        }
        let args = r.take(args_len)?;
        Ok(CallFrame {
            name,
            args,
            payload: r.rest(),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Ink batch v1
// ---------------------------------------------------------------------------------------------

/// Magic of an ink batch.
pub const BATCH_MAGIC: [u8; 4] = *b"PGIB";

/// Version of the ink batch layout.
pub const BATCH_VERSION: u8 = 1;

/// Bytes before the first record.
pub const BATCH_HEADER_LEN: usize = 36;

/// Record flag: a transform follows the stroke bytes.
pub const REC_XF: u8 = 1 << 0;
/// Record flag: a style override follows.
pub const REC_STYLE: u8 = 1 << 1;
/// Record flag: the author follows.
pub const REC_AUTHOR: u8 = 1 << 2;

/// Style flag: the colour is overridden.
pub const STYLE_COLOUR: u8 = 1 << 0;
/// Style flag: the width is overridden.
pub const STYLE_WIDTH: u8 = 1 << 1;

/// Bytes of a transform: six f32.
pub const XF_LEN: usize = 24;
/// Bytes of a style override.
pub const STYLE_LEN: usize = 8;

/// The ink of one page, or some of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InkBatch {
    /// The page.
    pub page: DocId,
    /// The page's change counter; 0 in requests.
    pub rev: u64,
    /// The strokes, each id at most once.
    pub records: Vec<InkRecord>,
}

/// One stroke with what is stored next to it.
#[derive(Clone, Debug, PartialEq)]
pub struct InkRecord {
    /// The stroke id (UUIDv7).
    pub id: StrokeId,
    /// The stroke in the stroke format v1, unchanged.
    pub stroke: Vec<u8>,
    /// The page's `ink_xf` entry, absent for identity.
    pub xf: Option<Matrix>,
    /// The page's `ink_style` entry, absent when the stroke's own colour and width apply.
    pub style: Option<StyleOverride>,
    /// The page's `ink_author` entry. Only in answers; requests leave it out (the core sets
    /// the session's user).
    pub author: Option<UserId>,
}

impl InkRecord {
    /// A record with only the stroke.
    pub fn new(id: StrokeId, stroke: Vec<u8>) -> InkRecord {
        InkRecord {
            id,
            stroke,
            xf: None,
            style: None,
            author: None,
        }
    }
}

/// Colour or width that replace the stroke's own (lasso colour).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleOverride {
    /// The colour, as the stroke format codes it.
    pub colour: Option<Colour>,
    /// The width in 0.01 page units, at least 1.
    pub width: Option<u16>,
}

impl StyleOverride {
    /// The 8 bytes of a style override as the ink batch carries them. The page's `ink_style`
    /// entry is `[1]` followed by these bytes.
    pub fn to_bytes(self) -> [u8; STYLE_LEN] {
        encode_style(self)
    }

    /// Reads the 8 bytes of a style override; `None` for unknown flags, an unknown colour,
    /// width 0 or set padding.
    pub fn from_bytes(bytes: &[u8; STYLE_LEN]) -> Option<StyleOverride> {
        decode_style(bytes)
    }
}

impl InkBatch {
    /// Encodes the batch.
    pub fn encode(&self) -> Vec<u8> {
        let size: usize = self
            .records
            .iter()
            .map(|r| {
                24 + r.stroke.len()
                    + if r.xf.is_some() { XF_LEN } else { 0 }
                    + if r.style.is_some() { STYLE_LEN } else { 0 }
                    + if r.author.is_some() { 16 } else { 0 }
            })
            .sum();
        let mut out = Vec::with_capacity(BATCH_HEADER_LEN + size);
        out.extend_from_slice(&BATCH_MAGIC);
        out.push(BATCH_VERSION);
        out.extend_from_slice(&[0, 0, 0]);
        out.extend_from_slice(self.page.0.as_bytes());
        out.extend_from_slice(&self.rev.to_le_bytes());
        out.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        for r in &self.records {
            let mut flags = 0;
            if r.xf.is_some() {
                flags |= REC_XF;
            }
            if r.style.is_some() {
                flags |= REC_STYLE;
            }
            if r.author.is_some() {
                flags |= REC_AUTHOR;
            }
            out.extend_from_slice(r.id.0.as_bytes());
            out.extend_from_slice(&[flags, 0, 0, 0]);
            out.extend_from_slice(&(r.stroke.len() as u32).to_le_bytes());
            out.extend_from_slice(&r.stroke);
            if let Some(m) = r.xf {
                for v in m.0 {
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            if let Some(s) = r.style {
                out.extend_from_slice(&encode_style(s));
            }
            if let Some(a) = r.author {
                out.extend_from_slice(a.0.as_bytes());
            }
        }
        out
    }

    /// Decodes and checks a batch: layout, reserved bits, lengths, no id twice, finite and
    /// invertible transforms, valid colours. The stroke bytes are not decoded here; the core
    /// checks them with `paigares_ink::decode`. The record count is open: the answer of
    /// `ink.page` holds every stroke of its page, and nothing limits those. A request goes
    /// through [`InkBatch::decode_request`].
    pub fn decode(bytes: &[u8]) -> Result<InkBatch, WireError> {
        Self::decode_up_to(bytes, usize::MAX)
    }

    /// Decodes and checks the batch of a request (`ink.add`, `ink.erase`): as
    /// [`InkBatch::decode`], with at most [`IDS_MAX`] records.
    pub fn decode_request(bytes: &[u8]) -> Result<InkBatch, WireError> {
        Self::decode_up_to(bytes, IDS_MAX)
    }

    fn decode_up_to(bytes: &[u8], max: usize) -> Result<InkBatch, WireError> {
        let mut r = Reader::new(bytes);
        if r.take(4)? != BATCH_MAGIC {
            return Err(r.err(WireErrorKind::Magic));
        }
        if r.u8()? != BATCH_VERSION {
            return Err(r.err(WireErrorKind::Version));
        }
        if r.take(3)? != [0, 0, 0] {
            return Err(r.err(WireErrorKind::Reserved));
        }
        let page = DocId(r.id()?);
        let rev = r.u64()?;
        let count = r.u32()? as usize;
        if count > max {
            return Err(r.err(WireErrorKind::TooMany));
        }
        let mut records = Vec::with_capacity(count.min(bytes.len() / 24));
        for _ in 0..count {
            let id = StrokeId(r.id()?);
            let flags = r.u8()?;
            if flags & !(REC_XF | REC_STYLE | REC_AUTHOR) != 0 || r.take(3)? != [0, 0, 0] {
                return Err(r.err(WireErrorKind::Reserved));
            }
            let len = r.u32()? as usize;
            if len == 0 {
                return Err(r.err(WireErrorKind::EmptyStroke));
            }
            let stroke = r.take(len)?.to_vec();
            let xf = if flags & REC_XF != 0 {
                let mut m = [0f32; 6];
                for v in &mut m {
                    *v = f32::from_le_bytes(r.array()?);
                }
                let m = Matrix(m);
                if !m.is_valid() {
                    return Err(r.err(WireErrorKind::Transform));
                }
                Some(m)
            } else {
                None
            };
            let style = if flags & REC_STYLE != 0 {
                let at = r.pos;
                Some(decode_style(&r.array()?).ok_or(WireError {
                    kind: WireErrorKind::Style,
                    offset: at,
                })?)
            } else {
                None
            };
            let author = if flags & REC_AUTHOR != 0 {
                Some(UserId(r.id()?))
            } else {
                None
            };
            records.push(InkRecord {
                id,
                stroke,
                xf,
                style,
                author,
            });
        }
        if !r.rest().is_empty() {
            return Err(r.err(WireErrorKind::Trailing));
        }
        let mut ids: Vec<StrokeId> = records.iter().map(|rec| rec.id).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return Err(WireError {
                kind: WireErrorKind::DuplicateId,
                offset: BATCH_HEADER_LEN,
            });
        }
        Ok(InkBatch { page, rev, records })
    }

    /// The checks of a request batch (`ink.add`, `ink.erase`) beyond the layout: the page must
    /// be the `page` argument, no record carries an author (`error.batch_invalid`, reasons
    /// `page` and `author`), and every stroke id is a UUIDv7 (`error.stroke_invalid`, reason
    /// `id`).
    pub fn check_request(&self, page: DocId) -> Result<(), ApiError> {
        if self.page != page {
            return Err(batch_invalid("page").with_param("offset", 8usize));
        }
        for (index, r) in self.records.iter().enumerate() {
            if r.author.is_some() {
                return Err(batch_invalid("author").with_param("index", index));
            }
            if r.id.0.version() != 7 {
                return Err(stroke_invalid(index, "id"));
            }
        }
        Ok(())
    }

    /// The checks of the pieces of a precise erase: `parents` has one entry per record, each
    /// one in `remove` (reason `parent`), and a piece carries no transform or style, since the
    /// core copies both from the parent (reason `piece`). Errors are `error.stroke_invalid`.
    pub fn check_pieces(&self, remove: &[StrokeId], parents: &[StrokeId]) -> Result<(), ApiError> {
        if parents.len() != self.records.len() {
            return Err(stroke_invalid(
                parents.len().min(self.records.len()),
                "parent",
            ));
        }
        for (index, (r, parent)) in self.records.iter().zip(parents).enumerate() {
            if !remove.contains(parent) {
                return Err(stroke_invalid(index, "parent"));
            }
            if r.xf.is_some() || r.style.is_some() {
                return Err(stroke_invalid(index, "piece"));
            }
        }
        Ok(())
    }
}

fn batch_invalid(reason: &'static str) -> ApiError {
    ApiError::new(ErrorCode::BadRequest)
        .with_key("error.batch_invalid")
        .with_param("reason", reason)
}

fn stroke_invalid(index: usize, reason: &'static str) -> ApiError {
    ApiError::new(ErrorCode::BadRequest)
        .with_key("error.stroke_invalid")
        .with_param("index", index)
        .with_param("reason", reason)
}

fn encode_style(s: StyleOverride) -> [u8; STYLE_LEN] {
    let mut b = [0u8; STYLE_LEN];
    if let Some(c) = s.colour {
        b[0] |= STYLE_COLOUR;
        b[1] = c.code();
        if let Colour::Custom(cc) = c {
            b[2] = cc.r;
            b[3] = cc.g;
            b[4] = cc.b;
            b[5] = cc.tone.code();
        }
    }
    if let Some(w) = s.width {
        b[0] |= STYLE_WIDTH;
        b[6..8].copy_from_slice(&w.to_le_bytes());
    }
    b
}

fn decode_style(b: &[u8; STYLE_LEN]) -> Option<StyleOverride> {
    let flags = b[0];
    if flags & !(STYLE_COLOUR | STYLE_WIDTH) != 0 {
        return None;
    }
    let colour = if flags & STYLE_COLOUR != 0 {
        let code = b[1];
        if code == Colour::CUSTOM_CODE {
            Some(Colour::Custom(CustomColour {
                r: b[2],
                g: b[3],
                b: b[4],
                tone: Tone::from_code(b[5])?,
            }))
        } else if b[2..6] != [0, 0, 0, 0] {
            return None;
        } else if let Some(ink) = InkId::from_code(code) {
            Some(Colour::Ink(ink))
        } else {
            Some(Colour::Highlighter(HighlighterId::from_code(code)?))
        }
    } else if b[1..6] != [0, 0, 0, 0, 0] {
        return None;
    } else {
        None
    };
    let raw_width = u16::from_le_bytes([b[6], b[7]]);
    let width = if flags & STYLE_WIDTH != 0 {
        if raw_width == 0 {
            return None;
        }
        Some(raw_width)
    } else if raw_width != 0 {
        return None;
    } else {
        None
    };
    Some(StyleOverride { colour, width })
}

// ---------------------------------------------------------------------------------------------
// Errors and the reader
// ---------------------------------------------------------------------------------------------

/// What is wrong with a frame or batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireErrorKind {
    /// The bytes end early.
    Truncated,
    /// Not a call frame or ink batch.
    Magic,
    /// An unknown batch version.
    Version,
    /// A reserved byte or bit is set.
    Reserved,
    /// The operation name is empty, too long or not `noun.verb` characters.
    Name,
    /// More than [`IDS_MAX`] records in a request.
    TooMany,
    /// A frame above [`FRAME_MAX`], or arguments above [`ARGS_MAX`].
    TooLarge,
    /// A record with no stroke bytes.
    EmptyStroke,
    /// A transform that is not finite, too large or not invertible.
    Transform,
    /// A style override with unknown flags, an unknown colour or width 0.
    Style,
    /// Bytes after the last record.
    Trailing,
    /// A stroke id appears twice.
    DuplicateId,
}

impl WireErrorKind {
    /// A short machine name, used as the `reason` parameter of the API error.
    pub const fn as_str(self) -> &'static str {
        match self {
            WireErrorKind::Truncated => "truncated",
            WireErrorKind::Magic => "magic",
            WireErrorKind::Version => "version",
            WireErrorKind::Reserved => "reserved",
            WireErrorKind::Name => "name",
            WireErrorKind::TooMany => "too_many",
            WireErrorKind::TooLarge => "too_large",
            WireErrorKind::EmptyStroke => "empty_stroke",
            WireErrorKind::Transform => "transform",
            WireErrorKind::Style => "style",
            WireErrorKind::Trailing => "trailing",
            WireErrorKind::DuplicateId => "duplicate_id",
        }
    }
}

/// A frame or batch the decoder rejects, with the byte offset where it noticed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireError {
    /// What is wrong.
    pub kind: WireErrorKind,
    /// Byte offset.
    pub offset: usize,
}

impl WireError {
    /// The API error of a call frame: `bad_request` with key `error.frame_invalid`, or
    /// `payload_too_large` for a frame or arguments above their limit.
    pub fn into_frame_error(self) -> ApiError {
        let code = if self.kind == WireErrorKind::TooLarge {
            ErrorCode::PayloadTooLarge
        } else {
            ErrorCode::BadRequest
        };
        ApiError::new(code)
            .with_key("error.frame_invalid")
            .with_param("reason", self.kind.as_str())
            .with_param("offset", self.offset)
    }

    /// The API error of an ink batch: `bad_request` with key `error.batch_invalid`, or
    /// `payload_too_large` for too many records.
    pub fn into_api_error(self) -> ApiError {
        let code = if self.kind == WireErrorKind::TooMany {
            ErrorCode::PayloadTooLarge
        } else {
            ErrorCode::BadRequest
        };
        ApiError::new(code)
            .with_key("error.batch_invalid")
            .with_param("reason", self.kind.as_str())
            .with_param("offset", self.offset)
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.kind.as_str(), self.offset)
    }
}

impl std::error::Error for WireError {}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader { bytes, pos: 0 }
    }

    fn err(&self, kind: WireErrorKind) -> WireError {
        WireError {
            kind,
            offset: self.pos,
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.bytes.len())
            .ok_or_else(|| self.err(WireErrorKind::Truncated))?;
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let mut a = [0u8; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }

    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, WireError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn id(&mut self) -> Result<Id, WireError> {
        Ok(Id::from_bytes(self.array()?))
    }

    fn rest(&mut self) -> &'a [u8] {
        let s = &self.bytes[self.pos..];
        self.pos = self.bytes.len();
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn sid(n: u128) -> StrokeId {
        StrokeId(Id::from_u128(n))
    }

    fn sample() -> InkBatch {
        InkBatch {
            page: DocId(Id::from_u128(0xabc)),
            rev: 42,
            records: vec![
                InkRecord::new(sid(1), vec![1, 2, 3]),
                InkRecord {
                    id: sid(2),
                    stroke: vec![9; 5],
                    xf: Some(Matrix([2.0, 0.0, 0.0, 2.0, 10.0, -5.5])),
                    style: Some(StyleOverride {
                        colour: Some(Colour::Highlighter(HighlighterId::Pink)),
                        width: Some(300),
                    }),
                    author: Some(UserId(Id::from_u128(77))),
                },
                InkRecord {
                    id: sid(3),
                    stroke: vec![4],
                    xf: None,
                    style: Some(StyleOverride {
                        colour: Some(Colour::Custom(CustomColour {
                            r: 1,
                            g: 2,
                            b: 3,
                            tone: Tone::Dark,
                        })),
                        width: None,
                    }),
                    author: None,
                },
            ],
        }
    }

    #[test]
    fn batch_round_trip_and_layout() {
        let b = sample();
        let bytes = b.encode();
        assert_eq!(&bytes[..4], b"PGIB");
        assert_eq!(bytes[4], 1);
        assert_eq!(&bytes[24..32], &42u64.to_le_bytes());
        assert_eq!(&bytes[32..36], &3u32.to_le_bytes());
        assert_eq!(
            bytes.len(),
            36 + (24 + 3) + (24 + 5 + 24 + 8 + 16) + (24 + 1 + 8)
        );
        assert_eq!(InkBatch::decode(&bytes).unwrap(), b);
        let empty = InkBatch::default().encode();
        assert_eq!(empty.len(), BATCH_HEADER_LEN);
        assert_eq!(InkBatch::decode(&empty).unwrap(), InkBatch::default());
    }

    /// Review finding core-2 of 13 December 2026: the answer of `ink.page` holds every stroke
    /// of its page, however many; only a request is limited to [`IDS_MAX`] records.
    #[test]
    fn an_answer_holds_more_records_than_a_request_may_carry() {
        let mut b = sample();
        let stroke = b.records[0].stroke.clone();
        b.records = (0..IDS_MAX as u128 + 1)
            .map(|i| InkRecord::new(sid(i + 1), stroke.clone()))
            .collect();
        let bytes = b.encode();
        assert_eq!(InkBatch::decode(&bytes).unwrap(), b);
        assert_eq!(
            InkBatch::decode_request(&bytes).unwrap_err().kind,
            WireErrorKind::TooMany
        );
        b.records.pop();
        assert_eq!(InkBatch::decode_request(&b.encode()).unwrap(), b);
    }

    #[test]
    fn batch_rejects() {
        let good = sample().encode();
        let kind = |bytes: &[u8]| InkBatch::decode(bytes).unwrap_err().kind;
        assert_eq!(kind(&good[..good.len() - 1]), WireErrorKind::Truncated);
        let mut extra = good.clone();
        extra.push(0);
        assert_eq!(kind(&extra), WireErrorKind::Trailing);
        let mut v = good.clone();
        v[4] = 2;
        assert_eq!(kind(&v), WireErrorKind::Version);
        let mut m = good.clone();
        m[0] = b'X';
        assert_eq!(kind(&m), WireErrorKind::Magic);
        let mut res = good.clone();
        res[5] = 1;
        assert_eq!(kind(&res), WireErrorKind::Reserved);
        let mut flags = good.clone();
        flags[36 + 16] = 0x80;
        assert_eq!(kind(&flags), WireErrorKind::Reserved);

        let mut dup = sample();
        dup.records[1].id = sid(1);
        assert_eq!(kind(&dup.encode()), WireErrorKind::DuplicateId);
        let mut nan = sample();
        nan.records[1].xf = Some(Matrix([f32::NAN, 0.0, 0.0, 1.0, 0.0, 0.0]));
        assert_eq!(kind(&nan.encode()), WireErrorKind::Transform);
        let mut flat = sample();
        flat.records[1].xf = Some(Matrix([1.0, 1.0, 1.0, 1.0, 0.0, 0.0]));
        assert_eq!(kind(&flat.encode()), WireErrorKind::Transform);
        let mut empty = sample();
        empty.records[0].stroke.clear();
        assert_eq!(kind(&empty.encode()), WireErrorKind::EmptyStroke);
        let mut w0 = sample();
        w0.records[1].style = Some(StyleOverride {
            colour: None,
            width: Some(0),
        });
        assert_eq!(kind(&w0.encode()), WireErrorKind::Style);

        let mut many = InkBatch::default().encode();
        many[32..36].copy_from_slice(&(IDS_MAX as u32 + 1).to_le_bytes());
        let err = InkBatch::decode_request(&many).unwrap_err();
        assert_eq!(err.kind, WireErrorKind::TooMany);
        assert_eq!(err.into_api_error().code, ErrorCode::PayloadTooLarge);
        let api = WireError {
            kind: WireErrorKind::Style,
            offset: 7,
        }
        .into_api_error();
        assert_eq!(api.msg_key, "error.batch_invalid");
    }

    #[test]
    fn frame_round_trip() {
        let payload = sample().encode();
        let f = CallFrame {
            name: "ink.add",
            args: br#"{"session":"x"}"#,
            payload: &payload,
        };
        let bytes = f.encode();
        assert_eq!(&bytes[..4], b"PGC1");
        assert_eq!(CallFrame::decode(&bytes).unwrap(), f);
        let q = CallFrame {
            name: "ink.page",
            args: b"{}",
            payload: &[],
        };
        assert_eq!(CallFrame::decode(&q.encode()).unwrap(), q);
        let bad = CallFrame {
            name: "Ink.Add",
            args: b"{}",
            payload: &[],
        };
        assert_eq!(
            CallFrame::decode(&bad.encode()).unwrap_err().kind,
            WireErrorKind::Name
        );
        // Sizes are checked before anything is read: the arguments, then the whole frame.
        let wide = vec![b' '; ARGS_MAX + 1];
        let long = CallFrame {
            name: "library.list",
            args: &wide,
            payload: &[],
        }
        .encode();
        let e = CallFrame::decode(&long).unwrap_err();
        assert_eq!(e.kind, WireErrorKind::TooLarge);
        assert_eq!(e.into_frame_error().code, ErrorCode::PayloadTooLarge);
        assert!(CallFrame::decode(&long[..long.len() - 1]).is_err());
        let fits = CallFrame {
            name: "library.list",
            args: &wide[1..],
            payload: &[],
        };
        assert_eq!(CallFrame::decode(&fits.encode()).unwrap(), fits);
        let heavy = vec![0u8; FRAME_MAX];
        let whole = CallFrame {
            name: "ink.add",
            args: b"{}",
            payload: &heavy,
        };
        assert_eq!(
            CallFrame::decode(&whole.encode()).unwrap_err(),
            WireError {
                kind: WireErrorKind::TooLarge,
                offset: 0
            }
        );
        assert_eq!(
            PAYLOAD_MAX,
            crate::capabilities::Limits::default().update_batch as usize
        );
        let err = CallFrame::decode(&bytes[..8]).unwrap_err();
        assert_eq!(err.kind, WireErrorKind::Truncated);
        assert_eq!(err.into_frame_error().msg_key, "error.frame_invalid");
    }

    #[test]
    fn request_checks() {
        let page = DocId(Id::from_u128(0xabc));
        let v7 = |n: u8| StrokeId(Id::v7(1_797_400_000_000, [n; 10]));
        let mut b = InkBatch {
            page,
            rev: 0,
            records: vec![
                InkRecord::new(v7(1), vec![1]),
                InkRecord::new(v7(2), vec![1]),
            ],
        };
        assert!(b.check_request(page).is_ok());
        let other = b.check_request(DocId(Id::from_u128(1))).unwrap_err();
        assert_eq!(other.msg_key, "error.batch_invalid");
        b.records[1].author = Some(UserId(Id::from_u128(5)));
        let author = b.check_request(page).unwrap_err();
        assert_eq!(author.msg_key, "error.batch_invalid");
        assert_eq!(author.params["reason"], "author".into());
        b.records[1].author = None;
        b.records[0].id = sid(3);
        let id = b.check_request(page).unwrap_err();
        assert_eq!(id.msg_key, "error.stroke_invalid");
        assert_eq!(id.params["reason"], "id".into());

        let parent = v7(9);
        b.records[0].id = v7(1);
        assert!(b.check_pieces(&[parent], &[parent, parent]).is_ok());
        let reason = |e: ApiError| e.params["reason"].clone();
        assert_eq!(
            reason(b.check_pieces(&[parent], &[parent]).unwrap_err()),
            "parent".into()
        );
        assert_eq!(
            reason(b.check_pieces(&[], &[parent, parent]).unwrap_err()),
            "parent".into()
        );
        b.records[1].xf = Some(Matrix::IDENTITY);
        assert_eq!(
            reason(b.check_pieces(&[parent], &[parent, parent]).unwrap_err()),
            "piece".into()
        );
        let empty = InkBatch::default();
        assert!(empty.check_pieces(&[parent], &[]).is_ok());
    }

    proptest! {
        #[test]
        fn decoding_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
            let _ = InkBatch::decode(&bytes);
            let _ = CallFrame::decode(&bytes);
        }

        #[test]
        fn round_trips(
            rev in any::<u64>(),
            strokes in proptest::collection::vec(
                (any::<u128>(), proptest::collection::vec(any::<u8>(), 1..40),
                 any::<bool>(), 0u8..8, proptest::option::of(1u16..)),
                0..8,
            ),
        ) {
            let mut seen = std::collections::BTreeSet::new();
            let records: Vec<InkRecord> = strokes
                .into_iter()
                .filter(|(id, ..)| seen.insert(*id))
                .map(|(id, stroke, xf, ink, width)| InkRecord {
                    id: sid(id),
                    stroke,
                    xf: xf.then_some(Matrix([1.5, 0.25, -0.5, 2.0, 3.0, 4.0])),
                    style: Some(StyleOverride {
                        colour: InkId::from_code(ink).map(Colour::Ink),
                        width,
                    }),
                    author: None,
                })
                .collect();
            let b = InkBatch { page: DocId(Id::from_u128(9)), rev, records };
            prop_assert_eq!(InkBatch::decode(&b.encode()).unwrap(), b);
        }
    }
}
