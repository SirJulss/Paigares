# SP-PEN-LINUX: the GTK pen helper

**Status (14 December 2026):** helper built, not yet measured on a pen device. A second rule for a helper that falls silent inside a stroke, judged at the lift of the stroke (plan, "Stifthelfer bei Ausfall"), is in the tree. It is added to the watchdog: the watchdog bullets below stay true, and so does the switch-off after three missed contacts. ADR-0002 stays Proposed until the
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
| A helper contact on a bar above the canvas draws and erases nothing, in a real browser | `packages/ink/bench/regressions.spec.ts` with `?source=gtk&bar=1` (Chromium) | pass |
| Receiver: mapping through the visual viewport, ping offset, suppression only while active, 150 ms tail, watchdog and degrade, `Aus`, forced off, missing plugin | Vitest, `linux-helper.test.ts` | pass |

## Not verified here

- Anything with a real pen: GDK cannot fake devices or axes, and the container has no
  `/dev/uinput`. Synthetic events carry no pressure, tilt or coordinates.
- Pressure levels, tilt range and sign per backend. The code assumes tilt ±90° on Wayland and
  ±64° on X11 (`tilt_range_deg`); both need a measurement.
- Which buttons GDK reports for BTN_STYLUS, BTN_STYLUS2 and BTN_STYLUS3, and whether a desktop's
  tablet settings remap them before GTK sees them.
- Whether WebKitGTK 2.52 dispatches the DOM `pointerdown` after the helper's down reaches JS
  (the watchdog covers the other order). Its source answers the pointer type: every GDK button
  and motion event becomes a mouse event, `pointerType: 'mouse'` with force 0
  (`Source/WebKit/Shared/gtk/WebEventFactory.cpp`, branches `webkitglib/2.50` and `2.52`), which is what
  the receiver expects.
- Whether proximity-out events carry the pen's device on every compositor (the handler accepts
  them without one).
- X11: GDK's XInput2 backend sends no proximity events at all. The helper announces the pen at
  its first motion and never hears it leave, so palm rejection keeps fingers away from the pen's
  last place and a real mouse counts as a contact the helper missed. Open until the X11 session
  is tested with a pen; it needs a rule for when a silent pen has left.
- Helper to JS latency and the share of libinput samples that reach JS.

## R1 checklist (about one hour, the day before or on the morning of the lecture)

Before: install the test build (`docs/runbooks/test-1.md`) and start it from a terminal (`paigares-next`), so that warnings of GTK and WebKitGTK stay visible; the app itself writes no log yet. Open a course, a lecture and the editor. Keep a pen and the free hand ready, and write the result of every step into the table at the end: pass, fail, and a number or a note where asked.

1. **The tablet is there (2 minutes).** `wayland-info | grep -i tablet` lists `zwp_tablet_manager_v2`. Under niri, check that the screen's digitizer is mapped to the built-in display (`input { tablet { ... } }`).
2. **Pressure (5 minutes).** Write five slow strokes with the Füller, from the lightest touch to firm. The line gets thicker and thinner smoothly, without steps. Note whether the lightest touch draws at all.
3. **Tilt (3 minutes).** Write a line with the pen tilted left, right, towards you and away: the line follows the tip without jumps. No tool's line changes with tilt in Test 1, and the app does not log tilt, so this step cannot show whether tilt arrives. The developer reads it from the test build: log `tiltX` and `tiltY` of the helper's decoded samples while you hold the four positions, and write down the signs and rough values.
4. **The eraser end (3 minutes).** Turn the pen around and rub over a stroke: it erases and draws nothing. Turn it back: the tip writes again at once.
5. **The barrel buttons (5 minutes).** Hold each barrel button and touch down on a stroke: it erases. No context menu opens, nothing is pasted, the page does not go back. Press each button while the pen hovers over the bar: nothing happens.
6. **The pen writes on the page, a tap elsewhere is no stroke (5 minutes).** Tap the pen on a button of the bar, on the menu ⋮ and on an open pen popover. Each tap acts on the control and leaves no dot on the page, also under the control. Then write a line right beside the bar: it draws.
7. **Palm rejection (5 minutes).** Rest the free hand on the screen and write a line. The palm draws nothing and the page does not scroll. Lift the pen, wait one second, and scroll with one finger: it scrolls.
8. **Write for 15 minutes as in a lecture.** Copy a page of a script, with short strokes, dots on i, crossings, underlines, and quick writing. While you do it, look for the three signs of a pen helper limit:
   - **The hint appears.** "Der Linux-Stifthelfer hat nicht reagiert und ist bis zum Neustart aus. Du schreibst weiter, ohne Druck und Neigung." If it shows during normal writing without a reason, note what you did just before (a pause with the pen resting, a quick double tap, a window switch).
   - **A short stroke keeps only its first point.** A stroke of a few millimetres, such as a dot with a tail or a short tick, shows as a dot.
   - **A seam drawn twice.** Somewhere in a long stroke the line is darker or thicker for a few millimetres, as if two strokes lay on each other. It matters most right after the hint appeared.
