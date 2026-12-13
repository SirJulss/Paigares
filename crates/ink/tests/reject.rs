//! One test per validation rule of stroke format v1 (architecture §4.3).

use paigares_ink::{
    Channels, Colour, ErrorKind, InkId, MAX_COORD, MAX_DUR_MS, MAX_POINTS, MAX_T0_MS, Point,
    Stroke, Tool, decode, encode,
};

/// A small valid stroke with pressure, tilt and per-point time.
fn valid() -> Stroke {
    let mut s = Stroke::new(Tool::Fountain, Colour::Ink(InkId::Ink), 230);
    s.channels = Channels {
        pressure: true,
        tilt: true,
        time: true,
    };
    s.t0 = 1_797_000_000_000;
    s.dur = 10;
    s.points = vec![
        Point {
            x: 100,
            y: 200,
            pressure: 400,
            tilt_x: 10,
            tilt_y: -5,
            t: 0,
        },
        Point {
            x: 150,
            y: 180,
            pressure: 450,
            tilt_x: 11,
            tilt_y: -5,
            t: 20,
        },
    ];
    s
}

fn kind(bytes: &[u8]) -> ErrorKind {
    decode(bytes).expect_err("must be rejected").kind
}

/// Appends unsigned LEB128.
fn uleb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let g = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(g);
            return;
        }
        out.push(g | 0x80);
    }
}

