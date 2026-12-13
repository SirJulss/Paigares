# @paigares/ink

Pen input and the ink engine of Paigares (ADR-0003): framework-free TypeScript around the Rust
crate `paigares-ink`, compiled to WebAssembly. It draws the stroke under the pen, keeps finished
ink in tiles, runs the eraser and the lasso, and reports what changed as operations for the core.

This file is the API for the editor in `@paigares/ui`. How the engine works inside is in
[`docs/ink/engine.md`](../../docs/ink/engine.md).

## Quick start

```ts
import { decodeInkBatch, encodeInkBatch } from '@paigares/api';
import { A4_HEIGHT, InkEngine, themeFromCss } from '@paigares/ink';

const engine = await InkEngine.mount(host, {
  theme: themeFromCss(host, highlighterAlphaOfTheTheme),
  ids, // the session's IdGenerator
  penSeen: prefs.pen_seen,
  fingerMode: prefs.finger_mode,
  handedness: prefs.handedness,
  gestures: prefs.gestures,
  eraser: prefs.eraser,
  paper: pages.paper,
});

// Pages of the section, top to bottom, 24 units of desk between A4 pages.
engine.setLayout(
  pages.pages.map((p, i) => ({ id: p.id, top: i * (A4_HEIGHT + 24), height: A4_HEIGHT })),
);
engine.fitWidth();

// Ink from the core.
const batch = decodeInkBatch(await backend.call('ink.page', { page }));
engine.setPageInk(page, batch.records);

// What the person did, to the core. Operations arrive when the pen is up.
engine.on('op', (op) => {
  if (op.type === 'add') {
    const payload = encodeInkBatch({ page: op.page, rev: 0, records: op.records });
    void backend.call('ink.add', { session, page: op.page, payload });
  }
  // erase, transform, restyle, move: see "Operations".
});

engine.setTool({ kind: 'pen', pen: prefs.pens[0] });
```

`host` is an element with a size (for example `position: absolute; inset: 0` under the bar). The
engine adds a stage element and two canvases to it, sets `touch-action: none`, `overflow: hidden`
and `isolation: isolate` on it, and removes its elements again in `destroy()`. Give the host the
desk colour (`background: var(--desk)`); the engine paints paper and ink.

## Rules the engine keeps, and what it needs from the editor

- **Pen down means no DOM write and no core call.** Between `pen {down: true}` and
  `pen {down: false}` the engine only draws on canvases. It delays `op`, `selection`, `viewport`,
  `penSeen` and `fallback` until the pen is up, and it queues `applyInk`, `setPageInk`,
  `setLayout`, `setPaper`, `setTheme`, `dropPage` and `setTool` calls made meanwhile. The editor must not write to the DOM in a `pen` listener either;
  set a flag and act on `pen {down: false}`.
- **Nothing runs while idle.** The engine uses no animation frame at all. Its only timer is the
  150 ms wait before tiles are painted again after a zoom.
- **One engine per editor.** `mount` loads the WASM module (once per call) and starts one tile
  worker.

## Mounting

`InkEngine.mount(host, options): Promise<InkEngine>`