9. **Feel of the latency (3 minutes).** Write a word fast, then a long zigzag. The line stays under the tip without lag or gaps. With the developer's debug build, `source.latency()` in the WebView console gives p50, p95 and max (target p95 ≤ 4 ms).
10. **Switch the helper off (5 minutes).** In Einstellungen, set "Linux-Stifthelfer" to "Aus". The pen still writes, now without pressure and tilt, and the eraser end writes like the tip. Set it back to "Automatisch": pressure returns without a restart. Then quit and start with `PAIGARES_PEN_GTK=0`: writing works without pressure. While "Aus" is set, repeat step 7 once: rest the free hand on the screen and write a line. With the helper off, the app no longer knows when the pen is near, so it relies on the touchscreen ignoring the palm next to the pen (libinput's touch arbitration). If the palm scrolls the page, draws, or a quick palm bounce takes a stroke back, write it down: then "Aus" is no safe way out on R1, and the helper should stay on (bug hunt finding pen-1 of 14 December 2026). If the palm check passes and the helper disturbs your writing in the lecture, this is the way out: setting "Aus" costs you pressure, tilt and the eraser end. "Aus" switches the native helper really off, at once and in every later session, as `PAIGARES_PEN_GTK=0` does; "Automatisch" switches it on again. With the helper off a barrel button reaches the page as a right-button press, and that press erases (decided on 23 December 2026, finding pen-2). Check it once with "Aus": hold each barrel button and touch down on a stroke. It erases, and no menu opens. Write down a button that does not: the system may report it as another button than the right one.
11. **The time stamp of the pointer events (for the developer).** The new switch-off rule trusts that WebKitGTK stamps the pen's mouse events with the time the pen was sampled, not with the time they are delivered. WebKitGTK's source says it does: `monotonicTimeForEvent` in `Source/WebKit/Shared/gtk/WebEventFactory.cpp` (branches `webkitglib/2.50` and `2.52`) takes the GDK event time, and WebCore's mouse and pointer events keep it (`MouseEvent.cpp`, `PointerEvent.cpp`); only an event without a time gets the time of delivery. This holds where the compositor's event times run on the monotonic clock, as WebKit itself assumes. The developer can confirm it from a build with the console: while the pen writes, log `performance.now() - event.timeStamp` for the pointer events on the canvas. Values that grow when the page is busy mean sample time; values that stay near 0 mean delivery time. Were they delivery times, the effect would also reach a healthy helper: in the simulator's replays 692 of 4,254 healthy orders count missed contacts, 408 draw ink twice, 6 draw up to 42 ms twice, and one switches a healthy helper off. After a silent helper the seam can be drawn twice for up to 262 ms (item 8). This is not a step for you in the lecture.

Write the results per desktop into this file (a table: step, result, numbers) and attach a `libinput record` of one stroke if something looks wrong. Under GNOME and KDE (Fedora live USB), do items 1 to 7 and 10 only.

### Known limits of the helper to look for

These are in `packages/ink/README.md`, "Known limits". None was tried with a real pen.

- The helper is switched off for the session when it stays silent for more than 250 ms after the end of a stroke, also when it was only held up. The sign is the hint (item 8). The cost is no pressure, tilt and eraser end until you restart; the ink stays.
- While the helper is silent inside a stroke, the stroke has no live ink. The rest appears up to 250 ms after the pen lifts.
- A mouse that lifts and presses again while the pen rests can switch a healthy helper off. Whether WebKitGTK produces such double presses is not known.
- Two quick presses can draw a short piece of ink twice.
- X11: GDK sends no proximity events, so the helper never hears the pen leave. This is not a niri case.

## Measurements still owed for the exit criteria

≥ 256 pressure levels; eraser end recognised; barrel button opens no menu; ≥ 95 % of the
libinput samples reach JS (`libinput record` against the sample count JS received); helper to
JS p95 ≤ 4 ms, also with recognition running; position error ≤ 0.5 px at scales 1 to 2 and
≤ 1 px in 4 rotations; palm test; camera p50 ≤ 3T + 7 ms against Chromium `--app`; and whether
WebKitGTK supports OffscreenCanvas, `desynchronized`, `wasm-unsafe-eval` and getUserMedia.
On R1 (WebKitGTK 2.54.4, Intel Iris Xe) WebKitGTK paints on the CPU since 14 December 2026,
because painting on the GPU broke the page (`crates/app`, `WEBKIT_CPU_PAINTING_ENV`); the
camera latency is measured with that setting, and once with GPU painting if a later WebKitGTK
fixes it.
