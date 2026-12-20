//! Synthetic handwriting for the segmentation tests: a port of 0.3 `tools/synth.mjs` (Hershey
//! single-stroke fonts plus hand-wobbled lines, circles and arrows) and `tools/demo_pages.mjs`
//! (the sample pages of `tests/analysis.test.mjs`). Deterministic: the same seed gives the same
//! strokes, here and in 0.3.
//!
//! The font data is `tests/fixtures/hershey.json` from 0.3 (hersheytext, MIT; the Hershey fonts'
//! acknowledgements are in `THIRD_PARTY_NOTICES.md`). Tests only, never shipped.
#![allow(dead_code)]

use std::f64::consts::PI;

use paigares_ink::Tool;
use paigares_ink::geom::P2;
use paigares_model::{Id, StrokeId};

/// The fixture, as the tests and the wasm32 golden read it.
pub const HERSHEY: &str = include_str!("../fixtures/hershey.json");

/// One glyph of a font: its path (`M x,y L x,y ...`) and its advance.
struct Glyph {
    d: String,
    o: f64,
}

/// The fonts of the fixture.
pub struct Fonts {
    scripts: Vec<Option<Glyph>>,
    futural: Vec<Option<Glyph>>,
}

impl Fonts {
    pub fn load() -> Fonts {
        let v: serde_json::Value = serde_json::from_str(HERSHEY).expect("fixture parses");
        let font = |name: &str| {
            v[name]["chars"]
                .as_array()
                .expect("chars")
                .iter()
                .map(|c| {
                    Some(Glyph {
                        d: c["d"].as_str()?.to_owned(),
                        o: c["o"].as_f64()?,
                    })
                })
                .collect()
        };
        Fonts {
            scripts: font("scripts"),
            futural: font("futural"),
        }
    }
}

/// A font and its scale.
#[derive(Clone, Copy)]
pub struct Style {
    pub mono: bool,
    pub scale: f64,
}

/// Handwriting: Hershey script at 2.2.
pub const T: Style = Style {
    mono: false,
    scale: 2.2,
};
/// Formulas and labels: Hershey sans at 1.5.
pub const M: Style = Style {
    mono: true,
    scale: 1.5,
};

/// A stroke: its number (the order it was written in) and its points in page units.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub n: u64,
    pub pts: Vec<P2>,
}

impl Stroke {
    /// Its id: UUIDv7 in writing order, as the app makes them.
    pub fn id(&self) -> StrokeId {
        stroke_id(self.n)
    }
}

/// The id of the `n`-th stroke.
pub fn stroke_id(n: u64) -> StrokeId {
    StrokeId(Id::v7(1_797_400_000_000 + n, [7; 10]))
}

/// The strokes as the segmentation takes them.
pub fn views(strokes: &[Stroke]) -> Vec<paigares_geom::segment::StrokeView<'_>> {
    strokes
        .iter()
        .map(|s| paigares_geom::segment::StrokeView {
            id: s.id(),
            tool: Tool::Fountain,
            points: &s.pts,
        })
        .collect()
}

