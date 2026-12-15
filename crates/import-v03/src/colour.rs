//! Tools, colours and widths of 0.3 (`static/js/ink.js:17-43`) mapped to format v1.

use paigares_ink::{Colour, HighlighterId, InkId, Tool};

/// The 0.3 ink palette; `None` was the tool's own ink.
const INKS: [(u32, InkId); 9] = [
    (0x1d2433, InkId::Ink), // INK on light paper
    (0xe8e6e1, InkId::Ink), // INK_DARK
    (0x2453b8, InkId::Blue),
    (0xc22f2f, InkId::Red),
    (0x1f8a4c, InkId::Green),
    (0xd9731a, InkId::Orange),
    (0x7a3db0, InkId::Violet), // "Purple" in 0.3
    (0x0f8a96, InkId::Teal),
    (0x7b8390, InkId::Grey),
];

/// The 0.3 highlighter palette.
const HIGHLIGHTERS: [(u32, HighlighterId); 5] = [
    (0xf5d33f, HighlighterId::Yellow),
    (0x86df7a, HighlighterId::Green),
    (0x74c3f2, HighlighterId::Blue),
    (0xf48fbf, HighlighterId::Pink),
    (0xf7ae5e, HighlighterId::Orange),
];

/// The 0.3 `tool` field.
pub fn tool(tool: Option<&str>) -> Tool {
    match tool {
        Some("ball") => Tool::Ballpoint,
        Some("pencil") => Tool::Pencil,
        Some("marker") => Tool::Highlighter,
        // `pen`, missing or unknown: the fountain pen, as in 0.3's toolOf().
        _ => Tool::Fountain,
    }
}

/// The colour for a 0.3 stroke: the nearest ink (or highlighter colour for the marker) by
/// distance in sRGB. A missing or unreadable colour is the tool's default.
pub fn colour(tool: Tool, hex: Option<&str>) -> Colour {
    let rgb = hex.and_then(parse_hex);
    if tool == Tool::Highlighter {
        let id = rgb.map_or(HighlighterId::Yellow, |c| nearest(c, &HIGHLIGHTERS));
        Colour::Highlighter(id)
    } else if tool == Tool::Pencil && rgb.is_none() {
        // 0.3 drew the pencil in its own grey.
        Colour::Ink(InkId::Grey)
    } else {
        Colour::Ink(rgb.map_or(InkId::Ink, |c| nearest(c, &INKS)))
    }
}

/// Whether [`colour`] keeps the colour exactly: no colour (the tool's own), or one of 0.3's own
/// colours for that tool (an ink for pens, a highlighter colour for the marker). Anything else
/// became the nearest one.
pub fn exact(tool: Tool, hex: Option<&str>) -> bool {
    let Some(hex) = hex else { return true };
    let Some(rgb) = parse_hex(hex) else {
        return false;
    };
    if tool == Tool::Highlighter {
        HIGHLIGHTERS.iter().any(|(c, _)| *c == rgb)
    } else {
        // The pencil's own greys (0.3 TOOLS.pencil) are Grey too.
        INKS.iter().any(|(c, _)| *c == rgb)
            || (tool == Tool::Pencil && (rgb == 0x9aa3ae || rgb == 0x8b939e))
    }
}

/// The default width of a 0.3 tool in 0.01 page units (`TOOLS[tool].width`).
pub fn default_width(tool: Tool) -> u16 {
    match tool {
        Tool::Fountain => 230,
        Tool::Ballpoint => 200,
        Tool::Pencil => 150,
        Tool::Highlighter => 1600,
    }
}

fn parse_hex(hex: &str) -> Option<u32> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn nearest<T: Copy>(rgb: u32, palette: &[(u32, T)]) -> T {
    let channels = |c: u32| [(c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff].map(i64::from);
    let target = channels(rgb);
    let distance = |c: u32| -> i64 {
        channels(c)
            .iter()
            .zip(target)
            .map(|(a, b)| (a - b) * (a - b))
            .sum()
    };
    // The palettes are not empty, so min_by_key always finds one; ties keep the first entry.
    palette
        .iter()
        .min_by_key(|(c, _)| distance(*c))
        .map_or(palette[0].1, |(_, id)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_0_3_colours_map_to_their_ids() {
        for (hex, id) in INKS {
            assert_eq!(
                colour(Tool::Fountain, Some(&format!("#{hex:06x}"))),
                Colour::Ink(id)
            );
        }
        for (hex, id) in HIGHLIGHTERS {
            assert_eq!(
                colour(Tool::Highlighter, Some(&format!("#{hex:06X}"))),
                Colour::Highlighter(id)
            );
        }
    }

    #[test]
    fn other_colours_take_the_nearest_ink() {
        assert_eq!(
            colour(Tool::Fountain, Some("#0000ff")),
            Colour::Ink(InkId::Blue)
        );
        assert_eq!(
            colour(Tool::Ballpoint, Some("#000000")),
            Colour::Ink(InkId::Ink)
        );
        assert_eq!(
            colour(Tool::Fountain, Some("#10898f")),
            Colour::Ink(InkId::Teal)
        );
        assert_eq!(colour(Tool::Fountain, None), Colour::Ink(InkId::Ink));
        assert_eq!(colour(Tool::Fountain, Some("red")), Colour::Ink(InkId::Ink));
        assert_eq!(colour(Tool::Pencil, None), Colour::Ink(InkId::Grey));
        assert_eq!(
            colour(Tool::Highlighter, None),
            Colour::Highlighter(HighlighterId::Yellow)
        );
    }

    #[test]
    fn exact_colours() {
        assert!(exact(Tool::Fountain, None));
        assert!(exact(Tool::Fountain, Some("#2453B8")));
        assert!(!exact(Tool::Fountain, Some("#2453b9")));
        assert!(!exact(Tool::Fountain, Some("#f5d33f")));
        assert!(exact(Tool::Highlighter, Some("#f5d33f")));
        assert!(exact(Tool::Pencil, Some("#9aa3ae")));
        assert!(!exact(Tool::Ballpoint, Some("blue")));
    }

    #[test]
    fn tools_and_widths() {
        assert_eq!(tool(Some("marker")), Tool::Highlighter);
        assert_eq!(tool(Some("pen")), Tool::Fountain);
        assert_eq!(tool(Some("brush")), Tool::Fountain);
        assert_eq!(default_width(Tool::Highlighter), 1600);
    }
}
