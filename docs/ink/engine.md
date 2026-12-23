# The ink engine

How the ink engine of Test 1 is built, and why. It implements ADR-0003 (ink engine), the input
rules of ADR-0002 and the plan's sections "Schreiben" and "Eingabe und Darstellung". The API for
the editor is in `packages/ink/README.md`; the byte layouts of the WASM interface are in
`crates/ink/wasm/src/lib.rs`.

| Part | Where |
| --- | --- |
| Geometry, in Rust | `crates/ink` (`paigares-ink`, `no_std` with `alloc`, maths only through `libm`) |
| WASM interface | `crates/ink/wasm` (`paigares-ink-wasm`) |
| Engine, in TypeScript | `packages/ink` (`@paigares/ink`) |

## One pipeline

Every picture of a stroke comes from one function chain in `crates/ink/src/pipeline.rs`:

1. **Quantised samples.** Positions in quanta (0.05 units), pressure in 10 bits, times in 0.5 ms:
   exactly what stroke format v1 stores. The live layer quantises each sample before it feeds it
   in, so the stored stroke replays the numbers the live layer saw.
2. **1€ filter on the position** (`filter.rs`), in the stroke's own coordinates. A resting pen is
   smoothed at 1.5 Hz; at writing speed the filter is nearly open, so the ink trails the pen by at
   most 0.16 units (0.03 mm). Strokes without per-point times are filtered as if sampled at
   120 Hz.
3. **Transform** (`ink_xf`), then the width scaled by `sqrt(|det|)`.
4. **Pressure curve:** a dead zone of 3 %, gamma 1, a moving average with weight 0.4. Without a
   pressure channel the width is constant.
5. **Outline** (`outline.rs`): a port of perfect-freehand 1.2.3 (MIT, notice in
   `crates/ink/LICENSE-perfect-freehand`). The outline is a closed polygon; the shape is the
   smooth path through it (`path.rs`: every corner is the control point of a quadratic curve
   between the midpoints of its edges), filled with the nonzero rule.

The numbers of steps 2, 4 and 5 per tool are **render profile 1** (`profile.rs`), the value of
byte 3 of a stroke. Changing any of them needs profile 2; a test pins them.

### Why the outline is a state machine

0.3 changed a stroke's look when the pen lifted. Here every rule is causal: a point's outline
depends on the points before it and on one point after it. `Outliner` therefore offers two views
of the same computation:

- `commit` returns the part of the shape that can no longer change, as a path. Consecutive
  committed paths overlap only inside the stroke (each starts at a point behind the cut), so
  drawing each once gives the finished shape and paints no edge twice.
- `tip` returns the rest up to the pen and through predicted samples, as if the stroke ended now.

A property test checks that for any batching the curves of all committed paths and of the last
tip are exactly the curves of the stored stroke's outline.

What differs from the original perfect-freehand is listed at the top of `outline.rs`: no taper,
no simulated pressure, no rule that needs the stroke's total length, half-disc caps, and a fix
for two sharp corners in a row, which the original pinches to nothing between them.

## Live layer

`packages/ink/src/render/live.ts`. One visible canvas, created with `desynchronized: true` (a
hint; `engine.info().desynchronized` says whether the browser granted it), and one hidden canvas
of the same size.

Per pen event the engine converts the new samples to quanta, calls `pg_live_push` once, and draws
what comes back:

1. the committed path into the hidden canvas;
2. on the visible canvas, inside the rectangles of the old tip, the committed path and the new
   tip: clear, copy the hidden canvas, fill the tip.

This is the plan's rule "per event only the last ≤ 32 points" taken to its end: what is drawn
again per event is the tip, the last one or two points plus the prediction. The rest of an
event's work is its own new samples; nothing before the cut is touched again.

The stroke is drawn opaque. Pencil and highlighter get their look from the canvas element:
`opacity`, and `mix-blend-mode: multiply` for the highlighter on light paper (`lighten` on dark
paper). So a stroke never darkens where it crosses itself, and the live highlighter already sits
under the ink. These styles change only when the tool changes.

