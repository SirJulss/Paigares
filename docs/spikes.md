# Spikes and UX studies

The registry of every question that only a measurement can answer (plan, "Meilensteine": spike and study tables). A spike is time-boxed, has one exit criterion and one fallback, and ends in an ADR. A UX study tunes a default inside a milestone; if it fails, the fallback ships.

- **Status** is one of: open, running, passed, paused, fallback taken.
- **When:** since the owner's decision of 13.12.2026 (plan, "Releases statt großem Wurf") a spike runs only where a release needs it; otherwise its fallback applies. SP-PEN-LINUX runs as part of Test 1, SP-LORO as part of Test 2, SP-PDF is closed and SP-MODELS is paused until after 0.4. SP-FEWSHOT (owner decision of 19.12.2026) runs only when Test 3 needs it. The plan's M0 dates no longer apply.
- **Raw data** stays in the lab metrics (`~/paigares-lab/metrics/` on R7) or in the spike's pull request; the ADR links it and records the measured values. Spike code lives under `spikes/` and never ships.
- **Draft ids**: the design drafts numbered spikes differently (architecture S1 to S11, process S1 to S6, UX S1 to S9). The column "Draft ids" maps them, so the drafts stay readable.
- T is one frame: 16.7 ms at 60 Hz, 8.3 ms at 120 Hz.

## Spikes

