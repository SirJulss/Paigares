//! The 1€ filter (Casiez, Roussel and Vogel, CHI 2012) on pen positions, and the pressure curve.
//!
//! Both are causal: a sample's result depends only on the samples before it. That is what lets
//! the live layer and the finished stroke share one geometry.

use crate::geom::P2;
use crate::profile::{FilterParams, PressureParams};

const TAU: f64 = core::f64::consts::TAU;

/// The smoothing factor of a first-order low-pass with cutoff `hz` at a sample interval `dt`.
fn alpha(hz: f64, dt: f64) -> f64 {
    let tau = 1.0 / (TAU * hz);
    1.0 / (1.0 + tau / dt)
}

/// A 1€ filter on a 2D position. Slow movement is smoothed (jitter), fast movement passes
/// almost unchanged (no lag).
#[derive(Clone, Copy, Debug)]
pub struct OneEuro {
    params: FilterParams,
    /// The last output, `None` before the first sample.
    last: Option<P2>,
    /// The low-passed velocity in units per second.
    velocity: P2,
}

impl OneEuro {
    /// A filter with the given parameters.
    pub fn new(params: FilterParams) -> OneEuro {
        OneEuro {
            params,
            last: None,
            velocity: P2::new(0.0, 0.0),
        }
    }

    /// Feeds a sample taken `dt` seconds after the previous one and returns the filtered
    /// position. The first sample passes unchanged. `dt` is raised to
    /// [`FilterParams::min_dt`], because pens report several samples with one timestamp.
    pub fn push(&mut self, p: P2, dt: f64) -> P2 {
        let Some(prev) = self.last else {
            self.last = Some(p);
            return p;
        };
        let dt = if dt.is_finite() {
            dt.max(self.params.min_dt)
        } else {
            self.params.min_dt
        };
        let raw_velocity = p.minus(prev).times(1.0 / dt);
        self.velocity = self
            .velocity
            .lerp(raw_velocity, alpha(self.params.d_cutoff, dt));
        let cutoff = self.params.min_cutoff + self.params.beta * self.velocity.len();
        let out = prev.lerp(p, alpha(cutoff, dt));
        self.last = Some(out);
        out
    }
}

/// The pressure curve: dead zone, gamma, then a light exponential moving average.
#[derive(Clone, Copy, Debug)]
pub struct PressureCurve {
    params: PressureParams,
    last: Option<f64>,
}

impl PressureCurve {
    /// A curve with the given parameters.
    pub fn new(params: PressureParams) -> PressureCurve {
        PressureCurve { params, last: None }
    }

    /// Maps a raw pressure (0 to 1) to the value the outline uses.
    pub fn push(&mut self, raw: f64) -> f64 {
        let p = &self.params;
        let lifted = ((raw - p.dead_zone) / (1.0 - p.dead_zone)).clamp(0.0, 1.0);
        let shaped = if p.gamma == 1.0 {
            lifted
        } else {
            libm::pow(lifted, p.gamma)
        };
        let out = match self.last {
            Some(prev) => prev + (shaped - prev) * p.smoothing,
            None => shaped,
        };
        self.last = Some(out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::profile;
    use crate::stroke::Tool;

    fn params() -> FilterParams {
        profile(1).unwrap().tool(Tool::Fountain).filter
    }

    #[test]
    fn a_still_pen_stays_where_it_is() {
        let mut f = OneEuro::new(params());
        let p = P2::new(100.0, 200.0);
        for _ in 0..50 {
            assert_eq!(f.push(p, 0.004), p);
        }
    }

    #[test]
    fn jitter_shrinks_and_fast_movement_keeps_up() {
        // ±0.1 units of jitter around a fixed point.
        let mut f = OneEuro::new(params());
        let mut worst = 0.0f64;
        for i in 0..200 {
            let wobble = if i % 2 == 0 { 0.1 } else { -0.1 };
            let out = f.push(P2::new(50.0 + wobble, 50.0), 0.004);
            if i > 20 {
                worst = worst.max((out.x - 50.0).abs());
            }
        }
        assert!(worst < 0.05, "jitter left: {worst}");

        // 400 units per second (about 84 mm/s): the ink trails by less than 0.2 units.
        let mut f = OneEuro::new(params());
        let mut lag = 0.0;
        for i in 0..200 {
            let x = f64::from(i) * 1.6;
            lag = x - f.push(P2::new(x, 0.0), 0.004).x;
        }
        assert!((0.0..0.2).contains(&lag), "lag: {lag}");

        // A short, quick stroke: 12 samples at 600 units per second end within 0.3 units.
        let mut f = OneEuro::new(params());
        let mut lag = 0.0;
        for i in 0..12 {
            let x = f64::from(i) * 5.0;
            lag = x - f.push(P2::new(x, 0.0), 1.0 / 120.0).x;
        }
        assert!((0.0..0.3).contains(&lag), "lag of a short stroke: {lag}");
    }

    #[test]
    fn the_filter_never_overshoots_a_step() {
        let mut f = OneEuro::new(params());
        f.push(P2::new(0.0, 0.0), 0.004);
        let mut last = 0.0;
        for _ in 0..500 {
            let out = f.push(P2::new(10.0, 0.0), 0.004).x;
            assert!(out >= last && out <= 10.0);
            last = out;
        }
        assert!(last > 9.99);
    }

    #[test]
    fn equal_timestamps_do_not_divide_by_zero() {
        let mut f = OneEuro::new(params());
        f.push(P2::new(0.0, 0.0), 0.0);
        let out = f.push(P2::new(1.0, 1.0), 0.0);
        assert!(out.x.is_finite() && out.y.is_finite());
        let out = f.push(P2::new(2.0, 2.0), f64::NAN);
        assert!(out.x.is_finite() && out.y.is_finite());
    }

    #[test]
    fn pressure_curve_ends_and_smoothing() {
        let p = profile(1).unwrap().tool(Tool::Fountain).pressure;
        let mut c = PressureCurve::new(p);
        assert_eq!(c.push(0.0), 0.0);
        let mut c = PressureCurve::new(p);
        assert_eq!(c.push(1.0), 1.0);
        // A jump is followed, not copied.
        let second = c.push(0.0);
        assert!(second > 0.0 && second < 1.0);
        // Below the dead zone counts as no pressure.
        let mut c = PressureCurve::new(p);
        assert_eq!(c.push(p.dead_zone / 2.0), 0.0);
    }
}