At pen-up the stroke is encoded by the core, gets its id and stays on the live layer ("parked"),
drawn from the outline of its stored bytes, until every tile it touches shows it. Tiles that would
show a parked stroke twice are held back while the pen is down and applied at the next pen-up.

**Prediction.** Predicted samples of the source are drawn in the tip and never stored, cut off
3 mm ahead of the pen. For the Linux pen helper the engine extrapolates the last two samples by
12 ms (`prediction: 'linear'`).

## Finished ink

`render/tiles.ts`, `render/renderer.ts`, `render/worker.ts`, `render/render-core.ts`.

- **Tiles** are 512 × 512 device px of the page column (not of one page), laid out in units
  inside one stage element. Pan and zoom set one CSS transform on the stage, with the translation
  snapped to device pixels, so a tile painted at the current scale is shown 1:1. After a zoom the
  old tiles stay, scaled, until the view has been quiet for 150 ms; then tiles are painted at the
  exact new scale and the old ones go once the screen is covered. This differs from the
  architecture draft's √2 zoom buckets: exact scales keep handwriting sharp at every zoom.
- **Renderer.** A module worker with its own instance of the WASM core and an OffscreenCanvas
  paints paper, highlighters, then ink, and returns `ImageBitmap`s. Outlines are computed at the
  first paint of a stroke and kept as `Path2D`. Where a worker cannot draw, the same class runs
  on the main thread in slices of at most 8 ms (`requestIdleCallback`, else a message channel),
  and pauses while the pen writes. If the worker fails later, the engine rebuilds the renderer on
  the main thread from its own state and emits `fallback`.
- **Revisions.** Every change the engine sends to the renderer carries a rising revision. A tile
  records the revision it must show; a result painted before that is dropped.