| Option       | Default                               | Meaning                                                          |
| ------------ | ------------------------------------- | ---------------------------------------------------------------- |
| `theme`      | required                              | Colours of paper, rules, inks and highlighters ([Theme](#theme)) |
| `paper`      | Kariert, A4                           | The course's paper (`Paper` of `@paigares/api`)                  |
| `ids`        | a new `IdGenerator`                   | Hands out stroke ids; pass the session's generator               |
| `tool`       | black Füller, width 230               | The first tool                                                   |
| `eraser`     | whole strokes, medium                 | `prefs.eraser`                                                   |
| `fingerMode` | `auto`                                | `prefs.finger_mode`                                              |
| `penSeen`    | `false`                               | `prefs.pen_seen`                                                 |
| `handedness` | `right`                               | `prefs.handedness`                                               |
| `gestures`   | both on                               | `prefs.gestures`                                                 |
| `source`     | `createPointerSource()`               | Where input comes from ([Input](#input))                         |
| `tileBudget` | 48 MiB                                | Bytes the tiles may hold; pass 24 MiB on phones                  |
| `renderer`   | `worker`                              | `main` paints tiles on the main thread                           |
| `prediction` | `source`; `linear` for the pen helper | Samples drawn ahead of the pen, never stored, at most 3 mm       |
| `predictMs`  | 12                                    | How far `linear` looks ahead                                     |

`engine.destroy()` removes listeners and elements and stops the worker.

## Theme

`InkTheme` holds CSS colours for one paper tone: `paper`, `paperEdge`, the four rule colours, the
eight inks, the five highlighters with their opacity, `highlighterMode` (`multiply` on light
paper, `opaque` on dark paper), `lasso` and `lassoFill`. The selection marks its own strokes with
a 2 px outline in `lasso` under the ink, plus a dashed frame with handles; `lassoFill` no longer
tints its box (unselected ink crossing the box looked selected).

- `themeFromCss(element, highlighterAlpha?)` reads the tokens of `@paigares/design` (`--paper`,
  `--rule-minor`, `--ink-blue`, `--hl-yellow`, `--hl-mode`, …) as they apply to `element`. Pass
  the page container, so a course's paper tone (`data-paper`) counts. `highlighterAlpha` comes
  from `themes.json` (`variants[].highlighters.<id>.alpha`); CSS does not carry it, and without it
  every highlighter uses 0.35.
- `engine.setTheme(theme)` after a theme change: one message to the renderer, one repaint.

The engine calls `getComputedStyle` only inside `themeFromCss`, never on its own.

## Pages and paper

- `engine.setLayout(pages: PageLayout[])`: `{ id, top, height }` in page units, top to bottom.
  Every page is 1000 units wide; `A4_HEIGHT` is 1414.29. On A4 paper leave a gap (the desk shows
  through) and add the extra empty page after the last one; it becomes real with its first
  stroke, which arrives as an `add` with that page's id. On endless paper lay the pages out
  without gaps and give the last page the height the ink needs plus room to write
  (`inkBounds(page)`). A page that is no longer listed is forgotten with its ink. Setting the
  layout the engine already has does nothing: no message to the renderer, no tile painted again.
- `engine.setPaper(paper)` after `course.set_paper`.
- Patterns: Kariert 5 mm (`GRID_STEP`), Liniert 8 mm with a margin line at 25 mm, Punkte 5 mm,
  Blanko. On A4 a pattern starts at each page's top edge; on endless paper it runs through.

## Ink from the core

| Call                                   | When                                                                                                                                           |
| -------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `setPageInk(page, records, keep?)`     | After `ink.page`: replaces the page's ink, except the strokes in `keep` (see below)                                                            |
| `applyInk(page, { upsert?, remove? })` | After `ink_changed` from another session and after undo or redo: `upsert` are the records of `ink.strokes`, `remove` the ids of the `InkDelta` |
| `dropPage(page)`                       | The page is gone for good                                                                                                                      |
| `inkBounds(page)`                      | Box around a page's ink (`PageRect`), for endless paper                                                                                        |
| `strokeCount(page)`                    | Strokes the engine holds                                                                                                                       |

Records are `InkRecord` of `@paigares/api` (`decodeInkBatch`). A stroke that does not decode is
skipped. The engine does not apply its own operations twice: skip `ink_changed` events of your own
session, as the contract says.

An `ink.page` answer shows the page as it was at some moment after the call started. An operation
the core has not answered by then may be missing from it, so the answer must not undo what the
person sees. Pass `keep`: the ids of the strokes of that page touched by every operation that
was not answered when the call started, and by every operation emitted since
(`opStrokes(op, page)`; `opPages(op)` names the pages of an operation). `setPageInk` neither
replaces nor removes those strokes. Without `keep`, a stroke written while the call was on its
way leaves the screen although it is saved.

A page counts as known to the core once its ink was set (`setPageInk`, `applyInk`) or the engine
emitted an `add` for it. The extra empty page of the layout is not known until then; the
selection commands below treat it differently.

## Tools and pens

```ts
engine.setTool({ kind: 'pen', pen }); // a PenPreset: Füller, Kugelschreiber, Bleistift, Marker
engine.setTool({ kind: 'eraser' });
engine.setTool({ kind: 'lasso' });
engine.setEraser({ mode: 'precise', size: 'small' });
engine.setInput({ fingerMode, handedness, gestures, penSeen });
```

- **Pens.** Füller: width follows pressure. Kugelschreiber: nearly constant. Bleistift: slightly
  see-through (`PENCIL_OPACITY`). Marker: constant width, flat ends, drawn under the ink with
  `multiply` on light paper and as an opaque tint on dark paper. Without pressure (mouse, finger,
  a pen that reports none) every pen has its stored width.
- **Eraser.** `stroke` removes whole strokes, `precise` cuts them where the eraser's edge passes
  and keeps the rest as new strokes. Sizes: `ERASER_RADIUS` (4, 10 and 24 units). The pen's
  eraser end and its barrel button erase with the same settings whatever the tool is, while
  `gestures.barrel_erase` is on. The right mouse button erases too.
- **Lasso.** Draw around strokes; a stroke is selected when more than half of its points are
  inside. A tap selects the stroke under it. Leaving the lasso tool ends the selection.

## Selection

While something is selected the engine shows it with a frame and four corner handles. Dragging
inside moves it, dragging a handle scales it around the opposite corner (0.1 to 10 times). A drag
that ends with the selection's centre on another page moves the strokes to that page: one `move`
when the core knows the page. Onto a page it does not know yet (the extra empty page) the
strokes go as copies with new ids, an `add` that makes the page, followed by an `erase` on the
page they came from: `ink.move_to_page` cannot make a page. Those are two undo steps, and the
`add` comes first, so a failure between the two leaves the ink twice, never lost.

| Call                                   | Operation emitted                                                       |
| -------------------------------------- | ----------------------------------------------------------------------- |
| `selection()`                          | none; returns `Selection \| null`                                       |
| `clearSelection()`                     | none                                                                    |
| `deleteSelection()`                    | `erase` without pieces                                                  |
| `recolourSelection(colour: PenColour)` | `restyle`                                                               |
| `copySelection(): InkRecord[]`         | none; keep the result as the app's clipboard                            |
| `paste(page, records, offset?)`        | `add`; the copies get new ids and are selected when the lasso is active |
| `moveSelectionToPage(page)`            | `move` ("Auf Seite verschieben…")                                       |
| `select(page, ids)`                    | none                                                                    |

`Selection` is `{ page, ids, bounds, rect }`: `bounds` in page units, `rect` in CSS px relative to
the host. Put the selection toolbar next to `rect`; the `selection` event fires again when the
selection moves on screen (scroll, zoom, drag) and with `null` when it ends.

## Operations

`engine.on('op', (op: InkOp) => …)`. The engine already shows the change. Send it to the core:

| `op.type`   | Fields                                | Core call                                                                                                   |
| ----------- | ------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `add`       | `page`, `records`                     | `ink.add` with `encodeInkBatch({ page, rev: 0, records })`; add `new_page` when the page does not exist yet |
| `erase`     | `page`, `remove`, `pieces`, `parents` | `ink.erase` with `remove`, `parents` and the pieces as the batch (a batch with count 0 when there are none) |
| `transform` | `page`, `ids`, `matrix`               | `ink.transform`                                                                                             |
| `restyle`   | `page`, `ids`, `colour`               | `ink.restyle`                                                                                               |
| `move`      | `from`, `to`, `ids`, `matrix`         | `ink.move_to_page`                                                                                          |

One pen stroke is one `add`. One eraser contact is one `erase`, however many strokes it touched;
the pieces of a precise erase carry no transform or style, the core copies both from the parent.
If a call fails with a retryable error, send the same operation again: its ids are the
idempotency key.

Operations are never dropped. The engine takes the pen from the moment it is mounted; an `op`
(and `penSeen`) emitted while nobody listens waits and goes to the first listener, oldest first.
Until then `setPageInk` leaves the strokes those waiting operations touched as the engine shows
them, because the core cannot know them yet. Listen right after `mount`, before the first
`ink.page` call, so nothing has to wait; from then on the listener keeps track of the operations
the core has not answered and names their strokes as `keep` (see "Ink from the core").

`op` is emitted at the end of a contact, just before the `pen` event with `down: false`. A
listener that must not call the core while the pen is down sends the operation when that `pen`
event arrives, in the same task.

## View

| Call                     | Effect                                                                                                                                                                                                                   |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `viewport()`             | `{ page, y, zoom, column, desk }`: the page at the top of the screen and the offset into it, for `position.set`; `desk` is the desk left, right and above the page in CSS px, for what the app pins to the page's corner |
| `setZoom(zoom, x?, y?)`  | 0.25 to 6, around a point of the host in CSS px (default: its centre)                                                                                                                                                    |
| `fitWidth()`             | The page width fills the host, with 16 px of desk on each side                                                                                                                                                           |
| `scrollTo(page, y?)`     | That page (plus `y` units) to the top                                                                                                                                                                                    |
| `reveal(page, rect?)`    | Scrolls as little as needed to show a `PageRect`: use it with `Location.rect` after undo and redo                                                                                                                        |
| `thumbnail(page, width)` | `Promise<ImageBitmap \| HTMLCanvasElement>` of the page, `width` device px wide, for the page overview                                                                                                                   |

A zoom of 1 shows the page at its physical size (5 mm of grid are 5 mm on a 96 dpi screen). The
wheel scrolls, ctrl + wheel (and a trackpad pinch) zooms; fingers scroll and pinch. Pan and zoom
are never animated. A page that is narrower than the host is always centred, with the same desk
on both sides; a wider one can be moved until 24 units of desk show beside it.

## Events

`engine.on(name, listener)` returns the function that stops listening.

| Event       | Value                          | Notes                                                                                                                                            |
| ----------- | ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `op`        | `InkOp`                        | See [Operations](#operations)                                                                                                                    |
| `pen`       | `{ down }`                     | Fires at once; do not write to the DOM in it                                                                                                     |
| `penSeen`   | `{}`                           | The first pen contact ended, or the first hover: call `prefs.set { pen_seen: true }`                                                             |
| `gesture`   | `{ action: 'undo' \| 'redo' }` | Two-finger and three-finger tap: call `edit.undo` or `edit.redo`                                                                                 |
| `viewport`  | `Viewport`                     | Scroll and zoom                                                                                                                                  |
| `selection` | `Selection \| null`            |                                                                                                                                                  |
| `caps`      | `InputCaps`                    | The source saw a pen, pressure, tilt, an eraser end, a barrel button or touch                                                                    |
| `fallback`  | `{ reason }`                   | The tile worker failed after it had started; the main thread paints tiles from now on. Whether a worker is used at all: `engine.info().renderer` |

## Input

The engine takes input through `InputSource` (`src/input/source.ts`, part of the Test 1
contract). `createPointerSource(options?)` is the DOM source: Pointer Events with coalesced and
predicted events for pens, fingers and mice. Options: `raw` takes pen samples from
`pointerrawupdate`; `noPen` leaves pens to the Linux pen helper, whose source wraps this one.

What a contact does is decided by `InputController`, not by the source:

- **Pen:** the tip uses the active tool; the eraser end and the barrel button erase.
- **Fingers before any pen was seen, or with `fingerMode: 'on'`:** one finger writes, two scroll
  and pinch.
- **Fingers after a pen was seen:** they never draw; one finger scrolls, two pinch.
- **Palm rejection** (plan, "Handfläche"): while the pen is in range and for 500 ms after, every
  touch is dropped, except a touch on the side of the free hand more than 60 mm from the tip;
  contacts over 35 px never count; a touch that was dropped stays dropped until it lifts. While
  the pen touches, fingers do not move the page.
- **Taps:** two fingers undo, three redo (under 250 ms, under 10 px), while
  `gestures.two_finger_undo` is on.
- **Rotation:** a stroke in progress ends and is kept when the screen rotates.
- **A contact that ends without a lift:** ink is never thrown away because a contact ended
  oddly, and no contact holds the pen down for good (WebKitWebDriver's pen sends a `pointerdown`
  and never its `pointerup`). A pen or mouse stroke ends at its last sample and is kept when the
  system cancels the contact (`pointercancel`, a broken GTK grab), when its pointer capture is
  lost, when the same pointer or another pen or mouse goes down anywhere in the window, and when
  the window loses the focus or the page is hidden. After the last two, a contact that is alive
  after all writes on in a new stroke. Only a finger's stroke is dropped: when the system
  cancels the touch, when a second finger lands, and when the pen arrives. The dot of a mouse
  contact that began less than 150 ms before a pen contact is dropped too: it is the pen's own
  emulated mouse.
- **An editor that closes:** call `engine.finishStroke()` before removing the listeners and
  before `destroy()`. It ends a stroke in progress and emits its `op`; `destroy()` alone drops
  a live stroke.

The plan asks the whole app to drop touches while the pen is near. Call
`engine.guardTouches(appRoot)` once: it stops touch `pointerdown`, `pointerup` and `click` on the
rest of the UI under the same rule and returns the function that removes it.

## Numbers for diagnostics

- `engine.penStats()` returns `{ events, p50, p95, p99, max }`: milliseconds the engine spent per
  pen event (budget row 1). `resetPenStats()` starts over.
- `engine.info()` returns the renderer in use (`worker` or `main`), whether the browser granted a
  `desynchronized` canvas, the input source, the tiles and bytes held, and `rev`, which counts
  what the engine sent to the renderer.

## Build, tests, bench

| Command (in `packages/ink`) | What it does                                                                                                                                                                                                                                                                                                                                                                                                             |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `pnpm run build`            | `scripts/build-wasm.mjs`: `cargo build -p paigares-ink-wasm --target wasm32-unknown-unknown --release`, then writes `wasm/paigares_ink.wasm` and `wasm/paigares_ink.wasm.js` (the same bytes as base64 in a module)                                                                                                                                                                                                      |
| `pnpm run check`            | `tsc` for the browser code and for tests, bench and configs                                                                                                                                                                                                                                                                                                                                                              |
| `pnpm run test`             | Builds the module, then Vitest: the input state machine, the pointer source, the view maths, the WASM core, and the digest that must equal the native build's                                                                                                                                                                                                                                                            |
| `pnpm run bench`            | Builds the module and the bench page, then Playwright in Chromium (`PLAYWRIGHT_CHROMIUM_EXECUTABLE` for a local browser): budget rows 1, 2 and 12, the walk through every tool with both renderers, the check that no DOM write happens while the pen is down, and `regressions.spec.ts` (operations that wait for a listener, a drag onto a page the core does not know, an unchanged layout, contacts that never lift) |

The two files in `wasm/` are build products and are not committed. The engine loads the module
from the `.js` file with a dynamic `import()`: the app's CSP has no `connect-src 'self'`, so a
`fetch` of the `.wasm` would be refused, while scripts from `'self'` and `'wasm-unsafe-eval'` are
allowed. Nothing is fetched from the network at runtime. The tile worker receives the bytes from
the main thread.

CI needs Rust with the pinned toolchain and the `wasm32-unknown-unknown` target (both from
`rust-toolchain.toml`) wherever it runs `pnpm run build`, `pnpm run test` or the bench. It needs
no wasm-bindgen, wasm-pack or wasm-opt.

## Files

| Path                                                    | What                                                                                       |
| ------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `src/engine.ts`                                         | `InkEngine`: sessions for writing, erasing, the lasso and dragging; pages, view, selection |
| `src/types.ts`, `src/units.ts`                          | Public types; page units, zoom and view maths                                              |
| `src/input/source.ts`                                   | The `InputSource` contract                                                                 |
| `src/input/pointer.ts`                                  | The DOM Pointer Events source                                                              |
| `src/input/controller.ts`                               | The input state machine: palm rejection, finger mode, taps                                 |
| `src/render/live.ts`                                    | The live layer                                                                             |
| `src/render/tiles.ts`                                   | Tiles on screen                                                                            |
| `src/render/renderer.ts`, `worker.ts`, `render-core.ts` | The renderer in a worker or on the main thread, and what it paints                         |
| `src/render/paper.ts`, `theme.ts`, `overlay.ts`         | Paper patterns, colours, the selection and eraser overlay                                  |
| `src/wasm/core.ts`                                      | `InkCore`: the typed wrapper around the module's exports                                   |
| `src/wasm/bytes.ts`                                     | `wasmBytes()`: the module's bytes from the generated `wasm/paigares_ink.wasm.js`           |
| `bench/`                                                | The bench page and its Playwright tests                                                    |

This package imports no Svelte, and only `src/input/` may import `@tauri-apps/api`
(`eslint.config.js`).
