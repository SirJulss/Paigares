//! The one pipeline from stored samples to a shape (ADR-0003): quanta → 1€ filter on the
//! position → transform → pressure curve → outline. The live layer, the tiles, thumbnails, PDFs
//! and the crops for recognition all run it, so a stroke looks the same everywhere.
//!
//! The input is always the quantised sample, also while the pen is down: the live layer
//! quantises each sample before it feeds it in. A finished stroke therefore replays exactly the
//! numbers the live layer saw.

use alloc::vec::Vec;

use crate::codec::encode;
use crate::error::{EncodeError, ErrorKind};
use crate::filter::{OneEuro, PressureCurve};
use crate::geom::{Affine, P2, Rect};
use crate::outline::{OutlineParams, Outliner};
use crate::path::PathBuf;
use crate::profile::{ToolParams, profile};
use crate::quant::{from_pressure, from_quanta, from_width};
use crate::stroke::{
    Channels, Colour, InputKind, MAX_COORD, MAX_DUR_MS, MAX_POINTS, MAX_PRESSURE, MAX_STROKE_BYTES,
    MAX_TILT, Point, RENDER_PROFILE, Stroke, Tool,
};
use crate::varint::{uleb_len, zigzag};

/// The pressure the outline uses for strokes without a pressure channel: the stored width.
const NO_PRESSURE: f64 = 0.5;

/// The look of a stroke that is not part of its samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The tool.
    pub tool: Tool,
    /// The width in 0.01 page units: the stroke's own, or the override of `ink_style`.
    pub width: u16,
    /// The render profile (byte 3).
    pub profile: u8,
    /// Which channels the samples carry.
    pub channels: Channels,
    /// The stroke's transform (`ink_xf`), `None` for identity.
    pub xf: Option<Affine>,
}

impl Look {
    /// The look of a stored stroke with its transform and an optional width override.
    pub fn of(stroke: &Stroke, xf: Option<Affine>, width: Option<u16>) -> Look {
        Look {
            tool: stroke.tool,
            width: width.unwrap_or(stroke.width),
            profile: stroke.render_profile,
            channels: stroke.channels,
            xf,
        }
    }

    /// The width in page units after the transform: half of it is the reach of the ink to
    /// each side of the centre line at pressure 0.5.
    pub fn size(&self) -> f64 {
        from_width(self.width) * self.xf.map_or(1.0, |xf| xf.scale())
    }
}

/// Runs samples through the filter, the transform and the pressure curve into an
/// [`Outliner`].
#[derive(Clone, Debug)]
pub struct Pipeline {
    tool: ToolParams,
    channels: Channels,
    xf: Option<Affine>,
    filter: OneEuro,
    pressure: PressureCurve,
    last_t: u32,
    outliner: Outliner,
}

impl Pipeline {
    /// A pipeline for one stroke, or `None` for a render profile this build does not know.
    pub fn new(look: &Look) -> Option<Pipeline> {
        let tool = *profile(look.profile)?.tool(look.tool);
        Some(Pipeline {
            tool,
            channels: look.channels,
            xf: look.xf,
            filter: OneEuro::new(tool.filter),
            pressure: PressureCurve::new(tool.pressure),
            last_t: 0,
            outliner: Outliner::new(OutlineParams::new(&tool, look.size())),
        })
    }

    /// One sample through filter, transform and pressure curve.
    fn map(
        &self,
        filter: &mut OneEuro,
        pressure: &mut PressureCurve,
        last_t: &mut u32,
        p: &Point,
    ) -> (P2, f64) {
        let dt = if self.channels.time {
            let dt = f64::from(p.t.saturating_sub(*last_t)) * 0.0005;
            *last_t = p.t.max(*last_t);
            dt
        } else {
            self.tool.filter.nominal_dt
        };
        let local = filter.push(P2::new(from_quanta(p.x), from_quanta(p.y)), dt);
        let at = self.xf.map_or(local, |xf| xf.apply(local));
        let level = if self.channels.pressure {
            pressure.push(from_pressure(p.pressure))
        } else {
            NO_PRESSURE
        };
        (at, level)
    }