- **Memory.** Tiles are counted in bytes (1 MiB each). Beyond the budget (48 MiB by default) the
  tiles off the screen that were on it longest ago are removed. Tiles on the screen never are,
  and while the tiles of a new zoom are still hidden, the old tiles that are on screen, or were
  when the zoom began, stay whatever the budget says: they are all the person sees until the
  switch (review of PR #100, finding 7; `tiles-zoom.test.ts` measures cover and bytes). Hidden
  tiles of a zoom that was left before it was painted go at once.
- **Paper** is painted into the tiles with one-pixel rules on whole device pixels. Each page also
  has a plain element in the paper colour under the tiles, so paper shows before the first tile.

## Tools

- **Page index.** `scene.rs` keeps a page's strokes by handle with a uniform grid of 64 units
  (`grid.rs`). The engine maps stroke ids to handles. The index lives in the main thread's WASM
  instance.
- **Stroke eraser.** A stroke is hit when the eraser, a disc swept between two samples, touches
  its ink: centre line within the eraser's radius plus half the stroke's width.
- **Precise eraser** (`erase.rs`). The centre line is cut where it crosses the eraser grown by
  half the stroke's width. A cut is a new sample on the segment it cuts, with pressure, tilt and
  time interpolated, so the remaining ink ends at the eraser's edge. Strokes with a transform are
  cut in page space and stored in their own coordinates. Ink that reaches less than 0.1 units into
  the eraser is left alone; that makes erasing repeatable, because a cut is rounded to a quantum
  and may lie a hair inside. Property tests: every sample outside the eraser is kept, once and in
  order; no piece reaches deeper than the tolerance; pieces are valid strokes; the same eraser
  cuts nothing more.
- **Lasso.** Nonzero winding (a lasso may cross itself); a stroke is selected when more than half
  of its samples are inside. While selected, strokes leave the tiles and are shown as one
  pre-rendered picture on the overlay canvas, which a drag moves or scales.

## Input

`input/controller.ts` is a state machine without DOM or clock: "now" is the time of the sample it
is given. It implements the four rules of the plan's "Handfläche" bullet (the tests name them)
and decides what each contact does. Two choices the plan leaves open:

- **Free hand.** "More than 60 mm from the tip" is combined with the side of the free hand: left
  of the tip for right-handers, right of it for left-handers (`prefs.handedness`). A forearm is
  also more than 60 mm from the tip, but on the writing side.
- **Pen without hover.** A source that never reports a hovering pen (a pen seen only through
  touch-like events) would keep touches blocked forever. For such a source the pen leaves range
  when it lifts, and the 500 ms count from there.

### How a contact ends

Ink is never thrown away because a contact ended in an unusual way. `input/pointer.ts` gives
every contact an end, `input/controller.ts` decides what happens to its stroke.

- **Cancel keeps the stroke of a pen or a mouse.** A `cancel` batch ends the stroke at its last
  sample and keeps it. A finger's stroke is dropped: on `cancel`, when a second finger turns
  writing into scrolling, and when the pen arrives.
- **What makes a `cancel`.** `pointercancel`; a lost pointer capture without a lift; the same
  pointer going down again; another pen or mouse going down anywhere in the window (a finger
  ends nothing, because a palm lands next to a pen that writes). The source ends the contact at
  its last position (a cancelled event often reports 0, 0 itself) and gives the capture back.
  WebKitWebDriver's pen sends one `pointerdown` and no `pointerup`; without this its capture
  would keep every later press away from the rest of the app. A press that the stale capture
  dragged over from a button beside the page starts no contact.
- **Window blur and a hidden page.** The engine listens for `blur` of the window and for
  `visibilitychange`. Both call `pauseStroke()`: the stroke in progress ends where it is and is
  kept, and the pen counts as lifted. If the same pen or mouse contact is alive after all and
  sends more samples, they start a new stroke, so nothing the person writes is left out. A
  finger's contact is ignored from then on.
- **`finishStroke()`** ends the stroke in progress, if there is one, and keeps it: its `op` and
  `pen {down: false}` are emitted before it returns. An editor that closes or reloads while a
  contact is open calls it before it removes its listeners and before `destroy()`, which drops a
  live stroke.
- **`PEN_MOUSE_MS` = 150.** WebKitGTK reports a pen as an emulated mouse too, and the helper's
  first message may come after it. A mouse contact younger than 150 ms when a pen goes down is
  that emulated mouse: its stroke is dropped, or the pen would leave a dot at every pen-down. An
  older mouse stroke is kept.

Two fingers report one after the other. A scroll step is taken when both have reported, and a
pinch starts only once their distance changed by 8 %, so scrolling with two fingers never zooms.

## WASM interface

Plain `extern "C"` exports over two byte buffers, not wasm-bindgen:

- the build needs only `cargo build --target wasm32-unknown-unknown`: no CLI tool whose version
  must match a crate, no generated JavaScript, nothing to download;
- the interface is 19 functions that pass numbers; bulk data goes through an input and an output
  buffer inside the module's memory;
- the only `unsafe` in the crate is the `#[unsafe(no_mangle)]` attribute on the exports; there is
  no unsafe block and no raw pointer is read in Rust.

The module has no imports. It is 165 KB (62 KB gzip); as the base64 module the engine imports,
220 KB (87 KB gzip). The engine's own JavaScript in the bench build is 58 KB (21 KB gzip, with the
bench page and the parts of `@paigares/api` it uses), the worker 10 KB.

**Determinism.** `paigares_ink::selftest::digest(seed, rounds)` runs generated strokes through
the whole pipeline, both erasers and the lasso and hashes every result bit. The native test
`crates/ink/tests/determinism.rs` and the Vitest test `packages/ink/src/wasm/determinism.test.ts`
compare the native and the wasm32 build against the same file,
`crates/ink/tests/golden/pipeline-digests.txt` (4 seeds, 200 rounds, 4,800 strokes).

## Ink from the core

