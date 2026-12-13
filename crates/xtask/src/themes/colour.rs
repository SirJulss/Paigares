//! Colour maths for the theme resolver.
//!
//! - WCAG 2 relative luminance and contrast ratio, with the exact WCAG coefficients.
//! - OKLab and OKLCH through the `palette` crate, plus a lightness shift that keeps hue and as much
//!   chroma as sRGB allows.
//! - Mixing in gamma-encoded sRGB (what a browser or canvas does with an alpha colour over an opaque
//!   one) and the multiply blend used for highlighters on light paper.
//! - Colour-vision-deficiency simulation with the Machado, Oliveira and Fernandes (2009) matrices at
//!   severity 1.0, applied to linear sRGB, and colour distance as OKLab ΔE × 100.

use palette::convert::FromColorUnclamped;
use palette::{LinSrgb, Oklab, Oklch, Srgb};

/// An opaque 8-bit sRGB colour. Every colour token resolves to one of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const BLACK: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };
    pub const WHITE: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };

    /// Parses `#rrggbb` (either case). Anything else is `None`.
    pub fn parse(text: &str) -> Option<Rgb8> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Rgb8 {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
        })
    }

    /// Lower-case `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    fn channels(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    fn from_channels(c: [u8; 3]) -> Rgb8 {
        Rgb8 {
            r: c[0],
            g: c[1],
            b: c[2],
        }
    }

    /// Linear-light sRGB components in 0..=1.
    pub fn linear(self) -> [f64; 3] {
        self.channels()
            .map(|c| srgb_to_linear(f64::from(c) / 255.0))
    }
}

