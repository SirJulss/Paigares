//! The decoded form of a stroke and the value ranges of stroke format v1.

use alloc::vec::Vec;

use crate::error::{EncodeError, ErrorKind};

/// The format version, byte 0 of every encoded stroke.
pub const VERSION: u8 = 1;

/// The newest render profile this build knows (byte 3). A profile names a version of the
/// smoothing and thinning table; changing the table later adds a profile and never alters old
/// strokes. Profile 0 is invalid. A newer profile is rejected, which is safe because the server
/// raises `min_client` before it accepts strokes with a new profile.
pub const RENDER_PROFILE: u8 = 1;

/// Most points in one stroke. Longer input is split into several strokes while writing.
pub const MAX_POINTS: usize = 65_535;

/// Most bytes of one encoded stroke that a page stores. Handwriting takes 4 to 6 bytes per
/// point and stays far below it; the format allows up to 18 (every channel, each point far from
/// the last), so the live stroke also ends when its encoding would pass this limit
/// ([`crate::pipeline::LiveStroke::push`]). The decoder does not know the limit: it belongs to
/// what a page accepts, not to format v1.
pub const MAX_STROKE_BYTES: usize = 512 * 1024;

/// Largest absolute coordinate in quanta: 2^24 q = 838,860.8 page units.
pub const MAX_COORD: i32 = 1 << 24;

/// Largest pressure level (10 bits).
pub const MAX_PRESSURE: u16 = 1023;

/// Largest absolute tilt in degrees, per axis.
pub const MAX_TILT: i8 = 90;

/// Largest pen-down time in ms since the Unix epoch: 2^53 - 1, so it is exact as a JS number.
pub const MAX_T0_MS: u64 = (1 << 53) - 1;

/// Longest stroke duration in ms (about 24.8 days), so per-point times fit in a `u32` of 0.5 ms.
pub const MAX_DUR_MS: u32 = (1 << 31) - 1;

/// How far the per-point times may differ from `dur`: 1 ms, counted in 0.5 ms units.
pub const TIME_TOLERANCE: u64 = 2;

/// The writing tool (byte 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Tool {
    /// Fountain pen, width follows pressure.
    Fountain = 0,
    /// Ballpoint pen, nearly constant width.
    Ballpoint = 1,
    /// Pencil: notes to self, never typeset or exported to LaTeX.
    Pencil = 2,
    /// Highlighter: drawn under the ink, never typeset.
    Highlighter = 3,
}

impl Tool {
    /// Every tool, in code order.
    pub const ALL: [Tool; 4] = [
        Tool::Fountain,
        Tool::Ballpoint,
        Tool::Pencil,
        Tool::Highlighter,
    ];

    /// The byte stored in the stroke header.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The tool for a header byte, or `None` for a reserved value.
    pub const fn from_code(code: u8) -> Option<Tool> {
        match code {
            0 => Some(Tool::Fountain),
            1 => Some(Tool::Ballpoint),
            2 => Some(Tool::Pencil),
            3 => Some(Tool::Highlighter),
            _ => None,
        }
    }

    /// Whether strokes of this tool reach recognition, the typeset view and LaTeX.
    pub const fn is_typeset(self) -> bool {
        matches!(self, Tool::Fountain | Tool::Ballpoint)
    }
}

/// The eight ink colours (colour byte 0-7). Inks are stored by id and resolved per paper tone
/// and theme at render time; exports always use the light set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum InkId {
    /// The default ink: near black on light paper, near white on dark paper.
    Ink = 0,
    /// Blue.
    Blue = 1,
    /// Red.
    Red = 2,
    /// Green.
    Green = 3,
    /// Orange.
    Orange = 4,
    /// Violet.
    Violet = 5,
    /// Teal: only for strokes imported from Paigares 0.3, never offered in the pen editor.
    Teal = 6,
    /// Grey.
    Grey = 7,
}

impl InkId {
    /// Every ink, in code order.
    pub const ALL: [InkId; 8] = [
        InkId::Ink,
        InkId::Blue,
        InkId::Red,
        InkId::Green,
        InkId::Orange,
        InkId::Violet,
        InkId::Teal,
        InkId::Grey,
    ];

    /// The colour byte.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The ink for a colour byte, or `None` outside 0-7.
    pub const fn from_code(code: u8) -> Option<InkId> {
        match code {
            0 => Some(InkId::Ink),
            1 => Some(InkId::Blue),
            2 => Some(InkId::Red),
            3 => Some(InkId::Green),
            4 => Some(InkId::Orange),
            5 => Some(InkId::Violet),
            6 => Some(InkId::Teal),
            7 => Some(InkId::Grey),
            _ => None,
        }
    }

    /// Whether the pen editor offers this ink. Teal exists only for the 0.3 import.
    pub const fn is_selectable(self) -> bool {
        !matches!(self, InkId::Teal)
    }
}

/// The five highlighter colours (colour byte 16-20).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum HighlighterId {
    /// Yellow, the default highlighter.
    Yellow = 16,
    /// Green.
    Green = 17,
    /// Blue.
    Blue = 18,
    /// Pink.
    Pink = 19,
    /// Orange.
    Orange = 20,
}