`setPageInk(page, records, keep?)` replaces the ink of a page with the records of an `ink.page`
answer. The answer may be older than what the person sees, so two kinds of strokes are neither
replaced nor removed: those touched by an operation that no listener has taken yet, and those in
`keep`. The editor passes in `keep` the strokes of every operation (`opStrokes(op, page)`) that
the core had not answered when the `ink.page` call started, or that came while it ran. A stroke
written while a page loads therefore stays on the screen. `applyInk` applies changes from other
windows, undo and redo; while the pen is down both wait for pen-up.

## View

- **Page centring.** `clampView` (`units.ts`) centres every page that fits into the host's
  width, with the same desk on both sides at any zoom. A page wider than the host can leave
  at most 24 units of desk beside it. Vertically the view stops at the first and last page with
  24 units of desk.
- **`viewport().desk`** gives, in CSS px, how far the page's left and right edges and the top
  of the first page are from the edges of the host (`{left, right, top}`, never negative). The
  editor places the page indicator with it: 12 px inside the page's top right corner, wherever
  the page sits. With the page fitted, the margins are 16 px on both sides; zoomed out they are
  equal within 1 px, the rest being the stage's snapping to device pixels.

## Linux helper clock

The helper stamps its messages with its own clock. `ClockSync` (`input/linux-helper.ts`) holds
the offset to `performance.now()` and when it was measured. The sources of one window share one
`ClockSync` (`PenHelper` in the app), so a source that starts within 30 s of the last
measurement (`RESYNC_MS`) subscribes at once, without the 8 pings (`SYNC_PINGS`) that measure
the offset. A new measurement runs when a pen comes into range more than 30 s after the last
one. The real-app test counts 8 `now` calls for the first editor and none more for a lecture
opened again.

## Measured

Chromium 1243 headless on the build machine, `pnpm --filter @paigares/ink bench`, 13 December
2026. The page holds 400 strokes before the measurement starts.

| Row | Measure | Budget | Result |
| --- | --- | --- | --- |
| 1 | App share per pen event, one event per frame, 4 samples per event (1,296 events) | p95 ≤ 4 ms, p99 ≤ 8 ms | p50 0.1 ms, p95 0.2 ms, p99 0.2 to 0.3 ms, max 0.4 to 4.3 ms |
| 1 | The same events without waiting for frames | p95 ≤ 4 ms, p99 ≤ 8 ms | p50 0.0 ms, p95 1.6 to 1.9 ms, p99 2.7 to 3.2 ms, max 4.8 to 8.1 ms |
| 2 | First point | ≤ 2 frames | drawn inside the event handler (median 0.2 to 0.3 ms, max 0.4 to 0.9 ms), on screen with the next frame: 1 frame in 40 of 40 |
| 12 | Timers and animation frames from 1 s after the last input, over 3 s | 0 | 0 |

The ranges are three runs; other builds were running on the machine during two of them. The
bench also checks that no DOM mutation happens between pen-down and pen-up while writing, erasing
in both modes, drawing a lasso and dragging a selection (a `MutationObserver` on the document: 0
in every case).

`performance.now()` resolves 0.1 ms in this browser. These are numbers of the web build in
Chromium. The app on R1 runs WebKitGTK; SP-PEN-LINUX measures it there, including whether
WebKitGTK has OffscreenCanvas in workers and a `desynchronized` canvas (`engine.info()` reports
both).

## Open points

- The numbers of render profile 1 (filter, thinning, pencil opacity) were chosen from the
  research report and unit tests, not on the owner's pen. They can still change until the first
  strokes are stored by a released build; after that a change is profile 2.
- A parked highlighter or pencil stroke is shown with the blend of the tool that is active now.
  If the tool changes in the few milliseconds before its tile arrives, it looks wrong for that
  moment.
- Tiles hold paper and ink together, so the live highlighter on dark paper is blended with
  `lighten` instead of sitting under the ink; its tint is slightly off until the pen lifts.
- The picture of a selection is not repainted while zooming; it is scaled until the next change
  of the selection.
- Hold-to-snap, scribble-erase and "Formen glätten" are not part of Test 1 and not built.
