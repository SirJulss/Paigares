//! # paigares-import-v03
//!
//! Brings notebooks from Paigares 0.3 into 1.0 without ever changing 0.3 (plan "Übernahme aus
//! 0.3", architecture §15, ADR-0029). It reads `~/Paigares/<slug>/` with its trash (`.trash`,
//! `.papierkorb`, `pages/.deleted`, `pages/.geloescht`) or the data directory of a 0.3 hub. The
//! core runs it as the command `import.legacy`; `paigares import-v03 <dir>` calls that command.
//!
//! - [`source`] reads the 0.3 folder, keeping every broken part as a problem with its position.
//! - [`plan`] maps it to 1.0: one course per notebook with one lecture holding the pages in
//!   0.3's order, pages and strokes with deterministic ids ([`ids`]), PDF backgrounds as blobs.
//!   Strokes ([`convert_stroke`]): `[x, y, p]` points become format v1 strokes with duration 0,
//!   no per-point time and the "times measured" flag off; hex colours map to the nearest ink id,
//!   teal stays ink 6 ([`colour`]).
//! - [`verify`] compares the result with the 0.3 data: counts and order, every point within
//!   the quantisation, tool, colour and width, backgrounds, and an image of every page drawn
//!   from both sides by the same rasteriser ([`raster`]).
//! - [`synth`] writes synthetic 0.3 folders for the tests (never real notes).
//! - **Readings:** 0.3 `results` and `overrides` become hints that fill the matching region
//!   without a model (M3).

pub mod colour;
pub mod ids;
pub mod plan;
pub mod raster;
pub mod source;
pub mod synth;
pub mod verify;

use paigares_ink::quant::{to_pressure, to_quanta, to_width};
use paigares_ink::{InputKind, MAX_POINTS, Point, Stroke};
use paigares_model::import::DeviationKind;

/// A converted 0.3 stroke: one v1 stroke per part (more than one for a stroke longer than
/// [`MAX_POINTS`]), and the mapping's documented changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Converted {
    /// The parts in order.
    pub parts: Vec<Stroke>,
    /// What the mapping changed (severity info).
    pub notes: Vec<DeviationKind>,
}

/// Converts a 0.3 stroke, or names why it cannot be (severity source).
pub fn convert_stroke(v03: &source::Stroke) -> Result<Converted, DeviationKind> {
    if v03.pts.is_empty() {
        return Err(DeviationKind::StrokeEmpty);
    }
    let mut notes = Vec::new();
    let tool = colour::tool(v03.tool.as_deref());
    let colour = colour::colour(tool, v03.color.as_deref());
    if !colour::exact(tool, v03.color.as_deref()) {
        notes.push(DeviationKind::ColourApproximated);
    }
    let width = match v03.width {
        None => colour::default_width(tool),
        Some(w) => to_width(w).unwrap_or_else(|| {
            notes.push(DeviationKind::WidthDefault);
            colour::default_width(tool)
        }),
    };
    let points = v03
        .pts
        .iter()
        .map(|&[x, y, p]| {
            Ok(Point {
                x: to_quanta(x).ok_or(DeviationKind::StrokeCoordinate)?,
                y: to_quanta(y).ok_or(DeviationKind::StrokeCoordinate)?,
                pressure: to_pressure(p),
                ..Point::default()
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if points.len() > MAX_POINTS {
        notes.push(DeviationKind::StrokeSplit);
    }
    let parts = points
        .chunks(MAX_POINTS)
        .map(|chunk| {
            let mut s = Stroke::new(tool, colour, width);
            s.input = InputKind::Pen;
            s.channels.pressure = true;
            s.t0 = v03.t.min(paigares_ink::MAX_T0_MS);
            s.points = chunk.to_vec();
            s
        })
        .collect();
    Ok(Converted { parts, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{Colour, InkId, Tool, decode, encode};

    fn stroke(pts: Vec<[f64; 3]>) -> source::Stroke {
        source::Stroke {
            id: 17,
            pts,
            t: 1_765_000_000_000,
            tool: None,
            color: Some("#0f8a96".into()),
            width: Some(2.3),
        }
    }

    #[test]
    fn converts_a_0_3_stroke() {
        let c = convert_stroke(&stroke(vec![[100.0, 200.0, 0.5], [101.5, 202.25, 0.75]])).unwrap();
        assert_eq!(c.parts.len(), 1);
        assert!(c.notes.is_empty());
        let s = &c.parts[0];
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
    fn splits_long_strokes_and_names_broken_ones() {
        let long: Vec<[f64; 3]> = (0..MAX_POINTS + 10)
            .map(|i| [i as f64 * 0.01, 5.0, 0.5])
            .collect();
        let c = convert_stroke(&stroke(long)).unwrap();
        assert_eq!(c.parts.len(), 2);
        assert_eq!(c.parts[0].points.len(), MAX_POINTS);
        assert_eq!(c.parts[1].points.len(), 10);
        assert_eq!(c.notes, vec![DeviationKind::StrokeSplit]);
        assert_eq!(
            convert_stroke(&stroke(vec![])),
            Err(DeviationKind::StrokeEmpty)
        );
        assert_eq!(
            convert_stroke(&stroke(vec![[f64::NAN, 1.0, 0.5]])),
            Err(DeviationKind::StrokeCoordinate)
        );
        assert_eq!(
            convert_stroke(&stroke(vec![[1e9, 1.0, 0.5]])),
            Err(DeviationKind::StrokeCoordinate)
        );
    }

    #[test]
    fn colours_and_widths_outside_0_3_are_noted() {
        let mut s = stroke(vec![[1.0, 1.0, 0.5]]);
        s.color = Some("#000000".into());
        s.width = Some(0.0);
        let c = convert_stroke(&s).unwrap();
        assert_eq!(c.parts[0].colour, Colour::Ink(InkId::Ink));
        assert_eq!(c.parts[0].width, 230);
        assert_eq!(
            c.notes,
            vec![
                DeviationKind::ColourApproximated,
                DeviationKind::WidthDefault
            ]
        );
    }
}
