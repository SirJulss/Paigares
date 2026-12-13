# Ink engine, latency and pen input in Tauri webviews: research report

**How this was checked.** The shared WebSearch budget was already used up before my first query. developer.chrome.com and blogs.windows.com can't be reached from this session; they would have to be allowed in the session's network settings. So I checked facts directly against primary sources: MDN browser-compat-data (BCD), WebKit and Chromium source, library repositories and developer.android.com. Anything marked *(unverified)* comes from prior knowledge.

## Findings

### 1. Only the two Chromium-based webviews deliver pen data

| | WebView2 (Windows) | Android System WebView | WebKitGTK (Linux) | WKWebView (macOS) |
|---|---|---|---|---|
| `pointerType "pen"`, pressure, tilt | yes (Chrome 55+) | yes. Tilt is computed from `AXIS_TILT` plus orientation, for the stylus only | **no**: every mouse event is built with the mouse pointer type and `force = 0` | **no**: only Force Touch trackpad pressure (`NSEventTypePressure`). No tablet subtype, no tilt, no eraser, no pen type |
| Eraser end / barrel button | spec mapping: `buttons & 32` / `& 2` | the eraser tool maps to Chromium's eraser type. **The S Pen button (`BUTTON_STYLUS_PRIMARY`) maps to `kLeft`**, so it is not reported as a barrel button | no | no |
| `getCoalescedEvents` / `getPredictedEvents` | 58 / 77 | same | WebKit has had them since Safari 18.2; whether the GTK port has them is unverified | Safari 18.2 |
| Low-latency path | `desynchronized` (Chrome 81: "ChromeOS and Windows"); Delegated Ink Trail (`navigator.ink`, Edge 93 / Chrome 94) | `desynchronized` (75) | BCD lists the flag since Safari 15; no evidence that it does anything | same |
| WebGPU | 113+ | 121+ | no option in OptionsGTK.cmake | Safari 26 |

