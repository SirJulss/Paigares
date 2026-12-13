# SP-PEN-LINUX: the GTK pen helper

**Status:** helper built, not yet measured on a pen device. ADR-0002 stays Proposed until the
owner's runs below fill in the numbers.

**Code:** `crates/plugin-pen-gtk` (`tauri-plugin-paigares-pen`), receiver
`packages/ink/src/input/linux-helper.ts`. Exit criteria: plan, spike table, row SP-PEN-LINUX;
ADR-0002.

## What the helper does

- One GTK `event` handler on the `webkit2gtk::WebView`, attached in `on_webview_ready` through
  `with_webview`. It lets every event through to WebKit except the pen's barrel buttons (any pen
  button other than 1), which it stops, so WebKit and wry see no right click, middle click or
  button 8 (`history.back()`).
- A second `event` handler on the WebView's toplevel, for the pen's proximity only. GDK puts
  proximity events on the toplevel's GdkWindow and retargets only button, motion and touch
  events to child windows, so GTK delivers proximity to the toplevel widget alone. Without it the
  receiver never hears that the pen left, and fingers stay blocked by palm rejection.
- GDK motion compression off on every GdkWindow from the WebView up to the toplevel, again on
  `realize`.
- Pen or eraser from the GDK device tool, else from the device source (X11 with the libinput
  driver has no tool). Mouse, touch and pucks are not the helper's.
- Pressure, tilt and position from the raw `GdkEvent` (never `GestureStylus::axes()`, which is
  unsound in gtk 0.19; `clippy.toml` bans it).
- Positions in viewport CSS px (logical px divided by WebKit's page zoom); the receiver applies
  the visual viewport. Event times are mapped onto the monotonic clock with a minimum-delay
  offset over the last 1 to 2 s (survives the u32 wrap); the receiver maps that clock onto
  `performance.now()` with 8 pings and the shortest round trip, renewed at proximity after 30 s
  and when the window becomes visible.
- Batches over a Tauri Channel as a flat JSON number array (wire format v1, documented in
  `src/map.rs`). Phase changes go out at once; motion goes out from a glib idle source at
  priority 1 (after the input burst, before the redraw), at the latest at 8 ms span or 48 samples.
  Every message stays far below the 8 KiB direct-eval limit of Tauri's Channel.
- Commands: `subscribe`, `unsubscribe`, `status`, `now`, `set_enabled`. Default permission
  `paigares-pen:default` allows all five. `PAIGARES_PEN_GTK=0` forces the helper off.
  `subscribe` answers with a proximity-in when the pen is in range already (it opened the
  lecture); the receiver counts channel messages from the moment it asks, and takes every
  message but a proximity-out as a pen in range.
- The helper sees the pen over the whole WebView, the page only where the canvas is on top. The
  receiver takes a helper contact for a stroke when the page has the canvas under its first
  point (one `elementFromPoint` at pen-down) or the DOM gave the same contact to the canvas
  already. A pen tap on a bar, in a popover or on a dialog draws and erases nothing; hover is
  passed on everywhere, for palm rejection.
- The receiver wraps the Pointer Events source. While the helper reports the pen (in range,
  touching, or less than 150 ms since it left) it drops the pen's emulated mouse events on the
  ink path and prevents `contextmenu`, `auxclick`, middle-button down and the mouseups 3 and 4.
  A DOM contact the helper does not confirm within 50 ms is drawn from the DOM with the helper's
  last pressure (plan fallback 1); after 3 such contacts the helper is off for the session and
  `onDegraded` fires. The setting `Aus` unsubscribes and switches the native helper off, so the
  barrel button reaches WebKit again.

## Verified here (container, no pen, Xvfb)

| Check | How | Result |
| --- | --- | --- |
| Phase state machine (proximity, down, move, up, cancel on leave and on grab broken, tool switch, barrel flag, stray presses) | Rust unit tests, `src/map/tests.rs` | pass |
| Batching: span below 8 ms, at most 48 samples, idle flush | Rust unit tests | pass |
| Every message is numbers only, below 8192 bytes, and round-trips, also at 10^8 ms uptime | proptest, 256 cases | pass |
| Clock mapping: minimum filter, never in the future, u32 wrap, forgetting a clock jump | Rust unit tests | pass |
| The Rust encoder and the TypeScript decoder agree | golden file `crates/plugin-pen-gtk/fixtures/wire-v1.json`, read by both test suites | pass |
| Real GTK handler: classification through a real `GdkDeviceTool`, idle flush, barrel buttons stopped, mouse ignored, off switch, compression off on the window chain | `xvfb-run cargo test -p tauri-plugin-paigares-pen` (synthetic events through the `event` signal) | pass |
| Proximity events on the toplevel's GdkWindow reach the helper through `gtk_main_do_event`, once, and only the helper of that toplevel; a late subscriber is told of a pen in range | the same test | pass |
| A helper contact on a bar above the canvas draws and erases nothing, in a real browser | `packages/ink/bench/regressions.spec.ts` with `?helper=1` (Chromium) | pass |
| Receiver: mapping through the visual viewport, ping offset, suppression only while active, 150 ms tail, watchdog and degrade, `Aus`, forced off, missing plugin | Vitest, `linux-helper.test.ts` | pass |

## Not verified here

- Anything with a real pen: GDK cannot fake devices or axes, and the container has no
  `/dev/uinput`. Synthetic events carry no pressure, tilt or coordinates.
- Pressure levels, tilt range and sign per backend. The code assumes tilt ±90° on Wayland and
  ±64° on X11 (`tilt_range_deg`); both need a measurement.
- Which buttons GDK reports for BTN_STYLUS, BTN_STYLUS2 and BTN_STYLUS3, and whether a desktop's
  tablet settings remap them before GTK sees them.
- Whether WebKitGTK 2.52 dispatches the DOM `pointerdown` after the helper's down reaches JS
  (the watchdog covers the other order), and whether it sets `pointerType: 'pen'`.
- Whether proximity-out events carry the pen's device on every compositor (the handler accepts
  them without one).
