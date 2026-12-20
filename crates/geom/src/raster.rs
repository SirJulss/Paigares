//! Strokes into pixels: the crops the reader reads and the PNG export (plan "Erkennung, Satz und
//! Export" step 2; architecture §8; ADR-0048).
//!
//! Every stroke is drawn with exactly the shape the screen fills: the outline of the ink
//! pipeline under the stroke's render profile ([`paigares_ink::pipeline::outline_path`]), filled
//! with the nonzero rule and anti-aliased. Two palettes:
//!
//! - [`Palette::Recognition`]: black on white, every stroke opaque. Only the tools that are
//!   typeset are drawn ([`Tool::is_typeset`]): pencil and highlighter never reach the reader. A
//!   model sees the writing, not its colours (ux-design-system §8.6).
//! - [`Palette::Print`]: the light ink set that exports use, as the editor draws it on light
//!   paper: highlighters first, under all ink, multiplied at their opacity; then the ink at its
//!   tool's opacity, stroke by stroke in the order given.
//!
//! A [`View`] places the page in the image: a page point `(x, y)` lands on the pixel
//! `((x - view.x) * view.scale, (y - view.y) * view.scale)`, and whatever falls outside the
//! image is clipped. The same input gives the same pixels on every run.

use paigares_ink::geom::{Affine, P2};
use paigares_ink::path::{self, PathBuf};
use paigares_ink::pipeline::outline_path;
use paigares_ink::profile::profile;
use paigares_ink::{Colour, HighlighterId, Stroke, Tone, Tool};
pub use tiny_skia;
use tiny_skia::{BlendMode, Color, FillRule, Paint, PathBuilder, Pixmap, PixmapMut, Transform};

/// The largest image [`render`] makes, in pixels: 64 MP, an A4 page at about 1,100 dpi.
pub const MAX_PIXELS: u64 = 1 << 26;

/// One stroke to draw, with what the page stores beside it.
#[derive(Clone, Copy, Debug)]
pub struct Inked<'a> {
    /// The stroke.
    pub stroke: &'a Stroke,
    /// Its transform (`ink_xf`), `None` for identity.
    pub xf: Option<Affine>,
    /// The colour of its style override (`ink_style`), if any.
    pub colour: Option<Colour>,
    /// The width of its style override, in 0.01 page units, if any.
    pub width: Option<u16>,
}

impl<'a> Inked<'a> {
    /// A stroke as it was written: no transform, no style override.
    pub fn new(stroke: &'a Stroke) -> Inked<'a> {
        Inked {
            stroke,
            xf: None,
            colour: None,
            width: None,
        }
    }
}

/// Where the page lands in the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The page x at the image's left edge, in page units.
    pub x: f64,
    /// The page y at the image's top edge, in page units.
    pub y: f64,
    /// Pixels per page unit; positive.
    pub scale: f64,
    /// The image width in pixels.
    pub width: u32,
    /// The image height in pixels.
    pub height: u32,
}

impl View {
    /// The pixel a page point lands on.
    pub fn pixel_of(self, p: P2) -> P2 {
        P2::new((p.x - self.x) * self.scale, (p.y - self.y) * self.scale)
    }

    /// Whether the view can be drawn: a positive, finite scale and origin, and at least one pixel
    /// and at most [`MAX_PIXELS`].
    pub fn is_valid(&self) -> bool {
        self.scale.is_finite()
            && self.scale > 0.0
            && self.x.is_finite()
            && self.y.is_finite()
            && self.width > 0
            && self.height > 0
            && u64::from(self.width) * u64::from(self.height) <= MAX_PIXELS
    }
}

/// The colours strokes are drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    /// Black on white; pencil and highlighter strokes left out.
    Recognition,
    /// The light ink set of the exports, highlighters under the ink.
    Print,
}

/// The light (print) colour of each ink, by colour byte (ux-design-system §8.6,
/// `packages/design/generated/themes.json`, `inks.light`).
const INKS_LIGHT: [[u8; 3]; 8] = [
    [0x1b, 0x1f, 0x2a], // ink
    [0x1d, 0x4f, 0xb8], // blue
    [0xb3, 0x26, 0x1e], // red
    [0x14, 0x6c, 0x3c], // green
    [0x9c, 0x4a, 0x00], // orange
    [0x6a, 0x35, 0xa8], // violet
    [0x0b, 0x66, 0x70], // teal, only in strokes imported from 0.3
    [0x5b, 0x62, 0x70], // grey
];