fn densify(pts: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = ((libm::hypot(b[0] - a[0], b[1] - a[1]) / step).ceil() as usize).max(1);
        for k in 1..=n {
            let t = k as f64 / n as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

fn round1(v: f64) -> f64 {
    libm::floor(v * 10.0 + 0.5) / 10.0
}

/// The pen of `synth.mjs`.
pub struct Pen<'a> {
    fonts: &'a Fonts,
    next: u64,
    state: u32,
    pub strokes: Vec<Stroke>,
}

impl<'a> Pen<'a> {
    pub fn new(fonts: &'a Fonts, seed: u32) -> Pen<'a> {
        Pen {
            fonts,
            next: 1,
            state: if seed == 0 { 1 } else { seed },
            strokes: Vec::new(),
        }
    }

    /// The LCG of `makeRng`: a value in 0..1.
    fn rnd(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        f64::from(self.state) / 4_294_967_296.0
    }

    fn jit(&mut self, a: f64) -> f64 {
        (self.rnd() * 2.0 - 1.0) * a
    }

    pub fn add(&mut self, pts: &[[f64; 2]]) -> usize {
        let pts = pts
            .iter()
            .map(|p| P2::new(round1(p[0]), round1(p[1])))
            .collect();
        self.strokes.push(Stroke { n: self.next, pts });
        self.next += 1;
        self.strokes.len() - 1
    }

    /// Text with its top-left at (x, y); returns the x where it ends.
    pub fn text(&mut self, s: &str, mut x: f64, y: f64, style: Style) -> f64 {
        let scale = style.scale;
        for ch in s.chars() {
            let glyph = if ch == ' ' {
                None
            } else {
                let font = if style.mono {
                    &self.fonts.futural
                } else {
                    &self.fonts.scripts
                };
                (ch as usize)
                    .checked_sub(33)
                    .and_then(|i| font.get(i))
                    .and_then(|g| g.as_ref())
                    .map(|g| (g.d.clone(), g.o))
            };
            let Some((d, o)) = glyph else {
                x += 8.0 * scale;
                continue;
            };
            for part in d.split('M').filter(|p| !p.trim().is_empty()) {
                let nums: Vec<f64> = part
                    .split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
                    .filter(|t| !t.is_empty())
                    .map(|t| t.parse().expect("number"))
                    .collect();
                let mut pts = Vec::new();
                for pair in nums.chunks_exact(2) {
                    let jx = self.jit(0.4);
                    let jy = self.jit(0.4);
                    pts.push([x + pair[0] * scale + jx, y + pair[1] * scale + jy]);
                }
                if pts.len() == 1 {
                    pts.push([pts[0][0] + 0.6, pts[0][1] + 0.6]);
                }
                let dense = densify(&pts, 3.0);
                self.add(&dense);
            }
            x += o * scale;
        }
        x
    }

    pub fn dot(&mut self, x: f64, y: f64) -> usize {
        let r = 2.0;
        self.add(&[
            [x - r, y],
            [x, y - r],
            [x + r, y],
            [x, y + r],
            [x - r * 0.8, y],
        ])
    }

    /// A hand-drawn straight line.
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, wobble: f64) -> usize {
        let l = libm::hypot(x1 - x0, y1 - y0);
        let n = ((l / 4.0).ceil() as usize).max(2);
        let nx = -(y1 - y0) / l;
        let ny = (x1 - x0) / l;
        let ph = self.rnd() * 6.0;
        let mut pts = Vec::new();
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let wv = libm::sin(t * 3.1 + ph) * wobble + self.jit(0.3);
            pts.push([x0 + (x1 - x0) * t + nx * wv, y0 + (y1 - y0) * t + ny * wv]);
        }
        self.add(&pts)
    }

    /// A circle drawn in one go, running a little past its start.
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64) -> usize {
        let a0 = -2.2 + self.jit(0.3);
        let n = (2.0 * PI * r / 4.0).ceil();
        let mut pts = Vec::new();
        let mut k = 0.0;
        while k <= n * 1.08 {
            let a = a0 + 2.0 * PI * k / n;
            let rr = r * (1.0 + self.jit(0.02));
            pts.push([cx + rr * libm::cos(a), cy + rr * libm::sin(a)]);
            k += 1.0;
        }
        self.add(&pts)
    }

    pub fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> usize {
        let c = [
            [x0, y0],
            [x1, y0 + self.jit(1.0)],
            [x1 + self.jit(1.0), y1],
            [x0, y1 + self.jit(1.0)],
            [x0 + self.jit(1.0), y0 + 2.0],
        ];
        let pts: Vec<[f64; 2]> = densify(&c, 4.0);
        let pts: Vec<[f64; 2]> = pts
            .into_iter()
            .map(|p| {
                let a = self.jit(0.4);
                let b = self.jit(0.4);
                [p[0] + a, p[1] + b]
            })
            .collect();
        self.add(&pts)
    }

    /// An arrow along a straight line or a bent arc; `head` is "hook", "separate" or "none".
    pub fn arrow(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, bend: f64, head: &str) -> usize {
        let size = 14.0;
        let l = libm::hypot(x1 - x0, y1 - y0);
        let nx = -(y1 - y0) / l;
        let ny = (x1 - x0) / l;
        let mx = (x0 + x1) / 2.0 + nx * bend;
        let my = (y0 + y1) / 2.0 + ny * bend;
        let n = ((l / 4.0).ceil() as usize).max(4);
        let mut pts = Vec::new();
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let u = 1.0 - t;
            let jx = self.jit(0.4);
            let jy = self.jit(0.4);
            pts.push([
                u * u * x0 + 2.0 * u * t * mx + t * t * x1 + jx,
                u * u * y0 + 2.0 * u * t * my + t * t * y1 + jy,
            ]);
        }
        let [ex, ey] = pts[pts.len() - 1];
        let [px, py] = pts[pts.len() - 3];
        let d = libm::hypot(ex - px, ey - py);
        let (ux, uy) = ((ex - px) / d, (ey - py) / d);
        let side = |s: f64| {
            [
                ex - size * (ux * 0.87 - s * uy * 0.5),
                ey - size * (uy * 0.87 + s * ux * 0.5),
            ]
        };
        if head == "hook" {
            pts.push(side(1.0));
            let dense = densify(&pts, 3.0);
            return self.add(&dense);
        }
        let s = self.add(&pts);
        if head == "separate" {
            let dense = densify(&[side(1.0), [ex, ey], side(-1.0)], 3.0);
            self.add(&dense);
        }
        s
    }

    /// A self-loop on a circle on the side `dir` (radians) with a hooked head.
    pub fn self_loop(&mut self, cx: f64, cy: f64, r: f64, dir: f64) -> usize {
        let size = 12.0;
        let (a0, a1) = (dir - 0.5, dir + 0.5);
        let p0 = [cx + r * libm::cos(a0), cy + r * libm::sin(a0)];
        let p1 = [cx + r * libm::cos(a1), cy + r * libm::sin(a1)];
        let far = [cx + 2.4 * r * libm::cos(dir), cy + 2.4 * r * libm::sin(dir)];
        let c0 = [
            far[0] + r * libm::cos(dir - PI / 2.0) * 0.9,
            far[1] + r * libm::sin(dir - PI / 2.0) * 0.9,
        ];
        let c1 = [
            far[0] + r * libm::cos(dir + PI / 2.0) * 0.9,
            far[1] + r * libm::sin(dir + PI / 2.0) * 0.9,
        ];
        let mut pts = Vec::new();
        for k in 0..=30 {
            let t = f64::from(k) / 30.0;
            let u = 1.0 - t;
            let bez = |i: usize| {
                u * u * u * p0[i]
                    + 3.0 * u * u * t * c0[i]
                    + 3.0 * u * t * t * c1[i]
                    + t * t * t * p1[i]
            };
            pts.push([bez(0), bez(1)]);
        }
        let [ex, ey] = pts[30];
        let [px, py] = pts[27];
        let d = libm::hypot(ex - px, ey - py);
        let (ux, uy) = ((ex - px) / d, (ey - py) / d);
        pts.push([
            ex - size * (ux * 0.87 - uy * 0.5),
            ey - size * (uy * 0.87 + ux * 0.5),
        ]);
        let dense = densify(&pts, 3.0);
        self.add(&dense)
    }

    pub fn curve(&mut self, f: impl Fn(f64) -> f64, x0: f64, x1: f64) -> usize {
        let mut pts = Vec::new();
        let mut x = x0;
        while x <= x1 {
            pts.push([x, f(x)]);
            x += 4.0;
        }
        self.add(&pts)
    }

    /// The width of a text without drawing it.
    pub fn text_width(&self, s: &str, style: Style) -> f64 {
        let font = if style.mono {
            &self.fonts.futural
        } else {
            &self.fonts.scripts
        };
        s.chars()
            .map(|ch| {
                let o = if ch == ' ' {
                    None
                } else {
                    (ch as usize)
                        .checked_sub(33)
                        .and_then(|i| font.get(i))
                        .and_then(|g| g.as_ref())
                        .map(|g| g.o)
                };
                o.unwrap_or(8.0) * style.scale
            })
            .sum()
    }
}

