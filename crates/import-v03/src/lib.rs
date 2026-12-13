//! # paigares-import-v03
//!
//! Brings notebooks from Paigares 0.3 into 1.0 without ever changing 0.3 (plan "Übernahme aus
//! 0.3", architecture §15). It reads `~/Paigares/<slug>/` with its trash (`.trash`,
//! `.papierkorb`, `.geloescht`) or the data directory of a 0.3 hub. It runs as
//! `paigares import-v03 <dir>` and as a row in the app's empty library.
//!
//! - **Ids are deterministic** ([`ids`]): UUIDv8 from BLAKE3 over slug, page id and stroke id, and
//!   fixed keys for the library entry and the "Importiert" section. Importing on two devices
//!   gives the same documents, and re-importing changes nothing.
//! - **Strokes** ([`stroke_from_v03`]): `[x, y, p]` points become format v1 strokes with duration
//!   0, no per-point time and the "times measured" flag off. Hex colours map to the nearest ink
//!   id; teal stays ink 6 ([`colour`]).
//! - **Readings:** 0.3 `results` and `overrides` become hints that fill the matching region
//!   without a model (M3).
//! - **Acceptance:** stroke counts in M2, readings in M3, the owner's full data in M8.

pub mod colour;
pub mod ids;

use paigares_ink::quant::{to_pressure, to_quanta, to_width};
use paigares_ink::{InputKind, MAX_POINTS, Point, Stroke};
use paigares_model::StrokeId;

/// A 0.3 stroke as stored in `pages/*.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct V03Stroke<'a> {
    /// `id`: the 0.3 stroke id; negative ids are the content hashes 0.3 gave strokes without one.
    pub id: i64,
    /// `[x, y, pressure]` in 0.3 page units (the page is 1000 wide) and pressure 0-1.
    pub points: &'a [[f64; 3]],
    /// `t`: ms since the Unix epoch when the stroke was written.
    pub t: u64,
    /// `tool`: `None`/`"pen"`, `"ball"`, `"pencil"` or `"marker"`.
    pub tool: Option<&'a str>,
    /// `color`: `"#rrggbb"`, or `None` for the tool's own ink.
    pub color: Option<&'a str>,
    /// `width` in page units, or `None` for the tool's default.
    pub width: Option<f64>,
}

/// Why a 0.3 stroke could not be converted. The import report lists these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The stroke has no points.
    Empty,
    /// A coordinate is not a finite number within the page range.
    Coordinate,
}

/// Converts a 0.3 stroke on page `page` of notebook `slug`. Longer strokes than format v1 allows
/// are split, so this returns one or more strokes, each with its own deterministic id
/// ([`ids::stroke`] with the part's index): no part overwrites another (invariant I4).
pub fn stroke_from_v03(
    slug: &str,
    page: &str,
    v03: &V03Stroke<'_>,
) -> Result<Vec<(StrokeId, Stroke)>, SkipReason> {
    if v03.points.is_empty() {
        return Err(SkipReason::Empty);
    }
    let tool = colour::tool(v03.tool);
    let colour = colour::colour(tool, v03.color);
    let width = v03
        .width
        .and_then(to_width)
        .unwrap_or_else(|| colour::default_width(tool));
    let points = v03
        .points
        .iter()
        .map(|&[x, y, p]| {
            Ok(Point {
                x: to_quanta(x).ok_or(SkipReason::Coordinate)?,
                y: to_quanta(y).ok_or(SkipReason::Coordinate)?,
                pressure: to_pressure(p),
                ..Point::default()
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(points
        .chunks(MAX_POINTS)
        .zip(0u32..)
        .map(|(chunk, part)| {
            let mut s = Stroke::new(tool, colour, width);
            s.input = InputKind::Pen;
            s.channels.pressure = true;
            s.t0 = v03.t.min(paigares_ink::MAX_T0_MS);
            s.points = chunk.to_vec();
            (ids::stroke(slug, page, v03.id, part), s)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, InkId, Tool, decode, encode};

    #[test]
    fn converts_a_0_3_stroke() {
        let points = [[100.0, 200.0, 0.5], [101.5, 202.25, 0.75]];
        let v03 = V03Stroke {
            id: 17,
            points: &points,
            t: 1_765_000_000_000,
            tool: None,
            color: Some("#0f8a96"),
            width: Some(2.3),
        };
        let strokes = stroke_from_v03("thi", "p1", &v03).unwrap();
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].0, ids::stroke("thi", "p1", 17, 0));
        let s = &strokes[0].1;
        assert_eq!(s.tool, Tool::Fountain);
        assert_eq!(s.colour, Colour::Ink(InkId::Teal));
        assert_eq!(s.width, 230);
        assert_eq!(s.dur, 0);
        assert!(!s.times_measured);
        assert_eq!(s.points[1].x, 2030);
        assert_eq!(s.points[1].y, 4045);
        assert_eq!(s.points[1].pressure, 767);
        assert_eq!(&decode(&encode(s).unwrap()).unwrap(), s);
    }

    #[test]
    fn splits_long_strokes_and_skips_broken_ones() {
        let long: Vec<[f64; 3]> = (0..MAX_POINTS + 10)
            .map(|i| [i as f64 * 0.01, 5.0, 0.5])
            .collect();
        let v03 = V03Stroke {
            id: -42,
            points: &long,
            t: 0,
            tool: Some("ball"),
            color: None,
            width: None,
        };
        let strokes = stroke_from_v03("thi", "p1", &v03).unwrap();
        assert_eq!(strokes.len(), 2);
        assert_eq!(strokes[0].1.points.len(), MAX_POINTS);
        assert_eq!(strokes[1].1.points.len(), 10);
        assert_eq!(
            stroke_from_v03(
                "thi",
                "p1",
                &V03Stroke {
                    points: &[],
                    ..v03.clone()
                }
            ),
            Err(SkipReason::Empty)
        );
        let nan = [[f64::NAN, 1.0, 0.5]];
        assert_eq!(
            stroke_from_v03(
                "thi",
                "p1",
                &V03Stroke {
                    points: &nan,
                    ..v03
                }
            ),
            Err(SkipReason::Coordinate)
        );
    }

    /// Regression: the parts of a split stroke shared one id, so all but one were lost in the
    /// page's ink map (invariant I4, "Import mit gleichen Zahlen").
    #[test]
    fn the_parts_of_a_split_stroke_have_distinct_stable_ids() {
        let long: Vec<[f64; 3]> = (0..65_545)
            .map(|i| [f64::from(i) * 0.01, 5.0, 0.5])
            .collect();
        let v03 = V03Stroke {
            id: 3,
            points: &long,
            t: 1_765_000_000_000,
            tool: None,
            color: None,
            width: None,
        };
        let first = stroke_from_v03("thi", "p1", &v03).unwrap();
        let again = stroke_from_v03("thi", "p1", &v03).unwrap();
        let ids: Vec<StrokeId> = first.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert_eq!(ids, again.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        let points: usize = first.iter().map(|(_, s)| s.points.len()).sum();
        assert_eq!(points, 65_545);
    }
}
