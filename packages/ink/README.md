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

// The Stift as a stroke style: { tool: prefs.pen.kind, colour: { ink: prefs.pen.ink }, width }.
engine.setTool({ kind: 'pen', pen: { tool: 'fountain', colour: { ink: 'ink' }, width: 240 } });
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

| Option           | Default                               | Meaning                                                          |
| ---------------- | ------------------------------------- | ---------------------------------------------------------------- |
| `theme`          | required                              | Colours of paper, rules, inks and highlighters ([Theme](#theme)) |
| `paper`          | Kariert, A4                           | The course's paper (`Paper` of `@paigares/api`)                  |
| `ids`            | a new `IdGenerator`                   | Hands out stroke ids; pass the session's generator               |
| `tool`           | black Füller, width 230               | The first tool                                                   |
| `eraser`         | whole strokes, medium                 | `prefs.eraser`                                                   |
| `fingerMode`     | `auto`                                | `prefs.finger_mode`                                              |
| `penSeen`        | `false`                               | `prefs.pen_seen`                                                 |
| `handedness`     | `right`                               | `prefs.handedness`                                               |
| `gestures`       | the finger tap off, the barrel on     | `prefs.gestures`                                                 |
| `source`         | `createPointerSource()`               | Where input comes from ([Input](#input))                         |
| `tileBudget`     | 96 MiB                                | Bytes the tiles may hold; pass 48 MiB on phones                  |
| `backdrops`      | none                                  | Draws the slides under the ink ([Slides](#slides-under-the-ink)) |
| `backdropBudget` | 128 MiB                               | Bytes those pictures may hold                                    |
| `lightTheme`     | the house light set                   | Paper and inks of pages with a slide, where the theme is dark    |
| `renderer`       | `worker`                              | `main` paints tiles on the main thread                           |
| `prediction`     | `source`; `linear` for the pen helper | Samples drawn ahead of the pen, never stored, at most 3 mm       |
| `predictMs`      | 12                                    | How far `linear` looks ahead                                     |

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
- **A new layout never moves the page under the pen.** Whatever came, went or grew above it (an
  import that ends, another window, another device by sync, endless paper that grows), one page
  keeps its place on the screen: the page of the last pen contact while any of it is on screen,
  else the page in the middle of the screen, else the other pages on screen from the nearest to
  the middle; the first of these that the new layout still has. A layout set while the pen is
  down waits for the lift, and the stroke stays on the page it began on. Only when none of
  those pages is left does the view stay at its column offset. So never call `scrollTo` after
  `setLayout` to "restore" the view; scroll only when the person asked for another place.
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
| `strokes(page, ids)`                   | The strokes `ids` of a page as they are now (`InkRecord`), without those it does not have                                                      |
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
engine.setTool({ kind: 'pen', pen }); // a PenPreset: the Stift (Füller, Kugelschreiber, Bleistift) or the Textmarker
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

| Call                      | Effect                                                                                                                                                                                                                   |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `viewport()`              | `{ page, y, zoom, column, desk }`: the page at the top of the screen and the offset into it, for `position.set`; `desk` is the desk left, right and above the page in CSS px, for what the app pins to the page's corner |
| `setZoom(zoom, x?, y?)`   | 0.25 to 6, around a point of the host in CSS px (default: its centre)                                                                                                                                                    |
| `fitWidth()`              | The page width fills the host, with 16 px of desk on each side                                                                                                                                                           |
| `scrollTo(page, y?)`      | That page (plus `y` units) to the top                                                                                                                                                                                    |
| `reveal(page, rect?)`     | Scrolls as little as needed to show a `PageRect`: use it with `Location.rect` after undo and redo                                                                                                                        |
| `thumbnail(page, width)`  | `Promise<ImageBitmap \| HTMLCanvasElement>` of the page with its slide and ink, `width` device px wide, for the page overview and the export's page choice; close an `ImageBitmap` once it is drawn                      |
| `crop(page, rect, width)` | The same for a `PageRect` of the page: the ink crop of a typeset block                                                                                                                                                   |
| `screenRect(page, rect)`  | Where a `PageRect` of a page is on screen, in CSS px of the host, to mark it from the outside                                                                                                                            |

A zoom of 1 shows the page at its physical size (5 mm of grid are 5 mm on a 96 dpi screen). The
wheel scrolls, ctrl + wheel (and a trackpad pinch) zooms; fingers scroll and pinch. Pan and zoom
are never animated. The view follows fingers and wheel once per frame.

A page that fits into the host is centred, with the same desk on both sides, until the person
pushes it to the side. From then on it stays where it is put, at every zoom, and at least a
quarter of it (or of the host, where the page is wider) stays on screen; `fitWidth()` brings it
back to the middle. A drag that goes mostly up or down keeps the column (`src/page-move.ts`), and two
fingers that zoom push the page only when the point between them moves by itself. Without such a
push a wider page can be moved until 24 units of desk show beside it.

## Slides under the ink

A page of the layout may carry `backdrop: { key, rect }`: a picture under its ink, a PDF slide.
Such a page is light paper with the light inks in every theme, on the page, in the selection,
under the eraser and in thumbnails. The engine gets the pictures from `options.backdrops`, a
`BackdropSource`: `(key, width, signal) => Promise<ImageBitmap>`.

- **When it asks.** With the pen up, in the window's idle time, one picture at a time: for the
  page in view and the one on either side of it, and for whatever else is within a screen of the
  view. A picture that is on its way when the pen comes down is not aborted (short strokes
  would starve it) and reaches the tiles at the lift. The source itself must not call the core
  while the pen is down: the editor's source waits for the pen gate before every read
  (`slidePictures` in `@paigares/ui`, `PdfDocument.open(source, { ready })`).
- **Memory.** `backdropBudget` bytes, 128 MiB by default: three 4:3 slides at the width a page
  fits a 3840 px screen. The page in view has its picture as wide as the screen shows it, at
  most 4096 px. The others keep theirs, nearest first, while the budget lasts; the two nearest
  get a narrower picture rather than none, and the rest give theirs back and ask again when
  they come near. A picture more than one and a half times as wide as needed (after zooming
  out) is drawn again, smaller. `info().backdrops` and `info().backdropBytes` say what is held.
- **Failures.** A rejection is taken as passing (the core was busy, a read failed once): the
  engine asks again after 1 s, then 2 s, doubling up to 30 s, with one timer that exists only
  while such a picture is missing. Reject with an error whose `permanent` is `true` when the
  picture can never be drawn (the file is broken): the page then keeps its light paper and is
  not asked for again in this editor.
- **Thumbnails.** `thumbnail()` of a page whose picture the renderer does not hold draws that
  picture for the thumbnail alone, as wide as the thumbnail shows it, and gives it back when
  the thumbnail is painted. These thumbnails are painted one after the other, each started with
  the pen up, so an overview of a hundred slides holds one picture at a time.
  `createThumbnailPainter({ pictures })` does the same for the Kurs screen's previews
  (`ThumbPage.background`).

## Events

`engine.on(name, listener)` returns the function that stops listening.

| Event       | Value                          | Notes                                                                                                                                            |
| ----------- | ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `op`        | `InkOp`                        | See [Operations](#operations)                                                                                                                    |
| `pen`       | `{ down }`                     | Fires at once; do not write to the DOM in it                                                                                                     |
| `penSeen`   | `{}`                           | The first pen contact ended, or the first hover: call `prefs.set { pen_seen: true }`                                                             |
| `gesture`   | `{ action: 'undo' \| 'redo' }` | Two-finger and three-finger tap: call `edit.undo` or `edit.redo`                                                                                 |
| `viewport`  | `Viewport`                     | Scroll and zoom                                                                                                                                  |
| `cursor`    | `{ hidden }`                   | The pen came: hide the mouse cursor. `false`: a real mouse moved again                                                                           |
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
- **Palm rejection** (plan, "Handfläche"): while the pen touches and for 500 ms after, every
  touch is dropped, except a touch on the side of the free hand more than 60 mm from the tip.
  While it only hovers, touches are dropped where the writing hand can rest: from 25 mm beside
  the tip on the side of the free hand, and from 15 mm above it. Two such fingers count after all
  once their distance has changed by 8 mm: that is a pinch and no hand. Contacts over 35 px never
  count; a touch that was dropped stays dropped until it lifts. While the pen touches, fingers do
  not move the page.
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
- **A listener that throws at pen down** does not cost the stroke: the contact starts all the
  same, and its lift always completes.
- **An editor that closes:** call `engine.finishStroke()` before removing the listeners and
  before `destroy()`. It ends a stroke in progress and emits its `op`; `destroy()` alone drops
  a live stroke.

### The Linux pen helper

`createLinuxHelperSource({ bridge })` (`src/input/linux-helper.ts`) takes the pen from the GTK
helper next to the WebView and leaves touch and the mouse to Pointer Events. WebKitGTK reports
the same pen as a mouse as well, up to 100 ms after the helper. Who draws a contact is decided
at its start:

- **The helper draws what it announces.** From its `down` to its `up` or `cancel` the emulated
  mouse is dropped: every DOM press while the helper shows the contact, and one press that
  arrives up to 100 ms (`LATE_DOM_MS`) after a contact the helper finished before its mouse
  came.
- **A mouse that arrives later still** is told by the time its press was sampled: a press
  sampled inside a contact the helper drew, or within 8 ms of it (`COVER_MS`), is that
  contact's mouse and is dropped, however many contacts the helper has finished since. If such
  a mouse writes on at a time for which the helper has drawn nothing, it is no late mouse: it
  waits for the helper like a new press.
- **The watchdog:** a DOM pen down while the helper reports the pen but shows no contact waits
  50 ms (`WATCHDOG_MS`) for the helper's `down`. If it comes, the helper draws and the mouse is
  dropped. If not, the DOM draws the contact with the helper's last pressure and it counts as
  missed (`state().degraded`). After three (`MAX_DEGRADED`) the helper is off for the session
  and `onDegraded` fires.
- **A late report:** a helper `down` that was sampled less than 50 ms after the newest
  DOM-drawn press was, or that arrives while the DOM draws a contact, reports a contact the
  DOM has drawn. It is not drawn, and it takes no DOM contact: a DOM press while the helper
  shows such a contact is drawn from the DOM at once and does not count as missed.
- **A helper that falls silent inside a contact:** nothing is decided while the mouse is down.
  The mouse stays dropped, and a helper that was only held up draws everything it sampled.
  The source keeps what the mouse reported with a button since the helper's last message.
  When the mouse lifts and the helper still shows the contact, the helper has until 250 ms
  (`STALE_CONTACT_MS`) after its last message, and 50 ms at least, to send anything. If it
  does, or if the mouse goes down again first (it pressed twice, or the next contact began),
  nothing happens: the next lift decides. If neither happens, the helper is gone: it is off
  for the session and `onDegraded` fires, and its stroke ends where it was and is kept. What
  the mouse reported after the helper's last sample is drawn as strokes of the mouse, the
  presses that came meanwhile included; a report within 3 px (`STALE_MOVE_PX`) of the helper's
  last position is the helper's last sample once more and is left out. From then on the DOM
  draws.
- **Outside the canvas:** the helper reports the pen wherever it touches the window. At each
  helper pen down the source asks once what lies under the tip (`elementFromPoint`); a contact
  that starts on a bar or a popover is no stroke, with the pen and with the eraser. Its hover
  still reaches the engine, for palm rejection. A DOM contact on the canvas overrules the hit
  test: it is drawn, by the helper if its down had not come yet, otherwise from the DOM.
- **A pen that is in range already:** the helper announces a pen once. A source that mounts
  later (the pen opened the lecture) is told by the plugin's answer to `subscribe`, which
  counts before that call returns, and takes any message but proximity-out as a pen in range.
  So the mouse of the first contact is the helper's to judge as well.
- **A helper that stops** (setting `Aus`, three missed contacts, silence inside a contact) ends
  its stroke with `cancel`, which keeps it, and tells the engine that its pen left range, so
  fingers scroll again.
- **The clock:** helper times are put on the page clock by a ping offset. A message that
  arrives before it was sent, by that offset, shows that the offset is too small, and raises
  it.

The source runs no timer while idle: the watchdog's timeout exists only after a DOM press the
helper did not announce and after a lift it did not report.

These rules were chosen by measurement. `src/input/sim/` plays 21,757 orders of events (helper
messages and the emulated mouse through the real Pointer Events source into the real
`InputController`; every sample's x is its true pen time, so lost and doubled ink count in ms)
and holds the source against what the revision before the rules did (`base.json`, written by
`scripts/record-pen-sim-base.mjs`; it names the revision). 6,000 of the orders are random.

- **A healthy helper (4,254 orders):** within 10 ms, never held up, clock right to 5 ms; the
  mouse up to 90 ms late and jittering, with lost captures, lost lifts, moves without a
  button, double presses, a pen that rests or hovers, a window that loses the focus. In
  4,234 of them the helper draws every stroke once, no contact counts as missed, and the
  helper stays on. Where the revision before did the same, the strokes are identical; it drew
  ink twice in 409 of the healthy orders and counted missed contacts in 694, which switches a
  healthy helper off after the third. In the other 20 the setting goes to `Aus` inside a
  stroke or the editor is mounted again inside one. There the strokes are those of the
  revision before: the mouse draws in 7 of them, and 2 count one missed contact (see the
  limits).
- **A fault (17,503 orders):** the pen always writes afterwards (the revision before: not in
  3,333), and 287,685 ms of ink are lost in all (the revision before: 1,403,057 ms). 5,398
  orders end with the helper switched off.

#### Known limits

Nothing here was tried with a real pen. The sign of a switch-off is the hint. The first three
limits were measured outside the grid test (replays of 14 December 2026: the grid's orders
with other time stamps, and orders the grid does not hold). The grid test does not guard them.

- **The time of the mouse's events is trusted.** A late mouse is told, and the mouse's part
  after a silent helper begins, by `PointerEvent.timeStamp` against the helper's sample times.
  If WebKitGTK stamps the emulated mouse when it delivers it instead of when the pen was
  sampled, both go wrong. Measured with all 21,757 orders stamped at delivery:
  - A healthy helper is about where the revision before was: 692 of the 4,254 orders count
    missed contacts and 408 draw ink twice. 8 count one more than before, 6 draw up to 42 ms
    twice where it was less, and one switches a healthy helper off where the revision before
    did not. In 5 healthy orders a whole short contact is lost that the revision before kept:
    a tap or a stroke of about 15 ms (R511, S1449, S1680, R2720, S1833), which in writing is a
    dot such as the one on an i. WebKitGTK's source (2.50 and 2.52: `monotonicTimeForEvent` in
    `Source/WebKit/Shared/gtk/WebEventFactory.cpp`) stamps mouse and pointer events with the GDK
    event time, the sample time, so this limit should not apply; the R1 checklist checks it
    first.
  - After a silent helper the seam is cut too late: what the mouse lags is drawn twice. 1,423
    fault orders draw more than 20 ms twice and more than the revision before, which drew
    2 ms at most twice in 1,394 of them; the largest is 262 ms. 2 orders lose over 300 ms
    more, both after a lost capture.
- **A mouse that lifts and presses again inside a contact can switch a healthy helper off.**
  The source takes the mouse's lift for the pen's. A resting pen sends nothing, so when the
  mouse lifts during a rest and is still up 50 ms later, with the helper silent for 250 ms by
  then, the helper counts as gone: it is off for the session and the rest of the stroke is
  the mouse's. Measured with a lift 400 ms into a rest: every gap of 60, 100, 200 and 400 ms
  between the lift and the next press switches the helper off (48 healthy orders). Gaps of
  40 ms and less are clean, and so is a double press while the pen moves. Ink is lost only
  when the pen writes on before the mouse presses again: 38 to 51 ms in 12 of the 48. With a
  clock that is 50 ms off, 28 to 39 ms are drawn twice at the seam. A helper that is held up
  while the mouse makes such a gap of 400 ms is given up on as well, and what the pen writes
  during the gap is lost: 338 to 375 ms more than before, without a lost capture. Whether
  WebKitGTK makes such double presses, and whether a resting pen really sends nothing, is
  not known.
- **Two presses within the watchdog's 50 ms are judged as one.** When a helper is more than
  50 ms late, a second press of the mouse that arrives while the first still waits is added
  to that wait. Only the first press is remembered as drawn from the DOM, so the helper's
  late report of the second contact is drawn again: up to about 300 ms of ink twice (one of
  9,787 further random fault orders goes from 41 to 301 ms). Nothing is lost by it. In those
  9,787 orders, 17 draw more than 20 ms twice and more than the revision before, by this and
  by other causes (stalls, a busy page, bursts), and 10 lose over 300 ms more, all after a
  lost capture.
- **Switched off means no pressure, tilt or eraser end** until the app restarts, and palm
  rejection then rests on the touchscreen alone: the controller knows a pen only by its kind,
  so a resting palm can pan the page or tap an undo unless libinput's touch arbitration drops
  touches near the pen (bug hunt finding pen-1 of 14 December 2026; the R1 checklist tests it
  in step 10). Switching off also
  happens to a helper that was only held up: for more than 250 ms after a lift, with no new
  press of the mouse meanwhile, or for more than 50 ms at three pen downs. A helper whose
  lift was lost and that says nothing after it is switched off at that lift.
- **A helper that dies while the pen hovers** is found only by three missed contacts. They
  are drawn from the DOM 50 ms late each. Until then the pen stays in range for the engine,
  and fingers do not scroll.
- **No live ink while the helper is silent inside a stroke.** The rest of that stroke appears
  up to 250 ms after the lift. Contacts that follow before the helper was given up on appear
  with it.
- **A mouse that lost its capture cannot draw the rest of its contact.** That is so in every
  Pointer Events session, and so after a switch-off. It also costs ink when a helper that is
  late by more than 50 ms, or held up, has left the contact to the DOM: the late report of
  the contact is not drawn, and nobody draws what follows the lost capture. In the grid this
  is the one case in which an order loses over 300 ms more than the revision before (1 of the
  17,503 fault orders, 616 ms); outside it, the double press above is another.
- **One seam by sample times.** What the mouse draws after a silent helper starts after the
  helper's last sample. If the clock offset is too large (the helper's times look older than
  they are), that much ink is drawn twice at this one seam, up to what the mouse lags. With a
  helper lift that was lost on top, 5 of the fault orders draw 21 to 48 ms twice where the
  revision before drew nothing twice.
- **13 fault orders still draw more than 20 ms twice** (the revision before: 1,632). Besides
  those 5: a clock that is off by 60 ms or more, which the late mouse rule cannot bridge (7
  orders, as before); and a busy page with a missed contact and a lost helper lift (1 order,
  as before).
- **An editor that mounts inside a contact** has not seen its start: the mouse draws that
  contact. When the mouse's press arrives after the mount (a mouse 40 or 90 ms late in the
  grid), the new source has heard of the pen by then, waits 50 ms for a `down` that was sent
  before it mounted, and counts one missed contact (2 healthy orders, as before).
- **The pen's hover can be drawn after a lost `pointerup`** when the DOM draws the contact:
  the Pointer Events source takes a move without a button for a move. A press ends it.
- **The touchpad** shares the mouse's pointer. A move of it inside a stroke that the mouse
  draws after a silent helper is a jump line.

What the R1 checklist (`docs/spikes/sp-pen-linux.md`) must look for, of the first three limits:

- **The time stamps: yes, and first.** While the pen writes, log
  `performance.now() - event.timeStamp` for the pointer events on the canvas. Values that
  grow when the page is busy mean sample time, and the rules behave as measured. Values that
  stay near 0 also then mean delivery time, and the numbers of the first limit apply.
- **The rest inside a stroke: yes.** Hold the pen still on the page for two seconds in the
  middle of a stroke and write on, ten times. The hint must not appear,
  `source.state().subscribed` stays `true`, and the pressure still shows in the line.
- **The two presses in one wait: no.** It needs a helper that is more than 50 ms late, which
  a person cannot bring about. The checklist only shows whether that happens at all: the
  maximum of `source.latency()` stays under 50 ms and `source.state().degraded` stays 0.

The plan asks the whole app to drop touches while the pen is near. Call
`engine.guardTouches(appRoot)` once: it stops the touches on the rest of the UI under the same
rule and returns the function that removes it. While the pen hovers, a press of less than 500 ms
clicks all the same. WebKitGTK makes the click of a touch after its lift, as a mouse, and makes
none when `pointerdown` was cancelled; so the guard cancels only while the pen writes, and drops
the mouse events of a hand that rested.

## Numbers for diagnostics

- `engine.penStats()` returns `{ events, p50, p95, p99, max }`: milliseconds the engine spent per
  pen event (budget row 1). `resetPenStats()` starts over.
- `engine.info()` returns the renderer in use (`worker` or `main`), whether the browser granted a
  `desynchronized` canvas, the input source, the tiles and bytes held, the slides' pictures and
  their bytes, and `rev`, which counts what the engine sent to the renderer.
- **Tiles ahead.** While the view moves, tiles are painted one ring around the screen and two in
  the direction of the movement (ADR-0053). Under them lies a coarse picture of the pages around
  the view, a quarter of the budget; it shows only where a sharp tile is missing.
- **Tiles and the budget.** `tileBudget` is what the tiles hold once a zoom has settled, or one
  screen where a screen alone is more (1920 x 1080 at 2x is 54 tiles, 54 MiB). While the tiles
  of a new zoom are painted, the old tiles that are on screen, or were when the zoom began,
  stay on top of that until the new ones show: at most one more screen (94 MiB at 1920 x 1080
  at 2x, 35 MiB on a phone of 412 x 915 at 2.625x). Nothing the person sees leaves the screen
  before its sharp replacement is there, also when the pen comes down meanwhile.

## Build, tests, bench

| Command (in `packages/ink`) | What it does                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `pnpm run build`            | `scripts/build-wasm.mjs`: `cargo build -p paigares-ink-wasm --target wasm32-unknown-unknown --release`, then writes `wasm/paigares_ink.wasm` and `wasm/paigares_ink.wasm.js` (the same bytes in a module). `scripts/build-pdf-data.mjs`: writes the decoders and fonts of pdf.js to `pdf-data/` the same way                                                                                                                                                                                                                                                                                                                                                                                                 |
| `pnpm run check`            | `tsc` for the browser code and for tests, bench and configs                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `pnpm run test`             | Builds the module, then Vitest: the input state machine, the pointer source, the pen helper's source with a reduced grid of its simulated orders (`PEN_SIM_FULL=1` plays all of them), the view maths, the tiles through a zoom (`TILE_REPORT=1` prints cover and bytes per screen), the thumbnail painter, `PdfDocument` against a stand-in for pdf.js, the WASM core, and the digest that must equal the native build's                                                                                                                                                                                                                                                                                    |
| `pnpm run bench`            | Builds the module and the bench page, then Playwright in Chromium (`PLAYWRIGHT_CHROMIUM_EXECUTABLE` for a local browser): budget rows 1, 2 and 12, the walk through every tool with both renderers, the check that no DOM write happens while the pen is down, and `regressions.spec.ts` (operations that wait for a listener, a drag onto a page the core does not know, an unchanged layout, contacts that never lift, and with `?source=gtk` the pen helper's source over a bridge the test plays), and `review-100.spec.ts` (the page under the pen through layout changes, and with `?slides=N` the slides: selection in a dark theme, thumbnails, the pen during a picture, failures, the byte budget) |

The two files in `wasm/` and the `.js` files in `pdf-data/` are build products and are not
committed. The engine loads the module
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
| `src/input/linux-helper.ts`                             | The Linux pen helper's source                                                              |
| `src/input/sim/`                                        | The simulated pen for that source: `world.ts`, the orders in `grid.ts`, `base.json`        |
| `src/input/controller.ts`                               | The input state machine: palm rejection, finger mode, taps                                 |
| `src/render/live.ts`                                    | The live layer                                                                             |
| `src/render/tiles.ts`                                   | Tiles on screen                                                                            |
| `src/render/renderer.ts`, `worker.ts`, `render-core.ts` | The renderer in a worker or on the main thread, and what it paints                         |
| `src/render/paper.ts`, `theme.ts`, `overlay.ts`         | Paper patterns, colours, the selection and eraser overlay                                  |
| `src/pdf/pdf.ts`                                        | `PdfDocument`: pdf.js for the import and the slides (ADR-0050)                             |
| `src/pdf/data.ts`                                       | `PdfData`: pdf.js's decoders and symbol fonts from the generated `pdf-data/*.js`           |
| `src/thumbs/`                                           | The thumbnail painter of the Kurs screen                                                   |
| `src/wasm/core.ts`                                      | `InkCore`: the typed wrapper around the module's exports                                   |
| `src/wasm/bytes.ts`                                     | `wasmBytes()`: the module's bytes from the generated `wasm/paigares_ink.wasm.js`           |
| `bench/`                                                | The bench page and its Playwright tests                                                    |

This package imports no Svelte, and only `src/input/` may import `@tauri-apps/api`
(`eslint.config.js`).
