# paigares-ink

Stroke format v1, quantisation and the ink geometry shared by screen, PDF and model crops.
`no_std` with `alloc`; maths only through `libm`, so native and wasm32 builds agree bit for bit.

A stroke is one immutable binary value, stored in the page document under its UUIDv7
(`ink: Map StrokeId -> Bytes`). Moving, scaling and recolouring never rewrite it; they live in the
separate `ink_xf` and `ink_style` maps. Raw samples are stored; smoothing happens at render time
under the render profile in byte 3, so a new profile never changes old strokes.

## Modules

| Module | What |
|---|---|
| `codec`, `stroke`, `varint`, `quant` | Stroke format v1 and its quantisation (below) |
| `pipeline` | The one way from a stroke to a shape (ADR-0003): quanta, 1€ filter, transform, pressure curve, outline. `outline`, `outline_path`, `ink_bounds`, `centre_line`, and `LiveStroke` for the stroke under the pen |
| `filter` | The 1€ filter on positions and the pressure curve; both causal |
| `outline` | The outline polygon: a port of perfect-freehand 1.2.3 as a streaming state machine (`Outliner`: `push`, `commit`, `tip`, `finish`). MIT, notice in `LICENSE-perfect-freehand`; what differs from the original is listed at the top of the file |
| `path` | Path commands (`move`, `line`, `quad`, `close` as `f32`) and the rule that turns a polygon into a smooth closed shape |
| `profile` | Render profiles: the numbers behind byte 3, per tool. Profile 1 is pinned by a test |
| `geom` | Points, rectangles, the affine transform of `ink_xf`, capsules (the eraser between two samples), point in polygon |
| `grid`, `scene` | A page's strokes by handle with a uniform grid index: stroke eraser hit test, precise eraser, lasso, tap pick, bounds |
| `erase` | The exact split of the precise eraser: cuts are new samples on the cut segment; what remains are new strokes |
| `selftest` | A digest of the whole pipeline over generated strokes; equal on every platform |

`docs/ink/engine.md` explains how the ink engine uses them. The WebAssembly interface for
`@paigares/ink` is the crate in `wasm/` (`paigares-ink-wasm`): plain exports over two byte
buffers, layouts in `wasm/src/lib.rs`.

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
- `tests/engine.rs`: property tests for the engine. The outline is finite, closed and inside
  `ink_bounds`; the pieces the live layer commits and its last tip hold exactly the curves of the
  stored stroke's outline, whatever the batches; the precise eraser keeps every sample outside the
  eraser, once and in order, reaches no deeper than its tolerance, yields valid strokes and cuts
  nothing twice; the winding test agrees with rectangles; the page index answers like a search
  through every stroke.
- `tests/determinism.rs` and `tests/golden/pipeline-digests.txt`: the digest of `selftest` for
  four seeds (4,800 generated strokes). `packages/ink/src/wasm/determinism.test.ts` holds the
  wasm32 build to the same file, so native and wasm32 give identical output. A changed digest
  means stored strokes would look different or the tools would decide differently; that needs a
  new render profile or a deliberate new line (`PAIGARES_BLESS=1`).
- `wasm/tests/abi.rs`: the WebAssembly interface, run natively through its buffers.
- `fuzz/fuzz_targets/stroke_decode.rs` (nightly, cargo-fuzz).