/// Heading with an underline, a paragraph, a bullet list, a formula on its own line, a fraction.
/// Returns the strokes of each part: heading text, underline, the two lines, the three items
/// (bullet, text), the formula, and the fraction.
pub struct TextPage {
    pub heading: std::ops::Range<usize>,
    pub underline: usize,
    pub lines: [std::ops::Range<usize>; 2],
    pub bullets: [usize; 3],
    pub items: [std::ops::Range<usize>; 3],
    pub formula: std::ops::Range<usize>,
    pub fraction: std::ops::Range<usize>,
    pub y: f64,
}

pub fn text_page(pen: &mut Pen<'_>, mut y: f64) -> TextPage {
    let x = 60.0;
    let start = pen.strokes.len();
    let end = pen.text(
        "Endliche Automaten",
        x,
        y,
        Style {
            mono: false,
            scale: 3.0,
        },
    );
    let heading = start..pen.strokes.len();
    let underline = pen.line(x - 4.0, y + 70.0, end + 6.0, y + 71.0, 1.2);
    y += 110.0;
    let a = pen.strokes.len();
    pen.text("Ein DFA ist ein 5-Tupel aus", x, y, T);
    let l0 = a..pen.strokes.len();
    y += 58.0;
    let a = pen.strokes.len();
    pen.text("Zustaenden und Uebergaengen.", x, y, T);
    let l1 = a..pen.strokes.len();
    y += 80.0;
    let mut bullets = [0; 3];
    let mut items = [0..0, 0..0, 0..0];
    for (i, item) in ["endliche Menge Q", "Alphabet", "Startzustand"]
        .iter()
        .enumerate()
    {
        bullets[i] = pen.dot(x + 12.0, y + 34.0);
        let a = pen.strokes.len();
        pen.text(item, x + 40.0, y, T);
        items[i] = a..pen.strokes.len();
        y += 58.0;
    }
    y += 40.0;
    let a = pen.strokes.len();
    pen.text("d(q,a) = p", x + 160.0, y, M);
    let formula = a..pen.strokes.len();
    y += 90.0;
    let a = pen.strokes.len();
    pen.text("n+1", x + 182.0, y, M);
    pen.line(x + 170.0, y + 44.0, x + 260.0, y + 44.0, 0.4);
    pen.text("2n", x + 192.0, y + 52.0, M);
    let fraction = a..pen.strokes.len();
    TextPage {
        heading,
        underline,
        lines: [l0, l1],
        bullets,
        items,
        formula,
        fraction,
        y: y + 120.0,
    }
}

