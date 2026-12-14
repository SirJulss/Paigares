# Performance budgets

The 20 budget rows of the plan (section "Qualität", "Performance-Budgets"), in English, with how each is measured and where it gates. The plan is binding; where this file and the plan differ, the plan wins.

**T** is one frame at the display's refresh rate: 16.7 ms at 60 Hz, 11.1 ms at 90 Hz, 8.3 ms at 120 Hz.

## What a gate does

| Gate | When the budget is missed |
| --- | --- |
| PR | The pull request fails (`pr-fast` or `pr-e2e`; rows marked "web" run in the browser). |
| Nightly | The lab on R7 opens a `perf-regression` issue. While one is open, no release tag `v*` is set. |
| M1, M4, Release | The milestone exit or the release tag is blocked until the row passes on the named devices. |

No row may regress (plan, milestone rule "keine Budget-Regression"): the last passing value is the reference, and a run that is worse beyond its measurement noise counts as a miss, even inside the budget. A ceiling rises only through an ADR. For row 14, if M1 measures less than the ceiling, the measured value plus 10 % becomes the new ceiling.

Gungraun counts instructions on the Rust hot paths in a separate job that is not required; it comments on a pull request from +3 % on.

## Rows

| # | Metric | Budget | Measured by | Gate | Last measured |
| --- | --- | --- | --- | --- | --- |
| 1 | The app's share of each pen event (`event.timeStamp` to the live segment drawn) | p95 ≤ 4 ms, p99 ≤ 8 ms | An in-app ring buffer read by Playwright; pen events through CDP `Input.dispatchMouseEvent` with `pointerType: "pen"` in Chromium, synthetic PointerEvents in WebKit; helper timestamps on Linux. Nightly in the real app under tauri-driver and on the Android emulator | PR (web), nightly (app) | 13 December 2026, 4 vCPU VM, headless Chromium 1243, synthetic pointer events, worker renderer, 400 strokes on the page: paced (one event per frame, 1,296 events) p50 0.10 ms, p95 0.20 ms, p99 0.20 ms, max 2.8 ms; unpaced burst p95 1.5 to 1.6 ms, p99 2.5 to 2.7 ms, max 3.5 ms (latest bench run, editor-view stage, 28 of 28 bench tests pass). Run again on 14 December 2026 in the pen helper's worktree (the source names no machine or browser), 38 of 38 bench tests: paced p95 0.2 ms, p99 0.2 ms; burst p95 1.4 ms, p99 2.3 ms. The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): paced p95 0.2 ms, p99 0.2 ms, max 0.6 ms; burst p95 2 ms, p99 3.4 ms, max 6 ms (39 of 39 bench tests). Still to measure on R1: the real app under the Linux pen helper (helper to JS p95 ≤ 4 ms is a separate exit criterion of SP-PEN-LINUX) |
| 2 | First dot: pointerdown to painted | ≤ 2 frames | Event Timing `duration` (Chromium), rAF marks (WebKit) | PR | 13 December 2026, same VM and browser: worst case 1 frame over 40 first points (the draw in the handler took a median 0.20 ms, max 0.60 ms); the latest bench run (editor-view stage) again 1 frame. Again 1 frame on 14 December 2026 (pen helper's worktree). The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): 1 frame over 40 first points. Still to measure on R1: Event Timing in the real app |
| 3 | Pen tip to light on screen, 240-fps camera | p50 ≤ 2T + 7 ms, p95 ≤ 3T + 7 ms (40 and 57 ms at 60 Hz); WebKit shells, Linux included, get +1T | `tools/latency` on a fixed rig: ≥ 30 strokes at about 100 mm/s along a ruler; it tracks a marker on the pen tip and the end of the ink in each frame, and counts frames to the first ink pixel for taps. On R1, R3 and R5 | M1, Release | |
| 4 | Frames while writing and scrolling in a 100-page course | p95 ≤ T; no frame > 50 ms while the pen is down | rAF histogram and Long Animation Frames (Chromium); Perfetto FrameTimeline and `dumpsys gfxinfo` (Android) | PR, nightly | |
| 5 | UI action (switch tool, open a sheet, jump to a page) | p95 ≤ 100 ms from input to the next paint | Event Timing, `performance.measure` | PR | 13 December 2026, release app (`bash e2e/app/run.sh budgets`) under Xvfb on a 4 vCPU x86_64 VM, load about 3, click until the paint that shows the effect, p95 per action: switch a tool 21 ms, open a menu 14 ms, open the page overview 34 ms, jump to a page 22 ms (editor-view stage; the stage before: 19, 11, 22, 20 ms). Since Ansicht left the bar (plan, "Ansicht bis Test 3"), opening a menu is ⋮ 30 times instead of ⋮ and Ansicht 15 times each, and the page overview opens from ⋮: 17, 16, 28, 26 ms (same VM, load about 3.5). The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): 23, 16, 31, 22 ms. Xvfb paints in software without a GPU: R1 has to confirm. Note below |
| 6 | Cold start until the last page accepts ink | Desktop ≤ 1 s; Android TTID ≤ 1 s and TTFD ≤ 2 s on a 4 GB phone; web ≤ 2 s | A tracing span from `main` to JS `ready`; `am start -W`; `reportFullyDrawn`; Playwright navigation timing | Nightly | |
| 7 | Open a 100-page course | First page writable ≤ 300 ms desktop, ≤ 700 ms Android | Fixed fixtures, `performance.measure` | PR, nightly | 13 December 2026, 4 vCPU VM, release build, core alone (no WebView, no rendering), 100 pages, 10 MiB, warm cache: open until one stroke is saved p95 5.53 ms for the first lecture and 5.36 ms for the latest (n = 15 each). In the release app under Xvfb (same VM, load about 3; click on a lecture until its first page accepts ink; editor-view stage, n = 30): p50 78 ms, p95 96 ms, max 115 ms; the core alone p95 5.2 ms (editor-data stage). The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): p50 79 ms, p95 100 ms, max 134 ms in the app (n = 30); the core alone p95 6.3 ms and 5.4 ms. Row 7 is noisy: one earlier run at load 8 to 9 missed with max 376 ms (p95 248 ms). Still to measure on R1: the same on the device |
| 8 | Memory on a 4 GB Android phone | App plus renderer ≤ 350 MB, core ≤ 150 MB; no low-memory kill, also across a camera round trip | `dumpsys meminfo` on both processes, `ApplicationExitInfo`; emulator R4 nightly, R2 and R4 before a release | Nightly | |
| 9 | Saving | ≤ 50 ms p95 after pen-up; `kill -9` loses at most the last stroke, a power cut at most one batch | A tracing span; the kill harness (100 runs); power cuts in QEMU (50 runs in M1) | PR, nightly | 13 December 2026, same VM, release build, 19,800 single-stroke `ink.add` calls, fsync of 4 KiB p95 0.14 ms: p50 0.19 ms, p95 0.30 ms, p99 0.53 ms, max 105.24 ms (an earlier run: p95 0.32 ms, max 6.26 ms). Kill harness: 100 kills while writing, 2,927 resolved calls, 0 resolved strokes lost, 0 documents damaged. In the release app (same VM, `ink.add` through `call_bin` until the answer, n = 300, editor-view stage): p50 2 ms, p95 3 ms, p99 4 ms, max 7 ms; the core alone p95 0.31 ms (editor-data stage). The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): the core alone p95 0.46 ms, max 5.92 ms (fsync p95 0.17 ms), the app p95 2 ms (n = 300); kill harness 100 kills, 2,589 resolved calls, 0 resolved strokes lost, 0 documents damaged. Still to measure on R1: the SSD's own sync time; power cuts are not simulated (M1) |
| 10 | Recognition, from the end of the wait after pen-up to the typeset line | R7: p50 ≤ 2 s, p95 ≤ 4 s; with a GPU ≤ 1 s; R1 as set in ADR-0013 after SP-MODELS (target p50 ≤ 3 s) | Spans per stage (wait, queue, encode, decode, render) while the golden set is replayed in the lab; pull requests that change a model or prompt run it too | Nightly | |
| 11 | Sync: a change appears on another device | p95 ≤ 2 s direct, ≤ 5 s through a relay | A three-device harness with `tc netem`; turmoil simulation | Nightly | |
| 12 | Energy | No UI wake-ups (rAF, timers) from 1 s after the last input; 1 h of writing uses ≤ 15 % more than a static page | A wake-up counter in a test build (PR); RAPL on R1 and battery statistics on R2 and R3 (release) | PR, Release | 13 December 2026, same VM and browser: 0 timers, intervals, animation frames and idle callbacks over 3 s of idle; 0 DOM mutations between pen-down and pen-up. In the release app under Xvfb (editor-view stage): 0 timers and 0 animation frames from 1 s to 6 s after the last input in all four states (library, editor after a stroke, after a menu, after a scroll). On 14 December 2026 the ink bench again counted 0 wake-ups. The gate run before the merge (14 December 2026, the same kind of 4 vCPU VM, load about 3): 0 timers and 0 animation frames in the four states again. Still to measure on R1: the energy half (1 h of writing against a static page, RAPL) |
| 13 | Search over 2,000 pages | p95 ≤ 100 ms desktop, ≤ 300 ms phone | criterion benchmark; Playwright | Nightly | |
| 14 | Size | Editor JS ≤ 150 KB gzipped; APK ≤ 40 MB; installer ≤ 30 MB; server image ≤ 120 MB. For the installers and the APK the limit measures the download size (owner, 13.12.2026); Typst adds about 12 MB compressed (34 MB installed) | size-limit; artifact size check in CI; image size in the lab | PR | 13 December 2026, `pnpm run build` (size-optimised `wasm-release` profile): app JS 73.96 KB gzipped plus the ink engine module 55.07 KB gzipped (WASM as one character per byte in a JS chunk; 131,594 bytes raw) = about 129 KB, under the 150 KB ceiling even if the engine counts as editor JS. Installer, APK and image sizes: not built yet |
| 15 | Study PDF, 30 pages | ≤ 3 s desktop, ≤ 10 s Android | Benchmark on fixed fixtures | Nightly | |
| 16 | Server | ≤ 300 MB without models; 100 batches/s on a 1-MB page at ≤ 10 % CPU | Soak run in the lab | Nightly | |
| 17 | Phone reader: tap to Reinschrift | ≤ 500 ms p95 on R2 | A tracing span from the tap to the first painted Reinschrift screen; Playwright on the Android WebView in the lab, and `tools/devicecheck` on R2 | Nightly | |
| 18 | Start a card session | ≤ 300 ms | `performance.measure` from the tap on "Karten lernen" to the first card painted; Playwright | PR | |
| 19 | R1 with local recognition running | Camera median at most +1T; a lecture uses ≤ 5 % more battery | The row 3 camera rig with a reading job running; battery over a replayed 90-minute lecture with and without local reading (RAPL) | Release | |
| 20 | Board photo | Processing ≤ 1.5 s on R2; photo on R1 within ≤ 5 s p95, also with the phone's screen off | A tracing span in the core on R2; the SP-BG-UPLOAD harness: 20 photos, screen off 2 s after each | M4 | |

**Row 5, course thumbnails.** A page preview in Kurs that is not in the cache should paint within 300 ms on a desktop (plan, "Kurs: Stelle und Vorschau"). This is a note, not a row of its own, until the measurement on R1 decides. The painter measures p95 101 to 149 ms with the worker renderer and p95 292 to 456 ms on the main thread (13 December 2026, Chromium 1243 on the same VM, an A4 page with 2,000 strokes at 160 CSS px and DPR 2, 40 uncached paints per run, six runs; the high ends came while other builds ran on the machine). The main-thread number is a regression guard only; WebKitGTK on R1 may fall back to it, and it is not measured there.

"Last measured" holds the value, the device and the date of the last passing run. M0 fills it with the baselines (plan, M0 acceptance: `docs/budgets.md`).

## Milestone rows

The plan's milestones name the rows they must pass at their exit:

| Milestone | Rows |
| --- | --- |
| M1 | 1 to 9, 12, 14 |
| M2 | 6, 11, 16 (row 17 moves to M3; until then the phone reader opens in Handschrift) |
| M3 | 10, 15, 17, 19 |
| M4 | 13, 20 |
| M6 | 18 |
| 1.0 | every row, measured within 7 days before the tag `v1.0.0` |