impl HighlighterId {
    /// Every highlighter colour, in code order.
    pub const ALL: [HighlighterId; 5] = [
        HighlighterId::Yellow,
        HighlighterId::Green,
        HighlighterId::Blue,
        HighlighterId::Pink,
        HighlighterId::Orange,
    ];

    /// The colour byte.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The highlighter colour for a colour byte, or `None` outside 16-20.
    pub const fn from_code(code: u8) -> Option<HighlighterId> {
        match code {
            16 => Some(HighlighterId::Yellow),
            17 => Some(HighlighterId::Green),
            18 => Some(HighlighterId::Blue),
            19 => Some(HighlighterId::Pink),
            20 => Some(HighlighterId::Orange),
            _ => None,
        }
    }
}

/// The paper tone a custom colour was picked on. Renderers flip its lightness for the other tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Tone {
    /// Picked on light paper.
    Light = 0,
    /// Picked on dark paper.
    Dark = 1,
}

impl Tone {
    /// The tone byte.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The tone for a byte, or `None` for a reserved value.
    pub const fn from_code(code: u8) -> Option<Tone> {
        match code {
            0 => Some(Tone::Light),
            1 => Some(Tone::Dark),
            _ => None,
        }
    }
}

/// A custom colour (colour byte 255, then r, g, b, tone). Custom inks arrive in v1.1; the format
/// carries them from v1 on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CustomColour {
    /// Red, sRGB.
    pub r: u8,
    /// Green, sRGB.
    pub g: u8,
    /// Blue, sRGB.
    pub b: u8,
    /// The paper tone the colour was picked on.
    pub tone: Tone,
}

/// The colour of a stroke (byte 4, plus 4 bytes for a custom colour).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Colour {
    /// One of the eight inks.
    Ink(InkId),
    /// One of the five highlighter colours.
    Highlighter(HighlighterId),
    /// A custom colour.
    Custom(CustomColour),
}

impl Colour {
    /// The colour byte that introduces a custom colour.
    pub const CUSTOM_CODE: u8 = 255;

    /// The colour byte.
    pub const fn code(self) -> u8 {
        match self {
            Colour::Ink(id) => id.code(),
            Colour::Highlighter(id) => id.code(),
            Colour::Custom(_) => Self::CUSTOM_CODE,
        }
    }
}

impl Default for Colour {
    fn default() -> Self {
        Colour::Ink(InkId::Ink)
    }
}

/// What produced the stroke (flag bits 5-6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(u8)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum InputKind {
    /// A pen or stylus.
    #[default]
    Pen = 0,
    /// A finger.
    Touch = 1,
    /// A mouse or trackpad.
    Mouse = 2,
    /// Generated: importer, test fixtures, synthetic handwriting.
    Synthetic = 3,
}

impl InputKind {
    /// The two-bit code.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The input kind for a two-bit code. Every value of the low two bits is valid.
    pub const fn from_bits(bits: u8) -> InputKind {
        match bits & 0b11 {
            0 => InputKind::Pen,
            1 => InputKind::Touch,
            2 => InputKind::Mouse,
            _ => InputKind::Synthetic,
        }
    }
}

/// Which optional per-point channels a stroke carries (flag bits 0-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Channels {
    /// Pressure, 10 bits per point.
    pub pressure: bool,
    /// Tilt in degrees per axis.
    pub tilt: bool,
    /// A time per point, in 0.5 ms since pen-down.
    pub time: bool,
}

/// One sample of a stroke, quantised.
///
/// Fields of a channel the stroke does not carry are 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Point {
    /// Horizontal position in quanta (1 q = 0.05 page units; the page is 1000 units wide).
    pub x: i32,
    /// Vertical position in quanta.
    pub y: i32,
    /// Pressure 0-1023, after the device's pressure calibration.
    pub pressure: u16,
    /// Tilt along x in degrees, -90 to 90.
    pub tilt_x: i8,
    /// Tilt along y in degrees, -90 to 90.
    pub tilt_y: i8,
    /// Time since pen-down in 0.5 ms units. The first point is at 0; times never decrease.
    pub t: u32,
}

/// A decoded stroke: raw samples after pressure calibration. Smoothing and the outline are
/// computed at render time under [`Stroke::render_profile`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stroke {
    /// The writing tool.
    pub tool: Tool,
    /// The colour, stored by id.
    pub colour: Colour,
    /// Base width in 0.01 page units, at least 1.
    pub width: u16,
    /// The render profile, 1 to [`RENDER_PROFILE`].
    pub render_profile: u8,
    /// What produced the stroke.
    pub input: InputKind,
    /// The times were measured while writing (false: imported or estimated).
    pub times_measured: bool,
    /// `t0` was corrected by the clock offset measured against the home server.
    pub clock_corrected: bool,
    /// The optional per-point channels.
    pub channels: Channels,
    /// Pen-down time in ms since the Unix epoch.
    pub t0: u64,
    /// Duration from pen-down to pen-up in ms. The end time is `t0 + dur`.
    pub dur: u32,
    /// The samples, 1 to [`MAX_POINTS`].
    pub points: Vec<Point>,
}