/// The sRGB transfer function, encoded to linear (IEC 61966-2-1, threshold 0.04045 as in WCAG 2.2).
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Rounds a 0..=255 channel value half up, as the resolver does everywhere.
fn channel(x: f64) -> u8 {
    // The clamp keeps the value in 0..=255, so the cast cannot truncate.
    (x + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// WCAG 2 relative luminance Y.
pub fn relative_luminance(c: Rgb8) -> f64 {
    let [r, g, b] = c.linear();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG 2 contrast ratio, 1.0 to 21.0, symmetric in its arguments.
pub fn contrast(a: Rgb8, b: Rgb8) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn lin_srgb(c: Rgb8) -> LinSrgb<f64> {
    Srgb::new(
        f64::from(c.r) / 255.0,
        f64::from(c.g) / 255.0,
        f64::from(c.b) / 255.0,
    )
    .into_linear()
}

fn oklab_of_linear(rgb: [f64; 3]) -> Oklab<f64> {
    Oklab::from_color_unclamped(LinSrgb::new(rgb[0], rgb[1], rgb[2]))
}

/// OKLab coordinates of a colour.
pub fn oklab(c: Rgb8) -> Oklab<f64> {
    Oklab::from_color_unclamped(lin_srgb(c))
}

/// OKLCH coordinates of a colour.
pub fn oklch(c: Rgb8) -> Oklch<f64> {
    Oklch::from_color_unclamped(oklab(c))
}

/// OKLab lightness L in 0..=1, the quantity the resolver shifts and logs as ΔL.
pub fn lightness(c: Rgb8) -> f64 {
    oklab(c).l
}

fn in_gamut(rgb: LinSrgb<f64>) -> bool {
    const EPS: f64 = 1e-9;
    [rgb.red, rgb.green, rgb.blue]
        .iter()
        .all(|v| (-EPS..=1.0 + EPS).contains(v))
}

fn quantise(rgb: LinSrgb<f64>) -> Rgb8 {
    let s: Srgb<f64> = Srgb::from_linear(LinSrgb::new(
        rgb.red.clamp(0.0, 1.0),
        rgb.green.clamp(0.0, 1.0),
        rgb.blue.clamp(0.0, 1.0),
    ));
    Rgb8::from_channels([s.red, s.green, s.blue].map(|v| channel(v * 255.0)))
}

/// The colour with OKLCH lightness `l` and the hue of `c`. Chroma stays as it is when the result fits
/// into sRGB; otherwise it is reduced by bisection until it does, so lightness and hue never move.
pub fn with_lightness(c: Rgb8, l: f64) -> Rgb8 {
    let lch = oklch(c);
    let l = l.clamp(0.0, 1.0);
    let at = |chroma: f64| LinSrgb::from_color_unclamped(Oklch::new(l, chroma, lch.hue));
    let full = at(lch.chroma);
    if in_gamut(full) {
        return quantise(full);
    }
    let (mut lo, mut hi) = (0.0_f64, lch.chroma);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if in_gamut(at(mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    quantise(at(lo))
}

/// `a` and `b` mixed in gamma-encoded sRGB; `t` is the share of `b` (b at opacity t over a).
pub fn mix(a: Rgb8, b: Rgb8, t: f64) -> Rgb8 {
    let (ca, cb) = (a.channels(), b.channels());
    let mut out = [0u8; 3];
    for i in 0..3 {
        out[i] = channel(f64::from(ca[i]) * (1.0 - t) + f64::from(cb[i]) * t);
    }
    Rgb8::from_channels(out)
}

/// A highlighter band on light paper: `colour` drawn with `multiply` at opacity `alpha` over
/// `paper`, blended in gamma-encoded sRGB like a 2D canvas does.
pub fn multiply(paper: Rgb8, colour: Rgb8, alpha: f64) -> Rgb8 {
    let (p, c) = (paper.channels(), colour.channels());
    let mut out = [0u8; 3];
    for i in 0..3 {
        out[i] = channel(f64::from(p[i]) * (1.0 - alpha + alpha * f64::from(c[i]) / 255.0));
    }
    Rgb8::from_channels(out)
}

/// Kinds of vision for the colour-blindness check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vision {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl Vision {
    /// Normal vision and the three deficiencies the gate checks.
    pub const ALL: [Vision; 4] = [
        Vision::Normal,
        Vision::Protanopia,
        Vision::Deuteranopia,
        Vision::Tritanopia,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Vision::Normal => "normal vision",
            Vision::Protanopia => "protanopia",
            Vision::Deuteranopia => "deuteranopia",
            Vision::Tritanopia => "tritanopia",
        }
    }

    /// Machado, Oliveira and Fernandes 2009, "A Physiologically-based Model for Simulation of Color
    /// Vision Deficiency", matrices for severity 1.0 (applied to linear RGB).
    fn matrix(self) -> Option<[[f64; 3]; 3]> {
        match self {
            Vision::Normal => None,
            Vision::Protanopia => Some([
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ]),
            Vision::Deuteranopia => Some([
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_820, 0.042_940, 0.968_881],
            ]),
            Vision::Tritanopia => Some([
                [1.255_528, -0.076_749, -0.178_779],
                [-0.078_411, 0.930_809, 0.147_602],
                [0.004_733, 0.691_367, 0.303_900],
            ]),
        }
    }
}

/// Linear RGB of `c` as seen with `vision`, clamped to 0..=1.
pub fn simulate(c: Rgb8, vision: Vision) -> [f64; 3] {
    let rgb = c.linear();
    match vision.matrix() {
        None => rgb,
        Some(m) => {
            let mut out = [0.0; 3];
            for (o, row) in out.iter_mut().zip(m.iter()) {
                *o = (row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]).clamp(0.0, 1.0);
            }
            out
        }
    }
}

/// Distance of two colours as seen with `vision`: Euclidean OKLab distance × 100.
pub fn delta_e(a: Rgb8, b: Rgb8, vision: Vision) -> f64 {
    let (x, y) = (
        oklab_of_linear(simulate(a, vision)),
        oklab_of_linear(simulate(b, vision)),
    );
    100.0 * ((x.l - y.l).powi(2) + (x.a - y.a).powi(2) + (x.b - y.b).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hex: &str) -> Rgb8 {
        Rgb8::parse(hex).unwrap()
    }

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn parses_and_prints_hex() {
        assert_eq!(
            c("#1D2433"),
            Rgb8 {
                r: 0x1d,
                g: 0x24,
                b: 0x33
            }
        );
        assert_eq!(c("#1d2433").hex(), "#1d2433");
        for bad in ["1d2433", "#1d243", "#1d24333", "#1g2433", "", "#"] {
            assert_eq!(Rgb8::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn wcag_luminance_and_contrast_match_known_values() {
        assert!(close(relative_luminance(Rgb8::WHITE), 1.0, 1e-12));
        assert!(close(relative_luminance(Rgb8::BLACK), 0.0, 1e-12));
        assert!(close(relative_luminance(c("#808080")), 0.215_860_5, 1e-6));
        assert!(close(contrast(Rgb8::BLACK, Rgb8::WHITE), 21.0, 1e-9));
        assert!(close(contrast(Rgb8::WHITE, Rgb8::BLACK), 21.0, 1e-9));
        assert!(close(contrast(c("#336699"), c("#336699")), 1.0, 1e-12));
        // The usual examples: #767676 is the lightest grey that passes 4.5:1 on white, #777777 fails.
        assert!(close(contrast(c("#767676"), Rgb8::WHITE), 4.54, 0.005));
        assert!(close(contrast(c("#777777"), Rgb8::WHITE), 4.48, 0.005));
        // House theme values from ux-design §8.4: accent on white 5.83, border-strong 3.09.
        assert!(close(contrast(c("#2f6f6a"), Rgb8::WHITE), 5.83, 0.005));
        assert!(close(contrast(c("#6b7280"), c("#25272c")), 3.09, 0.01));
    }

    #[test]
    fn oklab_matches_the_reference_values() {
        // Björn Ottosson's reference conversions for the sRGB primaries.
        let w = oklab(Rgb8::WHITE);
        assert!(close(w.l, 1.0, 1e-4) && close(w.a, 0.0, 1e-4) && close(w.b, 0.0, 1e-4));
        let r = oklab(c("#ff0000"));
        assert!(
            close(r.l, 0.627_955, 1e-4)
                && close(r.a, 0.224_863, 1e-4)
                && close(r.b, 0.125_846, 1e-4)
        );
        let g = oklab(c("#00ff00"));
        assert!(
            close(g.l, 0.866_440, 1e-4)
                && close(g.a, -0.233_888, 1e-4)
                && close(g.b, 0.179_498, 1e-4)
        );
        let b = oklab(c("#0000ff"));
        assert!(
            close(b.l, 0.452_014, 1e-4)
                && close(b.a, -0.032_457, 1e-4)
                && close(b.b, -0.311_528, 1e-4)
        );
        let lch = oklch(c("#ff0000"));
        assert!(close(lch.chroma, 0.257_683, 1e-4));
        assert!(close(lch.hue.into_degrees(), 29.234, 0.01));
        assert!(close(lightness(Rgb8::BLACK), 0.0, 1e-9));
    }

    #[test]
    fn lightness_shift_keeps_hue_and_round_trips() {
        for hex in [
            "#8839ef", "#df8e1d", "#1d2433", "#5fb3a9", "#ffffff", "#000000", "#ff0000",
        ] {
            let col = c(hex);
            let back = with_lightness(col, lightness(col));
            assert_eq!(back, col, "{hex} round trip");
        }
        let base = c("#8839ef");
        let darker = with_lightness(base, lightness(base) - 0.05);
        assert!(close(lightness(darker), lightness(base) - 0.05, 0.003));
        let (h0, h1) = (
            oklch(base).hue.into_degrees(),
            oklch(darker).hue.into_degrees(),
        );
        assert!(close(h0, h1, 1.0), "hue {h0} -> {h1}");
        // Far out of gamut: chroma gives way, lightness stays.
        let pale = with_lightness(c("#ff0000"), 0.95);
        assert!(close(lightness(pale), 0.95, 0.003));
    }

    #[test]
    fn mixing_and_multiply_reproduce_the_documented_house_values() {
        // accent-soft = accent at 14 % over surface (ux-design §8.4).
        assert_eq!(mix(c("#fbfbfa"), c("#2f6f6a"), 0.14), c("#dee7e6"));
        assert_eq!(mix(c("#1d1f23"), c("#5fb3a9"), 0.14), c("#263436"));
        assert_eq!(mix(c("#123456"), c("#abcdef"), 0.0), c("#123456"));
        assert_eq!(mix(c("#123456"), c("#abcdef"), 1.0), c("#abcdef"));
        // Yellow highlighter, multiply at 0.35 on the house paper (ux-design §8.6: band #ffefb6).
        assert_eq!(multiply(c("#fffdf8"), c("#ffd83d"), 0.35), c("#ffefb6"));
        assert_eq!(multiply(c("#fffdf8"), c("#ffd83d"), 0.0), c("#fffdf8"));
    }

    #[test]
    fn machado_matrices_keep_white_and_reproduce_the_ink_distances() {
        for v in Vision::ALL {
            let w = simulate(Rgb8::WHITE, v);
            assert!(w.iter().all(|x| close(*x, 1.0, 1e-5)), "{v:?}");
        }
        // ux-design §8.6: the default trio ink, blue, red keeps ΔE 18.5 (light) and 15.7 (dark).
        let min_trio = |inks: [&str; 3]| {
            let mut m = f64::MAX;
            for v in Vision::ALL {
                for i in 0..3 {
                    for j in i + 1..3 {
                        m = m.min(delta_e(c(inks[i]), c(inks[j]), v));
                    }
                }
            }
            m
        };
        assert!(close(
            min_trio(["#1b1f2a", "#1d4fb8", "#b3261e"]),
            18.5,
            0.1
        ));
        assert!(close(
            min_trio(["#ebe9e4", "#8fb5ff", "#ff958c"]),
            15.7,
            0.1
        ));
        assert!(close(
            delta_e(Rgb8::BLACK, Rgb8::WHITE, Vision::Normal),
            100.0,
            0.01
        ));
    }
}
