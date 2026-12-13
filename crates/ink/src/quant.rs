//! Quantisation from input values (page units, normalised pressure, degrees, milliseconds) to the
//! integers stored in stroke format v1, and back.
//!
//! Page units: a page is 1000 units wide (an A4 page is 1414.2 units tall), as in 0.3.
//! One quantum is 0.05 units, about 0.0105 mm on A4.

use crate::stroke::{MAX_COORD, MAX_PRESSURE, MAX_TILT};

/// Width of a page in page units.
pub const PAGE_WIDTH: f64 = 1000.0;

/// Height of an A4 page in page units.
pub const A4_HEIGHT: f64 = 1414.2;

/// Quanta per page unit (1 q = 0.05 units).
pub const QUANTA_PER_UNIT: f64 = 20.0;

/// Page units to quanta, rounded half away from zero. `None` for a non-finite value or one
/// beyond ±2^24 quanta.
pub fn to_quanta(units: f64) -> Option<i32> {
    let q = libm::round(units * QUANTA_PER_UNIT);
    // NaN fails the comparison too.
    if q.abs() <= f64::from(MAX_COORD) {
        Some(q as i32)
    } else {
        None
    }
}

/// Quanta to page units.
pub fn from_quanta(q: i32) -> f64 {
    f64::from(q) / QUANTA_PER_UNIT
}

/// Normalised pressure (0 to 1) to a 10-bit level. Values outside are clamped, NaN becomes 0.
pub fn to_pressure(p: f64) -> u16 {
    if p.is_nan() {
        return 0;
    }
    libm::round(p.clamp(0.0, 1.0) * f64::from(MAX_PRESSURE)) as u16
}

/// A 10-bit pressure level to normalised pressure (0 to 1).
pub fn from_pressure(level: u16) -> f64 {
    f64::from(level.min(MAX_PRESSURE)) / f64::from(MAX_PRESSURE)
}

/// Tilt in degrees (Pointer Events `tiltX`/`tiltY`) to whole degrees, clamped to ±90.
/// NaN becomes 0.
pub fn to_tilt(degrees: f64) -> i8 {
    if degrees.is_nan() {
        return 0;
    }
    let max = f64::from(MAX_TILT);
    libm::round(degrees.clamp(-max, max)) as i8
}

/// A width in page units to the stored 0.01 units. `None` unless the result is 1 to 65,535.
pub fn to_width(units: f64) -> Option<u16> {
    let w = libm::round(units * 100.0);
    if (1.0..=f64::from(u16::MAX)).contains(&w) {
        Some(w as u16)
    } else {
        None
    }
}

/// A stored width (0.01 units) to page units.
pub fn from_width(w: u16) -> f64 {
    f64::from(w) / 100.0
}

/// Milliseconds since pen-down to the stored 0.5 ms units. `None` for a negative, non-finite or
/// too large value.
pub fn to_half_ms(ms: f64) -> Option<u32> {
    let h = libm::round(ms * 2.0);
    if (0.0..=f64::from(u32::MAX)).contains(&h) {
        Some(h as u32)
    } else {
        None
    }
}

/// Stored 0.5 ms units to milliseconds.
pub fn from_half_ms(h: u32) -> f64 {
    f64::from(h) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quanta() {
        assert_eq!(to_quanta(0.0), Some(0));
        assert_eq!(to_quanta(1.0), Some(20));
        assert_eq!(to_quanta(0.025), Some(1));
        assert_eq!(to_quanta(-0.025), Some(-1));
        assert_eq!(to_quanta(PAGE_WIDTH), Some(20_000));
        assert_eq!(to_quanta(838_860.8), Some(MAX_COORD));
        assert_eq!(to_quanta(838_861.0), None);
        assert_eq!(to_quanta(f64::NAN), None);
        assert_eq!(to_quanta(f64::INFINITY), None);
        assert_eq!(from_quanta(20), 1.0);
    }

    #[test]
    fn quanta_round_trip_within_half_a_quantum() {
        for i in -2000..2000 {
            let units = f64::from(i) * 0.0137;
            let back = from_quanta(to_quanta(units).unwrap());
            assert!((back - units).abs() <= 0.025 + 1e-9, "{units} -> {back}");
        }
    }

    #[test]
    fn pressure() {
        assert_eq!(to_pressure(0.0), 0);
        assert_eq!(to_pressure(1.0), 1023);
        assert_eq!(to_pressure(0.5), 512);
        assert_eq!(to_pressure(-1.0), 0);
        assert_eq!(to_pressure(7.0), 1023);
        assert_eq!(to_pressure(f64::NAN), 0);
        assert_eq!(from_pressure(1023), 1.0);
        for level in 0..=MAX_PRESSURE {
            assert_eq!(to_pressure(from_pressure(level)), level);
        }
    }

    #[test]
    fn tilt_width_time() {
        assert_eq!(to_tilt(45.4), 45);
        assert_eq!(to_tilt(-120.0), -90);
        assert_eq!(to_tilt(f64::NAN), 0);
        assert_eq!(to_width(2.3), Some(230));
        assert_eq!(to_width(0.001), None);
        assert_eq!(to_width(700.0), None);
        assert_eq!(from_width(230), 2.3);
        assert_eq!(to_half_ms(8.3), Some(17));
        assert_eq!(to_half_ms(-1.0), None);
        assert_eq!(from_half_ms(17), 8.5);
    }
}
