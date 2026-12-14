use super::*;
use proptest::prelude::*;

fn ev(kind: Kind, pos: Option<(f64, f64)>, time: f64) -> RawEvent {
    RawEvent {
        kind,
        tool: Tool::Pen,
        pos,
        pressure: Some(0.5),
        tilt: Some((0.1, -0.2)),
        time,
    }
}

fn motion(x: f64, y: f64, time: f64) -> RawEvent {
    ev(Kind::Motion, Some((x, y)), time)
}

fn phases(batches: &[Batch]) -> Vec<Phase> {
    batches.iter().map(|b| b.phase).collect()
}

/// Mirrors the TypeScript decoder: header, then samples.
#[derive(Debug, PartialEq)]
struct Decoded {
    phase: u32,
    tool: u32,
    flags: u32,
    id: u32,
    t0: f64,
    flush: f64,
    samples: Vec<[f64; SAMPLE_FIELDS]>,
}

fn decode(msg: &str) -> Decoded {
    let v: Vec<serde_json::Value> = serde_json::from_str(msg).expect("valid JSON");
    let nums: Vec<f64> = v
        .iter()
        .map(|x| x.as_f64().expect("numbers only"))
        .collect();
    assert_eq!(nums[0], f64::from(WIRE_VERSION));
    let n = nums[7] as usize;
    assert_eq!(nums.len(), HEADER_FIELDS + n * SAMPLE_FIELDS);
    let samples = nums[HEADER_FIELDS..]
        .chunks(SAMPLE_FIELDS)
        .map(|c| c.try_into().unwrap())
        .collect();
    Decoded {
        phase: nums[1] as u32,
        tool: nums[2] as u32,
        flags: nums[3] as u32,
        id: nums[4] as u32,
        t0: nums[5],
        flush: nums[6],
        samples,
    }
}

// ----- numbers -----

#[test]
fn numbers_are_short_and_valid_json() {
    let mut s = String::new();
    for (v, d) in [
        (1.0, 3),
        (1.25, 3),
        (-0.0001, 3),
        (f64::NAN, 3),
        (f64::INFINITY, 1),
        (12.3456, 1),
        (100.0, 0),
    ] {
        num(&mut s, v, d);
        s.push(' ');
    }
    assert_eq!(s, "1 1.25 0 0 0 12.3 100 ");
}

// ----- clock -----

#[test]
fn clock_keeps_the_smallest_delay() {
    let mut c = EventClock::default();
    // Event times 1000, 1002, 1004 ms; seen after 5, 1 and 3 ms.
    assert_eq!(c.map(1000, 5005.0), 5005.0);
    assert_eq!(c.map(1002, 5003.0), 5003.0);
    // Offset minimum is 4001 now, so 1004 maps to 5005 although it was seen at 5007.
    assert_eq!(c.map(1004, 5007.0), 5005.0);
}

#[test]
fn clock_never_maps_into_the_future() {
    let mut c = EventClock::default();
    let mut now = 100.0;
    for i in 0..5000u32 {
        now += 1.0 + f64::from(i % 7);
        let raw = 50 + i * 3;
        let t = c.map(raw, now);
        assert!(t <= now, "{t} > {now}");
    }
}

#[test]
fn clock_forgets_old_offsets() {
    let mut c = EventClock::default();
    c.map(1000, 1000.0); // offset 0
    // The compositor clock jumps back by 500 ms: offsets are 500 from now on.
    let mut last = 0.0;
    for k in 1..400u32 {
        let now = 1000.0 + f64::from(k) * 10.0;
        last = c.map(500 + k * 10, now);
    }
    // After more than two windows the old minimum is gone: times match `now` again.
    assert_eq!(last, 1000.0 + 399.0 * 10.0);
}

#[test]
fn clock_survives_the_u32_wrap() {
    let mut c = EventClock::default();
    let start = u32::MAX - 4;
    assert_eq!(c.map(start, 10_000.0), 10_000.0);
    // Ten ms later the raw time has wrapped to 5.
    assert_eq!(c.map(5, 10_010.0), 10_010.0);
    assert_eq!(c.map(8, 10_014.0), 10_013.0);
}