| Id | Days | Exit criterion | Fallback | Needs from the owner | Settles | Draft ids | When | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| SP-PEN-LINUX | 5 | On niri, GNOME and KDE: ≥ 256 pressure levels; eraser end recognised; the barrel button opens no menu; ≥ 95 % of the libinput samples reach JS; helper to JS p95 ≤ 4 ms, also while recognition runs; position error ≤ 0.5 px at scale 1 to 2 and ≤ 1 px in 4 rotations; palm test; camera p50 ≤ 3T + 7 ms, measured against Chromium `--app`. Also checks OffscreenCanvas, `desynchronized`, `wasm-unsafe-eval` and getUserMedia in WebKitGTK | 1. Pressure from the helper, positions from the DOM. 2. Chromium `--app` with a loopback server, a secret per launch and an Origin check, Linux only and only with the owner's approval. 3. Tauri 3 with CEF later | About 2 h on R1: niri, then GNOME and KDE from Fedora live USBs (Sway, Hyprland and X11 if the owner starts those sessions); the 240-fps camera rig; approval if fallback 2 is needed | [ADR-0002](adr/0002-input-layer.md) | Arch S1, Process S1, UX S6 | Test 1 (20.12.2026) | open |
| SP-INK-ANDROID | 5 | Android tablet and Windows pen laptop meet budget row 3; app share p95 ≤ 4 ms; with a reading job running the camera median grows by ≤ 1T; the S Pen button erases without sample loss; within the ±100 dp band the back gesture takes no stroke | androidx.ink `InProgressStrokesView` over the WebView | About 1 h with R3 and R5, borrowed if the owner has none; the camera rig | [ADR-0002](adr/0002-input-layer.md) | Arch S2, Process S2, UX S7 | when a release needs it | open |
| SP-RENDERER | 2 | The class extension reaches wry; after `chrome://crash` the same page is back within 2 s, 20 of 20 runs, no stroke lost | A pinned fork of wry plus an upstream PR | Nothing (emulator); one confirming run on R2 | [ADR-0023](adr/0023-android-plugin.md) | Arch S9, Process S2 | when a release needs it | open |
| SP-LORO | 4 | A 100-page course: ≤ 6 B per point; first page writable ≤ 300 ms desktop, ≤ 700 ms Android; core ≤ 150 MB; merging 2 × 500 strokes ≤ 200 ms; undo per origin; fsync p95 ≤ 20 ms; 10,000 property cases converge | Strokes in an own append-only set (0.3 logic); replicas per window; `synchronous=NORMAL` with an fsync every 2 s | Nothing | [ADR-0006](adr/0006-crdt-and-doc-granularity.md), [ADR-0032](adr/0032-text-co-editing.md) | Arch S3, Process S3 | Test 2 (27.12.2026) | passed on 15.12.2026 on R1 (desktop; the Android open time waits for a device): 5.70 B per point in the product's own state, with history blobs instead of snapshots and pages folded when the reader leaves them; code in [`spikes/sp-loro/`](../spikes/sp-loro/) |
| SP-IPC-ANDROID | 2 | A stroke call p95 ≤ 3 ms, a 256-KB chunk ≤ 30 ms; a 200-MB PDF and a 100-page course together with the camera stay within budget row 8 | Bundle strokes, a Kotlin channel for files, compact the history | Nothing (4-GB emulator R4) | [ADR-0017](adr/0017-no-local-http.md) | Arch S4 | when a release needs it | open |
| SP-BG-UPLOAD | not set | Screen off 2 s after the photo: the photo reaches R1 in ≤ 5 s p95, 20 runs | A foreground service of type `dataSync` | 20 board photos with R2 while R1 is online | [ADR-0023](adr/0023-android-plugin.md) | none (new in the plan) | when a release needs it | open |
| SP-PDF | 5 | ≥ 99 % of the formulas convert (MiTeX against an own converter) and compile; 30 pages ≤ 3 s desktop, ≤ 10 s phone; growth ≤ 15 MB desktop, ≤ 12 MB Android; fonts on the licence list | A rejected formula as KaTeX SVG plus an entry in the check list | Three decisions (below) and the visual check of 200 formulas | [ADR-0015](adr/0015-typesetting.md) | Arch S5, Process S5 | closed | passed on 13.12.2026 with the own converter; code in [`spikes/sp-pdf/`](../spikes/sp-pdf/) |
| SP-MODELS | 10 | The smallest Apache- or MIT-licensed model with CER at most 0.5 points above 0.3, formula exact match at most 1 point below 0.3, and p50 ≤ 2 s on R7; uncertainty marks ≥ 90 % of the errors at ≤ 20 % false alarms | Qwen3-VL-2B stays; uncertainty from two readings | About 2 h of handwriting for golden set v0, plus a second writer | [ADR-0013](adr/0013-model-roster-and-licences.md) | Arch S6, Process S4 | after 0.4 | paused: until after 0.4, Qwen3-VL-2B reads as in 0.3 (the fallback); first runs on synthetic data stay on the build machine |
| SP-PHONE-AI | 3 | Qwen3.5-0.8B Q4: p95 ≤ 6 s per line, ≤ 5 % battery per lecture, no low-memory kill | Phones read through the server | R2 during one lecture, for the battery reading | [ADR-0012](adr/0012-recognition-runtime.md) | Arch S7 | when a release needs it | open |
| SP-LLAMA-ANDROID | 2 | llama-server starts from `nativeLibraryDir`; the APK grows by ≤ 12 MB | `llama-cpp-2` in an `:ai` process; otherwise a companion APK "Paigares KI" | Nothing (emulator); R2 optional | [ADR-0012](adr/0012-recognition-runtime.md) | Arch S10 | when a release needs it | open |
| SP-TAILNET | 1 | A WebSocket through `tailscale serve` holds for 90 min; forged identity headers are rejected; relay p95 ≤ 5 s | Server-sent events plus POST; sign-in by code | MagicDNS and HTTPS certificates switched on in the Tailscale admin console (owner step 7) | [ADR-0009](adr/0009-sync-protocol.md), [ADR-0018](adr/0018-auth.md) | Arch S8, Process S6 | when a release needs it | open |
| SP-IPAD | 2 | Safari delivers pressure and palm protection, p50 ≤ 50 ms | The iPad reads and corrects by typing | An iPad with Pencil (R8) for one session; without one, Playwright WebKit stands in and pressure stays unmeasured | [ADR-0002](adr/0002-input-layer.md) | Arch S11 | when a release needs it | open |
| SP-FEWSHOT | 3 | Golden set v0 only, split within each course: for each course, up to k = 3 pairs (handwriting crop and its ground-truth LaTeX) from one half are the examples through the `Recognizer` (prompt and k in `models/manifest.toml`), and the other half of the same course is scored. Passes when formula exact match is at least 3 points higher and CER at least 1 point lower than the same items without examples, no golden gate of ADR-0013 gets worse, and reading stays within budget row 10 (p50 2 s, p95 4 s) | The plan's same fix in the course only (v1), and alternatives re-ranked by own corrections in v1.1; the model sees no correction | Golden set v0 (the owner's handwriting, private repository) | a new ADR (few-shot examples in the recognizer) | none (owner decision of 19.12.2026) | when Test 3 needs it | not passed on 24 December 2026 (formulas +2.5 points, text +8.9 points with k = 3); fallback applies, text lines alone are the owner's open question: [`spikes/sp-fewshot.md`](spikes/sp-fewshot.md) |

