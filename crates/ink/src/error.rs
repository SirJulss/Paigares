//! Errors of the stroke codec.

use core::fmt;

/// What is wrong with a stroke. Shared by the decoder and by [`crate::Stroke::validate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The input ends before the stroke does.
    UnexpectedEnd,
    /// The version byte is not 1.
    Version(u8),
    /// Flag bit 7 is set.
    ReservedFlag,
    /// The tool byte is reserved.
    Tool(u8),
    /// The render profile is 0 or newer than this build knows.
    RenderProfile(u8),
    /// The colour byte is reserved (8-15 or 21-254).
    Colour(u8),
    /// The tone byte of a custom colour is reserved.
    Tone(u8),
    /// The width is 0.
    ZeroWidth,
    /// A LEB128 value uses more bytes than it needs.
    OverlongVarint,
    /// A LEB128 value does not fit in 64 bits.
    VarintOverflow,
    /// `t0` is beyond 2^53 - 1 ms.
    StartTime,
    /// `dur` is beyond [`crate::MAX_DUR_MS`].
    Duration,
    /// The point count is 0 or above 65,535.
    PointCount(u64),
    /// A coordinate is beyond ±2^24 quanta.
    Coordinate,
    /// A pressure value is outside 0-1023.
    Pressure,
    /// A tilt value is outside -90 to 90 degrees.
    Tilt,
    /// The first per-point time is not 0, a time decreases, or the times overflow.
    Time,
    /// The per-point times add up to a duration that differs from `dur` by more than 1 ms.
    TimeMismatch,
    /// Bytes follow the end of the stroke.
    TrailingBytes,
    /// A point sets a value for a channel the stroke does not carry (encoder only).
    UnusedChannel,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::UnexpectedEnd => f.write_str("the stroke ends early"),
            ErrorKind::Version(v) => write!(f, "unknown stroke format version {v}"),
            ErrorKind::ReservedFlag => f.write_str("reserved flag bit 7 is set"),
            ErrorKind::Tool(t) => write!(f, "reserved tool value {t}"),
            ErrorKind::RenderProfile(p) => write!(f, "unknown render profile {p}"),
            ErrorKind::Colour(c) => write!(f, "reserved colour value {c}"),
            ErrorKind::Tone(t) => write!(f, "reserved tone value {t} in a custom colour"),
            ErrorKind::ZeroWidth => f.write_str("the width is 0"),
            ErrorKind::OverlongVarint => f.write_str("a LEB128 value is longer than needed"),
            ErrorKind::VarintOverflow => f.write_str("a LEB128 value does not fit in 64 bits"),
            ErrorKind::StartTime => f.write_str("the start time is beyond 2^53 - 1 ms"),
            ErrorKind::Duration => f.write_str("the duration is too long"),
            ErrorKind::PointCount(n) => write!(f, "{n} points, expected 1 to 65,535"),
            ErrorKind::Coordinate => f.write_str("a coordinate is beyond ±2^24 quanta"),
            ErrorKind::Pressure => f.write_str("a pressure value is outside 0-1023"),
            ErrorKind::Tilt => f.write_str("a tilt value is outside -90 to 90 degrees"),
            ErrorKind::Time => f.write_str("the per-point times do not start at 0 and rise"),
            ErrorKind::TimeMismatch => {
                f.write_str("the per-point times differ from the duration by more than 1 ms")
            }
            ErrorKind::TrailingBytes => f.write_str("bytes follow the end of the stroke"),
            ErrorKind::UnusedChannel => {
                f.write_str("a point has a value for a channel the stroke does not carry")
            }
        }
    }
}

/// The decoder rejected the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DecodeError {
    /// Byte offset of the field that is wrong (for a short input: the input length).
    pub offset: usize,
    /// What is wrong.
    pub kind: ErrorKind,
}

impl DecodeError {
    pub(crate) const fn new(offset: usize, kind: ErrorKind) -> DecodeError {
        DecodeError { offset, kind }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid stroke at byte {}: {}", self.offset, self.kind)
    }
}

impl core::error::Error for DecodeError {}

/// The stroke cannot be encoded because it breaks a rule of the format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EncodeError {
    /// Index of the offending point, if the problem is in one point.
    pub point: Option<usize>,
    /// What is wrong.
    pub kind: ErrorKind,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.point {
            Some(i) => write!(f, "cannot encode stroke, point {i}: {}", self.kind),
            None => write!(f, "cannot encode stroke: {}", self.kind),
        }
    }
}

impl core::error::Error for EncodeError {}