#[test]
fn synthetic_events_map_to_now() {
    let mut c = EventClock::default();
    assert_eq!(c.map(0, 42.5), 42.5);
}

// ----- state machine -----

#[test]
fn a_stroke_goes_prox_in_hover_down_move_up_prox_out() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::ProximityIn, None, 0.0));
    b.push(motion(10.0, 10.0, 1.0));
    b.flush();
    b.push(ev(Kind::Press(1), Some((11.0, 10.0)), 2.0));
    b.push(motion(12.0, 10.0, 3.0));
    b.push(motion(13.0, 10.0, 4.0));
    b.push(ev(Kind::Release(1), Some((14.0, 10.0)), 5.0));
    b.push(ev(Kind::ProximityOut, None, 6.0));
    let out = b.drain_batches();
    assert_eq!(
        phases(&out),
        [
            Phase::ProximityIn,
            Phase::Hover,
            Phase::Down,
            Phase::Move,
            Phase::Up,
            Phase::ProximityOut
        ]
    );
    assert!(out[0].samples.is_empty());
    assert_eq!(out[2].samples.len(), 1);
    assert_eq!(out[3].samples.len(), 2);
    assert_eq!(out[4].samples[0].x, 14.0);
    assert!(out.iter().all(|x| x.id == 1));
    assert_eq!(out[2].samples[0].pressure, Some(32768));
    let (tx, ty) = out[2].samples[0].tilt.unwrap();
    assert!((tx - 9.0).abs() < 1e-9 && (ty + 18.0).abs() < 1e-9);
    assert!(!b.has_pending());
}

#[test]
fn leaving_range_while_down_cancels() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Press(1), Some((1.0, 1.0)), 0.0));
    b.push(motion(2.0, 2.0, 1.0));
    b.push(ev(Kind::ProximityOut, None, 2.0));
    assert_eq!(
        phases(&b.drain_batches()),
        [
            Phase::ProximityIn,
            Phase::Down,
            Phase::Move,
            Phase::Cancel,
            Phase::ProximityOut
        ]
    );
    assert!(!b.is_down());
}

#[test]
fn grab_broken_cancels_only_a_contact() {
    let mut b = Batcher::new(90.0);
    b.push(motion(1.0, 1.0, 0.0));
    b.push(ev(Kind::Cancel, None, 1.0));
    b.flush();
    assert_eq!(
        phases(&b.drain_batches()),
        [Phase::ProximityIn, Phase::Hover]
    );
    b.push(ev(Kind::Press(1), Some((1.0, 1.0)), 2.0));
    b.push(ev(Kind::Cancel, None, 3.0));
    b.push(ev(Kind::Release(1), Some((1.0, 1.0)), 4.0));
    assert_eq!(phases(&b.drain_batches()), [Phase::Down, Phase::Cancel]);
}

#[test]
fn switching_to_the_eraser_end_is_a_new_pointer() {
    let mut b = Batcher::new(90.0);
    b.push(motion(1.0, 1.0, 0.0));
    let mut e = motion(1.0, 1.0, 1.0);
    e.tool = Tool::Eraser;
    b.push(e);
    b.flush();
    let out = b.drain_batches();
    assert_eq!(
        phases(&out),
        [
            Phase::ProximityIn,
            Phase::Hover,
            Phase::ProximityOut,
            Phase::ProximityIn,
            Phase::Hover
        ]
    );
    assert_eq!(out[4].tool, Tool::Eraser);
    assert_eq!(out[4].id, 2);
    assert_eq!(out[0].id, 1);
}

