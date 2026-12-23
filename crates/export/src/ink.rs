//! Handwriting as vectors: the strokes of a block, drawn by the same outline pipeline as the
//! screen (`paigares_ink::pipeline`), in the light set every export uses (plan, "Exporte nutzen
//! den hellen Satz"). The study PDF embeds them as SVG, the LaTeX project as one-page PDF
//! figures; both are written here, from our own numbers only.

use std::fmt::Write as _;

use paigares_ink::geom::Affine;
use paigares_ink::{Colour, HighlighterId, InkId, Stroke, Tone, Tool};
use paigares_model::ops::{Matrix, PageRect};

/// One stroke as an export draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct InkLine {
    /// The decoded stroke.
    pub stroke: Stroke,
    /// Its transform.
    pub xf: Option<Matrix>,
    /// Its colour after the style override.
    pub colour: Colour,
    /// Its width after the style override, in 0.01 page units.
    pub width: Option<u16>,
}

/// Page units of margin around a block's box, so the pen's width is not cut off.
pub const MARGIN: f32 = 6.0;

/// The light set of the inks (`packages/design/generated/themes.json`, `inks.light`).
const fn ink_rgb(id: InkId) -> [u8; 3] {
    match id {
        InkId::Ink => [0x1b, 0x1f, 0x2a],
        InkId::Blue => [0x1d, 0x4f, 0xb8],
        InkId::Red => [0xb3, 0x26, 0x1e],
        InkId::Green => [0x14, 0x6c, 0x3c],
        InkId::Orange => [0x9c, 0x4a, 0x00],
        InkId::Violet => [0x6a, 0x35, 0xa8],
        InkId::Teal => [0x0b, 0x66, 0x70],
        InkId::Grey => [0x5b, 0x62, 0x70],
    }
}

/// The light set of the highlighters (`papers.light.highlighters`): colour and the opacity the
/// screen multiplies it with on light paper.
const fn highlighter_paint(id: HighlighterId) -> ([u8; 3], f32) {
    match id {
        HighlighterId::Yellow => ([0xff, 0xd8, 0x3d], 0.79),
        HighlighterId::Green => ([0x7e, 0xe0, 0x8f], 0.54),
        HighlighterId::Blue => ([0x7c, 0xc0, 0xff], 0.41),
        HighlighterId::Pink => ([0xff, 0x8f, 0xc6], 0.37),
        HighlighterId::Orange => ([0xff, 0xaa, 0x55], 0.43),
    }
}

/// The opacity of a highlighter stroke in another colour (`DEFAULT_HIGHLIGHTER_ALPHA`).
const HIGHLIGHTER_ALPHA: f32 = 0.35;

/// A custom colour on light paper: picked on dark paper, its lightness is mirrored and its hue
/// kept, as the screen does (`customColour` in `packages/ink/src/render/theme.ts`).
fn custom_rgb(r: u8, g: u8, b: u8, tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Light => [r, g, b],
        Tone::Dark => {
            let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
            let shift = 255 - r.max(g).max(b) - r.min(g).min(b);
            [r, g, b].map(|v| (v + shift).clamp(0, 255) as u8)
        }
    }
}

/// The colour and opacity of a stroke on light paper, as the screen fills it there
/// (`fillOf`): a highlighter at its theme opacity (multiplied, see [`under`]), a pencil at its
/// profile's opacity, any other pen opaque.
pub fn paint(line: &InkLine) -> ([u8; 3], f32) {
    let highlighter = line.stroke.tool == Tool::Highlighter;
    let opacity = paigares_ink::profile::profile(line.stroke.render_profile)
        .map_or(1.0, |p| p.tool(line.stroke.tool).opacity as f32);
    match line.colour {
        Colour::Highlighter(id) => {
            let (rgb, alpha) = highlighter_paint(id);
            (rgb, if highlighter { alpha } else { opacity })
        }
        Colour::Ink(id) => (
            ink_rgb(id),
            if highlighter {
                HIGHLIGHTER_ALPHA
            } else {
                opacity
            },
        ),
        Colour::Custom(c) => (
            custom_rgb(c.r, c.g, c.b, c.tone),
            if highlighter {
                HIGHLIGHTER_ALPHA
            } else {
                opacity
            },
        ),
    }
}

/// Whether a stroke is drawn under the ink of its page, multiplied with what is below it: the
/// highlighter.
pub fn under(line: &InkLine) -> bool {
    line.stroke.tool == Tool::Highlighter
}

/// The outline polygon of a stroke in page units.
pub fn polygon(line: &InkLine) -> Vec<(f64, f64)> {
    let xf = line.xf.and_then(|Matrix(m)| Affine::from_f32(m));
    paigares_ink::pipeline::outline(&line.stroke, xf, line.width)
        .into_iter()
        .map(|p| (p.x, p.y))
        .collect()
}

/// The box no part of a stroke's [`polygon`] leaves, in page units: its centre line grown by the
/// largest radius of its pen. Much cheaper than the polygon.
pub fn bounds(line: &InkLine) -> paigares_ink::geom::Rect {
    let xf = line.xf.and_then(|Matrix(m)| Affine::from_f32(m));
    paigares_ink::pipeline::ink_bounds(&line.stroke, xf, line.width)
}

