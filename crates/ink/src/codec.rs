//! Stroke format v1: encoder and strict decoder. The byte layout is in the crate's README.md.

use alloc::vec;
use alloc::vec::Vec;

use crate::error::{DecodeError, EncodeError, ErrorKind};
use crate::stroke::{
    Channels, Colour, CustomColour, HighlighterId, InkId, InputKind, MAX_DUR_MS, MAX_POINTS,
    MAX_PRESSURE, MAX_T0_MS, Point, RENDER_PROFILE, Stroke, Tone, Tool, VERSION, coord_ok, tilt_ok,
    times_match,
};
use crate::varint::{Reader, put_uleb, put_zigzag};

const FLAG_PRESSURE: u8 = 1 << 0;
const FLAG_TILT: u8 = 1 << 1;
const FLAG_TIME: u8 = 1 << 2;
const FLAG_TIMES_MEASURED: u8 = 1 << 3;
const FLAG_CLOCK_CORRECTED: u8 = 1 << 4;
const INPUT_SHIFT: u8 = 5;
const FLAG_RESERVED: u8 = 1 << 7;

/// Offset of the colour byte; the width follows it (after 4 more bytes for a custom colour).
const COLOUR_OFFSET: usize = 4;

/// Encodes a stroke. Fails if the stroke breaks a rule the decoder enforces.
pub fn encode(stroke: &Stroke) -> Result<Vec<u8>, EncodeError> {
    // Header of at most 39 bytes plus about 5 bytes per point.
    let mut out = Vec::with_capacity(40 + 6 * stroke.points.len());
    encode_into(stroke, &mut out)?;
    Ok(out)
}

/// Appends the encoding of `stroke` to `out`. On error `out` is left unchanged.
pub fn encode_into(stroke: &Stroke, out: &mut Vec<u8>) -> Result<(), EncodeError> {
    stroke.validate()?;
    let ch = stroke.channels;
    let mut flags = stroke.input.code() << INPUT_SHIFT;
    for (on, bit) in [
        (ch.pressure, FLAG_PRESSURE),
        (ch.tilt, FLAG_TILT),
        (ch.time, FLAG_TIME),
        (stroke.times_measured, FLAG_TIMES_MEASURED),
        (stroke.clock_corrected, FLAG_CLOCK_CORRECTED),
    ] {
        if on {
            flags |= bit;
        }
    }
    out.extend_from_slice(&[
        VERSION,
        flags,
        stroke.tool.code(),
        stroke.render_profile,
        stroke.colour.code(),
    ]);
    if let Colour::Custom(c) = stroke.colour {
        out.extend_from_slice(&[c.r, c.g, c.b, c.tone.code()]);
    }
    out.extend_from_slice(&stroke.width.to_le_bytes());
    put_uleb(out, stroke.t0);
    put_uleb(out, u64::from(stroke.dur));
    put_uleb(out, stroke.points.len() as u64);

    let pts = &stroke.points;
    let first = pts[0];
    put_zigzag(out, i64::from(first.x));
    put_zigzag(out, i64::from(first.y));
    if ch.pressure {
        put_uleb(out, u64::from(first.pressure));
    }
    if ch.tilt {
        put_zigzag(out, i64::from(first.tilt_x));
        put_zigzag(out, i64::from(first.tilt_y));
    }

    // Columns of deltas: all dx, then all dy, then the optional channels.
    let column = |out: &mut Vec<u8>, get: fn(&Point) -> i64| {
        for w in pts.windows(2) {
            put_zigzag(out, get(&w[1]) - get(&w[0]));
        }
    };
    column(out, |p| i64::from(p.x));
    column(out, |p| i64::from(p.y));
    if ch.pressure {
        column(out, |p| i64::from(p.pressure));
    }
    if ch.tilt {
        column(out, |p| i64::from(p.tilt_x));
        column(out, |p| i64::from(p.tilt_y));
    }
    if ch.time {
        // Validation guarantees rising times, so the differences are unsigned.
        for w in pts.windows(2) {
            put_uleb(out, u64::from(w[1].t - w[0].t));
        }
    }
    Ok(())
}