impl Stroke {
    /// A stroke with the given tool, colour and width, render profile [`RENDER_PROFILE`], pen
    /// input, no optional channels, no times and no points. Add points before encoding.
    pub fn new(tool: Tool, colour: Colour, width: u16) -> Stroke {
        Stroke {
            tool,
            colour,
            width,
            render_profile: RENDER_PROFILE,
            input: InputKind::Pen,
            times_measured: false,
            clock_corrected: false,
            channels: Channels::default(),
            t0: 0,
            dur: 0,
            points: Vec::new(),
        }
    }

    /// Pen-up time in ms since the Unix epoch.
    pub fn end_ms(&self) -> u64 {
        self.t0 + u64::from(self.dur)
    }

    /// Checks every rule the decoder enforces, so that a stroke which validates encodes and
    /// decodes back to an equal value.
    pub fn validate(&self) -> Result<(), EncodeError> {
        let whole = |kind| EncodeError { point: None, kind };
        if self.render_profile == 0 || self.render_profile > RENDER_PROFILE {
            return Err(whole(ErrorKind::RenderProfile(self.render_profile)));
        }
        if self.width == 0 {
            return Err(whole(ErrorKind::ZeroWidth));
        }
        if self.t0 > MAX_T0_MS {
            return Err(whole(ErrorKind::StartTime));
        }
        if self.dur > MAX_DUR_MS {
            return Err(whole(ErrorKind::Duration));
        }
        if self.points.is_empty() || self.points.len() > MAX_POINTS {
            return Err(whole(ErrorKind::PointCount(self.points.len() as u64)));
        }
        let mut previous_t = 0u32;
        for (i, p) in self.points.iter().enumerate() {
            let at = |kind| EncodeError {
                point: Some(i),
                kind,
            };
            if !coord_ok(i64::from(p.x)) || !coord_ok(i64::from(p.y)) {
                return Err(at(ErrorKind::Coordinate));
            }
            if self.channels.pressure {
                if p.pressure > MAX_PRESSURE {
                    return Err(at(ErrorKind::Pressure));
                }
            } else if p.pressure != 0 {
                return Err(at(ErrorKind::UnusedChannel));
            }
            if self.channels.tilt {
                if !tilt_ok(i64::from(p.tilt_x)) || !tilt_ok(i64::from(p.tilt_y)) {
                    return Err(at(ErrorKind::Tilt));
                }
            } else if p.tilt_x != 0 || p.tilt_y != 0 {
                return Err(at(ErrorKind::UnusedChannel));
            }
            if self.channels.time {
                let first_not_zero = i == 0 && p.t != 0;
                if first_not_zero || p.t < previous_t {
                    return Err(at(ErrorKind::Time));
                }
                previous_t = p.t;
            } else if p.t != 0 {
                return Err(at(ErrorKind::UnusedChannel));
            }
        }
        if self.channels.time && !times_match(u64::from(previous_t), self.dur) {
            return Err(whole(ErrorKind::TimeMismatch));
        }
        Ok(())
    }
}

/// Whether a coordinate in quanta is within ±2^24.
pub(crate) fn coord_ok(v: i64) -> bool {
    (-i64::from(MAX_COORD)..=i64::from(MAX_COORD)).contains(&v)
}

/// Whether a tilt in degrees is within ±90.
pub(crate) fn tilt_ok(v: i64) -> bool {
    (-i64::from(MAX_TILT)..=i64::from(MAX_TILT)).contains(&v)
}

/// Whether the summed per-point times (in 0.5 ms) match `dur` (in ms) within 1 ms.
pub(crate) fn times_match(sum_half_ms: u64, dur: u32) -> bool {
    sum_half_ms.abs_diff(2 * u64::from(dur)) <= TIME_TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for tool in Tool::ALL {
            assert_eq!(Tool::from_code(tool.code()), Some(tool));
        }
        for ink in InkId::ALL {
            assert_eq!(InkId::from_code(ink.code()), Some(ink));
        }
        for hl in HighlighterId::ALL {
            assert_eq!(HighlighterId::from_code(hl.code()), Some(hl));
        }
        for bits in 0..4 {
            assert_eq!(InputKind::from_bits(bits).code(), bits);
        }
        assert_eq!(Tool::from_code(4), None);
        assert_eq!(InkId::from_code(8), None);
        assert_eq!(HighlighterId::from_code(15), None);
        assert_eq!(HighlighterId::from_code(21), None);
    }

    #[test]
    fn teal_is_import_only() {
        let selectable: Vec<_> = InkId::ALL
            .into_iter()
            .filter(|i| i.is_selectable())
            .collect();
        assert_eq!(selectable.len(), 7);
        assert!(!InkId::Teal.is_selectable());
        assert_eq!(InkId::Teal.code(), 6);
    }

    #[test]
    fn time_tolerance_is_one_ms() {
        assert!(times_match(20, 10));
        assert!(times_match(22, 10));
        assert!(times_match(18, 10));
        assert!(!times_match(23, 10));
        assert!(!times_match(17, 10));
    }
}