    /// Feeds one sample.
    pub fn push(&mut self, p: &Point) {
        let mut filter = self.filter;
        let mut pressure = self.pressure;
        let mut last_t = self.last_t;
        let (at, level) = self.map(&mut filter, &mut pressure, &mut last_t, p);
        self.filter = filter;
        self.pressure = pressure;
        self.last_t = last_t;
        self.outliner.push(at, level);
    }

    /// See [`Outliner::commit`].
    pub fn commit(&mut self, out: &mut PathBuf) {
        self.outliner.commit(out);
    }

    /// See [`Outliner::tip`]. `predicted` are samples that are drawn but not kept.
    pub fn tip(&self, predicted: &[Point], out: &mut PathBuf) {
        let mut filter = self.filter;
        let mut pressure = self.pressure;
        let mut last_t = self.last_t;
        let ahead: Vec<(P2, f64)> = predicted
            .iter()
            .map(|p| self.map(&mut filter, &mut pressure, &mut last_t, p))
            .collect();
        self.outliner.tip(&ahead, out);
    }

    /// Ends the stroke.
    pub fn finish(&mut self) {
        self.outliner.finish();
    }

    /// The outline polygon after [`Pipeline::finish`].
    pub fn polygon(&self) -> Vec<P2> {
        self.outliner.polygon()
    }
}

/// The outline polygon of a stored stroke in page units, after its transform. Empty for an
/// unknown render profile.
pub fn outline(stroke: &Stroke, xf: Option<Affine>, width: Option<u16>) -> Vec<P2> {
    let Some(mut pipe) = Pipeline::new(&Look::of(stroke, xf, width)) else {
        return Vec::new();
    };
    for p in &stroke.points {
        pipe.push(p);
    }
    pipe.finish();
    pipe.polygon()
}

/// The filled shape of a stored stroke as path commands (see [`PathBuf::closed_smooth`]).
pub fn outline_path(stroke: &Stroke, xf: Option<Affine>, width: Option<u16>, out: &mut PathBuf) {
    out.closed_smooth(&outline(stroke, xf, width));
}

/// The points of a stroke's centre line in page units after its transform, unfiltered. Hit
/// tests, the eraser and the lasso work on these.
pub fn centre_line(stroke: &Stroke, xf: Option<Affine>) -> Vec<P2> {
    stroke
        .points
        .iter()
        .map(|p| {
            let local = P2::new(from_quanta(p.x), from_quanta(p.y));
            xf.map_or(local, |xf| xf.apply(local))
        })
        .collect()
}

/// The box around a stroke's ink in page units: its centre line grown by the largest radius
/// the tool can reach.
pub fn ink_bounds(stroke: &Stroke, xf: Option<Affine>, width: Option<u16>) -> Rect {
    let mut r = Rect::EMPTY;
    for p in centre_line(stroke, xf) {
        r.include(p);
    }
    let look = Look::of(stroke, xf, width);
    let thinning = profile(look.profile).map_or(1.0, |p| p.tool(look.tool).thinning);
    r.inflate(look.size() * (0.5 + 0.5 * thinning))
}

/// A stroke while the pen is down: it collects the samples and draws them.
#[derive(Clone, Debug)]
pub struct LiveStroke {
    stroke: Stroke,
    pipe: Pipeline,
    /// An upper bound of the stroke's encoded size so far.
    bytes: usize,
}

/// The most bytes the encoding takes before the second point: the header with a custom colour
/// and the longest `t0`, `dur` and point count, and a first point with every channel.
const HEAD_BYTES: usize = 48;

/// Where a live stroke ends: a little below [`MAX_STROKE_BYTES`], so that a piece a precise
/// erase cuts from it, with a head and end points of its own, stays below the limit as well.
const LIVE_BYTES: usize = MAX_STROKE_BYTES - 1024;

/// The bytes one more point adds to the encoding: its deltas to `last`, column by column.
fn point_bytes(c: Channels, last: &Point, p: &Point) -> usize {
    let signed = |a: i64, b: i64| uleb_len(zigzag(b - a));
    let mut n =
        signed(i64::from(last.x), i64::from(p.x)) + signed(i64::from(last.y), i64::from(p.y));
    if c.pressure {
        n += signed(i64::from(last.pressure), i64::from(p.pressure));
    }
    if c.tilt {
        n += signed(i64::from(last.tilt_x), i64::from(p.tilt_x))
            + signed(i64::from(last.tilt_y), i64::from(p.tilt_y));
    }
    if c.time {
        n += uleb_len(u64::from(p.t.saturating_sub(last.t)));
    }
    n
}