/// Decodes a stroke and rejects every deviation from format v1: a wrong version, reserved bits
/// or values, a point count of 0 or above 65,535, over-long or overflowing LEB128, coordinates
/// beyond ±2^24 quanta, pressure or tilt out of range, per-point times that do not add up to
/// `dur` within 1 ms, and trailing bytes.
///
/// Every input this accepts re-encodes with [`encode`] to the identical bytes.
pub fn decode(bytes: &[u8]) -> Result<Stroke, DecodeError> {
    let mut r = Reader::new(bytes);

    let version = r.u8()?;
    if version != VERSION {
        return Err(DecodeError::new(0, ErrorKind::Version(version)));
    }
    let flags = r.u8()?;
    if flags & FLAG_RESERVED != 0 {
        return Err(DecodeError::new(1, ErrorKind::ReservedFlag));
    }
    let channels = Channels {
        pressure: flags & FLAG_PRESSURE != 0,
        tilt: flags & FLAG_TILT != 0,
        time: flags & FLAG_TIME != 0,
    };
    let tool_byte = r.u8()?;
    let tool = Tool::from_code(tool_byte).ok_or(DecodeError::new(2, ErrorKind::Tool(tool_byte)))?;
    let render_profile = r.u8()?;
    if render_profile == 0 || render_profile > RENDER_PROFILE {
        return Err(DecodeError::new(
            3,
            ErrorKind::RenderProfile(render_profile),
        ));
    }
    let colour = read_colour(&mut r)?;
    let width_at = r.pos();
    let width = r.u16_le()?;
    if width == 0 {
        return Err(DecodeError::new(width_at, ErrorKind::ZeroWidth));
    }

    let t0_at = r.pos();
    let t0 = r.uleb()?;
    if t0 > MAX_T0_MS {
        return Err(DecodeError::new(t0_at, ErrorKind::StartTime));
    }
    let dur_at = r.pos();
    let dur = r.uleb()?;
    if dur > u64::from(MAX_DUR_MS) {
        return Err(DecodeError::new(dur_at, ErrorKind::Duration));
    }
    let dur = dur as u32;
    let n_at = r.pos();
    let n = r.uleb()?;
    if n == 0 || n > MAX_POINTS as u64 {
        return Err(DecodeError::new(n_at, ErrorKind::PointCount(n)));
    }
    let n = n as usize;

    // Every LEB128 value takes at least one byte. Checking that first keeps a short input from
    // making us allocate room for 65,535 points.
    let first_min = 2 + usize::from(channels.pressure) + 2 * usize::from(channels.tilt);
    let column_min = first_min + usize::from(channels.time);
    if r.remaining() < first_min + (n - 1) * column_min {
        return Err(r.end());
    }

    let mut points = vec![Point::default(); n];

    // First point, absolute values.
    let at = r.pos();
    let x = r.zigzag()?;
    if !coord_ok(x) {
        return Err(DecodeError::new(at, ErrorKind::Coordinate));
    }
    let at = r.pos();
    let y = r.zigzag()?;
    if !coord_ok(y) {
        return Err(DecodeError::new(at, ErrorKind::Coordinate));
    }
    // In range, so the casts below are exact.
    points[0].x = x as i32;
    points[0].y = y as i32;
    if channels.pressure {
        let at = r.pos();
        let p = r.uleb()?;
        if p > u64::from(MAX_PRESSURE) {
            return Err(DecodeError::new(at, ErrorKind::Pressure));
        }
        points[0].pressure = p as u16;
    }
    if channels.tilt {
        for axis in 0..2 {
            let at = r.pos();
            let t = r.zigzag()?;
            if !tilt_ok(t) {
                return Err(DecodeError::new(at, ErrorKind::Tilt));
            }
            if axis == 0 {
                points[0].tilt_x = t as i8;
            } else {
                points[0].tilt_y = t as i8;
            }
        }
    }

    // Delta columns. Each value is checked after it is added, so a column can never leave its
    // range, not even for one point.
    read_column(&mut r, &mut points, ErrorKind::Coordinate, coord_ok, |p| {
        &mut p.x
    })?;
    read_column(&mut r, &mut points, ErrorKind::Coordinate, coord_ok, |p| {
        &mut p.y
    })?;
    if channels.pressure {
        let ok = |v: i64| (0..=i64::from(MAX_PRESSURE)).contains(&v);
        read_column(&mut r, &mut points, ErrorKind::Pressure, ok, |p| {
            &mut p.pressure
        })?;
    }
    if channels.tilt {
        read_column(&mut r, &mut points, ErrorKind::Tilt, tilt_ok, |p| {
            &mut p.tilt_x
        })?;
        read_column(&mut r, &mut points, ErrorKind::Tilt, tilt_ok, |p| {
            &mut p.tilt_y
        })?;
    }
    if channels.time {
        let mut t = 0u64;
        for p in points.iter_mut().skip(1) {
            let at = r.pos();
            t = t.saturating_add(r.uleb()?);
            p.t = u32::try_from(t).map_err(|_| DecodeError::new(at, ErrorKind::Time))?;
        }
        if !times_match(t, dur) {
            return Err(DecodeError::new(dur_at, ErrorKind::TimeMismatch));
        }
    }

    if r.remaining() != 0 {
        return Err(DecodeError::new(r.pos(), ErrorKind::TrailingBytes));
    }

    Ok(Stroke {
        tool,
        colour,
        width,
        render_profile,
        input: InputKind::from_bits(flags >> INPUT_SHIFT),
        times_measured: flags & FLAG_TIMES_MEASURED != 0,
        clock_corrected: flags & FLAG_CLOCK_CORRECTED != 0,
        channels,
        t0,
        dur,
        points,
    })
}