/// A truth table drawn as a grid.
pub fn table_page(pen: &mut Pen<'_>, y: f64) -> f64 {
    let (x0, cw, rh) = (120.0, 90.0, 56.0);
    let rows = [
        ["a", "b", "y"],
        ["0", "0", "0"],
        ["0", "1", "1"],
        ["1", "0", "1"],
        ["1", "1", "0"],
    ];
    let x1 = x0 + 3.0 * cw;
    let y1 = y + rows.len() as f64 * rh;
    pen.line(x0, y, x1, y, 1.2);
    pen.line(x0, y + rh, x1, y + rh, 1.2);
    pen.line(x0, y1, x1, y1, 1.2);
    pen.line(x0, y, x0, y1, 1.2);
    pen.line(x0 + 2.0 * cw, y, x0 + 2.0 * cw, y1, 1.2);
    pen.line(x1, y, x1, y1, 1.2);
    for (i, r) in rows.iter().enumerate() {
        for (j, c) in r.iter().enumerate() {
            let s = if i == 0 { T } else { M };
            let tw = pen.text_width(c, s);
            let dy = if i == 0 { 4.0 } else { 10.0 };
            pen.text(
                c,
                x0 + j as f64 * cw + cw / 2.0 - tw / 2.0,
                y + i as f64 * rh + dy,
                s,
            );
        }
    }
    y1 + 60.0
}

