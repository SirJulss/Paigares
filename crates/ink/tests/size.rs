//! Size check for stroke format v1 on a realistic synthetic stroke. The plan budgets a header of
//! 20-28 bytes plus 4-6 bytes per point (0.3 stored 19.9 bytes per point as JSON), and SP-LORO
//! requires at most 6 bytes per point. Run with `--nocapture` to see the numbers.

use paigares_ink::quant::{QUANTA_PER_UNIT, to_half_ms, to_pressure, to_quanta, to_tilt};
use paigares_ink::{Channels, Colour, InkId, InputKind, Point, Stroke, Tool, decode, encode};

/// A small deterministic PRNG (xorshift64*), so the test needs no extra crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (v >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in [-1, 1).
    fn signed(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

/// A cursive word about 25 mm long and 4 mm high on A4, written at 120 Hz with the usual timing
/// jitter, sensor noise and a pressure curve that rises, wavers and falls off at pen-up.
fn realistic_stroke(with_tilt: bool) -> Stroke {
    const MM: f64 = 1000.0 / 210.0; // page units per mm on A4
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let n = 140;
    let (x0, y0) = (180.0, 420.0);
    let mut t_ms = 0.0;
    let mut points = Vec::with_capacity(n);
    for i in 0..n {
        let s = i as f64 / (n - 1) as f64;
        // Loops of a cursive "elle", drifting right.
        let phase = s * 6.0 * std::f64::consts::TAU;
        let x = x0 + 25.0 * MM * s + 1.6 * MM * phase.sin() + 0.02 * rng.signed();
        let y = y0 - 2.0 * MM * (1.0 - phase.cos()) + 0.02 * rng.signed();
        let pressure = (0.55 + 0.25 * (s * 3.0).sin() + 0.02 * rng.signed()) * (1.0 - s.powi(8));
        points.push(Point {
            x: to_quanta(x).unwrap(),
            y: to_quanta(y).unwrap(),
            pressure: to_pressure(pressure),
            tilt_x: if with_tilt {
                to_tilt(32.0 + 3.0 * s + rng.signed())
            } else {
                0
            },
            tilt_y: if with_tilt {
                to_tilt(-18.0 + 2.0 * s + rng.signed())
            } else {
                0
            },
            t: to_half_ms(t_ms).unwrap(),
        });
        // 120 Hz with jitter: 7.5 to 9.2 ms between samples.
        t_ms += 8.33 + 0.85 * rng.signed();
    }
    let last_t = points.last().unwrap().t;
    let mut stroke = Stroke::new(Tool::Fountain, Colour::Ink(InkId::Ink), 230);
    stroke.input = InputKind::Pen;
    stroke.times_measured = true;
    stroke.clock_corrected = true;
    stroke.channels = Channels {
        pressure: true,
        tilt: with_tilt,
        time: true,
    };
    stroke.t0 = 1_797_400_000_000; // December 2026
    stroke.dur = last_t.div_ceil(2);
    stroke.points = points;
    stroke
}

/// Bytes of the header including the first point, and bytes per further point.
fn measure(stroke: &Stroke) -> (usize, usize, f64) {
    let total = encode(stroke).unwrap().len();
    let mut first = stroke.clone();
    first.points.truncate(1);
    first.dur = 0;
    let header = encode(&first).unwrap().len();
    let per_point = (total - header) as f64 / (stroke.points.len() - 1) as f64;
    (header, total, per_point)
}

#[test]
fn bytes_per_point_on_a_realistic_stroke() {
    let plain = realistic_stroke(false);
    assert_eq!(decode(&encode(&plain).unwrap()).unwrap(), plain);
    let (header, total, per_point) = measure(&plain);
    println!(
        "stroke v1, pressure + time: {} points, header {header} B, total {total} B, \
         {per_point:.2} B per point ({:.2} B per point including the header; 0.3 JSON: 19.9)",
        plain.points.len(),
        total as f64 / plain.points.len() as f64,
    );
    assert!((20..=28).contains(&header), "header {header} B");
    assert!(per_point <= 6.0, "{per_point:.2} B per point, budget 6");

    let tilted = realistic_stroke(true);
    let (header, total, per_point) = measure(&tilted);
    println!(
        "stroke v1, pressure + tilt + time: header {header} B, total {total} B, \
         {per_point:.2} B per point"
    );
    assert!(per_point <= 8.0, "{per_point:.2} B per point with tilt");
}

#[test]
fn quantum_is_about_a_hundredth_of_a_millimetre() {
    let mm_per_quantum = 210.0 / 1000.0 / QUANTA_PER_UNIT;
    assert!((mm_per_quantum - 0.0105).abs() < 1e-9);
}