#[test]
fn barrel_press_sets_the_flag_and_splits_the_batch() {
    let mut b = Batcher::new(90.0);
    b.push(motion(1.0, 1.0, 0.0));
    b.push(ev(Kind::Press(3), Some((1.0, 1.0)), 1.0));
    b.push(ev(Kind::Press(1), Some((1.0, 1.0)), 2.0));
    b.push(motion(2.0, 1.0, 3.0));
    b.push(ev(Kind::Release(3), Some((2.0, 1.0)), 4.0));
    b.push(motion(3.0, 1.0, 5.0));
    b.flush();
    let out = b.drain_batches();
    assert_eq!(
        phases(&out),
        [
            Phase::ProximityIn,
            Phase::Hover,
            Phase::Down,
            Phase::Move,
            Phase::Move
        ]
    );
    assert_eq!(out[1].flags & FLAG_BARREL, 0);
    assert_ne!(out[2].flags & FLAG_BARREL, 0);
    assert_ne!(out[3].flags & FLAG_BARREL, 0);
    assert_eq!(out[4].flags & FLAG_BARREL, 0);
}

#[test]
fn a_second_tip_press_and_a_stray_release_change_nothing() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Release(1), Some((1.0, 1.0)), 0.0));
    b.push(ev(Kind::Press(1), Some((1.0, 1.0)), 1.0));
    b.push(ev(Kind::Press(1), Some((1.0, 1.0)), 2.0));
    assert_eq!(
        phases(&b.drain_batches()),
        [Phase::ProximityIn, Phase::Down]
    );
}

#[test]
fn motion_without_a_position_is_skipped() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Motion, None, 0.0));
    b.flush();
    assert_eq!(phases(&b.drain_batches()), [Phase::ProximityIn]);
}

#[test]
fn missing_axes_clear_the_flags() {
    let mut b = Batcher::new(90.0);
    let mut e = motion(1.0, 1.0, 0.0);
    e.pressure = None;
    e.tilt = None;
    b.push(e);
    b.flush();
    let out = b.drain_batches();
    assert_eq!(out[1].flags, 0);
    let msg = decode(&out[1].encode(1.0));
    assert_eq!(msg.samples[0][2], 0.0);
}

#[test]
fn a_late_subscriber_is_told_that_the_pen_is_near() {
    let mut b = Batcher::new(90.0);
    // No pen in range: nothing to tell.
    b.announce(1.0);
    assert!(b.drain_batches().is_empty());

    // The pen came into range before anyone subscribed; its proximity-in went to nobody.
    b.push(motion(1.0, 2.0, 10.0));
    b.flush();
    b.drain_batches();
    b.announce(20.0);
    let out = b.drain_batches();
    assert_eq!(phases(&out), [Phase::ProximityIn]);
    assert_eq!((out[0].id, out[0].tool, out[0].t0), (1, Tool::Pen, 20.0));
    assert!(out[0].samples.is_empty());
    // It is the same pointer: the hover that follows carries the same id.
    b.push(motion(2.0, 2.0, 21.0));
    b.flush();
    let out = b.drain_batches();
    assert_eq!(phases(&out), [Phase::Hover]);
    assert_eq!(out[0].id, 1);

    // Motion that waits for its flush stays in order behind nothing: it goes out first.
    b.push(motion(3.0, 2.0, 22.0));
    b.announce(23.0);
    assert_eq!(
        phases(&b.drain_batches()),
        [Phase::Hover, Phase::ProximityIn]
    );

    // Out of range again: nothing to tell.
    b.push(ev(Kind::ProximityOut, None, 30.0));
    b.drain_batches();
    b.announce(31.0);
    assert!(b.drain_batches().is_empty());
}

// ----- batching -----

#[test]
fn a_batch_spans_less_than_8_ms() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Press(1), Some((0.0, 0.0)), 0.0));
    for i in 1..=20 {
        b.push(motion(f64::from(i), 0.0, f64::from(i)));
    }
    b.flush();
    let out = b.drain_batches();
    let moves: Vec<_> = out.iter().filter(|x| x.phase == Phase::Move).collect();
    assert_eq!(moves.len(), 3);
    for m in moves {
        let span = m.samples.last().unwrap().time - m.t0;
        assert!(span < MAX_SPAN_MS);
    }
}

