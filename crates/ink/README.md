# paigares-ink

Stroke format v1, quantisation and (later) the ink geometry shared by screen, PDF and model crops.
`no_std` with `alloc`; maths only through `libm`, so native and wasm32 builds agree bit for bit.

A stroke is one immutable binary value, stored in the page document under its UUIDv7
(`ink: Map StrokeId -> Bytes`). Moving, scaling and recolouring never rewrite it; they live in the
separate `ink_xf` and `ink_style` maps. Raw samples are stored; smoothing happens at render time
under the render profile in byte 3, so a new profile never changes old strokes.

## Stroke format v1

Integers are little-endian. uLEB128 is unsigned LEB128; zigzag maps a signed value to unsigned
(0, -1, 1, -2, 2 ... to 0, 1, 2, 3, 4 ...) before LEB128.

| Offset | Size | Field | Encoding |
|---|---|---|---|
| 0 | 1 | version | `0x01` |
| 1 | 1 | flags | b0 pressure, b1 tilt, b2 per-point time, b3 times measured (0 = imported or estimated), b4 clock corrected, b5-6 input (0 pen, 1 touch, 2 mouse, 3 synthetic), b7 = 0 |
| 2 | 1 | tool | 0 fountain pen, 1 ballpoint, 2 pencil, 3 highlighter |
| 3 | 1 | render profile | version of the smoothing and thinning table, currently 1 |
| 4 | 1 | colour | 0-7 inks (ink, blue, red, green, orange, violet, teal, grey; teal = 6 only from the 0.3 import), 16-20 highlighters (yellow, green, blue, pink, orange), 255 custom |
| 5 | 4 | custom colour | only if byte 4 is 255: r, g, b, tone (0 picked on light paper, 1 on dark) |
| 5 or 9 | 2 | width | u16, in 0.01 page units (the page is 1000 units wide) |
| ... | var | t0 | uLEB128, ms since the Unix epoch at pen-down (clock-corrected if b4) |
| ... | var | dur | uLEB128, ms from pen-down to pen-up |
| ... | var | n | uLEB128, number of points, 1-65,535 |
| ... | var | x0, y0 | zigzag LEB128, in quanta: 1 q = 0.05 page units, about 0.0105 mm on A4 |
| ... | var | p0 | uLEB128, pressure 0-1023, if b0 |
| ... | var | tx0, ty0 | zigzag LEB128, tilt in degrees -90 to 90, if b1 |
| ... | column | dx[n-1], then dy[n-1] | zigzag LEB128 deltas |
| ... | column | dp[n-1] | zigzag LEB128, if b0 |
| ... | column | dtx[n-1], then dty[n-1] | zigzag LEB128, if b1 |
| ... | column | dt[n-1] | uLEB128, in 0.5 ms units, if b2 |

The first point is at pen-down, so per-point times start at 0 and never decrease.

### What the decoder rejects

The decoder rejects every deviation, so anything it accepts re-encodes to the identical bytes
(the fuzz target `fuzz/fuzz_targets/stroke_decode.rs` checks exactly that):

- a version other than 1;
- flag bit 7, a reserved tool (4-255), render profile 0 or one newer than this build, a reserved
  colour (8-15, 21-254), a reserved tone (2-255) in a custom colour;
- width 0;
- n = 0 or n > 65,535;
- a LEB128 value written with more bytes than needed, or one that does not fit in 64 bits;
- `t0` above 2^53 - 1 (the largest exact JS number) or `dur` above 2^31 - 1 ms;
- a coordinate beyond ±2^24 quanta, pressure outside 0-1023, tilt outside -90 to 90, checked for
  every point after each delta;
- per-point times whose sum differs from `dur` by more than 1 ms, or that overflow;
- trailing bytes, and input that ends early.

The encoder runs the same checks before it writes anything, and also refuses a point that sets a
value for a channel the stroke does not carry.

## Size

A header of 20-28 bytes (including the first point), then about 4-6 bytes per point: dx and dy
1-2 bytes each, dp 1 byte, dt 1 byte. Paigares 0.3 stored 19.9 bytes per point as JSON.
`cargo test -p paigares-ink --test size -- --nocapture` prints the numbers for a realistic
synthetic stroke; SP-LORO requires at most 6 bytes per point.

## Tests

- `tests/roundtrip.rs`: proptest round trips for valid strokes (random and pen-like), arbitrary
  bytes, mutated encodings, and strokes of up to 65,535 points.
- `tests/golden.rs`: three fixed strokes and their exact bytes, written from the table above by
  a separate encoder. A change to the layout fails here; it needs format version 2.
- `tests/reject.rs`: one test per validation rule.
- `tests/size.rs`: the size check above.
- `fuzz/fuzz_targets/stroke_decode.rs` (nightly, cargo-fuzz).
