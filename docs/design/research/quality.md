# Performance budgets and quality engineering for the Paigares rebuild

**How this was researched.** The shared web-search budget was already used up when this brief started, so no WebSearch ran. I checked facts by fetching primary sources directly: Android developer docs, MDN browser-compat-data (BCD), and the Tauri, Playwright, Perfetto and Chrome DevTools sources on GitHub. I also used local evidence from the repo and from earlier run logs. The session's network blocks graphicsinterface.org and playwright.dev; they would have to be allowed to check those pages. Items marked † come from prior knowledge and were not re-checked here.

## Findings

**1. Pen latency people notice.** Four lab studies used prototypes with about 1 ms latency: Ng et al. (UIST 2012), Jota et al. (CHI 2013), Ng et al. (CHI 2014) and Annett et al. (GI 2014) †. Together they report:
- Users still notice improvements well below 10 ms when dragging.
- Pointing performance starts to drop at about 25 ms.
- For writing and drawing, the threshold lies at roughly 20–50 ms, depending on the task and on whether the hand covers the ink.
- Commercial stylus systems in 2014 were at 65–120 ms.

In practice: under 25 ms feels like paper, under 50 ms is acceptable.

**2. What the web stack offers** (BCD, https://github.com/mdn/browser-compat-data):

| API | Support | What it means here |
|---|---|---|
| `getCoalescedEvents` | Chrome 58, Firefox 59, Safari 18.2 | usable in all shells with a recent engine |
| `getPredictedEvents` | Chrome 77, Firefox 89, Safari 18.2 | same |
| Delegated Ink Trail (`navigator.ink`) | Chrome 94, Edge 93, Android WebView; not Safari or Firefox | Windows (WebView2) and Android only |
| `desynchronized` 2D canvas (low latency) | Chrome 81 (ChromeOS/Windows only), Chrome Android 75, Edge 79, Safari 15 | most shells |
| OffscreenCanvas 2D | Chrome 69, Firefox 105, Safari 16.4 | render ink off the main thread |
| `pointerrawupdate` | Chrome 77 (secure context only since 142), Firefox 148; not Safari | Chromium shells only |
| Event Timing | Chrome 76, Firefox 89, Safari 26.2 | measuring input to paint |
| Long Animation Frames | Chrome 123 only | jank detection on Chromium |

- With Delegated Ink Trail, the operating system draws the trail ahead of the app. The explainer gives no millisecond figures and says apps should then stop predicting points themselves (https://github.com/WICG/ink-enhancement).
- Event Timing does not report continuous events such as `pointermove` †. Latency per ink point therefore has to be measured by the app itself.
- Native Android offers front-buffered rendering (`GLFrontBufferedRenderer`, API 29+), `MotionEventPredictor` (API 19+) and `requestUnbufferedDispatch`. Touch sampling ranges from 60 to 1000 Hz (https://developer.android.com/develop/ui/views/touch-and-input/stylus-input/advanced-stylus-features).

**3. Frame and response budgets.**
- Android: 16 ms per frame at 60 Hz, 11 ms at 90 Hz, 8 ms at 120 Hz. A frame over 700 ms is "frozen"; no response for over 5 s is an ANR (https://developer.android.com/topic/performance/vitals/render).
- RAIL: handle input within 50 ms and respond within 100 ms. Produce a frame in ≤ 10 ms, because the browser needs about 6 ms of the 16 ms. Do idle work in chunks of ≤ 50 ms. Repeat loads should take under 2 s (https://github.com/GoogleChrome/web.dev/blob/main/src/site/content/en/fast/rail/index.md).

**4. Startup.** Android vitals calls the time to first frame (TTID) excessive at ≥ 5 s cold, ≥ 2 s warm and ≥ 1.5 s hot (https://developer.android.com/google/play/vitals/launch-time). TTID comes from `am start -W` or the logcat "Displayed" line. Time to full display (TTFD) comes from `reportFullyDrawn`. Perfetto shows an "Android App Startups" slice (https://developer.android.com/topic/performance/vitals/launch-time).

**5. Memory on Android.**
- From API 26, WebView renders in a separate sandboxed process, and may fall back to a single process on low-RAM devices.
- Most WebView memory is native, so Java heap dumps and in-app memory APIs miss it. It has to be measured with `dumpsys meminfo` on the renderer's process ID, or with Perfetto (https://developer.android.com/develop/ui/views/layout/webapps/manage-webview-memory).
- If the renderer is killed or crashes and the app does not handle `onRenderProcessGone` (API 26+), the app crashes or is stopped (https://developer.android.com/develop/ui/views/layout/webapps/managing-webview).
- **wry 0.58.2, which the current app uses through tauri 2.13.0, does not handle `onRenderProcessGone`.** I checked the local cargo registry and wry's dev branch (`src/android/kotlin/RustWebViewClient.kt`). On a 4 GB phone, every time Android reclaims the renderer, the whole app dies.
- `ApplicationExitInfo` reports low-memory kills (`REASON_LOW_MEMORY`), ANR traces and, from API 31, native crash tombstones (https://developer.android.com/reference/android/app/ApplicationExitInfo).
- Model sizes in `/home/user/models`: Qwen3-VL-2B Q8_0 is 1.83 GB plus a 0.82 GB vision projector (F16); Uni-MuMER is the same size. That is 2.65 GB per model and 5.3 GB for both, so running the vision models on a 4 GB phone is not realistic.

**6. Recognition latency, measured locally.** Earlier runs of the current app logged their timings on a 4-vCPU Xeon at 2.3 GHz, CPU only (`/tmp/claude-0/s/148651424614/scratchpad/llama-text.log` and `/tmp/claude-0/s/148651424614/scratchpad/llama-math.log`):

| Model | Requests | Median | p90 | Max |
|---|---|---|---|---|
| Text (Qwen3-VL-2B) | 109 | 1.37 s | 6.2 s | 37.0 s |
| Formulas (Uni-MuMER) | 46 | 1.23 s | 15.4 s | 37.1 s |

- Without contention, prompt processing ran at 85–177 tokens/s and output at 16–24 tokens/s. One line costs about 100–480 input tokens (image included) and 2–21 output tokens.
- The whole slow tail falls on moments when both model servers were computing at the same time. Time per input token rose from about 6–12 ms to 90–160 ms, and time per output token from about 45 ms to 0.3–3.2 s. The cause is two 4-thread llama.cpp (ggml) thread pools on 4 cores.
- The current code passes `--poll 0` so that idle threads sleep (`/home/user/kladde/crates/paigares-server/src/models.rs`). That does not help when both servers are busy.

**7. Sync latency today.** The client syncs 1.5 s after a local change and otherwise every 30 s (`SETTLE` and `EVERY` in `/home/user/kladde/crates/paigares-server/src/sync_client.rs`). A stroke can therefore take about 31.5 s to show up on another device.

**8. Data volume.** An earlier 60-page synthetic test notebook (`/tmp/claude-0/s/148651424614/scratchpad/kperf/perf-2/pages`) averages per page 403 strokes, 11.7k points and 217 KB of JSON. That is 18.6 bytes per point without per-point timestamps, or about 22 MB for 100 pages. Real pens sampling at 120–360 Hz will produce more points.

**9. Tooling facts.**
- **Tauri:** `tauri-driver` (pre-alpha) wraps WebKitWebDriver on Linux and msedgedriver on Windows. macOS has no WebDriver for its WebView (https://github.com/tauri-apps/tauri/tree/dev/crates/tauri-driver). The Tauri docs now recommend WebdriverIO's `@wdio/tauri-service` with an embedded server plugin, `tauri-plugin-wdio-webdriver`, which also covers macOS (https://v2.tauri.app/develop/tests/webdriver/). tauri-driver 2.2.0 already drove the Linux app in this workspace.
- **Playwright on Android:** it attaches to an app's WebView through its `webview_devtools_remote` socket (https://github.com/microsoft/playwright/blob/main/packages/playwright-core/src/server/android/android.ts). The public `_android` API is experimental †.
- **Pen events in Chromium tests:** the DevTools protocol command `Input.dispatchMouseEvent` accepts `pointerType: "pen"`, `force` (experimental), `tiltX`, `tiltY` and `twist` (https://github.com/ChromeDevTools/devtools-protocol/blob/master/pdl/domains/Input.pdl).
- **cargo-fuzz:** uses libFuzzer, needs nightly Rust, runs only on x86-64/AArch64 Unix (not Windows), MIT/Apache (https://github.com/rust-fuzz/cargo-fuzz). Loro, a Rust CRDT library, keeps a dedicated fuzz crate (https://github.com/loro-dev/loro/tree/main/crates/fuzz).
- **Gungraun** (successor of iai-callgrind, v0.20.1, MIT/Apache): counts instructions under Valgrind, runs each benchmark once, and stays stable on noisy CI machines. Linux only (https://github.com/iai-callgrind/iai-callgrind).
- **Tracing and Android profiling:**
  - tracing-chrome (MIT) writes Chrome trace JSON that ui.perfetto.dev can open (https://github.com/thoren-d/tracing-chrome).
  - Perfetto FrameTimeline (Android 12+) labels why frames were late, e.g. "app missed deadline" or "buffer stuffing" (https://github.com/google/perfetto/blob/main/docs/data-sources/frametimeline.md).
  - On Pixel 6 and later, Android Studio's Power Profiler shows power per subsystem: CPU cores, GPU, display, memory, Wi-Fi (https://developer.android.com/studio/profile/power-profiler).
- **Crash capture:** EmbarkStudios crash-handler and minidumper write minidumps from a separate process on Linux, Android (arm/aarch64), Windows x64 and macOS; MIT/Apache (https://github.com/EmbarkStudios/crash-handling).
- **Latency hardware:** WALT (Apache-2.0) uses a finger-like probe, so it does not work with active pens (https://github.com/google/walt).
- **Test data:** MathWriting (Google's handwritten-math dataset) is CC BY-NC-SA 4.0 (https://github.com/google-research/google-research/tree/master/mathwriting). It can be used for private evaluation but must never be committed to the MIT-licensed repo.
- **Current baseline:** 46 Rust tests, 41 Node tests, Playwright end-to-end and sync scripts, and one Ubuntu CI job. There are no property tests, no fuzzing, no performance gates and no screenshot comparisons.

## Recommendations for the rebuild

### R1 Budgets

"Gate" says where a miss fails the build: on every PR, nightly, or before a release.

| # | Metric | Budget | Measured automatically by | Gate |
|---|---|---|---|---|
| 1 | Ink, app's share (`event.timeStamp` → segment drawn) | p95 ≤ 4 ms, p99 ≤ 8 ms | timing inside the ink loop; Playwright + DevTools pen events with timestamps | PR |
| 2 | First dot (pointerdown → paint) | ≤ 2 frames | Event Timing `duration` | PR (Chromium), nightly (WebKit) |
| 3 | Pen tip to light on screen | p50 ≤ 30 ms and p95 ≤ 45 ms on Chromium shells; p95 ≤ 50 ms on WebKit shells | 240-fps camera on a fixed rig, reference devices | release |
| 4 | Frames while writing, scrolling, zooming a 100-page notebook | p95 ≤ refresh interval; no frame > 50 ms while the pen is down; no frozen frames | rAF histogram, Long Animation Frames, Perfetto FrameTimeline, `dumpsys gfxinfo` | PR (desktop), nightly (Android) |
| 5 | UI actions (switch tool, open menu, jump to page) | p95 ≤ 100 ms, handler ≤ 50 ms | Event Timing, `performance.measure` | PR |
| 6 | Cold start until the last page accepts ink | desktop ≤ 1 s; Android TTID ≤ 1 s, TTFD ≤ 2 s on a 4 GB phone | Rust tracing span from `main` to a JS `ready` mark; `am start -W`; `reportFullyDrawn` through the bridge | nightly |
| 7 | Open a 100-page notebook | first page writable ≤ 300 ms desktop / ≤ 700 ms Android; time independent of page count | fixed 100-page notebook, `performance.measure` | PR / nightly |
| 8 | Memory on a 4 GB Android phone | app plus renderer ≤ 350 MB while editing, ≤ 150 MB in the background; ≤ 10% growth over a 90-min soak; no low-memory kills, including a switch to the camera and back | `dumpsys meminfo` on both processes, `ApplicationExitInfo` | nightly |
| 9 | Local save | changed page on disk ≤ 50 ms p95 after pen-up; `kill -9` loses at most the last stroke | tracing span; kill test | PR |
| 10 | Recognition | line typeset p50 ≤ 2 s, p95 ≤ 4 s after pen-up on a CPU server with ≥ 8 threads, ≤ 1 s with a GPU; accuracy (character error rate, formula exact-match) drops no more than 1 point | tracing span per stage; replayed set of real pages | nightly |
| 11 | Sync | other device p95 ≤ 2 s on a direct connection, ≤ 5 s through a Tailscale relay; 100-page notebook to a new device ≤ 15 s at 50 Mbit/s; no lost changes | 3-device harness with `tc netem` | nightly |
| 12 | Energy | no rAF or timer wake-ups while idle; one hour of writing costs ≤ 15% more than the screen showing a static page (AI off) | wake-up counter in CI; Pixel power rails, RAPL on laptops | PR (idle), release |

Rows 1–3 follow the literature. The 4 ms app share leaves room for digitizer, compositor and display. Row 6 is five times stricter than Android vitals. Row 10 is within reach: the median was 1.37 s per line on 4 slow vCPUs without contention.

How to measure on WebKit shells: the same in-page timing (marks, rAF histograms), read out through WebDriver; use Web Inspector timelines for manual digging.

How to measure Rust code:
- Give every stage a named tracing span (`recognize.wait/encode/decode`, `sync.push/pull`, `store.save`) and export them with tracing-chrome.
- Benchmark wall-clock time with criterion/divan † on a quiet machine.
- Gate PRs on Gungraun instruction counts.
- On Android, also emit the same spans as system trace markers (`ATrace`) † so they appear in Perfetto.

### R2 Design choices that make the budgets reachable

1. **Separate live ink from finished ink.** Draw the stroke being written on a small low-latency layer (`desynchronized` canvas, coalesced and predicted points; Delegated Ink Trail on Windows and Android). Keep finished strokes in cached tiles drawn by an OffscreenCanvas worker. Do not call into Rust for every point; hand the stroke over at pen-up.
2. **Measure Android before going native.** Build a native ink overlay (GLFrontBufferedRenderer + MotionEventPredictor in a Tauri plugin) only if row 3 fails on Android.
3. **Store pages in a compact binary format.** Use per-page chunks with delta- and varint-encoded coordinates, 8-bit pressure and timestamps. Load them lazily, plus a small index per notebook. My estimate is 3–5 bytes per point instead of 18.6. Keep JSON as an export format.
4. **One inference scheduler per machine.** Never let two model servers compute on the same cores.
   - Priority: the line just written, then the visible page, then the rest.
   - Cancel jobs whose strokes have changed.
   - Cap output tokens and set timeouts per crop size.
   - Phones send recognition to the server.
5. **Push sync changes.** Use a server-sent events or WebSocket channel with batched changes; keep the 30 s poll only as a fallback.
6. **Survive renderer loss on Android.** Implement `onRenderProcessGone`: recreate the WebView and restore from the saved state. Test it with `loadUrl("chrome://crash")`.
7. **Serve the web UI over HTTPS** (Tailscale certificates †). Service workers † and `pointerrawupdate` (since Chrome 142) only work in a secure context.

### R3 Test pyramid

- **About 70%: unit and property tests**, under 60 s in total. Geometry, smoothing, hit-testing, layout analysis, LaTeX builder, storage, merge.
- **About 20%: integration and golden tests.** API contract tests for the axum server; recognition with recorded model-server responses replayed; sync with several in-process devices; LaTeX golden files.
- **About 8%: Playwright end-to-end tests in the browser**, including screenshot comparisons and the budgets.
- **About 2%: tests of the installed app**: tauri-driver on Linux and Windows, WebdriverIO on macOS, Playwright `_android`, plus the device lab.
- **Alongside the pyramid:** fuzzing, mutation testing, soak runs and failure injection.

What each layer covers:

- **Sync and merge code (CRDT).** Use proptest † state-machine tests with 2–5 simulated devices. Randomly cut the network, deliver changes twice or out of order, and skew clocks by up to an hour.
  - Properties to hold: all devices end in the same state; applying a change twice equals once; order of concurrent changes does not matter; no stroke lost or duplicated; stroke IDs unique; page order stays a permutation; clocks never go backwards.
  - Run 256 cases per PR and 100k nightly.
  - Fuzz targets: decoding of the change log, sync messages and page chunks; applying arbitrary change sequences with a convergence check; the LaTeX escaper; PDF and InkML import.
  - Run cargo-mutants † on the core and aim for ≥ 80% of mutants caught.
- **LaTeX golden tests.** Take fixed strokes plus mocked recognition results and snapshot the `.tex` with insta †. Compile every golden file with Tectonic † or lualatex using `-no-shell-escape`. Render each to PNG with `pdftoppm` and compare pixels with a tolerance. Fuzz the escaper with hostile input (`\write18`, `\input`, unbalanced braces).
- **Screenshot comparisons.** Playwright `toHaveScreenshot` † inside the official Playwright container: 8 themes (Catppuccin ×4, Gruvbox ×2, default ×2) × 3 viewports (390×844, 1280×800, 1440×900) × about 8 screens ≈ 190 images. Mask anything dynamic. Add automatic contrast checks (axe-core, MPL-2.0, used only in testing †) and touch-target checks (≥ 48 dp). These feed the "only continue at 9/10" beauty rounds.
- **Pen input in tests.** In Chromium, send real pen events through the DevTools protocol (pressure, tilt, timestamps). In WebKit and Firefox, dispatch synthetic PointerEvents, which only exercises the app logic.
- **Synthetic handwriting.**
  - Keep the Hershey-font generator for pipeline tests.
  - Add recordings of real pen sessions replayed at the device's rate; these also serve as input for latency and performance tests.
  - Add variations: slant ±15°, scale, wandering baseline, speed and pressure noise, shuffled stroke order.
  - Generate diagrams with known structure (automata, flowcharts, UML, trees, graphs, tables, code blocks) and score recognition by node and edge F1.
  - Keep a private evaluation set from MathWriting, never committed.

### R4 CI matrix

| Stage | Where | Contents | Time |
|---|---|---|---|
| Every PR | Linux x86-64 | fmt, clippy, nextest + proptest (256 cases), Node tests, LaTeX goldens; Playwright Chromium + WebKit smoke with budget rows 1, 2, 4, 5, 7, 9, 12; screenshot comparisons; cargo-deny allowing only MIT/Apache/BSD/ISC/OFL †; Gungraun on hot paths (fail at > 3%) | ≤ 15 min |
| Every PR, light | Windows, macOS | build, unit tests, app smoke test (tauri-driver / WebdriverIO) | ≤ 20 min |
| Nightly | home server as self-hosted runner, quiet, fixed CPU clock | fuzzing (20 min per target, corpus kept); proptest 100k; cargo-mutants on changed files; wall-clock trends; model evaluation (accuracy, time per stage); 90-min soak; sync with injected network faults; Android emulators at API 29 and latest (startup, FrameTimeline, memory, `_android` tests) | 2–4 h |
| Release | device lab: 4 GB Android phone, Android pen tablet, Windows pen laptop, Linux + Wacom, Mac | camera latency, one-hour battery run, 48 h of fuzzing with no new crash, exploratory bug bash, beauty/practicality round ≥ 9/10 | 1 day |

Store every metric per commit as JSON lines on the home server, plot the trends, and post the change on each PR.

### R5 Crash and error reporting without cloud

- **Rust:** a panic hook writes `crash-<timestamp>.json` with message, backtrace, version, OS and the last 200 tracing events from an in-memory ring buffer. It never includes note content. For native crashes (llama.cpp, WebView glue), crash-handler and minidumper write minidumps from a separate process.
- **JavaScript:** errors, unhandled promise rejections, CSP violations and frames over 200 ms go into the same folder, passed through the Rust core.
- **Android:** on every start, read `getHistoricalProcessExitReasons` (low-memory kills, ANR traces, tombstones from API 31) into the same format.
- **Delivery:** reports stay on the device. On a paired device, the user can choose to send them to their own home server, which groups duplicates by stack hash and shows a Diagnostics page. No third-party service.

### R6 Recurring bug hunt

- **Weekly, 90 minutes, with a rotating focus:**
  1. Sync: offline edits on both sides, delete against edit, clock skew, restore from backup.
  2. Input: resting palm, eraser end, two-finger gestures, rotating mid-stroke, split screen.
  3. Recognition and LaTeX: hostile handwriting, empty or huge crops, LaTeX injection.
  4. Resources: a 1000-page notebook, full disk, missing or corrupt model, camera round trip on the 4 GB phone.
- **Each session:**
  - Start by going through the crash folder and the performance dashboard.
  - Then an adversarial review: a person, or an AI agent given the week's changes and the invariants above, has to write failing tests.
  - Every bug gets a regression test before the fix.
  - Minimized crash inputs join the fuzz corpus.
- **Monthly:** a failure-injection day (`kill -9` during save, network partitions, corrupted files), a dependency and licence audit, and a review of the mutation-testing report.
- **Every release:** compare the budgets with the dashboards, and repeat the camera latency and battery runs.

### R7 What to avoid

- Wall-clock performance gates on shared CI machines.
- A call into Rust per pen point, redrawing the whole page per pointer event, or an animation loop that keeps running while idle.
- Two model servers computing at the same time on the same cores, and generations without a token limit.
- Vision models on 4 GB phones.
- Datasets with non-commercial licences inside the repo.
- Serving the web UI over plain HTTP.

## Open questions and risks

1. **Linux app shell.** It is unverified whether WebKitGTK supports pen pressure, coalesced and predicted events, the `desynchronized` canvas and OffscreenCanvas. The current README already sends Linux users who run the models to a Chromium window. Decide early: WebKitGTK, or a bundled Chromium.
2. **Android WebView latency** is unknown until it is measured with a camera. If it misses the budget, the native overlay means two renderers that have to look identical.
3. **Reference hardware** (the owner's phone, tablet, laptop and server) has to be fixed before the budgets mean anything.
4. **Recognition numbers** come from a CPU-only 4-vCPU sandbox. GPU and phone performance, and how the time splits between image encoding and text processing, were not measured.
5. **Phone battery with on-device AI.** Rough estimate: up to about 300 lines per lecture × 3–6 s × 5–8 W ≈ 1.3–4 Wh, which is about 7–24% of a ~17 Wh battery. This needs measuring on a Pixel.
6. **Not re-checked this session:** the literature numbers (search budget used up, graphicsinterface.org blocked), and that Event Timing excludes `pointermove`.
7. **Automation on two platforms is immature.** macOS depends on the young WebdriverIO Tauri service, or on CrabNebula's paid key. Playwright's `_android` API is experimental. cargo-fuzz does not run on Windows.
8. **Relayed sync latency** through Tailscale relays (DERP) was not measured, so the 5 s budget is a guess.
9. **Renderer-loss handling** may arrive in wry or Tauri later. Check before writing a custom plugin.