#[test]
fn a_span_just_below_8_ms_is_written_as_8() {
    // The wire keeps three decimals, so the last sample of a batch may read exactly 8 ms.
    let mut b = Batcher::new(90.0);
    b.push(motion(0.0, 0.0, 1.0e8));
    b.push(motion(1.0, 0.0, 1.0e8 + 7.9998));
    b.flush();
    let out = b.drain_batches();
    assert_eq!(phases(&out), [Phase::ProximityIn, Phase::Hover]);
    assert_eq!(out[1].samples.len(), 2);
    assert_eq!(decode(&out[1].encode(1.0e8 + 8.0)).samples[1][5], 8.0);
}

#[test]
fn a_batch_holds_at_most_48_samples() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Press(1), Some((0.0, 0.0)), 0.0));
    for i in 0..100 {
        b.push(motion(f64::from(i), 0.0, 1.0 + f64::from(i) * 0.01));
    }
    // 48 + 48 went out inline, 4 wait for the idle flush.
    assert!(b.has_pending());
    let out = b.drain_batches();
    assert_eq!(phases(&out)[2..], [Phase::Move, Phase::Move]);
    assert!(out[2..].iter().all(|x| x.samples.len() == MAX_SAMPLES));
    b.flush();
    assert_eq!(b.drain_batches()[0].samples.len(), 4);
}

#[test]
fn encode_writes_the_header_and_relative_times() {
    let mut b = Batcher::new(90.0);
    b.push(ev(Kind::Press(1), Some((10.5, 20.25)), 1000.0));
    b.push(motion(11.0, 21.0, 1001.0));
    b.push(motion(12.0, 22.0, 1003.0));
    b.flush();
    let msgs = b.drain(1004.5);
    assert_eq!(
        msgs[1],
        "[1,1,0,6,1,1000,1004.5,1,10.5,20.25,32768,9,-18,0]"
    );
    assert_eq!(
        msgs[2],
        "[1,2,0,6,1,1001,1004.5,2,11,21,32768,9,-18,0,12,22,32768,9,-18,2]"
    );
    assert_eq!(msgs[0], "[1,5,0,0,1,1000,1004.5,0]");
}

/// The shared golden file: the TypeScript receiver decodes the same messages
/// (`packages/ink/src/input/linux-helper.test.ts`). `UPDATE_FIXTURES=1` rewrites it.
#[test]
fn golden_messages_match_the_fixture() {
    let mut b = Batcher::new(90.0);
    let mut msgs = Vec::new();
    fn step(b: &mut Batcher, msgs: &mut Vec<String>, e: RawEvent) {
        b.push(e);
        msgs.extend(b.drain(e.time + 0.5));
    }
    step(&mut b, &mut msgs, ev(Kind::ProximityIn, None, 5000.0));
    step(&mut b, &mut msgs, motion(100.0, 200.0, 5001.0));
    b.flush();
    msgs.extend(b.drain(5001.5));
    step(
        &mut b,
        &mut msgs,
        ev(Kind::Press(1), Some((100.25, 200.5)), 5002.0),
    );
    step(&mut b, &mut msgs, motion(101.0, 201.0, 5003.0));
    step(&mut b, &mut msgs, motion(102.0, 202.0, 5004.0));
    b.flush();
    msgs.extend(b.drain(5004.25));
    step(
        &mut b,
        &mut msgs,
        ev(Kind::Press(2), Some((102.0, 202.0)), 5005.0),
    );
    step(&mut b, &mut msgs, motion(103.0, 203.0, 5006.0));
    step(
        &mut b,
        &mut msgs,
        ev(Kind::Release(1), Some((103.5, 203.5)), 5007.0),
    );
    let mut eraser = motion(50.0, 60.0, 5010.0);
    eraser.tool = Tool::Eraser;
    eraser.pressure = None;
    eraser.tilt = None;
    step(&mut b, &mut msgs, eraser);
    b.flush();
    msgs.extend(b.drain(5010.5));
    step(&mut b, &mut msgs, ev(Kind::ProximityOut, None, 5011.0));

    let text = format!("[\n  {}\n]\n", msgs.join(",\n  "));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/wire-v1.json");
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let golden = std::fs::read_to_string(path).expect("fixture exists");
    assert_eq!(
        text, golden,
        "run with UPDATE_FIXTURES=1 after a format change"
    );
}

