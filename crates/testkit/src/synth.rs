//! Synthetic handwriting: cursive-like strokes with pressure and per-point times, valid by
//! construction. Good for size checks, sync tests and fixtures; real glyphs come with the
//! Hershey port.

use paigares_ink::quant::{to_half_ms, to_pressure, to_quanta};
use paigares_ink::{Channels, Colour, InkId, InputKind, MAX_DUR_MS, Point, Stroke, Tool};
use paigares_model::wire::InkRecord;
use paigares_model::{Id, IdGenerator, StrokeId};

use crate::Rng;

/// Page units per millimetre on A4 (the page is 1000 units wide, A4 is 210 mm).
pub const UNITS_PER_MM: f64 = 1000.0 / 210.0;

/// One handwritten-looking stroke starting near (`x`, `y`) in page units at `t0` ms, about
/// `len_mm` long, sampled at 120 Hz.
pub fn stroke(rng: &mut Rng, x: f64, y: f64, len_mm: f64, t0: u64) -> Stroke {
    let samples = ((len_mm * 4.0) as usize).clamp(2, 4_000);
    let loops = rng.range(1.0, 5.0);
    let height = rng.range(1.5, 3.0) * UNITS_PER_MM;
    let mut points = Vec::with_capacity(samples);
    let mut t_ms = 0.0;
    for i in 0..samples {
        let s = i as f64 / (samples - 1) as f64;
        let phase = s * loops * std::f64::consts::TAU;
        let px = x + len_mm * UNITS_PER_MM * s + 0.4 * height * phase.sin();
        let py = y - 0.5 * height * (1.0 - phase.cos());
        let pressure =
            (0.45 + 0.3 * (s * 3.1).sin() + 0.03 * rng.range(-1.0, 1.0)) * (1.0 - s.powi(6));
        points.push(Point {
            // Fixtures stay on the page, so the coordinates are always in range.
            x: to_quanta(px).unwrap_or_default(),
            y: to_quanta(py).unwrap_or_default(),
            pressure: to_pressure(pressure),
            t: to_half_ms(t_ms).unwrap_or_default(),
            ..Point::default()
        });
        t_ms += rng.range(7.5, 9.2);
    }
    let last = points.last().map_or(0, |p| p.t);
    let mut stroke = Stroke::new(Tool::Fountain, Colour::Ink(InkId::Ink), 230);
    stroke.input = InputKind::Synthetic;
    stroke.times_measured = true;
    stroke.channels = Channels {
        pressure: true,
        tilt: false,
        time: true,
    };
    stroke.t0 = t0;
    stroke.dur = last.div_ceil(2).min(MAX_DUR_MS);
    stroke.points = points;
    stroke
}

/// A line of `words` strokes written left to right from (`x`, `y`), with fresh UUIDv7 ids.
pub fn line(
    rng: &mut Rng,
    ids: &mut IdGenerator,
    x: f64,
    y: f64,
    words: usize,
    t0: u64,
) -> Vec<(StrokeId, Stroke)> {
    let mut out = Vec::with_capacity(words);
    let (mut x, mut t) = (x, t0);
    for _ in 0..words {
        let len = rng.range(6.0, 25.0);
        let s = stroke(rng, x, y, len, t);
        let id = StrokeId(ids.next(t, rng.id_bytes()));
        x += (len + rng.range(2.0, 5.0)) * UNITS_PER_MM;
        t = s.end_ms() + 250;
        out.push((id, s));
    }
    out
}

/// A page of handwriting as ink batch records: `lines` lines of `words` strokes each, from the
/// top margin down, 8 mm apart. With 22 lines of 9 words this is a well-filled A4 page of about
/// 200 strokes and 50 KiB.
pub fn page(
    rng: &mut Rng,
    ids: &mut IdGenerator,
    lines: usize,
    words: usize,
    t0: u64,
) -> Vec<InkRecord> {
    let mut out = Vec::with_capacity(lines * words);
    let mut t = t0;
    for row in 0..lines {
        let y = (25.0 + 8.0 * row as f64) * UNITS_PER_MM;
        for (id, stroke) in line(rng, ids, 20.0 * UNITS_PER_MM, y, words, t) {
            t = stroke.end_ms() + 250;
            // Valid by construction, so encoding cannot fail.
            if let Ok(bytes) = paigares_ink::encode(&stroke) {
                out.push(InkRecord::new(id, bytes));
            }
        }
        t += 1_500;
    }
    out
}

/// A fixed id for fixtures that must not change between runs.
pub fn fixed_id(n: u64) -> Id {
    Id::v7(1_797_400_000_000 + n, [0; 10])
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::{decode, encode};

    #[test]
    fn synthetic_strokes_are_valid_and_compact() {
        let mut rng = Rng::new(1);
        let mut ids = IdGenerator::new();
        let strokes = line(&mut rng, &mut ids, 80.0, 300.0, 8, 1_797_400_000_000);
        assert_eq!(strokes.len(), 8);
        let mut last_id = None;
        for (id, s) in &strokes {
            let bytes = encode(s).unwrap();
            assert_eq!(&decode(&bytes).unwrap(), s);
            assert!(
                bytes.len() <= 28 + 6 * s.points.len(),
                "{} bytes",
                bytes.len()
            );
            assert!(last_id.is_none_or(|last| *id > last));
            last_id = Some(*id);
        }
    }

    #[test]
    fn a_synthetic_page_is_a_valid_ink_batch() {
        use paigares_model::DocId;
        use paigares_model::wire::InkBatch;
        let mut rng = Rng::new(3);
        let mut ids = IdGenerator::new();
        let records = page(&mut rng, &mut ids, 22, 9, 1_797_400_000_000);
        assert_eq!(records.len(), 198);
        let batch = InkBatch {
            page: DocId(fixed_id(1)),
            rev: 0,
            records,
        };
        let bytes = batch.encode();
        assert!(bytes.len() < 80 * 1024, "{} bytes", bytes.len());
        let back = InkBatch::decode(&bytes).unwrap();
        assert!(back.check_request(batch.page).is_ok());
        assert!(back.records.iter().all(|r| decode(&r.stroke).is_ok()));
    }
}
