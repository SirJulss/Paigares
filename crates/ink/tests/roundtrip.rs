//! Property tests for stroke format v1: valid strokes survive encode and decode unchanged, and
//! every input the decoder accepts is the canonical encoding of what it decodes to.

use paigares_ink::{
    Channels, Colour, CustomColour, HighlighterId, InkId, InputKind, MAX_COORD, MAX_DUR_MS,
    MAX_PRESSURE, MAX_T0_MS, MAX_TILT, Point, RENDER_PROFILE, Stroke, Tone, Tool, decode, encode,
};
use proptest::prelude::*;

fn tool() -> impl Strategy<Value = Tool> {
    prop::sample::select(Tool::ALL.to_vec())
}

fn colour() -> impl Strategy<Value = Colour> {
    prop_oneof![
        prop::sample::select(InkId::ALL.to_vec()).prop_map(Colour::Ink),
        prop::sample::select(HighlighterId::ALL.to_vec()).prop_map(Colour::Highlighter),
        (any::<[u8; 3]>(), any::<bool>()).prop_map(|([r, g, b], dark)| {
            let tone = if dark { Tone::Dark } else { Tone::Light };
            Colour::Custom(CustomColour { r, g, b, tone })
        }),
    ]
}

fn input() -> impl Strategy<Value = InputKind> {
    (0u8..4).prop_map(InputKind::from_bits)
}

/// One raw sample: position, pressure, tilt and the time step to the next sample (0.5 ms units).
type Raw = (i32, i32, u16, i8, i8, u32);

/// Samples either anywhere in range (large jumps) or as a pen-like random walk (small steps).
fn raw_points(max_len: usize) -> impl Strategy<Value = Vec<Raw>> {
    let tilt = -MAX_TILT..=MAX_TILT;
    let anywhere = (
        -MAX_COORD..=MAX_COORD,
        -MAX_COORD..=MAX_COORD,
        0..=MAX_PRESSURE,
        tilt.clone(),
        tilt.clone(),
        // 65,535 steps of at most 15 s keep the sum below MAX_DUR_MS in 0.5 ms units.
        0u32..30_000,
    );
    let jumpy = prop::collection::vec(anywhere, 1..=max_len);
    let walk = (
        -30_000i32..30_000,
        -30_000i32..300_000,
        prop::collection::vec(
            (
                -200i32..200,
                -200i32..200,
                0..=MAX_PRESSURE,
                tilt.clone(),
                tilt,
                0u32..40,
            ),
            1..=max_len,
        ),
    )
        .prop_map(|(x0, y0, steps)| {
            let (mut x, mut y) = (x0, y0);
            steps
                .into_iter()
                .map(|(dx, dy, p, tx, ty, dt)| {
                    x += dx;
                    y += dy;
                    (x, y, p, tx, ty, dt)
                })
                .collect()
        });
    prop_oneof![jumpy, walk]
}

prop_compose! {
    fn stroke(max_len: usize)(
        tool in tool(),
        colour in colour(),
        width in 1u16..,
        input in input(),
        flags in any::<[bool; 5]>(),
        t0 in prop_oneof![0..=MAX_T0_MS, Just(MAX_T0_MS), 1_700_000_000_000u64..1_900_000_000_000],
        free_dur in 0..=MAX_DUR_MS,
        dur_pick in 0usize..3,
        raw in raw_points(max_len),
    ) -> Stroke {
        let [pressure, tilt, time, times_measured, clock_corrected] = flags;
        let channels = Channels { pressure, tilt, time };
        let mut t = 0u32;
        let points: Vec<Point> = raw
            .iter()
            .enumerate()
            .map(|(i, &(x, y, p, tx, ty, dt))| {
                if i > 0 {
                    t += dt;
                }
                Point {
                    x,
                    y,
                    pressure: if pressure { p } else { 0 },
                    tilt_x: if tilt { tx } else { 0 },
                    tilt_y: if tilt { ty } else { 0 },
                    t: if time { t } else { 0 },
                }
            })
            .collect();
        // With per-point times, dur must match their sum within 1 ms; pick any valid value.
        let dur = if time {
            let sum = u64::from(t);
            let candidates: Vec<u32> = [sum / 2, sum.div_ceil(2), (sum / 2) + 1, (sum / 2).saturating_sub(1)]
                .into_iter()
                .filter(|d| sum.abs_diff(2 * d) <= 2)
                .map(|d| d as u32)
                .collect();
            candidates[dur_pick % candidates.len()]
        } else {
            free_dur
        };
        Stroke {
            tool,
            colour,
            width,
            render_profile: RENDER_PROFILE,
            input,
            times_measured,
            clock_corrected,
            channels,
            t0,
            dur,
            points,
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn valid_strokes_round_trip(s in stroke(300)) {
        prop_assert_eq!(s.validate(), Ok(()));
        let bytes = encode(&s).unwrap();
        let back = decode(&bytes).unwrap();
        prop_assert_eq!(&back, &s);
        prop_assert_eq!(encode(&back).unwrap(), bytes);
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        if let Ok(s) = decode(&bytes) {
            prop_assert_eq!(encode(&s).unwrap(), bytes);
        }
    }

    #[test]
    fn mutated_strokes_are_rejected_or_canonical(
        s in stroke(40),
        at in any::<prop::sample::Index>(),
        xor in 1u8..,
        cut in any::<prop::sample::Index>(),
        tail in prop::collection::vec(any::<u8>(), 1..4),
    ) {
        let bytes = encode(&s).unwrap();

        let mut flipped = bytes.clone();
        flipped[at.index(bytes.len())] ^= xor;
        if let Ok(other) = decode(&flipped) {
            prop_assert_eq!(encode(&other).unwrap(), flipped);
        }

        let short = &bytes[..cut.index(bytes.len())];
        prop_assert!(decode(short).is_err());

        let mut long = bytes.clone();
        long.extend_from_slice(&tail);
        prop_assert!(decode(&long).is_err());
    }
}

/// Strokes of up to `MAX_POINTS` points round-trip too. One case takes about 80 ms, so this runs a
/// fixed 8 cases outside the `proptest!` macro: the macro lets `PROPTEST_CASES` override its
/// config, and the lab's 100,000 nightly cases would make this single test take hours.
/// `PROPTEST_CASES` scales only the cheap properties above (convention in `CLAUDE.md`).
#[test]
fn long_strokes_round_trip() {
    let config = ProptestConfig {
        cases: 8,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    proptest::test_runner::TestRunner::new(config)
        .run(&stroke(paigares_ink::MAX_POINTS), |s| {
            let bytes = encode(&s).unwrap();
            prop_assert_eq!(decode(&bytes).unwrap(), s);
            Ok(())
        })
        .unwrap();
}