fn zz(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

/// Hand-written encoding of a stroke without optional channels, for crafting invalid input.
/// `n` and `xs` may disagree on purpose.
fn craft(n: u64, t0: u64, dur: u64, xs: &[i64]) -> Vec<u8> {
    let mut b = vec![1, 0, 0, 1, 0, 100, 0];
    uleb(&mut b, t0);
    uleb(&mut b, dur);
    uleb(&mut b, n);
    if let Some((first, rest)) = xs.split_first() {
        uleb(&mut b, zz(*first));
        uleb(&mut b, 0); // y0
        for w in xs.windows(2) {
            uleb(&mut b, zz(w[1] - w[0]));
        }
        for _ in rest {
            uleb(&mut b, 0); // dy
        }
    }
    b
}

#[test]
fn the_valid_sample_decodes() {
    let s = valid();
    assert_eq!(decode(&encode(&s).unwrap()), Ok(s));
    assert_eq!(decode(&craft(2, 0, 0, &[5, 9])).unwrap().points[1].x, 9);
}

#[test]
fn rejects_wrong_version() {
    let mut b = encode(&valid()).unwrap();
    for v in [0, 2, 0xff] {
        b[0] = v;
        assert_eq!(kind(&b), ErrorKind::Version(v));
    }
}

#[test]
fn rejects_reserved_flag_bit() {
    let mut b = encode(&valid()).unwrap();
    b[1] |= 0x80;
    let err = decode(&b).unwrap_err();
    assert_eq!((err.offset, err.kind), (1, ErrorKind::ReservedFlag));
}

#[test]
fn rejects_reserved_tool_profile_colour_and_tone() {
    let base = encode(&valid()).unwrap();
    let mut b = base.clone();
    b[2] = 4;
    assert_eq!(kind(&b), ErrorKind::Tool(4));

    for p in [0, 2] {
        let mut b = base.clone();
        b[3] = p;
        assert_eq!(kind(&b), ErrorKind::RenderProfile(p));
    }

    for c in [8, 15, 21, 254] {
        let mut b = base.clone();
        b[4] = c;
        assert_eq!(kind(&b), ErrorKind::Colour(c));
    }

    // Custom colour with a reserved tone byte.
    let mut b = base[..4].to_vec();
    b.extend_from_slice(&[255, 1, 2, 3, 2]);
    b.extend_from_slice(&base[5..]);
    let err = decode(&b).unwrap_err();
    assert_eq!((err.offset, err.kind), (8, ErrorKind::Tone(2)));
}

#[test]
fn rejects_zero_width() {
    let mut b = encode(&valid()).unwrap();
    b[5] = 0;
    b[6] = 0;
    assert_eq!(kind(&b), ErrorKind::ZeroWidth);
}

#[test]
fn rejects_point_count_zero_and_too_many() {
    assert_eq!(kind(&craft(0, 0, 0, &[])), ErrorKind::PointCount(0));
    let too_many = MAX_POINTS as u64 + 1;
    assert_eq!(
        kind(&craft(too_many, 0, 0, &[0])),
        ErrorKind::PointCount(too_many)
    );
}

#[test]
fn rejects_overlong_leb128() {
    // t0 = 5 written in two bytes.
    let mut b = vec![1, 0, 0, 1, 0, 100, 0, 0x85, 0x00];
    b.extend_from_slice(&[0, 1, 0, 0]);
    let err = decode(&b).unwrap_err();
    assert_eq!((err.offset, err.kind), (7, ErrorKind::OverlongVarint));

    // Two points; the x delta 0 is written in two bytes, then dy = 0.
    let mut b = craft(2, 0, 0, &[0]);
    let dx_at = b.len();
    b.extend_from_slice(&[0x80, 0x00, 0x00]);
    let err = decode(&b).unwrap_err();
    assert_eq!((err.offset, err.kind), (dx_at, ErrorKind::OverlongVarint));
}

#[test]
fn rejects_leb128_overflow() {
    let mut b = vec![1, 0, 0, 1, 0, 100, 0];
    b.extend_from_slice(&[0xff; 10]);
    b.push(0x01);
    assert_eq!(kind(&b), ErrorKind::VarintOverflow);
}

#[test]
fn rejects_times_out_of_range() {
    assert_eq!(
        kind(&craft(1, MAX_T0_MS + 1, 0, &[0])),
        ErrorKind::StartTime
    );
    assert!(decode(&craft(1, MAX_T0_MS, 0, &[0])).is_ok());
    assert_eq!(
        kind(&craft(1, 0, u64::from(MAX_DUR_MS) + 1, &[0])),
        ErrorKind::Duration
    );
}

#[test]
fn rejects_coordinates_beyond_2_pow_24() {
    let max = i64::from(MAX_COORD);
    assert!(decode(&craft(1, 0, 0, &[max])).is_ok());
    assert!(decode(&craft(1, 0, 0, &[-max])).is_ok());
    assert_eq!(kind(&craft(1, 0, 0, &[max + 1])), ErrorKind::Coordinate);
    assert_eq!(kind(&craft(1, 0, 0, &[-max - 1])), ErrorKind::Coordinate);
    // A delta that leaves the range for one point only, then comes back.
    assert_eq!(
        kind(&craft(3, 0, 0, &[max, max + 1, 0])),
        ErrorKind::Coordinate
    );
}

/// Two points at the origin with one optional channel (`flag`): the first value `v0` (written
/// by `first`) and one delta `dv` (zigzag). Times are 0 and there is no per-point time.
fn craft_channel(flag: u8, first: impl Fn(&mut Vec<u8>), dv: i64, second_axis: bool) -> Vec<u8> {
    let mut b = vec![1, flag, 0, 1, 0, 100, 0, 0, 0, 2];
    b.extend_from_slice(&[0, 0]); // x0, y0
    first(&mut b);
    b.extend_from_slice(&[0, 0]); // dx, dy
    uleb(&mut b, zz(dv));
    if second_axis {
        b.push(0); // dty
    }
    b
}

#[test]
fn rejects_pressure_and_tilt_out_of_range() {
    let pressure = |p0: u64, dp: i64| craft_channel(0x01, |b| uleb(b, p0), dp, false);
    assert_eq!(
        decode(&pressure(1000, 23)).unwrap().points[1].pressure,
        1023
    );
    assert_eq!(kind(&pressure(1000, 24)), ErrorKind::Pressure);
    assert_eq!(kind(&pressure(1024, 0)), ErrorKind::Pressure);
    assert_eq!(kind(&pressure(0, -1)), ErrorKind::Pressure);

    // Tilt carries two axes: tx0, ty0, then the dtx and dty columns.
    let tilt = |tx0: i64, dtx: i64| {
        craft_channel(
            0x02,
            |b| {
                uleb(b, zz(tx0));
                uleb(b, 0);
            },
            dtx,
            true,
        )
    };
    assert_eq!(decode(&tilt(-90, 180)).unwrap().points[1].tilt_x, 90);
    assert_eq!(kind(&tilt(90, 1)), ErrorKind::Tilt);
    assert_eq!(kind(&tilt(-91, 0)), ErrorKind::Tilt);
}

#[test]
fn rejects_time_sum_off_by_more_than_one_ms() {
    let s = valid(); // dt = 20 half-ms = 10 ms = dur
    for dur in [9, 10, 11] {
        let mut ok = s.clone();
        ok.dur = dur;
        assert!(decode(&encode(&ok).unwrap()).is_ok(), "dur {dur}");
    }
    // Craft dur = 12 ms by editing the encoded dur byte of the valid stroke.
    let b = encode(&s).unwrap();
    let mut wrong = b.clone();
    let dur_at = 7 + 6; // t0 takes 6 bytes
    assert_eq!(wrong[dur_at], 10);
    wrong[dur_at] = 12;
    assert_eq!(kind(&wrong), ErrorKind::TimeMismatch);
    wrong[dur_at] = 8;
    assert_eq!(kind(&wrong), ErrorKind::TimeMismatch);
}

#[test]
fn rejects_trailing_and_missing_bytes() {
    let b = encode(&valid()).unwrap();
    let mut long = b.clone();
    long.push(0);
    let err = decode(&long).unwrap_err();
    assert_eq!((err.offset, err.kind), (b.len(), ErrorKind::TrailingBytes));
    for cut in 0..b.len() {
        assert!(decode(&b[..cut]).is_err(), "prefix of {cut} bytes");
    }
    assert_eq!(kind(&[]), ErrorKind::UnexpectedEnd);
}

#[test]
fn a_huge_point_count_with_little_data_fails_fast() {
    let b = craft(MAX_POINTS as u64, 0, 0, &[0]);
    assert_eq!(kind(&b), ErrorKind::UnexpectedEnd);
}

#[test]
fn encoder_refuses_what_the_decoder_would_reject() {
    let mut s = valid();
    s.points[1].t = 30;
    assert_eq!(encode(&s).unwrap_err().kind, ErrorKind::TimeMismatch);

    let mut s = valid();
    s.points[0].t = 1;
    assert_eq!(encode(&s).unwrap_err().kind, ErrorKind::Time);

    let mut s = valid();
    s.channels.pressure = false;
    let err = encode(&s).unwrap_err();
    assert_eq!((err.point, err.kind), (Some(0), ErrorKind::UnusedChannel));

    let mut s = valid();
    s.points.clear();
    assert_eq!(encode(&s).unwrap_err().kind, ErrorKind::PointCount(0));

    let mut s = valid();
    s.points[1].x = MAX_COORD + 1;
    assert_eq!(encode(&s).unwrap_err().point, Some(1));
}