/// The light colour of each highlighter, by colour byte minus 16, with the opacity the house
/// light paper multiplies it at (`papers.light.highlighters` of `themes.json`).
const HIGHLIGHTERS_LIGHT: [([u8; 3], f32); 5] = [
    ([0xff, 0xd8, 0x3d], 0.79), // yellow
    ([0x7e, 0xe0, 0x8f], 0.54), // green
    ([0x7c, 0xc0, 0xff], 0.41), // blue
    ([0xff, 0x8f, 0xc6], 0.37), // pink
    ([0xff, 0xaa, 0x55], 0.43), // orange
];

/// The opacity of a highlighter stroke in a colour that is not a highlighter colour
/// (`highlighters.light.alpha` of `themes.json`).
const HIGHLIGHTER_ALPHA: f32 = 0.35;

/// How one stroke is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fill {
    rgb: [u8; 3],
    alpha: f32,
    under: bool,
    multiply: bool,
}

/// A custom colour on light paper: one picked on dark paper has its lightness mirrored and keeps
/// its hue, as the editor does (`packages/ink/src/render/theme.ts`, `customColour`).
fn custom_light(r: u8, g: u8, b: u8, tone: Tone) -> [u8; 3] {
    if tone == Tone::Light {
        return [r, g, b];
    }
    let max = i32::from(r.max(g).max(b));
    let min = i32::from(r.min(g).min(b));
    let shift = 255 - max - min;
    // max + shift = 255 - min and min + shift = 255 - max, so every channel stays in 0-255.
    let ch = |v: u8| (i32::from(v) + shift).clamp(0, 255) as u8;
    [ch(r), ch(g), ch(b)]
}

/// The fill of a stroke in the print palette, as the editor fills it on light paper
/// (`fillOf` in `packages/ink/src/render/theme.ts`).
fn print_fill(tool: Tool, colour: Colour, opacity: f32) -> Fill {
    let highlighter = tool == Tool::Highlighter;
    let (rgb, alpha) = match colour {
        Colour::Highlighter(id) => {
            let (rgb, alpha) =
                HIGHLIGHTERS_LIGHT[usize::from(id.code() - HighlighterId::Yellow.code())];
            (rgb, if highlighter { alpha } else { opacity })
        }
        Colour::Ink(id) => (
            INKS_LIGHT[usize::from(id.code())],
            if highlighter {
                HIGHLIGHTER_ALPHA
            } else {
                opacity
            },
        ),
        Colour::Custom(c) => (
            custom_light(c.r, c.g, c.b, c.tone),
            if highlighter {
                HIGHLIGHTER_ALPHA
            } else {
                opacity
            },
        ),
    };
    Fill {
        rgb,
        alpha,
        under: highlighter,
        multiply: highlighter,
    }
}

/// How a stroke is filled under a palette; `None` when the palette leaves it out.
fn fill_of(ink: &Inked<'_>, palette: Palette) -> Option<Fill> {
    let tool = ink.stroke.tool;
    match palette {
        Palette::Recognition => tool.is_typeset().then_some(Fill {
            rgb: [0, 0, 0],
            alpha: 1.0,
            under: false,
            multiply: false,
        }),
        Palette::Print => {
            let opacity =
                profile(ink.stroke.render_profile).map_or(1.0, |p| p.tool(tool).opacity as f32);
            Some(print_fill(
                tool,
                ink.colour.unwrap_or(ink.stroke.colour),
                opacity,
            ))
        }
    }
}

/// The outline of a stroke as a tiny-skia path in image pixels, or `None` when nothing of it
/// lands in the image (an unknown render profile has no outline).
fn pixel_path(ink: &Inked<'_>, view: &View, scratch: &mut PathBuf) -> Option<tiny_skia::Path> {
    scratch.clear();
    outline_path(ink.stroke, ink.xf, ink.width, scratch);
    let bounds = scratch.bounds()?;
    let lo = view.pixel_of(P2::new(bounds.x0, bounds.y0));
    let hi = view.pixel_of(P2::new(bounds.x1, bounds.y1));
    if hi.x < 0.0 || hi.y < 0.0 || lo.x > f64::from(view.width) || lo.y > f64::from(view.height) {
        return None;
    }
    let px = |x: f32, y: f32| {
        let p = view.pixel_of(P2::new(f64::from(x), f64::from(y)));
        (p.x as f32, p.y as f32)
    };
    let mut pb = PathBuilder::with_capacity(scratch.cmds.len() / 3, scratch.cmds.len() / 3);
    for cmd in path::commands(&scratch.cmds)? {
        match cmd {
            path::Command::Move([x, y]) => {
                let (x, y) = px(x, y);
                pb.move_to(x, y);
            }
            path::Command::Line([x, y]) => {
                let (x, y) = px(x, y);
                pb.line_to(x, y);
            }
            path::Command::Quad([cx, cy], [x, y]) => {
                let (cx, cy) = px(cx, cy);
                let (x, y) = px(x, y);
                pb.quad_to(cx, cy, x, y);
            }
            path::Command::Close => pb.close(),
        }
    }
    pb.finish()
}