impl LiveStroke {
    /// Starts a stroke at pen-down. `t0` is the wall clock in ms since the Unix epoch. Fails
    /// for a width of 0.
    pub fn begin(
        tool: Tool,
        colour: Colour,
        width: u16,
        input: InputKind,
        pressure: bool,
        tilt: bool,
        t0: u64,
    ) -> Result<LiveStroke, EncodeError> {
        let mut stroke = Stroke::new(tool, colour, width);
        stroke.input = input;
        stroke.times_measured = true;
        stroke.channels = Channels {
            pressure,
            tilt,
            time: true,
        };
        stroke.t0 = t0;
        stroke.render_profile = RENDER_PROFILE;
        if width == 0 {
            return Err(EncodeError {
                point: None,
                kind: ErrorKind::ZeroWidth,
            });
        }
        let pipe = Pipeline::new(&Look::of(&stroke, None, None)).ok_or(EncodeError {
            point: None,
            kind: ErrorKind::RenderProfile(RENDER_PROFILE),
        })?;
        Ok(LiveStroke {
            stroke,
            pipe,
            bytes: HEAD_BYTES,
        })
    }

    /// The samples so far.
    pub fn len(&self) -> usize {
        self.stroke.points.len()
    }

    /// Whether the stroke has no sample yet.
    pub fn is_empty(&self) -> bool {
        self.stroke.points.is_empty()
    }

    /// A sample made valid for this stroke: values clamped into range, channels the stroke
    /// does not carry set to 0, the time not before `after`.
    fn clean(&self, p: &Point, after: u32, first: bool) -> Point {
        let c = self.stroke.channels;
        Point {
            x: p.x.clamp(-MAX_COORD, MAX_COORD),
            y: p.y.clamp(-MAX_COORD, MAX_COORD),
            pressure: if c.pressure {
                p.pressure.min(MAX_PRESSURE)
            } else {
                0
            },
            tilt_x: if c.tilt {
                p.tilt_x.clamp(-MAX_TILT, MAX_TILT)
            } else {
                0
            },
            tilt_y: if c.tilt {
                p.tilt_y.clamp(-MAX_TILT, MAX_TILT)
            } else {
                0
            },
            t: if first {
                0
            } else {
                p.t.clamp(after, 2 * MAX_DUR_MS)
            },
        }
    }

    /// Adds samples; `t` counts 0.5 ms from pen-down. Returns how many were taken: fewer than
    /// given once the stroke holds [`MAX_POINTS`] or its encoding would come within 1 KiB of
    /// [`MAX_STROKE_BYTES`]; the caller then ends this stroke and starts the next one. A stroke
    /// that refused a sample takes no later one either.
    pub fn push(&mut self, points: &[Point]) -> usize {
        let mut taken = 0;
        for p in points {
            if self.stroke.points.len() >= MAX_POINTS || self.bytes > LIVE_BYTES {
                break;
            }
            let last = self.stroke.points.last().copied();
            let after = last.map_or(0, |l| l.t);
            let p = self.clean(p, after, last.is_none());
            if let Some(last) = last {
                let cost = point_bytes(self.stroke.channels, &last, &p);
                if self.bytes + cost > LIVE_BYTES {
                    // Full: no smaller sample slips in after this one, the order would break.
                    self.bytes = LIVE_BYTES + 1;
                    break;
                }
                self.bytes += cost;
            }
            self.pipe.push(&p);
            self.stroke.points.push(p);
            taken += 1;
        }
        taken
    }

    /// The part of the shape that became final since the last call.
    pub fn commit(&mut self, out: &mut PathBuf) {
        self.pipe.commit(out);
    }