fn arb_event() -> impl Strategy<Value = RawEvent> {
    let kind = prop_oneof![
        8 => Just(Kind::Motion),
        1 => (1u32..10).prop_map(Kind::Press),
        1 => (1u32..10).prop_map(Kind::Release),
        1 => Just(Kind::ProximityIn),
        1 => Just(Kind::ProximityOut),
        1 => Just(Kind::Cancel),
    ];
    let coord = prop_oneof![-1.0e9..1.0e9f64, Just(f64::NAN), Just(f64::INFINITY)];
    (
        kind,
        prop::bool::ANY,
        prop::option::of((coord.clone(), coord)),
        prop::option::of(-2.0..2.0f64),
        prop::option::of((-3.0..3.0f64, -3.0..3.0f64)),
        0.0..5.0f64,
    )
        .prop_map(|(kind, eraser, pos, pressure, tilt, dt)| RawEvent {
            kind,
            tool: if eraser { Tool::Eraser } else { Tool::Pen },
            pos,
            pressure,
            tilt,
            time: dt,
        })
}

proptest! {
    /// Every message is valid JSON of numbers only, stays below the 8 KiB direct-eval limit,
    /// and decodes to what was batched. Down and up are alone; contacts are balanced.
    #[test]
    fn messages_are_small_numeric_and_round_trip(events in prop::collection::vec(arb_event(), 1..400)) {
        let mut b = Batcher::new(90.0);
        let mut t = 1.0e8; // a day of uptime: f64 keeps sub-ms precision
        let mut down = false;
        for mut e in events {
            t += e.time;
            e.time = t;
            b.push(e);
            if e.kind == Kind::Motion && (e.time as u64).is_multiple_of(3) {
                b.flush();
            }
            for batch in b.drain_batches() {
                let msg = batch.encode(t);
                prop_assert!(msg.len() < 8192, "{} bytes", msg.len());
                prop_assert!(msg.bytes().all(|c| c.is_ascii_digit() || b"[],.-".contains(&c)));
                let d = decode(&msg);
                prop_assert_eq!(d.phase, batch.phase as u32);
                prop_assert_eq!(d.tool, batch.tool as u32);
                prop_assert_eq!(d.flags, batch.flags);
                prop_assert_eq!(d.id, batch.id);
                prop_assert!((d.t0 - batch.t0).abs() <= 0.0005 + 1e-6);
                prop_assert!((d.flush - t).abs() <= 0.0005 + 1e-6);
                prop_assert_eq!(d.samples.len(), batch.samples.len());
                prop_assert!(batch.samples.len() <= MAX_SAMPLES);
                for (s, got) in batch.samples.iter().zip(&d.samples) {
                    prop_assert!((got[0] - s.x.clamp(-1.0e6, 1.0e6)).abs() <= 0.0005 + 1e-6);
                    prop_assert!((got[5] - (s.time - batch.t0)).abs() <= 0.0005 + 1e-6);
                    // The span is checked before the wire rounds it: 7.9998 ms is written as 8.
                    prop_assert!(got[5] >= 0.0 && s.time - batch.t0 < MAX_SPAN_MS);
                }
                match batch.phase {
                    Phase::Down => {
                        prop_assert!(!down);
                        prop_assert_eq!(batch.samples.len(), 1);
                        down = true;
                    }
                    Phase::Up | Phase::Cancel => {
                        prop_assert!(down);
                        prop_assert!(batch.samples.len() <= 1);
                        down = false;
                    }
                    Phase::Move => prop_assert!(down),
                    Phase::Hover => prop_assert!(!down),
                    Phase::ProximityIn | Phase::ProximityOut => {
                        prop_assert!(batch.samples.is_empty());
                        prop_assert!(!down);
                    }
                }
            }
        }
    }
}