Sources:
- BCD: [PointerEvent](https://github.com/mdn/browser-compat-data/blob/main/api/PointerEvent.json), [HTMLCanvasElement](https://github.com/mdn/browser-compat-data/blob/main/api/HTMLCanvasElement.json), [Ink](https://github.com/mdn/browser-compat-data/blob/main/api/Ink.json), [GPU](https://github.com/mdn/browser-compat-data/blob/main/api/GPU.json)
- WebKit: [GTK WebEventFactory.cpp](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/Shared/gtk/WebEventFactory.cpp), [WebKitWebViewBase.cpp](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/gtk/WebKitWebViewBase.cpp), [mac WebEventFactory.mm](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/Shared/mac/WebEventFactory.mm), [OptionsGTK.cmake](https://github.com/WebKit/WebKit/blob/main/Source/cmake/OptionsGTK.cmake)
- Chromium: [blink_event_util.cc](https://github.com/chromium/chromium/blob/main/ui/events/blink/blink_event_util.cc), [motion_event_android.cc](https://github.com/chromium/chromium/blob/main/ui/events/android/motion_event_android.cc)

What this means:

- **Linux.**
  - The pen data is lost inside WebKitGTK. Nothing in WebKitWebViewBase reads `GDK_SOURCE_PEN` or `GDK_AXIS_PRESSURE`, so no compositor can fix it: not niri, GNOME, KDE or X11. Touch does get through.
  - The pen arrives as a mouse. That means no pressure and no tilt, and the eraser end draws like the tip.
  - Tauri 2 here uses webkit2gtk-4.1, which is GTK3 (`/home/user/kladde/.github/workflows/apps.yml`).
  - The ADR claims "All four deliver pointer events with pen pressure" (`/home/user/kladde/docs/adr/0001-rust-tauri-local-first.md`). That is wrong for both Linux and macOS.
  - Chromium's Ozone/Wayland does implement the tablet protocol: there are `wayland_tablet*.cc` files in its [BUILD.gn](https://github.com/chromium/chromium/blob/main/ui/ozone/platform/wayland/BUILD.gn). So today's Chromium "app mode" launcher, or CEF, can get pressure.
- **WebKitGTK now draws 2D with Skia** (`USE_SKIA ON`, Cairo off). OffscreenCanvas, including in workers, is enabled.
- **iPad becomes reachable without an iOS app.** According to BCD, Safari on iOS has pressure (13+) and coalesced and predicted events (18.2). The home server's web UI can therefore serve iPad users.

### 2. Ways to lower latency

- **Coalesced events and `pointerrawupdate`.** Chromium aligns `pointermove` to animation frames. `getCoalescedEvents` gets back every sample in between. `pointerrawupdate` (Chromium only, *unverified* 77+) delivers them before the next animation frame.
- **Prediction.** Predicted events hide about one frame. When the prediction is wrong you get "whiskers" at corners, so cap how far ahead it draws.
- **Delegated Ink Trail** ([WICG explainer](https://github.com/WICG/ink-enhancement)).
  - The OS compositor draws the newest segment, starting from the last point the app rendered, using only colour, diameter and opacity. The app still draws the real stroke.
  - It does not work with a `desynchronized` canvas and should not be combined with prediction.
  - `requestPresenter` fails where the platform can't do it.
- **Native Android: [Jetpack Ink](https://developer.android.com/jetpack/androidx/releases/ink).**
  - Version 1.0.0 is stable (17 Dec 2025); 1.1.0-alpha13 came out on 2 Dec 2026.
  - It offers `InProgressStrokesView`, a low-latency view for the stroke being drawn, plus motion prediction and several input devices at once.
  - Its partial-stroke eraser (`Stroke.subtract`/`split`) is experimental. It arrived in alpha05 (Jul 2026), got anti-aliased cut edges in alpha10 and mesh serialization in alpha11.
  - Platforms: Android, iOS 15+, JVM.
  - Its C++ core is [google/ink](https://github.com/google/ink) (Apache-2.0, Bazel 7). It has WebAssembly (Embind) builds and Skia, WebGPU, OpenGL and Metal renderers, but "no hard guarantees about interface stability".
- **Measured numbers: I could not get any for webview inking.**
  - Vendor claims, *unverified*: Apple Pencil about 9 ms since iPadOS 13; S Pen 2.8 ms on the Galaxy S22 Ultra, with prediction.
  - My estimate: plain canvas inking in a 60 Hz webview takes 2–4 frames (33–66 ms) from pen to screen. The `desynchronized` canvas or the delegated trail, and prediction, each save about one frame.
  - Measure with [WALT](https://github.com/google/walt) (Apache-2.0) or a 240-fps phone camera.

### 3. Libraries to reuse

| Library | Licence / version | Use |
|---|---|---|
| [perfect-freehand](https://github.com/steveruizok/perfect-freehand) | MIT, 1.2.3, no runtime dependencies | Outline polygons from points and pressure. Defaults: size 8, thinning, smoothing and streamline 0.5, `simulatePressure` true, `last` true. Fill the outline with a `Path2D`. [Excalidraw](https://github.com/excalidraw/excalidraw/blob/master/packages/excalidraw/package.json) (MIT, 0.18.0) uses it at 1.2.0. |
| [ink-stroke-modeler](https://github.com/google/ink-stroke-modeler) | Apache-2.0, C++20 | Smoothing plus prediction, "designed mainly for handwriting". The Rust port [ink-stroke-modeler-rs](https://github.com/flxzt/ink-stroke-modeler-rs) (Apache-2.0 or MIT) is only partly done. |
| 1€ filter (Casiez et al., CHI 2012) | the paper | About 30 lines of code; implement it yourself. |
| [rbush](https://github.com/mourner/rbush) / [flatbush](https://github.com/mourner/flatbush) | MIT 4.0.1 (depends on quickselect) / ISC 4.10.0 | Spatial index of stroke boxes: rbush can change at runtime, flatbush is built once and then fixed. |
| Ink storage schema | Apache-2.0 | [`CodedNumericRun`](https://github.com/google/ink/blob/main/ink/storage/proto/coded_numeric_run.proto) stores packed `sint32` deltas plus a float scale and offset. [`CodedStrokeInputBatch`](https://github.com/google/ink/blob/main/ink/storage/proto/stroke_input_batch.proto) has columns for x, y, `elapsed_time_seconds`, pressure, tilt, orientation, `barrel_twist` and `tool_type`. |
| [tldraw](https://github.com/tldraw/tldraw/blob/main/LICENSE.md) | own licence: "Not to use the Software in Production Environments" without a licence key | **Do not use its code.** |
| Rnote (GPL-3.0), Xournal++ (GPL-2.0) | — | Ideas only: a tool for inserting vertical space, the shape recognizer, a stroke stabilizer, audio linked to strokes (*unverified*). |

### 4. The current engine (`/home/user/kladde/static/js/sheet.js`, `ink.js`)

Already good:
- a `desynchronized` canvas for the stroke being drawn
- coalesced events plus 3 predicted events
- pointer capture
- palm rejection: touches are ignored for 500 ms after the pen was seen
- eraser end and side button
- scribble to erase
- 512-px tiles cached by least recent use, with new strokes drawn into existing tiles

Problems:

1. **The live stroke is redrawn from scratch on every move.** `drawLive` clears the whole live canvas and redraws the whole stroke on each `pointermove`. A stroke of n points costs O(n²) in total, and every event allocates new arrays.
2. **The stroke changes its look while you write.** `drawStroke` picks single-path or per-segment drawing from the pressure range of the whole stroke (below 0.12). Once a stroke crosses that threshold, its look changes mid-stroke. Per-segment round caps leave seams where ink is see-through, and they are slow.
3. **The precise eraser leaves ragged gaps.** It drops whole sample points instead of cutting exactly where the eraser touches.
4. **The tile cache is capped by count, not memory.** 110 tiles × 512² × 4 B is about 115 MB, too much for Android.
5. **Page shadows use `shadowBlur` on every paint.**
6. **No smoothing filter, no pressure curve, and points are stored as JSON.**

## Recommendations for the rebuild

**P0. Decide where pen input comes from before writing the engine.**

1. **Add an input-source layer, with native helpers where the webview loses pen data.**
   - Windows and Android use DOM pointer events.
   - **Linux:** a Tauri plugin.
     - Get the `webkit2gtk::WebView` through `with_webview` and listen to GTK3 motion, button and proximity events.
     - Let each event continue on to WebKit (`Propagation::Proceed`).
     - Read `GDK_AXIS_PRESSURE`, `XTILT` and `YTILT`, and the device source (`Pen` or `Eraser`).
     - Call `gdk_window_set_event_compression(FALSE)`, or GTK may merge motion samples.
     - Stream batched samples to JavaScript over a Tauri Channel. JavaScript takes pen strokes from this stream and touch from the DOM.
   - **macOS:** the same idea with an `NSEvent` local monitor (pressure, tilt, eraser device type). Low priority, since Macs have no built-in pen.
   - **Fallbacks:** keep the Chromium `--app` launcher, and evaluate CEF ([cef-rs](https://github.com/tauri-apps/cef-rs), Apache-2.0/MIT, x86_64 and ARM64 on all three desktops). Whether Tauri's CEF runtime is mature is unverified, and it adds roughly 100+ MB (*approx.*).
   - Also send WebKitGTK a patch upstream.
2. **Android helper in `MainActivity`.**
   - When a stylus has `BUTTON_STYLUS_PRIMARY` pressed, either send a "barrel" flag to JavaScript or rewrite the tool type to `TOOL_TYPE_ERASER`, so the side button erases. Test this on a device.
   - Call `setSystemGestureExclusionRects` so edge swipes don't steal strokes (*unverified*: Android 10+, about 200 dp per edge).
3. **One deterministic stroke pipeline, written once.**
   - Steps: raw samples (always kept) → 1€ filter on position → pressure curve → perfect-freehand outline → `Path2D`.
   - Pressure curve: p′ = clamp((p − p₀)/(1 − p₀))^γ, with p₀ ≈ 0.03 and γ presets of 0.7, 1.0 and 1.4. Smooth pressure lightly (EMA, α ≈ 0.4). If every sample is exactly 0.5 or 0, the device has no pressure: draw a constant width.
   - Starting presets: thinning 0.6 for the fountain pen and 0.15 for the ballpoint; highlighter with no thinning and flat caps; streamline ≤ 0.3, because the default 0.5 adds visible lag.
   - Use it for live ink, finished ink, thumbnails, PDF export and recognition crops, so nothing changes look when the pen lifts.
   - Prefer a Rust `ink-core` crate compiled to WASM. The home server can then rasterize strokes for the models exactly as clients draw them. Porting perfect-freehand's MIT code is fine with its notice kept.
4. **Live ink, per platform.**
   - Redraw only the last 16–32 points that may still change, plus at most one frame of prediction, capped at about 3 mm. Clear only a small rectangle, and use a preallocated `Float32Array` ring buffer instead of new arrays.
   - Windows: Delegated Ink Trail on a normal canvas, no prediction. Test it against `desynchronized` plus prediction.
   - Android: `desynchronized` plus `getPredictedEvents`.
   - WebKit: a normal canvas with our own linear predictor.
   - Use `pointerrawupdate` where it exists.
   - Do no DOM writes while the pen touches the screen.
5. **Finished ink in tiles.**
   - Tiles of 256–512 device px, with zoom levels in √2 steps.
   - Draw them in a worker with OffscreenCanvas and hand them over as `ImageBitmap`.
   - Pan and zoom by moving the tile layer with a CSS transform, and redraw tiles when idle.
   - Cap tile memory by bytes: about 48 MB on desktop and 24 MB on phones.
   - Draw page shadows with CSS.
   - Use Canvas2D with `Path2D` now, keep a WebGL2 renderer possible for later, and don't build on WebGPU: WebKitGTK has none, and Linux Chrome has it only on Intel Gen12+ GPUs.

**P1. The engine's features.**

6. **Storage.**
   - Columnar binary per stroke, in the style of `CodedNumericRun`: x and y quantized to 0.05 page units (about 0.01 mm), time as millisecond deltas, pressure in 8–10 bits, tilt optional.
   - Encode deltas as zigzag varints and compress each page with zstd. Keep an absolute start time per stroke, which allows audio sync later.
   - My estimate is 4–6 bytes per point, against about 15–20 in today's JSON.
   - Keep a JSON export for readability.
7. **Hit testing and erasing.**
   - One rbush per page holding each stroke's box plus half its width; then test exact distance to the eraser's swept circle.
   - Lasso selects a stroke when at least 60–70% of its points lie inside.
   - The precise eraser cuts the stroke's centre line at the exact intersection, with interpolated pressure and time. Cut ends get no taper.
   - Never erase pixels: it breaks recognition, sync and vector export.
8. **Hold to snap a shape.**
   - Trigger: the pen moves less than about 1 mm for 450–600 ms after at least 10 mm of ink.
   - Line: PCA fit, deviation under 4% of its length, angle snapped to 0/45/90° when within 5°.
   - Circle or ellipse: Taubin or Fitzgibbon fit; counts as closed when the gap is under 15% of the perimeter.
   - Polygon: corners by ShortStraw or Ramer–Douglas–Peucker; a rectangle needs 4 corners at 90 ± 15°.
   - Arrow: a line with a V head, or a second stroke within 1 s.
   - Keeping the pen down lets you adjust the shape. Store it as a shape object and keep the original ink, so it can be turned back. Automata, flowcharts and UML then become TikZ directly.
   - All of these thresholds are starting values to tune.
9. **Undo and redo.**
   - One transaction per gesture: add, remove, transform, style.
   - Undo emits new forward operations that reuse the same stroke ids, which fits the last-writer-wins sync per stroke.
   - Store a lasso transform as an affine field and apply it later.
   - Keep a separate history on each device, capped at about 200 steps.
10. **Palm rejection and finger gestures.**
    - Once a pen has been seen, fingers never draw.
    - Ignore touches while the pen hovers or touches, and for 300–500 ms after it lifts.
    - Reject large contacts: width or height above about 35 CSS px (tune this).
    - Treat `pointercancel` as "abort".
    - One finger pans, two fingers pinch (as a CSS transform), a two-finger tap undoes and a three-finger tap redoes (under 300 ms and 10 px).
    - Set `touch-action: none` and turn off viewport zoom.
11. **Treat iPad Safari through the web UI as a supported target.**

**P2. Measure, then go further.**

12. **A latency test page.** Show `event.timeStamp` against draw time and long tasks, replay recorded input traces, and do 240-fps camera tests on a Galaxy Tab, a Windows pen device, Wacom on Wayland and an iPad.
13. **Only if the budget below is missed:** put Jetpack Ink's live-stroke view above the Android WebView, and use google/ink as WASM for finished ink so both look the same.

**Avoid:** tldraw's code; pixel erasing; redrawing the whole stroke on each event; recognition or saving on the main thread while the pen is down; combining `desynchronized` with the delegated ink trail.

**Latency budget** (my proposed targets; no measurements behind them):

| Stage | 60 Hz | 120 Hz |
|---|---|---|
| Input to JavaScript handler | ≤ 1 frame (about 0 with `pointerrawupdate`) | same |
| JavaScript work per event (filter and outline of the last points) | ≤ 0.5 ms | ≤ 0.5 ms |
| Drawing the live stroke (small dirty rectangle) | ≤ 1 ms | ≤ 1 ms |
| Main-thread tasks longer than 8 ms while the pen is down | 0 | 0 |
| Pen to screen, median | ≤ 40 ms | ≤ 25 ms |
| Felt delay with prediction or the delegated trail | ≤ 25 ms | ≤ 15 ms |
| Drawing one tile, in the worker | ≤ 8 ms | — |

## Open questions and risks

- **The Linux helper.**
  - Whether GTK3 merges motion samples in WebKitGTK windows is unverified.
  - Not yet worked out: the delay through the Tauri Channel on WebKitGTK, matching GDK time to `performance.now()`, and HiDPI coordinates.
  - The helper needs rework if Tauri moves to GTK4.
- **Android.**
  - The S Pen button on real devices: Samsung's Air command may take button presses while the pen hovers (*unverified*).
  - Old System WebView versions on Android 8 (minSdk 26).
- **Low-latency paths.**
  - Does the Delegated Ink Trail work with Tauri's WebView2 hosting mode? BCD lists Android, but the trail's effect there is unverified.
  - Whether `desynchronized` does anything in WebKit.
- **Bigger engines.** How large and stable the google/ink WASM build is, and how mature Tauri's CEF runtime is.
- **Calibration.** Pressure response differs by device (Wacom, Surface, S Pen), so a calibration screen is needed.
- **Recognition.** Cut fragments and snapped shapes must be handled by the layout analysis.
- **Numbers.** All latency figures above are estimates until they are measured on devices.