- X11: GDK's XInput2 backend sends no proximity events at all. The helper announces the pen at
  its first motion and never hears it leave, so palm rejection keeps fingers away from the pen's
  last place and a real mouse counts as a contact the helper missed. Open until the X11 session
  is tested with a pen; it needs a rule for when a silent pen has left.
- Helper to JS latency and the share of libinput samples that reach JS.
- The app wiring: the integration step registers the plugin and passes the bridge.

## Owner checklist (15 minutes per desktop: niri, GNOME, KDE)

Before: start the test build from a terminal with `RUST_LOG=info`. Open a course, a lecture, and
the editor. Open the WebView inspector console (right click is disabled on the canvas; use the
keyboard shortcut of the dev build) to read `source.state()` and `source.latency()` where noted.

1. **Tablet present (1 min).** `wayland-info | grep -i tablet` lists `zwp_tablet_manager_v2`.
   On niri, check that the digitizer is mapped to the built-in screen (`input { tablet { ... } }`).
   In the console, `status` reports `backend: "wayland"` and `tabletSeat: true`.
2. **Pressure (2 min).** Draw five slow strokes with the Füller, from the lightest touch to
   firm. The line width follows smoothly, with no steps. Note whether the lightest touch
   draws at all.
3. **Tilt (1 min).** Hover the pen tilted left, right, towards you and away. Write down the
   signs and rough values of tilt shown in the console log of one hover batch.
4. **Eraser end (2 min).** Turn the pen around and rub over a stroke: it erases and draws
   nothing. Turn back: the tip writes again at once.
5. **Barrel button (2 min).** Hold each barrel button and touch down: it erases, and no context
   menu opens, no text is pasted, the page does not navigate back. Press each button while
   hovering over the toolbar: nothing happens.
6. **Palm (2 min).** Rest the hand on the screen, then write a line. The palm draws nothing,
   and no page scrolls. Lift the pen, wait one second, pan with one finger: it scrolls.
7. **Latency feel (2 min).** Write a word fast, then a long zigzag. The line stays under the tip
   with no visible lag or gaps. Then `source.latency()`: note p50, p95 and max (target p95 ≤ 4 ms).
8. **Taps on the UI (1 min).** Tap toolbar buttons and the page overview with the pen tip:
   each works with one tap.
9. **Fallback (2 min).** Settings, Linux-Stifthelfer: `Aus`. The pen still writes (without
   pressure), and the barrel button now behaves like a right click outside the canvas. Set it
   back to `Automatisch`; pressure returns without a restart. Then quit, start with
   `PAIGARES_PEN_GTK=0`: writing works without pressure. In the console,
   `source.state().degraded` stayed 0 during the whole run.

Write the results per desktop into this file (a table: step, result, numbers) and attach a
`libinput record` of one stroke if anything looks wrong.

## Measurements still owed for the exit criteria

≥ 256 pressure levels; eraser end recognised; barrel button opens no menu; ≥ 95 % of the
libinput samples reach JS (`libinput record` against the sample count JS received); helper to
JS p95 ≤ 4 ms, also with recognition running; position error ≤ 0.5 px at scales 1 to 2 and
≤ 1 px in 4 rotations; palm test; camera p50 ≤ 3T + 7 ms against Chromium `--app`; and whether
WebKitGTK supports OffscreenCanvas, `desynchronized`, `wasm-unsafe-eval` and getUserMedia.