    /// The rest of the shape up to the pen, through `predicted` samples.
    pub fn tip(&self, predicted: &[Point], out: &mut PathBuf) {
        let after = self.stroke.points.last().map_or(0, |l| l.t);
        let first = self.stroke.points.is_empty();
        let mut last_t = after;
        let ahead: Vec<Point> = predicted
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let p = self.clean(p, last_t, first && i == 0);
                last_t = p.t;
                p
            })
            .collect();
        self.pipe.tip(&ahead, out);
    }

    /// Ends the stroke at pen-up and returns it with its encoding. Fails for a stroke without
    /// samples.
    pub fn finish(mut self) -> Result<(Stroke, Vec<u8>), EncodeError> {
        let last_t = self.stroke.points.last().map_or(0, |p| p.t);
        self.stroke.dur = last_t.div_ceil(2).min(MAX_DUR_MS);
        let bytes = encode(&self.stroke)?;
        Ok((self.stroke, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::decode;
    use crate::path::{Command, commands};
    use crate::stroke::InkId;
    use alloc::collections::BTreeSet;

    fn samples(n: usize) -> Vec<Point> {
        (0..n)
            .map(|i| Point {
                x: 2000 + (i as i32) * 25,
                y: 3000 + ((i as i32 * 37) % 90) - 45,
                pressure: 300 + ((i as u16 * 53) % 500),
                tilt_x: 0,
                tilt_y: 0,
                t: (i as u32) * 8,
            })
            .collect()
    }

    fn live(tool: Tool, pressure: bool) -> LiveStroke {
        LiveStroke::begin(
            tool,
            Colour::Ink(InkId::Ink),
            230,
            InputKind::Pen,
            pressure,
            false,
            1_765_000_000_000,
        )
        .unwrap()
    }

    fn curves(cmds: &[f32]) -> BTreeSet<([u32; 2], [u32; 2])> {
        commands(cmds)
            .unwrap()
            .into_iter()
            .filter_map(|c| match c {
                Command::Quad(a, b) => Some((a.map(f32::to_bits), b.map(f32::to_bits))),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_live_shape_is_the_stored_shape() {
        for tool in Tool::ALL {
            for pressure in [true, false] {
                let pts = samples(150);
                let mut l = live(tool, pressure);
                let mut drawn = PathBuf::new();
                for batch in pts.chunks(4) {
                    assert_eq!(l.push(batch), batch.len());
                    l.commit(&mut drawn);
                    // The tip is drawn on its own layer and thrown away.
                    let mut tip = PathBuf::new();
                    l.tip(&[], &mut tip);
                    assert!(!tip.is_empty());
                }
                let mut pipe_end = l.clone();
                pipe_end.pipe.finish();
                pipe_end.pipe.tip(&[], &mut drawn);

                let (stroke, bytes) = l.finish().unwrap();
                assert_eq!(decode(&bytes).unwrap(), stroke);
                let mut stored = PathBuf::new();
                outline_path(&decode(&bytes).unwrap(), None, None, &mut stored);
                assert_eq!(curves(&drawn.cmds), curves(&stored.cmds), "{tool:?}");
            }
        }
    }

    #[test]
    fn a_stroke_ends_before_its_encoding_passes_the_limit() {
        // The most bytes a point can take: far from the last one in every channel.
        let wild: Vec<Point> = (0..MAX_POINTS as u32)
            .map(|i| {
                let sign = if i % 2 == 0 { 1 } else { -1 };
                Point {
                    x: sign * MAX_COORD,
                    y: -sign * MAX_COORD,
                    pressure: if i % 2 == 0 { MAX_PRESSURE } else { 0 },
                    tilt_x: (sign * 90) as i8,
                    tilt_y: (-sign * 90) as i8,
                    t: i * 20_000,
                }
            })
            .collect();
        let begin = || {
            LiveStroke::begin(
                Tool::Fountain,
                Colour::Ink(InkId::Ink),
                230,
                InputKind::Pen,
                true,
                true,
                1_765_000_000_000,
            )
            .unwrap()
        };
        let mut rest = &wild[..];
        let mut strokes = 0;
        while !rest.is_empty() {
            let mut l = begin();
            let taken = l.push(rest);
            assert!(taken > 0);
            // A full stroke takes nothing more, however small the next sample is.
            if taken < rest.len() {
                assert_eq!(l.push(&rest[taken..=taken]), 0);
            }
            let (stroke, bytes) = l.finish().unwrap();
            assert_eq!(stroke.points.len(), taken);
            assert!(bytes.len() <= LIVE_BYTES, "{} bytes", bytes.len());
            // The limit is not far from what the bytes really are: nothing is split early.
            if taken < rest.len() {
                assert!(
                    bytes.len() > MAX_STROKE_BYTES - 128,
                    "{} bytes",
                    bytes.len()
                );
            }
            assert_eq!(decode(&bytes).unwrap(), stroke);
            rest = &rest[taken..];
            strokes += 1;
        }
        assert!(strokes > 1);

        // Ordinary handwriting still fills a stroke to the last point.
        let calm: Vec<Point> = (0..MAX_POINTS as i32 + 5)
            .map(|i| Point {
                x: 2000 + i * 25,
                y: 3000 + ((i * 37) % 90) - 45,
                pressure: 300 + ((i * 53) % 500) as u16,
                tilt_x: 0,
                tilt_y: 0,
                t: i as u32 * 8,
            })
            .collect();
        let mut l = live(Tool::Fountain, true);
        assert_eq!(l.push(&calm), MAX_POINTS);
        assert!(l.finish().unwrap().1.len() <= MAX_STROKE_BYTES);
    }

    #[test]
    fn samples_are_made_valid() {
        let mut l = live(Tool::Fountain, false);
        let wild = Point {
            x: i32::MAX,
            y: i32::MIN,
            pressure: 9999,
            tilt_x: 120,
            tilt_y: -120,
            t: 77,
        };
        let back = Point { t: 3, ..wild };
        assert_eq!(l.push(&[wild, wild, back]), 3);
        let (stroke, _) = l.finish().unwrap();
        assert_eq!(stroke.points[0].t, 0);
        assert_eq!(stroke.points[1].t, 77);
        assert_eq!(stroke.points[2].t, 77);
        assert_eq!(stroke.points[0].x, MAX_COORD);
        assert_eq!(stroke.points[0].y, -MAX_COORD);
        assert_eq!(stroke.points[0].pressure, 0);
        assert_eq!(stroke.points[0].tilt_x, 0);
        assert_eq!(stroke.dur, 39);
    }

    #[test]
    fn an_empty_stroke_does_not_encode() {
        assert!(live(Tool::Fountain, true).finish().is_err());
        assert!(
            LiveStroke::begin(
                Tool::Fountain,
                Colour::default(),
                0,
                InputKind::Pen,
                true,
                false,
                0
            )
            .is_err()
        );
    }

    #[test]
    fn a_stroke_stops_at_the_point_limit() {
        let mut l = live(Tool::Ballpoint, false);
        let p = Point {
            x: 1,
            y: 1,
            ..Point::default()
        };
        let many = alloc::vec![p; MAX_POINTS + 10];
        assert_eq!(l.push(&many), MAX_POINTS);
        assert_eq!(l.push(&many[..3]), 0);
        assert!(l.finish().is_ok());
    }

    #[test]
    fn a_transform_scales_the_width_and_moves_the_ink() {
        let (stroke, _) = {
            let mut l = live(Tool::Ballpoint, false);
            l.push(&samples(60));
            l.finish().unwrap()
        };
        let plain = ink_bounds(&stroke, None, None);
        let xf = Affine::scale_around(2.0, P2::new(0.0, 0.0));
        let scaled = ink_bounds(&stroke, Some(xf), None);
        assert!((scaled.x1 - scaled.x0 - 2.0 * (plain.x1 - plain.x0)).abs() < 1e-9);
        let poly = outline(&stroke, Some(xf), None);
        let bounds = poly.iter().fold(Rect::EMPTY, |mut r, p| {
            r.include(*p);
            r
        });
        assert!(bounds.x0 >= scaled.x0 - 1e-9 && bounds.x1 <= scaled.x1 + 1e-9);
        assert!(bounds.y0 >= scaled.y0 - 1e-9 && bounds.y1 <= scaled.y1 + 1e-9);
        // A width override replaces the stored width.
        let wide = ink_bounds(&stroke, None, Some(2300));
        assert!(wide.x1 - wide.x0 > plain.x1 - plain.x0 + 20.0);
    }
}