/// Draws strokes onto an image whose size is the view's. Highlighters (print palette) go under
/// every ink stroke; otherwise the strokes are drawn in the order given. A view that does not
/// match the image or is not valid draws nothing.
pub fn draw(pixmap: &mut PixmapMut<'_>, strokes: &[Inked<'_>], view: &View, palette: Palette) {
    if !view.is_valid() || pixmap.width() != view.width || pixmap.height() != view.height {
        return;
    }
    let mut scratch = PathBuf::new();
    for under in [true, false] {
        for ink in strokes {
            let Some(fill) = fill_of(ink, palette) else {
                continue;
            };
            if fill.under != under {
                continue;
            }
            let Some(path) = pixel_path(ink, view, &mut scratch) else {
                continue;
            };
            let [r, g, b] = fill.rgb;
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(r, g, b, 255));
            paint.shader.apply_opacity(fill.alpha.clamp(0.0, 1.0));
            paint.anti_alias = true;
            if fill.multiply {
                paint.blend_mode = BlendMode::Multiply;
            }
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}

/// A white image of the view's size with the strokes drawn on it, or `None` for a view that is
/// not valid.
pub fn render(strokes: &[Inked<'_>], view: &View, palette: Palette) -> Option<Pixmap> {
    if !view.is_valid() {
        return None;
    }
    let mut pixmap = Pixmap::new(view.width, view.height)?;
    pixmap.fill(Color::WHITE);
    draw(&mut pixmap.as_mut(), strokes, view, palette);
    Some(pixmap)
}

/// The image as a PNG file (8-bit RGBA), or `None` if encoding fails.
pub fn png(pixmap: &Pixmap) -> Option<Vec<u8>> {
    pixmap.encode_png().ok()
}

/// The colour a stroke of this colour has in the print palette, as sRGB bytes.
pub fn print_colour(colour: Colour) -> [u8; 3] {
    match colour {
        Colour::Ink(id) => INKS_LIGHT[usize::from(id.code())],
        Colour::Highlighter(id) => {
            HIGHLIGHTERS_LIGHT[usize::from(id.code() - HighlighterId::Yellow.code())].0
        }
        Colour::Custom(c) => custom_light(c.r, c.g, c.b, c.tone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::quant::to_quanta;
    use paigares_ink::{Channels, CustomColour, InkId, Point};

    /// A ballpoint stroke through page points, width 2 units.
    fn stroke(points: &[(f64, f64)], tool: Tool, colour: Colour) -> Stroke {
        let mut s = Stroke::new(tool, colour, 200);
        s.channels = Channels {
            pressure: false,
            tilt: false,
            time: false,
        };
        for &(x, y) in points {
            s.points.push(Point {
                x: to_quanta(x).unwrap(),
                y: to_quanta(y).unwrap(),
                ..Point::default()
            });
        }
        s
    }

    /// A horizontal line from (10, 20) to (90, 20), sampled every unit.
    fn line(tool: Tool, colour: Colour) -> Stroke {
        let pts: Vec<(f64, f64)> = (10..=90).map(|x| (f64::from(x), 20.0)).collect();
        stroke(&pts, tool, colour)
    }

    fn pixel(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let c = p.pixel(x, y).unwrap().demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }

    fn view(x: f64, y: f64, scale: f64, w: u32, h: u32) -> View {
        View {
            x,
            y,
            scale,
            width: w,
            height: h,
        }
    }

    /// The box of the pixels darker than mid grey: (x0, y0, x1, y1), inclusive.
    fn ink_box(p: &Pixmap) -> Option<(u32, u32, u32, u32)> {
        let mut b: Option<(u32, u32, u32, u32)> = None;
        for y in 0..p.height() {
            for x in 0..p.width() {
                if pixel(p, x, y)[0] < 128 {
                    b = Some(match b {
                        None => (x, y, x, y),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    });
                }
            }
        }
        b
    }

    #[test]
    fn a_stroke_renders_where_it_should() {
        let s = line(Tool::Ballpoint, Colour::Ink(InkId::Blue));
        let p = render(
            &[Inked::new(&s)],
            &view(0.0, 0.0, 1.0, 100, 40),
            Palette::Recognition,
        )
        .unwrap();
        // Black on the line, white away from it.
        assert_eq!(pixel(&p, 50, 20), [0, 0, 0, 255]);
        assert_eq!(pixel(&p, 50, 30), [255, 255, 255, 255]);
        assert_eq!(pixel(&p, 5, 20), [255, 255, 255, 255]);
        // The ink spans the line and its round ends, about one unit to each side.
        let (x0, y0, x1, y1) = ink_box(&p).unwrap();
        assert!(
            (8..=10).contains(&x0) && (90..=92).contains(&x1),
            "x {x0}..{x1}"
        );
        assert!(
            (18..=20).contains(&y0) && (20..=22).contains(&y1),
            "y {y0}..{y1}"
        );
    }

    #[test]
    fn scale_and_clip_place_the_page() {
        let s = line(Tool::Ballpoint, Colour::default());
        // Twice the size, the page's (40, 10) at the top-left corner: the line runs from x = -60
        // to 100 and lies at y = 20; everything left of the image is clipped.
        let p = render(
            &[Inked::new(&s)],
            &view(40.0, 10.0, 2.0, 60, 40),
            Palette::Recognition,
        )
        .unwrap();
        let (x0, y0, x1, y1) = ink_box(&p).unwrap();
        assert_eq!(x0, 0, "clipped at the left edge");
        assert_eq!(x1, 59, "clipped at the right edge");
        assert!(
            (17..=20).contains(&y0) && (20..=23).contains(&y1),
            "y {y0}..{y1}"
        );
        // Nothing of the line lands in a view below it.
        let below = render(
            &[Inked::new(&s)],
            &view(0.0, 50.0, 1.0, 100, 40),
            Palette::Recognition,
        )
        .unwrap();
        assert_eq!(ink_box(&below), None);
    }

    #[test]
    fn the_same_input_gives_the_same_pixels() {
        let a = stroke(
            &[
                (5.0, 5.0),
                (20.0, 30.0),
                (40.0, 8.0),
                (60.0, 33.0),
                (75.0, 12.0),
            ],
            Tool::Fountain,
            Colour::Ink(InkId::Red),
        );
        let b = line(Tool::Pencil, Colour::Ink(InkId::Green));
        let c = line(
            Tool::Highlighter,
            Colour::Highlighter(HighlighterId::Yellow),
        );
        let strokes = [Inked::new(&a), Inked::new(&b), Inked::new(&c)];
        for palette in [Palette::Recognition, Palette::Print] {
            let v = view(0.0, 0.0, 3.3, 300, 130);
            let one = png(&render(&strokes, &v, palette).unwrap()).unwrap();
            let two = png(&render(&strokes, &v, palette).unwrap()).unwrap();
            assert_eq!(one, two);
            assert_eq!(&one[1..4], b"PNG");
        }
    }

    /// Regression: pencil strokes were drawn into the reader's crops in solid black, although the
    /// pencil is never typeset (plan "Umfang").
    #[test]
    fn recognition_draws_only_typeset_tools_in_black() {
        let v = view(0.0, 0.0, 1.0, 100, 40);
        for tool in [Tool::Highlighter, Tool::Pencil] {
            let s = line(tool, Colour::Ink(InkId::Red));
            let p = render(&[Inked::new(&s)], &v, Palette::Recognition).unwrap();
            assert_eq!(ink_box(&p), None, "{tool:?} is left out");
        }
        for tool in [Tool::Fountain, Tool::Ballpoint] {
            let s = line(tool, Colour::Ink(InkId::Red));
            let p = render(&[Inked::new(&s)], &v, Palette::Recognition).unwrap();
            assert_eq!(
                pixel(&p, 50, 20),
                [0, 0, 0, 255],
                "{tool:?} in opaque black"
            );
        }
    }

    #[test]
    fn print_uses_the_light_inks_and_puts_highlighters_under_the_ink() {
        let ink = line(Tool::Ballpoint, Colour::Ink(InkId::Blue));
        let v = view(0.0, 0.0, 1.0, 100, 40);
        let p = render(&[Inked::new(&ink)], &v, Palette::Print).unwrap();
        assert_eq!(pixel(&p, 50, 20), [0x1d, 0x4f, 0xb8, 255]);

        // A highlighter given after the ink still lies under it: the ink stays its own colour.
        let mut hl = line(
            Tool::Highlighter,
            Colour::Highlighter(HighlighterId::Yellow),
        );
        hl.width = 1200;
        let p = render(&[Inked::new(&ink), Inked::new(&hl)], &v, Palette::Print).unwrap();
        assert_eq!(pixel(&p, 50, 20), [0x1d, 0x4f, 0xb8, 255]);
        // Beside the ink the band is yellow multiplied on white at its opacity.
        let band = pixel(&p, 50, 15);
        assert_eq!(band[0], 255);
        assert!(band[2] < 140 && band[2] > 70, "blue channel {band:?}");

        // A pencil is see-through, as on screen.
        let pencil = line(Tool::Pencil, Colour::Ink(InkId::Ink));
        let p = render(&[Inked::new(&pencil)], &v, Palette::Print).unwrap();
        let c = pixel(&p, 50, 20);
        assert!(c[0] > 0x1b + 20 && c[0] < 128, "pencil {c:?}");
    }

    #[test]
    fn the_style_override_and_the_transform_apply() {
        let s = line(Tool::Ballpoint, Colour::Ink(InkId::Blue));
        let v = view(0.0, 0.0, 1.0, 100, 60);
        let mut inked = Inked::new(&s);
        inked.colour = Some(Colour::Ink(InkId::Red));
        inked.xf = Some(Affine::translate(0.0, 20.0));
        inked.width = Some(600);
        let p = render(&[inked], &v, Palette::Print).unwrap();
        assert_eq!(pixel(&p, 50, 40), [0xb3, 0x26, 0x1e, 255]);
        assert_eq!(pixel(&p, 50, 20), [255, 255, 255, 255]);
        // Six units wide: two units off the centre line is still ink.
        assert_eq!(pixel(&p, 50, 42), [0xb3, 0x26, 0x1e, 255]);
    }

    #[test]
    fn a_dot_is_drawn() {
        let s = stroke(&[(50.0, 20.0)], Tool::Ballpoint, Colour::default());
        let p = render(
            &[Inked::new(&s)],
            &view(0.0, 0.0, 4.0, 400, 160),
            Palette::Recognition,
        )
        .unwrap();
        assert_eq!(pixel(&p, 200, 80), [0, 0, 0, 255]);
    }

    #[test]
    fn custom_colours_picked_on_dark_paper_are_mirrored() {
        let dark = CustomColour {
            r: 0xff,
            g: 0xcc,
            b: 0x00,
            tone: Tone::Dark,
        };
        // max 255, min 0: the shift is 0, the colour stays.
        assert_eq!(print_colour(Colour::Custom(dark)), [0xff, 0xcc, 0x00]);
        let grey = CustomColour {
            r: 0xe0,
            g: 0xe0,
            b: 0xe0,
            tone: Tone::Dark,
        };
        assert_eq!(print_colour(Colour::Custom(grey)), [0x1f, 0x1f, 0x1f]);
        let light = CustomColour {
            tone: Tone::Light,
            ..grey
        };
        assert_eq!(print_colour(Colour::Custom(light)), [0xe0, 0xe0, 0xe0]);
    }

    #[test]
    fn invalid_views_draw_nothing() {
        let s = line(Tool::Ballpoint, Colour::default());
        for v in [
            view(0.0, 0.0, 0.0, 10, 10),
            view(0.0, 0.0, f64::NAN, 10, 10),
            view(0.0, 0.0, 1.0, 0, 10),
            view(0.0, 0.0, 1.0, 1 << 14, 1 << 13),
        ] {
            assert!(
                render(&[Inked::new(&s)], &v, Palette::Recognition).is_none(),
                "{v:?}"
            );
        }
        // A view that does not match the image leaves it as it is.
        let mut p = Pixmap::new(10, 10).unwrap();
        p.fill(Color::WHITE);
        draw(
            &mut p.as_mut(),
            &[Inked::new(&s)],
            &view(0.0, 0.0, 1.0, 100, 40),
            Palette::Print,
        );
        assert!(p.pixels().iter().all(|c| c.red() == 255));
    }
}
