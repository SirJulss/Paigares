//! Golden vectors for stroke format v1: fixed strokes and their exact bytes.
//!
//! Strokes are stored forever (ADR-0004), so the byte layout must never change by accident. The
//! round-trip and property tests pass for any encoder and decoder that agree with each other (for
//! example interleaved instead of columnar deltas, or another channel order); these vectors do
//! not. The hex strings were written from the layout table in `crates/ink/README.md` by a separate
//! encoder, not taken from this crate's output.
//!
//! Changing one of these vectors needs format version 2 and a migration, never an edit here.

use paigares_ink::{
    Channels, Colour, CustomColour, HighlighterId, InkId, InputKind, Point, RENDER_PROFILE, Stroke,
    Tone, Tool, decode, encode,
};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn check(stroke: &Stroke, golden: &str) {
    assert_eq!(
        hex(&encode(stroke).unwrap()),
        golden,
        "encoding of {stroke:?}"
    );
    assert_eq!(&decode(&unhex(golden)).unwrap(), stroke);
}

/// Every channel: pressure, tilt and per-point time; a pen stroke in blue with a 7-byte t0.
#[test]
fn ballpoint_with_pressure_tilt_and_time() {
    let stroke = Stroke {
        tool: Tool::Ballpoint,
        colour: Colour::Ink(InkId::Blue),
        width: 230,
        render_profile: RENDER_PROFILE,
        input: InputKind::Pen,
        times_measured: true,
        clock_corrected: false,
        channels: Channels {
            pressure: true,
            tilt: true,
            time: true,
        },
        t0: 1_765_584_000_000,
        dur: 25,
        points: vec![
            Point {
                x: 1000,
                y: -2000,
                pressure: 512,
                tilt_x: -10,
                tilt_y: 45,
                t: 0,
            },
            Point {
                x: 1010,
                y: -1990,
                pressure: 600,
                tilt_x: -8,
                tilt_y: 44,
                t: 20,
            },
            Point {
                x: 1005,
                y: -1985,
                pressure: 590,
                tilt_x: -8,
                tilt_y: 46,
                t: 50,
            },
        ],
    };
    // version 01, flags 0f, tool 01, profile 01, colour 01, width e600, t0 80a887a8b133, dur 19,
    // n 03, x0 d00f, y0 9f1f, p0 8004, tx0 13, ty0 5a, dx 1409, dy 140a, dp b00113, dtx 0400,
    // dty 0104, dt 141e
    check(
        &stroke,
        "010f010101e60080a887a8b1331903d00f9f1f8004135a1409140ab0011304000104141e",
    );
}

/// A custom colour on dark paper, touch input, clock corrected, imported times, pressure only.
#[test]
fn custom_colour_touch_pressure_only() {
    let stroke = Stroke {
        tool: Tool::Fountain,
        colour: Colour::Custom(CustomColour {
            r: 0x12,
            g: 0x34,
            b: 0x56,
            tone: Tone::Dark,
        }),
        width: 35,
        render_profile: RENDER_PROFILE,
        input: InputKind::Touch,
        times_measured: false,
        clock_corrected: true,
        channels: Channels {
            pressure: true,
            tilt: false,
            time: false,
        },
        t0: 0,
        dur: 1200,
        points: vec![
            Point {
                x: -70_000,
                y: 300_000,
                pressure: 0,
                ..Point::default()
            },
            Point {
                x: -69_800,
                y: 300_064,
                pressure: 1023,
                ..Point::default()
            },
            Point {
                x: -69_800,
                y: 299_000,
                pressure: 1,
                ..Point::default()
            },
        ],
    };
    // version 01, flags 31, tool 00, profile 01, colour ff 12345601, width 2300, t0 00, dur b009,
    // n 03, x0 dfc508, y0 c0cf24, p0 00, dx 900300, dy 8001cf10, dp fe0ffb0f
    check(
        &stroke,
        "01310001ff12345601230000b00903dfc508c0cf24009003008001cf10fe0ffb0f",
    );
}

/// One point, no channels: a highlighter dot made with a mouse.
#[test]
fn single_point_highlighter() {
    let stroke = Stroke {
        tool: Tool::Highlighter,
        colour: Colour::Highlighter(HighlighterId::Yellow),
        width: 800,
        render_profile: RENDER_PROFILE,
        input: InputKind::Mouse,
        times_measured: true,
        clock_corrected: false,
        channels: Channels::default(),
        t0: 1_700_000_000_123,
        dur: 0,
        points: vec![Point::default()],
    };
    // version 01, flags 48, tool 03, profile 01, colour 10, width 2003, t0 fbd095ffbc31, dur 00,
    // n 01, x0 00, y0 00
    check(&stroke, "01480301102003fbd095ffbc3100010000");
}

/// The vectors above are for render profile 1, the only one so far.
#[test]
fn render_profile_is_one() {
    assert_eq!(RENDER_PROFILE, 1);
}