/// The "+" style: no border, one line under the header, one between input and output.
pub fn cross_table_page(pen: &mut Pen<'_>, y: f64) -> f64 {
    let (x0, cw, rh) = (140.0, 110.0, 52.0);
    let rows = [["n", "T(n)"], ["1", "1"], ["2", "3"], ["4", "7"]];
    for (i, r) in rows.iter().enumerate() {
        for (j, c) in r.iter().enumerate() {
            pen.text(c, x0 + j as f64 * cw + 20.0, y + i as f64 * rh + 6.0, M);
        }
    }
    pen.line(x0, y + rh - 2.0, x0 + 2.0 * cw, y + rh - 2.0, 1.2);
    pen.line(
        x0 + cw - 8.0,
        y,
        x0 + cw - 8.0,
        y + rows.len() as f64 * rh,
        1.2,
    );
    y + rows.len() as f64 * rh + 60.0
}

/// A DFA: q0 (initial) --a--> q1 (accepting), q1 --b--> q0 (bent back), a loop b on q0.
pub fn automaton_page(pen: &mut Pen<'_>, y: f64) -> f64 {
    let r = 38.0;
    let c0 = [220.0, y + 150.0];
    let c1 = [480.0, y + 150.0];
    pen.circle(c0[0], c0[1], r);
    pen.circle(c1[0], c1[1], r);
    pen.circle(c1[0], c1[1], r - 8.0);
    pen.text("q0", c0[0] - 18.0, c0[1] - 14.0, M);
    pen.text("q1", c1[0] - 18.0, c1[1] - 14.0, M);
    pen.arrow(
        c0[0] + r + 2.0,
        c0[1] - 12.0,
        c1[0] - r - 2.0,
        c1[1] - 12.0,
        -30.0,
        "hook",
    );
    pen.text("a", 340.0, c0[1] - 78.0, T);
    pen.arrow(
        c1[0] - r + 4.0,
        c1[1] + 22.0,
        c0[0] + r - 4.0,
        c0[1] + 22.0,
        -30.0,
        "separate",
    );
    pen.text("b", 340.0, c0[1] + 58.0, T);
    pen.self_loop(c0[0], c0[1], r, -PI / 2.0);
    pen.text("b", c0[0] - 8.0, c0[1] - 150.0, T);
    pen.arrow(c0[0] - r - 90.0, c0[1], c0[0] - r - 2.0, c0[1], 0.0, "hook");
    y + 280.0
}

/// A plot: two axes with arrowheads, a parabola, axis labels.
pub fn sketch_page(pen: &mut Pen<'_>, y: f64) -> f64 {
    let ox = 160.0;
    let oy = y + 260.0;
    pen.arrow(ox, oy, ox + 320.0, oy, 0.0, "separate");
    pen.arrow(ox, oy, ox, oy - 240.0, 0.0, "separate");
    pen.curve(|x| oy - ((x - ox) / 18.0).powi(2), ox + 4.0, ox + 260.0);
    pen.text("x", ox + 330.0, oy - 10.0, M);
    pen.text("y", ox - 30.0, oy - 250.0, M);
    oy + 60.0
}

/// All of it on one page, one below the other.
pub fn full_page(fonts: &Fonts, seed: u32) -> Vec<Stroke> {
    let mut pen = Pen::new(fonts, seed);
    let t = text_page(&mut pen, 40.0);
    let y = table_page(&mut pen, t.y + 20.0);
    let y = automaton_page(&mut pen, y + 20.0);
    let y = sketch_page(&mut pen, y + 20.0);
    cross_table_page(&mut pen, y + 20.0);
    pen.strokes
}
