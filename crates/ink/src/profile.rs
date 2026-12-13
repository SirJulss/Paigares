//! Render profiles: the smoothing and thinning table that byte 3 of a stroke names.
//!
//! Stored strokes are raw samples; how they are smoothed and how pressure becomes width is
//! decided here. A change to any number below is a new profile: old strokes keep their look,
//! and the decoder of an older build rejects the new profile instead of drawing it wrongly.

use crate::stroke::Tool;

/// Parameters of the 1€ filter on positions, in page units and seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterParams {
    /// Cutoff in Hz for a pen at rest: lower smooths more.
    pub min_cutoff: f64,
    /// How much the cutoff rises per unit per second of speed: higher means less lag.
    pub beta: f64,
    /// Cutoff in Hz of the low-pass on the speed estimate.
    pub d_cutoff: f64,
    /// The shortest sample interval the filter assumes, in seconds.
    pub min_dt: f64,
    /// The sample interval assumed for strokes without per-point times, in seconds.
    pub nominal_dt: f64,
}

/// Parameters of the pressure curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressureParams {
    /// Raw pressure below this counts as 0.
    pub dead_zone: f64,
    /// Exponent after the dead zone; 1 is linear.
    pub gamma: f64,
    /// Weight of the newest sample in the moving average, 0 to 1.
    pub smoothing: f64,
}

/// How a stroke ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// A half disc.
    Round,
    /// A straight cut across the stroke.
    Flat,
}

/// What one tool looks like under a profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolParams {
    /// The 1€ filter.
    pub filter: FilterParams,
    /// The pressure curve.
    pub pressure: PressureParams,
    /// How strongly pressure changes the width: 0 is a constant width, 1 goes from 0 to twice
    /// the stored width.
    pub thinning: f64,
    /// Outline points closer than `width × smoothing` to the previous one are dropped.
    pub smoothing: f64,
    /// How much each new point is pulled towards the previous one before the outline is
    /// built: 0 takes the filtered point as it is.
    pub streamline: f64,
    /// Both ends of the stroke.
    pub cap: Cap,
    /// Opacity of the fill, 0 to 1. The highlighter's opacity comes from the theme instead.
    pub opacity: f64,
    /// The smallest radius, as a share of the stored width.
    pub min_radius: f64,
}

/// A render profile: one [`ToolParams`] per tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    /// The value of byte 3.
    pub id: u8,
    tools: [ToolParams; 4],
}

impl Profile {
    /// The parameters of a tool.
    pub fn tool(&self, tool: Tool) -> &ToolParams {
        &self.tools[tool.code() as usize]
    }
}

const FILTER_1: FilterParams = FilterParams {
    // A resting pen is smoothed at 1.5 Hz. At writing speed the filter is almost open: the ink
    // trails the pen by at most 1 / (2π · beta) = 0.16 units (0.03 mm). The speed estimate has to
    // follow within a few samples, because handwriting strokes last a tenth of a second.
    min_cutoff: 1.5,
    beta: 1.0,
    d_cutoff: 10.0,
    min_dt: 0.001,
    nominal_dt: 1.0 / 120.0,
};

const PRESSURE_1: PressureParams = PressureParams {
    dead_zone: 0.03,
    gamma: 1.0,
    smoothing: 0.4,
};

const PROFILE_1: Profile = Profile {
    id: 1,
    tools: [
        // Fountain pen: the width follows pressure.
        ToolParams {
            filter: FILTER_1,
            pressure: PRESSURE_1,
            thinning: 0.6,
            smoothing: 0.5,
            streamline: 0.0,
            cap: Cap::Round,
            opacity: 1.0,
            min_radius: 0.05,
        },
        // Ballpoint: nearly constant.
        ToolParams {
            filter: FILTER_1,
            pressure: PRESSURE_1,
            thinning: 0.15,
            smoothing: 0.5,
            streamline: 0.0,
            cap: Cap::Round,
            opacity: 1.0,
            min_radius: 0.05,
        },
        // Pencil: a little pressure, slightly see-through, so crossing lines darken.
        ToolParams {
            filter: FILTER_1,
            pressure: PRESSURE_1,
            thinning: 0.35,
            smoothing: 0.5,
            streamline: 0.0,
            cap: Cap::Round,
            opacity: 0.75,
            min_radius: 0.05,
        },
        // Highlighter: constant width, flat ends, drawn under the ink.
        ToolParams {
            filter: FILTER_1,
            pressure: PRESSURE_1,
            thinning: 0.0,
            smoothing: 0.15,
            streamline: 0.0,
            cap: Cap::Flat,
            opacity: 1.0,
            min_radius: 0.05,
        },
    ],
};

/// The profile for byte 3 of a stroke, or `None` for a profile this build does not know.
pub fn profile(id: u8) -> Option<&'static Profile> {
    match id {
        1 => Some(&PROFILE_1),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::RENDER_PROFILE;

    #[test]
    fn every_profile_the_codec_accepts_exists() {
        assert!(profile(0).is_none());
        for id in 1..=RENDER_PROFILE {
            assert_eq!(profile(id).unwrap().id, id);
        }
        assert!(profile(RENDER_PROFILE + 1).is_none());
    }

    #[test]
    fn profile_1_is_frozen() {
        // These numbers decide how every stored stroke looks. Changing one needs profile 2.
        let p = profile(1).unwrap();
        assert_eq!(p.tool(Tool::Fountain).thinning, 0.6);
        assert_eq!(p.tool(Tool::Ballpoint).thinning, 0.15);
        assert_eq!(p.tool(Tool::Pencil).thinning, 0.35);
        assert_eq!(p.tool(Tool::Pencil).opacity, 0.75);
        assert_eq!(p.tool(Tool::Highlighter).thinning, 0.0);
        assert_eq!(p.tool(Tool::Highlighter).cap, Cap::Flat);
        for tool in Tool::ALL {
            let t = p.tool(tool);
            assert_eq!(t.filter, FILTER_1);
            assert_eq!(t.pressure, PRESSURE_1);
            assert_eq!(t.streamline, 0.0);
        }
        assert_eq!(FILTER_1.min_cutoff, 1.5);
        assert_eq!(FILTER_1.beta, 1.0);
        assert_eq!(FILTER_1.d_cutoff, 10.0);
        assert_eq!(PRESSURE_1.dead_zone, 0.03);
    }
}