/// The frame a block's ink is drawn in: its box with [`MARGIN`] around it.
pub fn frame(bbox: PageRect) -> PageRect {
    PageRect {
        x: bbox.x - MARGIN,
        y: bbox.y - MARGIN,
        w: bbox.w.max(0.0) + 2.0 * MARGIN,
        h: bbox.h.max(0.0) + 2.0 * MARGIN,
    }
}

fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// The strokes as an SVG in page units, cut to `frame`. Highlighter strokes come first, under
/// the ink.
pub fn svg(lines: &[InkLine], frame: PageRect) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="{}" height="{}">"#,
        frame.x, frame.y, frame.w, frame.h, frame.w, frame.h
    );
    let mut ordered: Vec<&InkLine> = lines.iter().collect();
    ordered.sort_by_key(|l| l.stroke.tool != Tool::Highlighter);
    for line in ordered {
        let poly = polygon(line);
        if poly.len() < 3 {
            continue;
        }
        let (rgb, alpha) = paint(line);
        let _ = write!(out, r#"<path fill="{}""#, hex(rgb));
        if alpha < 1.0 {
            let _ = write!(out, r#" fill-opacity="{alpha}""#);
        }
        out.push_str(r#" d="M"#);
        for (i, (x, y)) in poly.iter().enumerate() {
            if i > 0 {
                out.push('L');
            }
            let _ = write!(out, "{x:.2} {y:.2}");
        }
        out.push_str(r#"Z"/>"#);
    }
    out.push_str("</svg>");
    out
}

/// The strokes as a PDF of one page the size of `frame` (1 page unit = 1 pt), for the figures of
/// the LaTeX project. Uncompressed, no fonts, nothing but filled paths; each stroke at its
/// opacity ([`paint`]), a highlighter multiplied as on screen.
pub fn pdf(lines: &[InkLine], frame: PageRect) -> Vec<u8> {
    let mut content = String::new();
    let mut ordered: Vec<&InkLine> = lines.iter().collect();
    ordered.sort_by_key(|l| l.stroke.tool != Tool::Highlighter);
    // One graphics state per opacity and blend mode in use, named /G0, /G1 and so on.
    let mut states: Vec<(String, bool)> = Vec::new();
    for line in ordered {
        let poly = polygon(line);
        if poly.len() < 3 {
            continue;
        }
        let (rgb, alpha) = paint(line);
        let [r, g, b] = rgb.map(|v| f32::from(v) / 255.0);
        let state = (format!("{:.3}", alpha.clamp(0.0, 1.0)), under(line));
        let n = states.iter().position(|s| *s == state).unwrap_or_else(|| {
            states.push(state);
            states.len() - 1
        });
        let _ = write!(content, "/G{n} gs {r:.3} {g:.3} {b:.3} rg ");
        for (i, (x, y)) in poly.iter().enumerate() {
            let px = x - f64::from(frame.x);
            let py = f64::from(frame.y + frame.h) - y;
            let op = if i == 0 { "m" } else { "l" };
            let _ = write!(content, "{px:.2} {py:.2} {op} ");
        }
        content.push_str("h f\n");
    }
    let mut states_dict = String::from("/ExtGState <<");
    for (n, (alpha, multiply)) in states.iter().enumerate() {
        let blend = if *multiply { "/Multiply" } else { "/Normal" };
        let _ = write!(states_dict, " /G{n} << /ca {alpha} /BM {blend} >>");
    }
    states_dict.push_str(" >>");
    let states = states_dict;
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << {states} >> /Contents 4 0 R >>",
            frame.w, frame.h
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}endstream",
            content.len()
        ),
    ];
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for o in offsets {
        let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use paigares_ink::Point;

    fn line(colour: Colour) -> InkLine {
        let mut s = Stroke::new(Tool::Ballpoint, colour, 160);
        s.points = (0..20)
            .map(|i| Point {
                x: 200 + i * 40,
                y: 400 + (i % 3) * 20,
                ..Point::default()
            })
            .collect();
        InkLine {
            stroke: s,
            xf: None,
            colour,
            width: None,
        }
    }

    #[test]
    fn ink_becomes_paths_in_the_light_set() {
        let mut marker = line(Colour::Highlighter(HighlighterId::Yellow));
        marker.stroke.tool = Tool::Highlighter;
        let lines = [line(Colour::Ink(InkId::Blue)), marker];
        let frame = frame(PageRect {
            x: 10.0,
            y: 20.0,
            w: 40.0,
            h: 5.0,
        });
        let svg = svg(&lines, frame);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("#1d4fb8"));
        assert!(
            svg.find("#ffd83d").unwrap() < svg.find("#1d4fb8").unwrap(),
            "the highlighter is under the ink"
        );
        let pdf = pdf(&lines, frame);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/MediaBox [0 0 52.00 17.00]"));
        assert!(text.contains(" h f"));
        // The highlighter at its theme opacity, multiplied; the ink opaque.
        assert!(text.contains("/ca 0.790 /BM /Multiply"), "{text}");
        assert!(text.contains("/ca 1.000 /BM /Normal"), "{text}");
        assert!(text.ends_with("%%EOF\n"));
        // The cross-reference table points at the objects (byte offsets, not characters).
        let xref = pdf.windows(6).position(|w| w == b"\nxref\n").unwrap() + 1;
        let start: usize = text[text.rfind("startxref\n").unwrap() + 10..]
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(start, xref);
    }
}