SP-BG-UPLOAD has no timebox in the plan; it needs the Android plugin and runs once that exists.

### SP-PDF: measured values

From [`spikes/sp-pdf/RESULTS.md`](../spikes/sp-pdf/RESULTS.md) (a loaded 4-vCPU container, not a reference device; Typst 0.15.1, 656 formulas that KaTeX 0.19.1 accepts):

| Exit criterion | Measured | Verdict |
| --- | --- | --- |
| ≥ 99 % of the formulas convert and compile | own converter 655 of 656 (99.85 %; the 530 realistic ones all); MiTeX 0.2.4 as published 0 of 656, patched 592 (90.2 %) | passed with the own converter |
| 30 pages ≤ 3 s desktop | 237.7 ms cold (median of 5 processes), 32.3 ms after a one-page change | passed |
| 30 pages ≤ 10 s on a phone | not measured (no Android device or NDK) | open, measured with the Android app |
| growth ≤ 15 MB desktop | +38.21 MB raw, +11.97 MB as xz (opt-level "s": 32.50 MB, 10.54 MB) | missed raw, met as a download: the owner decides which counts |
| growth ≤ 12 MB Android | not measured | open, measured with the Android app |
| fonts on the licence list | NCM Bold, Italic, Math (GUST) and Atkinson Mono (OFL) yes; NewCM10-Regular is GPL-3.0 with font exception | the owner decides: NewCM10-Book (GUST), a named exception, or Libertinus Serif |

Open with the owner (plan, "Entscheidungen beim Bau", SP-PDF): the text font, the W3C and CC0-only data inside every Typst build, whether the 15 MB limit means the download or the installation, and the visual check of the 200-formula contact sheet (`RESULTS.md` section 9).

## UX studies

| Id | In | Question | Criterion | Otherwise | Needs from the owner | Draft ids | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| UX-TNUM | M0 | Does Atkinson Hyperlegible Next have tabular figures? | The `tnum` feature exists in the font | Counters in boxes of fixed width | Nothing | UX S2 | open |
| UX-GLARE | M1 | Which paper tone works in a lecture hall? | The owner's glare test over 2 lectures | Papier "Hell" becomes the default | 2 lectures with the current build | UX S9 | open |
| UX-2FTAP | M1 | Does the two-finger tap for undo fire by mistake? | < 1 false trigger per 90 min | The gesture is off by default; the button stays | Lectures with the current build | UX S3 | decided 24 December 2026: the owner's palm undid steps several times in the first try on R1, so the gesture is off by default; the detection is stricter since, for those who switch it on |
| UX-SNAP | M1 | Hold-to-snap: which hold time between 450 and 600 ms? | < 1 false snap per page | The gesture is off; "Formen glätten" stays | Lectures with the current build | UX S4 | open |
| UX-DELAY | M3 | How long to wait after pen-up before reading, between 1.0 and 2.5 s? | The shortest wait with ≤ 0.3 aborted jobs per line | 1.5 s | Lectures with the M3 build | none | open |
| UX-CAMERA | M4 | A CameraX plugin instead of the system camera? | Board photo in ≤ 3 taps | The system camera through `<input capture>` | Board photos in a lecture with R2 | UX S1 | open |
| UX-CORNERS | M4 | Are the automatic corners right? | ≥ 80 % of 50 photos need no corner change | Corners by hand | 50 board photos | none | open |
| UX-MARKS | M4 | Are hand-drawn margin symbols ★ ? ☐ recognised? | ≥ 95 % recognised | Marking through the block sheet | The owner's own margin symbols | UX S8 | open |
| UX-SCRIBBLE | M5 | Does scribble-to-erase hit hatching? | 0 false erasures on hatching | Scribbling stays off | The owner's own hatchings | UX S5 | open |

The material for UX-2FTAP, UX-CORNERS, UX-MARKS and UX-SCRIBBLE comes from the owner: lectures written with the current build, 50 board photos, the owner's margin symbols and hatchings (plan, "Meilensteine", "Was nur du kannst").