fn read_colour(r: &mut Reader<'_>) -> Result<Colour, DecodeError> {
    let code = r.u8()?;
    if let Some(id) = InkId::from_code(code) {
        return Ok(Colour::Ink(id));
    }
    if let Some(id) = HighlighterId::from_code(code) {
        return Ok(Colour::Highlighter(id));
    }
    if code != Colour::CUSTOM_CODE {
        return Err(DecodeError::new(COLOUR_OFFSET, ErrorKind::Colour(code)));
    }
    let (red, green, blue) = (r.u8()?, r.u8()?, r.u8()?);
    let tone_at = r.pos();
    let tone_byte = r.u8()?;
    let tone =
        Tone::from_code(tone_byte).ok_or(DecodeError::new(tone_at, ErrorKind::Tone(tone_byte)))?;
    Ok(Colour::Custom(CustomColour {
        r: red,
        g: green,
        b: blue,
        tone,
    }))
}

/// Reads `n - 1` zigzag deltas into the field `field` of points 1.., starting from point 0.
fn read_column<T>(
    r: &mut Reader<'_>,
    points: &mut [Point],
    kind: ErrorKind,
    in_range: impl Fn(i64) -> bool,
    field: impl Fn(&mut Point) -> &mut T,
) -> Result<(), DecodeError>
where
    T: Copy + Into<i64> + TryFrom<i64>,
{
    let mut value: i64 = (*field(&mut points[0])).into();
    for p in points.iter_mut().skip(1) {
        let at = r.pos();
        let delta = r.zigzag()?;
        value = value
            .checked_add(delta)
            .filter(|v| in_range(*v))
            .ok_or(DecodeError::new(at, kind))?;
        *field(p) = T::try_from(value).map_err(|_| DecodeError::new(at, kind))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Stroke {
        let mut s = Stroke::new(Tool::Fountain, Colour::Ink(InkId::Blue), 230);
        s.channels = Channels {
            pressure: true,
            tilt: false,
            time: true,
        };
        s.times_measured = true;
        s.t0 = 1_797_000_000_000;
        s.dur = 17;
        s.points = vec![
            Point {
                x: 2000,
                y: 3000,
                pressure: 500,
                t: 0,
                ..Point::default()
            },
            Point {
                x: 2040,
                y: 2990,
                pressure: 520,
                t: 17,
                ..Point::default()
            },
            Point {
                x: 2100,
                y: 2970,
                pressure: 530,
                t: 34,
                ..Point::default()
            },
        ];
        s
    }

    #[test]
    fn round_trip() {
        let s = sample();
        let bytes = encode(&s).unwrap();
        assert_eq!(decode(&bytes), Ok(s));
    }

    #[test]
    fn header_layout() {
        let bytes = encode(&sample()).unwrap();
        assert_eq!(bytes[0], VERSION);
        // pressure, time, times measured; pen input
        assert_eq!(bytes[1], 0b0000_1101);
        assert_eq!(bytes[2], Tool::Fountain.code());
        assert_eq!(bytes[3], RENDER_PROFILE);
        assert_eq!(bytes[4], InkId::Blue.code());
        assert_eq!(u16::from_le_bytes([bytes[5], bytes[6]]), 230);
    }

    #[test]
    fn custom_colour_round_trip() {
        let mut s = sample();
        s.colour = Colour::Custom(CustomColour {
            r: 12,
            g: 200,
            b: 99,
            tone: Tone::Dark,
        });
        let bytes = encode(&s).unwrap();
        assert_eq!(&bytes[4..9], &[255, 12, 200, 99, 1]);
        assert_eq!(decode(&bytes), Ok(s));
    }

    #[test]
    fn encode_into_leaves_output_alone_on_error() {
        let mut s = sample();
        s.width = 0;
        let mut out = vec![1, 2, 3];
        assert!(encode_into(&s, &mut out).is_err());
        assert_eq!(out, [1, 2, 3]);
    }
}
