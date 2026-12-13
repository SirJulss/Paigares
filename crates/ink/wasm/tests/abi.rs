//! The interface as the TypeScript loader uses it, run natively: requests go into the input
//! buffer, results come out of the output buffer.

use paigares_ink::path::{Command, commands};
use paigares_ink::{Channels, Colour, InkId, Point, Stroke, Tool, decode, encode};
use paigares_ink_wasm::{ALL, State, Status};

fn f32s(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

fn u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

fn write(state: &mut State, bytes: &[u8]) {
    state.input_mut(bytes.len()).copy_from_slice(bytes);
}

/// A horizontal ballpoint stroke of width 2 from (x, y), 50 units long.
fn stroke(x: i32, y: i32) -> Vec<u8> {
    let mut s = Stroke::new(Tool::Ballpoint, Colour::Ink(InkId::Blue), 200);
    s.channels = Channels::default();
    s.points = (0..=10)
        .map(|i| Point {
            x: (x + i * 5) * 20,
            y: y * 20,
            ..Point::default()
        })
        .collect();
    encode(&s).unwrap()
}

fn samples(points: &[[i32; 6]]) -> Vec<u8> {
    points
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

#[test]
fn outline_returns_the_header_and_a_path() {
    let mut state = State::default();
    let bytes = stroke(100, 100);
    write(&mut state, &bytes);
    let n = state.outline(bytes.len(), false, 0);
    assert!(n > 0);
    let out = f32s(state.output());
    assert_eq!(out.len(), 12 + n as usize);
    // Ink from 99 to 151 and 99 to 101, rounded outwards; the end trails by the filter's lag.
    assert!(out[0] < 99.0 && out[0] > 98.99);
    assert!(out[2] > 150.7 && out[2] < 151.01, "{}", out[2]);
    assert_eq!(&out[4..12], [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 11.0, 1.0]);
    let path = commands(&out[12..]).unwrap();
    assert!(matches!(path[0], Command::Move(_)));
    assert_eq!(*path.last().unwrap(), Command::Close);

    // With a transform and a width override.
    let mut request = bytes.clone();
    for v in [2.0f32, 0.0, 0.0, 2.0, 10.0, 0.0] {
        request.extend_from_slice(&v.to_le_bytes());
    }
    write(&mut state, &request);
    assert!(state.outline(bytes.len(), true, 400) > 0);
    let out = f32s(state.output());
    assert!(out[0] < 210.0 - 4.0 && out[0] > 205.9, "{}", out[0]);
}

#[test]
fn bad_requests_are_refused() {
    let mut state = State::default();
    write(&mut state, &[1, 2, 3]);
    assert_eq!(state.outline(3, false, 0), Status::BadStroke as i32);
    assert_eq!(state.outline(9, false, 0), Status::ShortInput as i32);
    let bytes = stroke(0, 0);
    write(&mut state, &bytes);
    assert_eq!(
        state.outline(bytes.len(), true, 0),
        Status::ShortInput as i32
    );
    let mut flat = bytes.clone();
    flat.extend_from_slice(&[0; 24]);
    write(&mut state, &flat);
    assert_eq!(
        state.outline(bytes.len(), true, 0),
        Status::BadTransform as i32
    );
    write(&mut state, &bytes);
    assert_eq!(
        state.outline(bytes.len(), false, 70_000),
        Status::BadValue as i32
    );
    assert_eq!(state.live_push(0, 0), Status::NoLiveStroke as i32);
    assert_eq!(state.live_end(), Status::NoLiveStroke as i32);
    assert_eq!(
        state.live_begin(9, 0, 200, 0, 1, 0.0),
        Status::BadValue as i32
    );
    assert_eq!(
        state.live_begin(0, 9, 200, 0, 1, 0.0),
        Status::BadValue as i32
    );
    assert_eq!(
        state.live_begin(0, 0, 0, 0, 1, 0.0),
        Status::BadValue as i32
    );
    assert_eq!(
        state.live_begin(0, 0, 200, 0, 1, f64::NAN),
        Status::BadValue as i32
    );
    assert_eq!(
        state.scene_hit(1, [f64::NAN, 0.0, 0.0, 0.0], 1.0),
        Status::BadValue as i32
    );
    assert_eq!(state.scene_transform(1, 1, false), Status::Unknown as i32);
}

#[test]
fn a_live_stroke_from_pen_down_to_pen_up() {
    let mut state = State::default();
    assert_eq!(state.live_begin(0, 1, 230, 0, 1, 1_765_000_000_000.0), 0);

    // Pen-down: the first point shows as a dot in the tip, nothing is committed.
    write(&mut state, &samples(&[[2000, 2000, 500, 0, 0, 0]]));
    assert_eq!(state.live_push(1, 0), 1);
    let out = f32s(state.output());
    assert!(out[2] < out[0], "no committed path yet");
    assert!(out[6] > out[4], "a tip");
    assert_eq!(&out[8..12], [0.0, out[9], 1.0, 1.0]);
    assert!(out[9] > 0.0);

    // A few batches with one predicted sample each.
    let mut committed = 0.0;
    for i in 1..30 {
        let x = 2000 + i * 40;
        write(
            &mut state,
            &samples(&[
                [x, 2000, 500, 0, 0, i * 16],
                [x + 40, 2000, 500, 0, 0, i * 16 + 16],
            ]),
        );
        assert_eq!(state.live_push(1, 1), 1);
        let out = f32s(state.output());
        committed += out[8];
        assert_eq!(out.len(), 12 + out[8] as usize + out[9] as usize);
        // The tip reaches past the pen to the predicted sample.
        assert!(f64::from(out[6]) > f64::from(x) / 20.0 + 2.0);
    }
    assert!(committed > 0.0);

    let len = state.live_end();
    assert!(len > 0);
    let stroke = decode(state.output()).unwrap();
    assert_eq!(stroke.points.len(), 30);
    assert_eq!(stroke.colour, Colour::Ink(InkId::Blue));
    assert_eq!(stroke.width, 230);
    assert!(stroke.channels.pressure && stroke.channels.time && !stroke.channels.tilt);
    assert_eq!(stroke.t0, 1_765_000_000_000);
    assert_eq!(stroke.dur, 232);
    assert_eq!(state.live_end(), Status::NoLiveStroke as i32);
}

#[test]
fn a_page_index_from_put_to_erase() {
    let mut state = State::default();
    for (handle, y) in [(1u32, 100), (2, 120), (3, 500)] {
        let bytes = stroke(100, y);
        write(&mut state, &bytes);
        assert_eq!(state.scene_put(7, handle, bytes.len(), false, 0), 0);
        let b = f32s(state.output());
        assert!(b[1] < y as f32 && b[3] > y as f32);
    }
    // Another page is another index.
    assert_eq!(state.scene_hit(8, [125.0, 90.0, 125.0, 130.0], 1.0), 0);
    assert_eq!(state.scene_hit(7, [125.0, 90.0, 125.0, 130.0], 1.0), 2);
    assert_eq!(u32s(state.output()), [1, 2]);

    // Lasso around the first two.
    let polygon: Vec<u8> = [90.0f32, 90.0, 160.0, 90.0, 160.0, 130.0, 90.0, 130.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    write(&mut state, &polygon);
    assert_eq!(state.scene_lasso(7, 4), 2);
    assert_eq!(u32s(state.output()), [1, 2]);

    assert_eq!(state.scene_pick(7, 120.0, 101.0, 3.0), 1);
    assert_eq!(u32s(state.output()), [1]);
    assert_eq!(state.scene_pick(7, 120.0, 300.0, 3.0), 0);

    write(
        &mut state,
        &[1u32, 3]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    );
    assert_eq!(state.scene_bounds(7, 2), 1);
    let b = f32s(state.output());
    assert!(b[1] < 99.0 && b[3] > 501.0);
    assert_eq!(state.scene_bounds(7, ALL), 1);
    assert_eq!(state.scene_bounds(9, ALL), 0);

    // Move stroke 3 up to y = 110 and cut all three with one sweep.
    let xf: Vec<u8> = [1.0f32, 0.0, 0.0, 1.0, 0.0, -390.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    write(&mut state, &xf);
    assert_eq!(state.scene_transform(7, 3, true), 0);
    assert_eq!(
        state.scene_erase(7, [125.0, 90.0, 125.0, 130.0], 2.0, 100),
        3
    );
    let out = state.output().to_vec();
    let mut at = 0;
    let mut next = 100;
    for parent in [1u32, 2, 3] {
        let head = u32s(&out[at..at + 8]);
        assert_eq!(head, [parent, 2]);
        at += 8;
        for _ in 0..2 {
            let piece = u32s(&out[at..at + 8]);
            assert_eq!(piece[0], next);
            next += 1;
            let len = piece[1] as usize;
            at += 8 + 16;
            let s = decode(&out[at..at + len]).unwrap();
            assert!(s.points.len() >= 5);
            at += len.next_multiple_of(4);
        }
    }
    assert_eq!(at, out.len());

    assert_eq!(state.scene_remove(7, 100), 1);
    assert_eq!(state.scene_remove(7, 100), 0);
    assert_eq!(state.scene_drop(7), 1);
    assert_eq!(state.scene_hit(7, [125.0, 90.0, 125.0, 130.0], 1.0), 0);
}

#[test]
fn the_self_test_returns_the_digest() {
    let mut state = State::default();
    assert_eq!(state.selftest(3, 1), 8);
    let digest = u64::from_le_bytes(state.output().try_into().unwrap());
    assert_eq!(digest, paigares_ink::selftest::digest(3, 1));
}
