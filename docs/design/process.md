# Paigares 1.0 build plan

As of 2026-12-13. This plan rests on the 13 research reports (cited as [research:…] and [critic]), on the 0.3 repo (`/home/user/kladde/…:line`) and on the installed skills. I checked every version and licence named below on crates.io or the npm registry today, and GitHub's behaviour in github/docs today. "(unverified)" marks anything I could not check.

**Ground rules**
- **Gates decide; dates are only a guide.** A milestone closes only when its exit criteria pass. The calendar assumes agents write the code and the owner gives about 3 hours of device time per milestone (more in M0 and M8).
- **Riskiest work first.** M0 measures six unknowns before any product code. M1 then builds the hardest daily path (pen → ink → disk) on every platform.
- **Always usable.** From M1 on, every milestone ends with an installable build the owner can take into a lecture.
- **Not in 1.0, to stay minimal:**
  - audio and transcripts (per-point times are stored, so audio can follow later)
  - zoom window and ruler (decided after usability test 1 in M3)
  - free-form tags
  - end-to-end encryption and passkeys
  - public share links
  - an installable offline web app
  - slide layouts
  - Solarized, Everforest, Ayu, One and GitHub themes
  - AI chat or summaries, algebra solving, running code
  - pen input on macOS
  - app stores

## 1. Milestones

Size: S ≤ 1 week, M = 2–3 weeks, L = 4 weeks of calendar time.

| M | Vertical slice | Size | Dates (approx.) | Tag | Main risk retired |
|---|---|---|---|---|---|
| M0 | Repo, CI, spikes, ADRs | L | 2026-12-14 → 2027-01-10 | – | Linux pen, Android ink and crashes, Loro memory, models, PDF engine, tailnet transport |
| M1 | Ink notebook, local and offline | L | 01-11 → 02-07 | `v1.0.0-alpha.1` | Ink latency and data safety on every platform |
| M2 | Library, sync, home server, web, reading on the phone | L | 02-08 → 03-07 | `alpha.2` | Convergence, auth, multi-user model |
| M3 | Recognition, typeset view, correction, export | L | 03-08 → 04-04 | `alpha.3` | The core promise: ink → corrected LaTeX/PDF |
| M4 | CS content: diagrams, code, plots, templates | L | 04-05 → 05-02 | `alpha.4` | Quality of diagram geometry |
| M5 | Lecture material: board photo, slides, search, outline, marks | M | 05-03 → 05-23 | `beta.1` | Camera on 4 GB phones, search over a whole semester |
| M6 | Flashcards and study view | M | 05-24 → 06-06 | `beta.2` | Merging reviews; ready before the July exams |
| M7 | Shared notebooks, all themes, local AI on Android, accessibility | M | 06-07 → 06-27 | `beta.3` | Concurrent users; phone battery |
| M8 | Hardening, 0.3 migration, release | L | 06-28 → 07-25 | `rc.N` → `1.0.0` | Release-grade quality |

This order has the lecture loop (M3) ready before the summer semester starts in mid-April 2027 (the date varies by university). Flashcards (M6) arrive before the July exams.

**Exit rules that apply to every milestone.** Each milestone below lists only what it adds.
- **E1 Functional.** The acceptance criteria in the milestone's screen specs (`docs/screens/*.md`, written as Given/When/Then per `ui-ux-behaves:ui-ux`) pass as automated tests. The device checklist passes on the reference devices named.
- **E2 Budgets.** Every budget row the milestone touches meets its gate (§2), and no PR or nightly row has regressed.
- **E3 Beauty.** Every screen added or changed scores at least 9 in each of Minimalism, Gesamtwirkung and Praktikabilität, and the answer to "Ist zu viel auf dem Bildschirm?" is Nein (§5). This holds in the house theme, light and dark, in German, on all 8 viewports.
- **E4 Tests.** New code has unit or property tests. Every fix comes with a regression test that failed first. The nightly run is green three nights in a row. No test stays quarantined as flaky for more than 7 days.
- **E5 Review.**
  - The milestone's adversarial review (§4) has no open high findings.
  - `/security-review` is clean for the surfaces touched.
  - The `vectorlab-ux-skills:ux-audit` hard gate passes.
- **E6 Release hygiene.**
  - A CHANGELOG entry and release notes in German and English.
  - The tag is created by the owner.
  - Artifacts exist for Linux, Windows, macOS and Android, plus the Docker image.

### M0 Foundation and spikes (L)

**Goal.** A green CI on the new repo, and six measured answers that turn the critic's ten decisions into ADRs [critic, Recommendations].

**Scope**
- **Repo.** Scaffolding and the owner's setup steps (§8). CI lanes `pr-fast`, `pr-e2e`, `desktop` and `android` (§3.7). A skeleton of the lab on the home server.
- **Measurement harness.**
  - tracing spans exported with tracing-chrome 0.7.2.
  - A latency route `#/lab/latency` showing a high-contrast trail, a frame counter and in-app timings.
  - A camera analysis tool in `tools/latency/` (Python and OpenCV, dev-only).
  - Metrics stored as JSON lines per commit, and a lab dashboard built with `dataviz`.
- **Test data.** Golden set v0 (kept private, §3.4). The synthetic Hershey handwriting generator ported from `/home/user/kladde/tools/synth.mjs`.
- **User research.** Five 20-minute interviews with classmates: guide from `design:user-research`, summary with `design:research-synthesis`. They confirm the step-count table and the toolbar contents; the critic noted that no students had been asked yet [critic §1].
- **Six spikes**, run in parallel by separate agents. Each is timeboxed and ends in an ADR that links its raw data.

**S1 Linux pen input through a GTK helper (5 days; owner: 1 h on R1 and 1 h with Fedora live USBs)**
- **Why.**
  - WebKitGTK builds every pen event as a mouse event with force 0, so Tauri on Linux loses pressure and the eraser [research:ink §1; checked by critic §2].
  - The 0.3 ADR claims the opposite (`/home/user/kladde/docs/adr/0001-rust-tauri-local-first.md:48`).
  - R1 is the owner's main writing device.
- **Build.** A Tauri 2.13.1 plugin that:
  - gets the `webkit2gtk` WebView through `with_webview` (crate 3.1.0, MIT);
  - adds GTK3 motion, button and proximity handlers that return `Propagation::Proceed`, so WebKit still sees every event;
  - calls `gdk_window_set_event_compression(FALSE)`;
  - reads `GDK_AXIS_PRESSURE`, `XTILT`, `YTILT` and the device source (Pen or Eraser);
  - sends samples to JS in one batch per frame over a Tauri Channel. JS takes pen strokes from the channel and touch from the DOM.
- **Exit criteria.** All must pass on niri, then on GNOME and KDE from Fedora live images:
  - at least 256 distinct pressure levels;
  - the eraser end arrives as an eraser and the barrel button as button 2;
  - at least 95% of the samples that `libinput debug-events` shows for the same stroke reach JS;
  - from GDK event to JS handler: p95 ≤ 4 ms, p99 ≤ 8 ms;
  - position error ≤ 0.5 CSS px at scales 1, 1.25, 1.5 and 2;
  - touch still pans, zooms and is rejected under the palm;
  - camera latency within §2 row 3.
- **Fallback, in this order:**
  1. Take pressure from the helper and positions from DOM coalesced events, joined by timestamp.
  2. If no pen events reach the helper, run the UI on Linux in a Chromium `--app` window. Chromium's Ozone/Wayland backend implements the tablet protocol [research:ink §1]. The window talks to the core over loopback, guarded by a 256-bit secret made at every launch plus an Origin check. This is 0.3's route, hardened.
  3. Re-test Tauri 3's CEF runtime at each of its betas [research:stack §1].
- **ADR-0001** (app shell, UI stack, input-source layer).

**S2 Android WebView: ink latency, renderer crash, camera round trip (5 days; owner: 1 h with R2/R3)**
- **Why.**
  - WebView latency has never been measured.
  - wry 0.58.2 does not handle `onRenderProcessGone`, so when Android reclaims the renderer the whole app dies [research:quality §5]. I checked wry's `dev` branch today: `RustWebViewClient.kt` still has no such handler.
  - The S Pen side button arrives as the main button, not as a barrel button [checked by critic §2].
- **Build.** One ink loop in three variants:
  - (A) `desynchronized` canvas with coalesced and predicted events, prediction capped at one frame or 3 mm;
  - (B) a normal canvas with Delegated Ink Trail and no prediction;
  - (C) a plain canvas as the baseline.

  Plus a Kotlin plugin that:
  - recreates the WebView when the renderer is gone and restores the route, scroll position and the stroke in progress;
  - turns `BUTTON_STYLUS_PRIMARY` into a barrel flag;
  - sets `setSystemGestureExclusionRects` on both screen edges.
- **Exit criteria.**
  - The best variant meets §2 row 3 at the device's refresh rate.
  - After `chrome://crash` or `am kill` of the renderer, the app recovers within 2 s with no stroke lost, in 20 of 20 runs.
  - A round trip to the camera app succeeds 20 of 20 times on the 4 GB emulator. If the process dies anyway, the photo is imported on restart.
  - The S Pen button erases (if R3 is a Samsung).
  - Strokes that start at least 2 mm from the edge are never taken by the back gesture.
- **Fallback.**
  - If latency misses by more than one frame: native wet ink with androidx.ink 1.0 `InProgressStrokesView` laid over the WebView while the pen is down [research:ink P2]. It is kept only if the finished stroke differs from the web renderer's by at most 2% of its pixels.
  - For the crash hook: an upstream PR to wry, plus a pinned `[patch]` fork until it lands. Shipping without the hook is not an option.
- **ADR-0002.**

**S3 Loro data model and memory with a 100-page notebook (4 days)**
- **Build.**
  - Stroke codec v1 in the `model` crate [research:ink P1.6]: x and y quantised to 0.05 units, zigzag-varint deltas, 8-bit pressure, a millisecond delta per point, an absolute start time, optional tilt.
  - Loro 1.20.0 documents [research:sync P0.1]: a library (movable tree), a notebook (movable list of page ids plus settings) and a page (map from stroke id to bytes, plus results, overrides and items).
  - Test data: 100 pages from the 0.3 performance corpus (403 strokes and 11.7k points per page [research:quality §8]), and a 670-page semester library.
- **Exit criteria.**
  - At most 5 bytes per point before zstd and 3.5 after.
  - A page document with 403 strokes opens in ≤ 20 ms on desktop and ≤ 60 ms on the 4 GB emulator.
  - The first page is writable in ≤ 300 ms on desktop and ≤ 700 ms on Android, and this time stays within 10% for notebooks of 10, 100 and 1,000 pages.
  - With pages loaded lazily, loaded data stays ≤ 60 MB on Android.
  - Merging two replicas that each wrote 500 strokes offline takes ≤ 200 ms.
  - After 90 minutes of writing (3,600 strokes), the history is at most twice the size of the snapshot.
  - Documents saved with 1.20.0 load in Loro's current `main`.
  - A property test with 2–5 replicas converges in all of 10k cases.
- **Fallback.**
  - If the numbers fail, strokes leave Loro and live in our own append-only stroke set per page: 0.3's last-writer-wins design (`/home/user/kladde/crates/paigares-core/src/sync.rs:40-406`) with UUIDv7 ids. Loro keeps the library, notebooks, typed text and results.
  - If the format proves unstable, pin the version and keep a JSON mirror of every page.
- **ADR-0003** (data model, ids, clocks, sync engine).

**S4 Recognition benchmark: Qwen3.5-2B against the 0.3 models (5 days; owner: 2 h of writing)**
- **Golden set v0.** The owner copies prompted items in 0.3, so the correct answer comes from the prompt:
  - 200 text lines in German and English, with umlauts and CS terms;
  - 120 formulas: sets, logic, sums, fractions, matrices up to 3×3, O-notation, ε against ∈, ∅ against 0;
  - 15 code snippets, 15 sets of diagram labels and 10 tables;
  - plus 100 lines and 60 formulas from a second writer.
- **Candidates:**
  - (A) the 0.3 setup: Qwen3-VL-2B Q8_0, with Uni-MuMER re-reading formulas;
  - (B) Qwen3.5-2B Q8_0, non-thinking mode;
  - (C) Qwen3.5-2B Q4_K_M;
  - (D) Qwen3.5-0.8B Q8_0;
  - (E) B, plus Uni-MuMER for regions the strokes mark as formulas.

  All run on one pinned llama.cpp commit, with 64–256 image tokens per crop and versioned prompts [research:recognition P1.7].
- **Measured** on R7 (CPU), on R1 (CPU and Vulkan iGPU) and on a CPU-only CI machine:
  - text: character error rate (CER) and word error rate;
  - formulas: exact match, exact match allowing one error, edit distance after KaTeX normalisation;
  - code: CER and the share that parses;
  - latency p50 and p95, split into image encoding and text generation; peak RAM;
  - whether `n_probs` works with image input, and how well calibrated it is [critic §3].
- **Exit criteria.**
  - The default reader is the smallest Apache- or MIT-licensed model that meets all three: text CER at most 0.5 points above A, formula exact match at most 3 points below A, and p50 ≤ 2 s per line on R7.
  - Uni-MuMER becomes an opt-in download only if it adds at least 5 points of formula exact match on the owner's set. It is never bundled and never mirrored, because its training data includes MathWriting (CC BY-NC-SA) [checked by critic §2].
- **Fallback.**
  - If no permissive candidate is within bounds, Qwen3-VL-2B (Apache-2.0) stays the default reader and formulas rely on the opt-in model. The nightly harness re-runs this comparison for every new model release.
  - If `n_probs` gives no usable confidence, disagreement between two readings serves as the signal instead.
- **ADR-0004.** It also sets the local recognition budget for R1 (§2 row 10).

**S5 PDF engine: Typst against Tectonic (4 days)**
- **Inputs:** the 0.3 LaTeX fixtures, the S4 gold formulas (about 500, including the second writer and synthetic items), and ten generated lecture documents with theorem environments, `align`, booktabs tables, TikZ automata, `listings` and pseudocode.
- **Typst 0.15.1 path.**
  - Document structure → Typst directly.
  - Formulas from LaTeX via MiTeX 0.2.4 (Apache-2.0; last release June 2024).
  - Diagrams as our own SVG. No CeTZ, because it is LGPL-3.0 [research:stem D].
  - Fonts only from the licence allowlist.
- **Tectonic 0.17.0 path** (MIT, XeTeX only): compile the `.tex` export against a pinned, self-hosted bundle with `--only-cached`.
- **Exit criteria.** Typst becomes the built-in engine for study PDFs on all targets if all of these hold:
  - at least 99% of the gold formulas convert and render;
  - 30 pages compile in ≤ 3 s on R1 and ≤ 10 s on the 4 GB emulator;
  - the APK grows by at most 15 MB;
  - all fonts are on the allowlist. New Computer Modern's GUST licence is not on the list (which licence applies is unverified), so the fallback fonts are Libertinus or STIX Two (both OFL), unless the owner extends the list.
- **Fallback.**
  - Tectonic runs in-process on desktop and server. Android gets the typeset PDF from the server when it is reachable, and the handwriting PDF offline.
  - Either way, `.tex` stays first-class: it must compile with pdfLaTeX and LuaLaTeX, as on Overleaf [critic decision 5].
  - Anything that needs LuaLaTeX (MinecrafTeX, piton) lives only in the optional `latex` server container.
- **ADR-0005.**

**S6 Tailnet transport check (1 day)**
- **Test:** `tailscale serve` in front of axum listening on a Unix socket.
  - Do WebSocket upgrades pass?
  - Do the `Tailscale-User-*` identity headers arrive, with copies sent by clients stripped? The stripping was checked in source [critic §3].
  - Is the `*.ts.net` HTTPS name a secure context, i.e. does a service worker register?
  - What is the p95 for a 1 KB update forced through a DERP relay?
- **Exit criteria:** WebSockets work, the identity headers can be trusted, and relay p95 ≤ 5 s.
- **Fallback:** server-sent events plus POST instead of WebSockets; pairing tokens instead of identity headers.
- **ADR-0006.**

**ADRs written in M0**

| ADR | Default decision | Settled by |
|---|---|---|
| 0001 App shell, input | Tauri 2.13.1 + Svelte 5.60.2 + TypeScript + Vite 8.4.2. An input-source layer (DOM events, GTK helper, Android helper). macOS last. Android minSdk 29, needed for gesture-exclusion rects (0.3 used 26) | S1 |
| 0002 Android ink, recovery | Variant A or B; a Kotlin plugin | S2 |
| 0003 Data, ids, sync | Loro 1.20.0 hidden behind `core`; three document levels; UUIDv7 stroke ids; a new Loro peer id per window or session; merge order by logical time. The wall clock, corrected by a measured offset, is used only to place items in lectures [critic decision 2] | S3 |
| 0004 Recognition | Jobs keyed by a hash of their strokes; results sync as data; one scheduler per machine. Desktop uses a `llama-server` sidecar (a model crash cannot take the notebook down; the binary comes with the model pack, SHA-pinned). The server uses the official llama.cpp image. Phones use the server | S4 |
| 0005 Typesetting | Typst built in; `.tex` first-class | S5 |
| 0006 Transport, modes, security | One server binary; `/hello` reports capabilities; settings `RECOGNITION`, `WEB=off\|view\|edit`, `LATEX`; Loro Protocol over one WebSocket per client; `tailscale serve` → Unix socket; pairing code and QR; no HTTP server inside the apps; strict CSP (0.3 shipped `"csp": null`, `/home/user/kladde/crates/paigares-app/tauri.conf.json:13`) | S6 |
| 0007 Storage | SQLite in WAL mode (rusqlite 0.44.0 bundled, FTS5 trigram index); files named by BLAKE3 hash (1.8.9); export archive; backups | S3 |
| 0008 Multi-user | Users own devices. Each notebook has an owner/editor/viewer list, checked when a client joins its room. Presence messages, undo per user, a map from Loro peer to user | design |
| 0009 Interaction | One action registry; at most 8/12/12 visible controls on phone/tablet/desktop; 48 px touch targets; saved pens; one "+"; every gesture has a visible button and a switch [critic decision 8] | interviews |
| 0010 Design, themes | Tokens built from theme data; contrast gate in CI; ink stored as colour names; 19 variants by 1.0 [research:design P0–P1] | design |
| 0011 Languages | German and English catalogues; follows the system language, switchable; CI checks both catalogues have the same keys; a pseudo-locale 35% longer | design |
| 0012 Quality process | §2–§5 of this plan | this plan |
| 0013 Release | §7 of this plan | this plan |

**Exit.** Besides E1–E6 (E3 does not apply in M0, which has no product screens):
- all 13 ADRs merged with their numbers;
- CI green;
- golden-set v0 baseline scores recorded;
- the budgets in `docs/budgets.md`;
- the codec property test and the first two fuzz targets running nightly.

**Deliverables:** the repo, CI, the lab, 13 ADRs, spike apps kept under `spikes/` (never shipped), golden set v0, dashboard v0, the interview summary.

**Skills:**
- planning and ADRs: `system-design-skills:requirements-scoping`, `system-design-skills:design` with `consistency-coordination`, `data-storage`, `blob-store`, `api-design`, `sequencer`, `task-scheduling`, `resilience-failure`, `back-of-the-envelope`, `architecture-diagram`, `observability`; `engineering:architecture` (ADR format), `engineering:testing-strategy`, `engineering:documentation`;
- design foundations: `frontend-design:frontend-design` once, for the house direction; `design:design-system` for the token structure;
- tools: `dataviz`, `run` on the spike apps, `/security-review` on ADR-0006.

### M1 Ink notebook, local and offline (L) → `alpha.1`

**Goal.** A student can write a whole lecture on R1, R3 and R5, and nothing is lost.

**Scope**
- **`ink` crate (native and WASM)** [research:ink P0.3, P1.7]:
  - 1€ smoothing filter;
  - pressure curve with presets γ 0.7, 1.0 and 1.4;
  - perfect-freehand outline (ported; MIT notice kept);
  - hit testing with an R-tree (rstar 0.14.0);
  - the lasso selects a stroke when at least 60% of its points are inside;
  - the precise eraser cuts strokes at the exact intersection.
- **Input** per ADR-0001 and ADR-0002:
  - palm rejection: touch is ignored while the pen hovers or touches and for 300–500 ms after, and contacts wider than about 35 CSS px are rejected;
  - finger mode on devices that have never reported a pen. It switches at the first pen contact, with a one-line notice and Undo [research:ux P0].
- **Renderer** [research:ink P0.5]:
  - a live layer per platform, as the spikes decided;
  - finished ink in 256–512 px tiles drawn by an OffscreenCanvas worker;
  - tile memory capped at 48 MB on desktop and 24 MB on phones;
  - page shadows in CSS;
  - no timers and no animation frames while idle.
- **Tools.**
  - **Saved pens:** 2 on phones, 4 elsewhere. Each stores tool, colour id, width and pen type. Tapping the active pen opens its settings; keys 1–4 select pens on desktop.
  - **Highlighter**, drawn under the ink.
  - **Eraser:** whole strokes or precise, 3 sizes, all in its own sheet.
  - **Lasso:** move, scale, recolour, copy, cut, paste, duplicate, delete, and "pencil ↔ pen".
  - **Undo and redo:** one step per gesture, 200 steps per device.
  - **Scribble to erase:** only over existing ink, followed by an Undo chip.
  - **Gestures:** two-finger tap undoes, three-finger tap redoes. Every gesture also has a visible button and can be switched off.
- **Pages:**
  - grid, lined, dotted or blank paper; A4 or endless;
  - continuous scrolling, with new pages added automatically;
  - one page indicator that can be dragged to jump;
  - pinch zoom from 0.25× to 6×.
- **Storage** per ADR-0003 and ADR-0007:
  - saved within 50 ms after the pen lifts;
  - trash with Undo;
  - recovery after a renderer crash on desktop too (WebKitGTK `web-process-terminated`, WebView2 `ProcessFailed`).
- **Screens.**
  - Home (List pattern): notebooks, New notebook, rename in place, delete with Undo.
  - Settings v0: language, appearance, gestures, finger writing, Diagnostics.
- **Design system v1:**
  - tokens; the house theme, light and dark [research:design P0.6];
  - a Lucide 1.91.0 sprite of about 60 icons (ISC);
  - Inter in a Latin variable cut (48 KB, OFL);
  - motion tokens; the contrast gate;
  - pen colours `ink, blue, red, green, orange, violet, teal, grey`; highlighters `yellow, green, blue, pink, orange`.
- **Action registry.** Each action has: id, label key, icon, shortcut, scope, frequency, enabled, run. The registry builds the toolbar, the ⋯ sheet, the context menu, the shortcut list and a basic Ctrl+K palette.
- **Languages.** German and English from the first string.
- **Crash capture.** A panic hook, JavaScript errors and Android's exit reasons are written to a crash folder. Diagnostics shows and copies the reports [research:quality R5].
- **Builds.**
  - AppImage, deb, rpm; MSI and NSIS; an unsigned universal DMG; APK.
  - The identifier is `io.github.sirjulss.paigares.dev` ("Paigares Dev"), so 0.3 stays installed alongside it (§8).

**Exit (in addition to E1–E6)**
- A recorded 90-minute lecture replayed on R1 keeps 100% of its strokes.
- 100 random `kill -9` lose at most the last stroke each.
- Step counts [research:ux]: switch pen 1, change colour 2, undo 1, erase 0–1, new notebook 2, go to page N 2.
- The camera latency budget is met on R1, R3 and R5 (if available).
- Budget rows 1, 2, 4–9, 12 and 14 meet their gates.

**Screens rated in the beauty round:** writing (pen mode and finger mode), pen sheet, eraser sheet, lasso toolbar, ⋯ sheet, home (empty and full), trash, settings, Diagnostics, first start.

**Skills**
- **Before each screen:**
  - `vectorlab-ux-skills:page-patterns`: Home = List; the editor = Detail with the view modes Ink, Split and TeX; Settings = Settings; Trash = List. This is recorded in `.ux-profile.md`.
  - `vectorlab-ux-skills:surfaces`.
  - `ui-ux-behaves:ui-ux` with `ui-ux-active` (delete with Undo, no confirmation dialog) and `ui-ux-passive` (save status shown only when data is at risk).
  - `ui-design-review:ui-compare`: the bar and saved pens against GoodNotes, Notability and Samsung Notes [research:competitors §1.4].
  - `frontend-design:frontend-design`, `design:design-system`.
  - VectorLab `icon-buttons`, `keyboard`, `viewports`, `motion`, `reduced-motion`.
- **After building:** the beauty round (§5); `ui-ux-behaves:walkthrough` on "switch pen and undo" and "start a notebook"; `ui-ux-behaves:copy-check`; `design:accessibility-review`; `vectorlab-ux-skills:ux-audit`.
- **Code:** `/code-review high` on the ink and core crates; `/security-review` on IPC, CSP and capabilities; `dataviz` for latency histograms.

### M2 Library, sync, home server, web, reading on the phone (L) → `alpha.2`

**Goal.** Notes are organised by semester, course and lecture, and appear on every device and in any browser through the home server. The phone is for reading.

**Scope**
- **Organisation** [research:extras P0.1]:
  - Semester → Course → Lecture → pages. A lecture has a number, date, start, end and title; "New lecture" fills in the next number and today's date.
  - Each lecture gets a header.
  - Items that arrive without a page (such as photos) are placed by time window.
  - Each device's clock offset is measured at every sync.
- **Sync** per ADR-0003 and ADR-0006 [research:sync P0–P1]:
  - one room per document; version vectors; `GET /changes?since=` on reconnect;
  - strokes are sent when the pen lifts, grouped over 200–500 ms;
  - files are addressed by BLAKE3 hash, support HTTP ranges, and upload in resumable 4 MiB chunks;
  - phones keep the library, pinned notebooks and the last 14 days, with a "Keep offline" switch per course;
  - one sync indicator, shown only when it needs attention: changes unsynced for over 10 minutes, or an error.
- **Server** (`paigares-server`):
  - users and devices; tokens stored only as hashes;
  - pairing by QR code or by an 8-character code (40 bits, valid 10 minutes, single use);
  - browser login through Tailscale identity headers or a pairing code;
  - access lists checked when a client joins a room (one user now, more in M7);
  - `/hello`, `/livez` and `/readyz` endpoints;
  - a slim image for amd64 and arm64, and a compose file with a Tailscale sidecar;
  - `paigares backup|restore|verify`, using `VACUUM INTO` and keeping 7 daily, 4 weekly and 6 monthly copies; a warning when no backup has run for 7 days;
  - Diagnostics groups uploaded crash reports by stack hash.
- **Web UI.**
  - The same Svelte build, served over HTTPS.
  - Editable (`WEB=edit` is the default).
  - Open documents are buffered in IndexedDB, so a flaky lecture-hall network loses no strokes.
- **Phone.** Notebooks open in reading mode: pan and zoom, with no toolbar until "Write".
- **Themes:**
  - Catppuccin (Latte, Frappé, Macchiato, Mocha) and Gruvbox (Light, Dark), with documented contrast adjustments [research:design §3].
  - A picker: Appearance Auto/Light/Dark, plus one light and one dark theme, shown as cards with a paper-and-ink sample.
  - Paper tone set per notebook.
- **Importer** for 0.3 data, from `~/Paigares` and from a 0.3 hub data folder:
  - keeps stroke ids (through a mapping table), results, overrides, `unitTypes`, `bg` and `bgIndex`;
  - never modifies the 0.3 data [research:current, open questions].

**Exit (in addition to E1–E6)**
- Two devices and a browser edit one notebook offline, then converge without any dialog.
- Two windows on one device, and two browsers on the server, never overwrite each other's strokes. This was critical bug 1 in 0.3 [research:current §3], and it is the first sync test written. 0.3's own sync test only checked that different devices pick different id ranges (`/home/user/kladde/tools/sync-e2e.mjs:67`).
- Revoking a device works.
- Backup → restore → verify succeeds.
- The owner's real 0.3 data imports with identical stroke counts and ids.
- Pairing takes at most 4 steps.
- Budget rows 6 (web), 11 and 16 meet their gates.

**Screens rated:** course and lecture lists (empty and full), lecture header, pairing, devices, sync states (offline and error), web login, theme picker, notebook settings, phone reading mode. Catppuccin and Gruvbox are rated on home and writing.

**Skills:**
- design of sync and server: `consistency-coordination`, `api-design`, `blob-store`, `resilience-failure`, `observability` (health checks, backup warnings);
- screens: `ui-ux-behaves:ui-ux-form` (pairing, lecture), `ui-ux-date` (lecture date and time), `ui-ux-table` (lists, devices), `ui-ux-passive` (offline, stale data, sync errors); VectorLab `forms`, `defaults` (next lecture number and date), `empty-states`;
- code: `/security-review` on every server PR; `/code-review high` on sync.

### M3 Recognition, typeset view, correction, export (L) → `alpha.3`

**Goal.** Handwriting becomes typeset text and maths. A misreading is fixed in two taps. A lecture exports as PDF and `.tex`.

**Scope**
- **`layout` crate** (native, and WASM in a worker):
  - the 0.3 analysis ported, with every threshold in units of the writing size S [research:current §2]: bands, lines, headings, lists, frames, tables, Def/Satz/Lemma/Beweis/Bsp environments and `align` chains;
  - blocks are identified by area (≥ 50% overlap), so corrections survive re-analysis.
- **`recognize` crate** per ADR-0004:
  - wait 1.5 s after the pen lifts; the wait ends early when the pen goes down on a new line;
  - priority: the line just finished, then the visible page, then the rest; low priorities age upwards;
  - cancel a job when its strokes change; run identical stroke sets once;
  - one job at a time on a CPU host, 2–4 at a time on a GPU [critic, model workers];
  - a model manager with a manifest (files, SHA-256, sizes, licence, device tier, prompt version), resumable downloads from a pinned Hugging Face revision or the home server's mirror (permissive models only);
  - a device setting: "Read handwriting: Automatic / This device / Home server / Off".
- **Server mode (a)** [research:sync P1.7]: `RECOGNITION=on`; the llama.cpp container (profile `ai`, `--sleep-idle-seconds 600`); the queue position is shown ("3 blocks before yours").
- **TeX view:**
  - an Ink · Split · TeX switch. Split is the default on wide screens; phones default to TeX for reading;
  - the preview comes from the same document structure as the export (KaTeX 0.19.1, loaded lazily);
  - a status per block; a quiet dot marks low confidence; no permanent margin chips [critic §2];
  - tapping a block lights up its ink.
- **Correction** in a popover (tablet, desktop) or a bottom sheet (phone) [research:stem 5]:
  - it shows the ink crop, the reading, up to 3 alternatives as 48 px chips, and a LaTeX field with live preview;
  - actions: Accept / Re-read / Change type / Undo;
  - lasso → "Treat as";
  - scratching out and rewriting inside a formula re-reads only that group;
  - a review queue after the lecture (Inbox pattern; keys 1, 2, 3 and Enter on desktop).
- **Export:**
  - study PDF per ADR-0005 (typeset only or with ink; print-light or theme colours; A4 or phone width);
  - an Overleaf-ready `.tex` zip that compiles with pdfLaTeX and LuaLaTeX: no `fontspec`, `listings` rather than `minted`;
  - handwriting PDF via krilla 0.8.2;
  - copy a formula or a derivation as LaTeX;
  - on Android, the system share sheet, because the Tauri clipboard only takes plain text there [research:stem F].
- **Optional `latex` server container** [research:current P0.4]: `openin_any=p`, `openout_any=p`, no shell escape, a queue of 2, timeouts, and it compiles only documents the server generated itself.

**Exit (in addition to E1–E6)**
- Golden-set gate: text CER at most S4's baseline + 0.5, formula exact match at least baseline − 1.
- Correcting a reading takes at most 2 taps plus typing; exporting takes at most 3 steps.
- Every golden document compiles in Typst (on each PR) and in pdfLaTeX and LuaLaTeX (nightly); at least 99% of the golden formulas parse in KaTeX.
- Budget rows 10 and 15 meet their gates; no frame over 50 ms while recognition runs.
- Usability test 1: five students do the core tasks, including a correction; targets SUS ≥ 80 and SEQ ≥ 6/7 [research:ux]. The results decide on the zoom window and the ruler.

**Screens rated:** TeX view (split, TeX only, phone), correction popover and sheet, review queue, export sheet, model download (progress, paused, failed), recognition setting, block states.

**Skills:**
- design of the pipeline: `task-scheduling`, `caching`;
- the correction UI is an open design question, so it gets three concepts, each run through `design:design-critique`, before one is chosen (the depth rule in `ui-ux-behaves:ui-ux`);
- screens: `ui-ux-dialog`, `ui-ux-passive`; VectorLab `loaders` (nothing under 100 ms, inline up to 1 s, skeleton beyond) and `surfaces`;
- `/security-review` on the TeX and Typst sandbox and on model downloads;
- `dataviz` for the golden-set report.

### M4 CS content: diagrams, code, plots, templates (L) → `alpha.4`

**Goal.** The owner's four examples work: flowchart, UML class diagram, function graph and code snippet. So do automata, trees and graphs, pseudocode, truth tables and matrices [research:lecture §3].

**Scope**
- **Hold to snap** [research:ink P1.8]:
  - trigger: the pen rests (moves under 1 mm) for 450–600 ms after drawing at least 10 mm of ink;
  - result: a clean line, circle or ellipse, rectangle, diamond or arrow, shown first as a preview;
  - the original ink is kept, and the gesture can be switched off;
  - Samsung's "a slow 'd' turns into a line" complaint [research:competitors §1.3] is a fixed false-trigger test case.
- **Geometry kernel** in `layout` [research:recognition P1.8]:
  - boxes drawn from several strokes are merged before table detection;
  - it recognises rounded boxes, parallelograms, double circles, arrowheads (→ ▷ ◇ ◆ or none) and dashed lines;
  - every diagram is stored as graph JSON, rendered as a themed SVG preview, exported as TikZ, and as Mermaid in Markdown;
  - the vision model reads only the labels, from 64-token crops.
- **Diagram types:**
  - automaton (exists in 0.3);
  - flowchart;
  - UML class (a box with 1–2 dividers);
  - tree or graph, kept at the sketched positions;
  - function plot: axes, ticks and a curve → TikZ `plot[smooth]`; "Plot exactly" → pgfplots when a formula is recognised.
- **One-tap corrections:**
  - tap an edge end to cycle its arrowhead;
  - tap a node to make it a start or final state;
  - tap a line to toggle dashed;
  - type chips (up to 5, ranked, 48 px) appear on tap or lasso.
- **Code:**
  - detected by keyword voting, braces and indentation; indentation taken from where lines start;
  - the language comes from the course default plus a constrained field in the model output;
  - typed editing with CodeMirror 6 (`@codemirror/view` 6.44.3), loaded lazily;
  - exported with `listings`; pseudocode with `algpseudocode`.
- **Tables and inserts:**
  - truth tables and small matrices are recognised automatically;
  - the "+" sheet offers formula, code, function graph, flowchart, UML class, tree/graph, automaton, table, truth table (inputs filled in) and matrix, ordered by the course's subject profile;
  - on phones, "+" sits inside ⋯.
- **Golden set v1** [research:recognition, evaluation plan]: at least 500 lines, 300 formulas, 60 diagrams, 40 code snippets and 20 tables, from at least 5 writers; plus generated diagrams with known structure.

**Exit (in addition to E1–E6)**
- On generated diagrams: F1 for nodes ≥ 0.95, edges ≥ 0.90, labels ≥ 0.90. These are starting thresholds; for the owner's set, the first measurement becomes the floor, which can only rise.
- The share of blocks that need no correction is reported per type.
- Inserting takes at most 2 steps.
- Every type's TikZ compiles and its Mermaid parses.
- Page analysis takes ≤ 30 ms on desktop and ≤ 100 ms on a phone.
- The CodeMirror chunk is ≤ 150 KB gzipped and loads only with the first code block.

**Screens rated:** insert sheet, diagram correction and chips, code block (viewing and editing), plot block, snapped shapes.

**Skills:** `ui-design-review:ui-compare` (diagram correction against MyScript Notes and OneNote); `ui-ux-dialog`; VectorLab `icon-buttons`. The adversary agent focuses on false snaps and false diagram detection.

### M5 Lecture material: board photo, slides, search, outline, marks (M, 3 weeks) → `beta.1`

**Goal.** Everything from a lecture lands in one place and can be found again.

**Scope**
- **Board photo on the phone** [research:extras P1.5]:
  1. The camera opens through `<input capture>`; wry opens the system camera [research:extras §7].
  2. Four corner handles (at least 48 px) sit on a guessed outline.
  3. Choose Original, Whiteboard or Blackboard. The cleanup runs in Rust: divide the photo by a blurred copy, stretch the contrast, and invert for blackboards. The background can optionally be made transparent.
  4. The photo is scaled to at most 2560 px, saved as WebP or JPEG at quality ≈ 80, and stripped of GPS EXIF data.
  5. It is filed into the current lecture by time window, on every device. Its text is read for search on the server or a desktop.
- **PDF slides:** import and annotate (pdf.js 6.5.438 for display; text extracted for search; files deduplicated by hash). Images can be pasted, dropped or chosen as a file.
- **One search field** [research:ux P0.3]:
  - typed text finds content, `>` lists actions, `:12` jumps to page 12;
  - FTS5 trigram index with umlaut folding, plus 0.3's typo tolerance (`search.rs:98-164` [research:current §2]);
  - filter chips for course, block type and mark;
  - results show the ink snippet, the recognised text and the page.
- **Outline** built from headings, definitions and theorems; PDF bookmarks.
- **Marks** ★ ? ☐, set from the lasso menu or by a long press on a block's margin mark; each course gets an "Open questions" list [critic decision 3].
- **Exercise sheets** are a kind of lecture with a due date, and export a submission PDF with a header of names and student IDs [research:lecture, organisation P1].
- **Page history:** "Restore as new version", using Loro's history.

**Exit (in addition to E1–E6)**
- The photo flow takes at most 4 steps from the lecture screen on a phone.
- The camera round trip succeeds 20 of 20 times on the 4 GB profile, within the memory budget.
- A photo taken with the device clock off by ±10 minutes still lands in the right lecture.
- Budget row 13 (search) meets its gate.

**Screens rated:** camera crop and filters, search (empty, results, no results), outline, open questions, import, exercise-sheet header.

**Skills:** `ui-ux-table` (results); VectorLab `empty-states`; `ui-ux-date` (due dates); `distributed-search`; `blob-store`; `/security-review` on the image and PDF importers (decompression bombs, malformed files).

### M6 Flashcards and study view (M, 2 weeks) → `beta.2`

**Goal.** Lecture blocks become cards the owner reviews on the phone with a finger, in time for the July exams.

**Scope**
- **Making cards:**
  - cards are suggested from definition and theorem blocks and wait in an inbox until accepted with one tap;
  - lasso → "Make card" stores a snapshot of the ink and can hide part of it, as a cloze.
- **Scheduling and merging** [research:extras P2.9]:
  - FSRS scheduling with the `fsrs` crate 7.0.0 (BSD-3-Clause);
  - reviews are stored as append-only events (card, time, rating, device) and merged as a union; each card's state is recomputed from its events.
- **Review screen:** an attention queue (Inbox pattern) with Again / Hard / Good / Easy as large buttons within thumb reach.
- **Study view per course:** Outline, Definitions, Cards, Export.
- **Anki export** as TSV with a stable GUID column, so re-importing updates cards. Maths uses `\(…\)` and `\[…\]`, and `}}` is escaped inside clozes [research:stem E].
- **Summary sheet:** a PDF built only from blocks the student pinned, never filled automatically [critic, smaller conflicts].

**Exit (in addition to E1–E6)**
- One tap per rating.
- FSRS output matches the reference test vectors.
- A phone reviewing offline while a desktop also reviews loses no review (invariant I11).
- A 500-card session runs without a dropped frame.
- A second Anki export updates the existing cards instead of duplicating them.

**Screens rated:** study view tabs, card review (front, back, "nothing due"), card inbox, Make card.

**Skills:** `ui-ux-tabs`; `ui-ux-chart` only if a forecast is shown (the default is a single number, "12 due"); VectorLab `verbs` for the rating labels.

### M7 Shared notebooks, all themes, local AI on Android, accessibility (M, 3 weeks) → `beta.3`

**Goal.** Several people edit one notebook through the home server; all 19 theme variants ship; reading on the Android device itself becomes an option.

**Scope**
- **Multi-user**, per ADR-0008:
  - the owner adds a person, which creates a user and a pairing code;
  - notebook ⋯ → "Share" with people on this server, as editor or viewer;
  - shared notebooks appear under "Shared with me";
  - presence shows as initials on the page indicator ("A · p. 4");
  - other people's strokes appear when their pen lifts;
  - undo is per user, viewers see no tools, and recognition takes turns across users [research:sync P1.7].
- **Themes:**
  - added: Nord, Rosé Pine (Main, Moon, Dawn), Tokyo Night (Night, Storm), Dracula and Alucard, Kanagawa (Wave, Dragon, Lotus);
  - any colour adjustment with ΔL > 0.08 needs the owner's decision [research:design P0.1];
  - a handedness setting.
- **Local AI on Android (opt-in):**
  - Qwen3.5-0.8B Q4_K_M (about 0.74 GB) through llama-cpp-2 0.1.161, running in its own `:ai` Android process;
  - it runs only while the phone is idle or charging;
  - it is not offered on phones with less than 6 GB RAM. That threshold is unverified and will be set by measurement.
- **Accessibility pass:** every flow works with the keyboard alone on desktop; screen-reader names and states; focus order; `forced-colors` on Windows; `prefers-contrast: more`.

**Exit (in addition to E1–E6)**
- Two users edit at the same time (two browser contexts as two users, plus invariant I8).
- A write crafted by a viewer is rejected (fuzzed).
- Presence p95 ≤ 1 s.
- Every theme passes the contrast gate, and the beauty gate on home and writing.
- Local AI uses at most 5% of the battery per 90-minute lecture, measured on R2/R3; otherwise the option stays off.
- axe finds nothing serious or critical on any screen.

**Screens rated:** share sheet, people list, presence, the picker with 19 variants, local AI setting.

**Skills:** `scaling-evolution` (what breaks first with 5 users); `ui-ux-active` (share, revoke); `ui-ux-form`; `design:accessibility-review` (the skill checks WCAG 2.1 AA, while we aim for 2.2 AA [research:design §5]); VectorLab `keyboard` and `colour-palette`.

### M8 Hardening, 0.3 migration, release (L) → `rc.N` → `1.0.0`

**Scope**
- The owner uses rc builds on R1, R2 and the server for at least one lecture week.
- Test campaigns: 48 hours of fuzzing; 1M property-test cases; mutation score of at least 80% on `model`, `core` and `sync`; 90-minute soak runs on every reference device; a failure-injection day.
- A full `/security-review`, and a licence audit (cargo-deny, the npm script, the model manifest).
- Full migration of the owner's 0.3 data, from the desktop and from the hub.
- Release identity: `io.github.sirjulss.paigares`, signed with the 0.3 key if it still exists (§8).
- Documents in German and English (`engineering:documentation`, `unslop`): user guide, home-server guide, privacy note, troubleshooting.
- Usability test 2 with five students.
- The full beauty matrix; camera latency and battery runs.
- `engineering:deploy-checklist`; a release dry run with rc tags.

**Exit:** §10.

## 2. Performance budgets

T is one frame at the display's refresh rate: 16.7 ms at 60 Hz, 11.1 ms at 90 Hz, 8.3 ms at 120 Hz.

What a gate does when a budget is missed:
- **PR:** the check fails.
- **Nightly:** it opens a `perf-regression` issue that blocks the next tag.
- **Milestone / release:** it blocks that exit or that tag.

| # | Metric | Budget | Measured automatically by | Gate |
|---|---|---|---|---|
| 1 | Ink, app's share: `event.timeStamp` → live segment drawn | p95 ≤ 4 ms, p99 ≤ 8 ms; no main-thread task > 8 ms while the pen is down | in-app ring buffer read by Playwright; real pen events via CDP `Input.dispatchMouseEvent` with `pointerType:"pen"` in Chromium, synthetic PointerEvents in WebKit; helper timestamps on Linux | PR (Chromium, WebKit); nightly (Android emulator) |
| 2 | First dot: pointerdown → painted | ≤ 2 frames | Event Timing `duration` (Chromium); rAF marks (WebKit) | PR; nightly |
| 3 | Pen tip to light on screen | p50 ≤ 2T + 7 ms and p95 ≤ 3T + 7 ms. That is 40/57 ms at 60 Hz, 29/40 ms at 90 Hz, 24/32 ms at 120 Hz. WebKit shells (macOS, Safari on iPad) get +1T | a 240-fps camera on a fixed rig, ≥ 30 strokes drawn at about 100 mm/s along a ruler. `tools/latency` tracks a marker on the pen tip and the end of the ink in each frame (lag = gap ÷ speed) and counts frames to the first ink pixel for taps | M1 exit and every release, on R1, R3, R5 |
| 4 | Frames while writing, scrolling and zooming in a 100-page notebook | p95 ≤ T; none > 50 ms while the pen is down; no frozen frame (> 700 ms) | rAF histogram and Long Animation Frames (Chromium); Perfetto FrameTimeline and `dumpsys gfxinfo` (Android) | PR (desktop); nightly (Android) |
| 5 | UI actions (switch tool, open a sheet, jump to a page) | input → next paint p95 ≤ 100 ms; handler ≤ 50 ms | Event Timing, `performance.measure` | PR |
| 6 | Cold start until the last page accepts ink | desktop ≤ 1 s; Android time to first frame (TTID) ≤ 1 s and time to full display (TTFD) ≤ 2 s on a 4 GB phone; web UI ≤ 2 s cold and ≤ 0.5 s warm over the tailnet | tracing span from `main` to JS `ready`; `am start -W`; `reportFullyDrawn`; Playwright navigation timing | nightly; release on devices |
| 7 | Open a 100-page notebook | first page writable ≤ 300 ms desktop, ≤ 700 ms Android; 10 vs 1,000 pages within 10% | fixed fixtures, `performance.measure` | PR (desktop); nightly (Android) |
| 8 | Memory | 4 GB Android: app plus renderer ≤ 350 MB (PSS) while editing, ≤ 150 MB in the background, ≤ 10% growth over a 90-minute soak, no low-memory kill even across a camera round trip. Tile cache ≤ 24 MB on phones, ≤ 48 MB on desktop. Desktop ≤ 500 MB (RSS) without models | `dumpsys meminfo` on both processes, `ApplicationExitInfo`; `/proc/<pid>/smaps_rollup` on Linux | nightly (emulator); release (R2, R4) |
| 9 | Local save | changed page durable ≤ 50 ms p95 after pen-up; `kill -9` loses at most the last stroke (100 of 100 runs) | tracing span; kill harness | PR |
| 10 | Recognition, from the end of the 1.5 s pen-up wait (which ends early when the pen starts a new line) to the typeset line | R7 with a CPU of ≥ 8 threads: p50 ≤ 2 s, p95 ≤ 4 s; with a GPU p50 ≤ 1 s; locally on R1: set in ADR-0004 (target p50 ≤ 3 s); a 30-line page ≤ 60 s on R7. Accuracy: text CER may rise ≤ 0.5 points and formula exact match may drop ≤ 1 point against the accepted model | spans per stage (wait, queue, encode, decode, render) while the golden set is replayed | nightly in the lab; PRs that change a model or prompt run it too |
| 11 | Sync | change on another device p95 ≤ 2 s direct, ≤ 5 s through a DERP relay; a 100-page notebook reaches a new device in ≤ 15 s at 50 Mbit/s; reconnect after 1 h offline with 500 strokes ≤ 3 s; no lost changes | three-device harness with `tc netem`; turmoil simulation | nightly |
| 12 | Energy | no rAF or timer wake-ups from 1 s after the last input; one hour of writing uses ≤ 15% more energy than a static page (AI off); local AI on Android ≤ 5% battery per 90-minute lecture | wake-up counter in a test build; RAPL on R1; Android Power Profiler or battery stats on R2/R3 | PR (idle); release |
| 13 | Search | p95 ≤ 100 ms desktop, ≤ 300 ms phone, over 2,000 pages | criterion benchmark; Playwright | nightly |
| 14 | Size | editor-path JS ≤ 150 KB gzipped (KaTeX, CodeMirror and pdf.js load lazily); arm64 APK ≤ 40 MB without models; desktop installer ≤ 30 MB; server image ≤ 120 MB | size-limit 14.3.0; artifact size check | PR |
| 15 | Export | typeset PDF of 30 pages ≤ 3 s desktop, ≤ 10 s on a 4 GB Android phone | benchmark | nightly |
| 16 | Server | ≤ 300 MB (RSS) without models, for a semester library and 3 users; models unloaded after 600 s idle; change log compacted after about 500 updates or 1 MB | soak run in the lab | nightly |

**Notes**
- **Rows 1–3** settle the conflict the critic found between the ink and quality briefs [critic §2]:
  - The budget follows each refresh rate, as the ink brief proposed (≤ 40 ms at 60 Hz, ≤ 25 ms at 120 Hz) [research:ink].
  - It is measured with a camera, as the quality brief proposed, because the WALT tool uses a finger-like probe that active pens don't trigger [critic].
  - The app's 4 ms share leaves room for digitizer, compositor and display [research:quality R1].
- **Row 10** measures from the end of the waiting period, as the critic asked. The 0.3 models read a line in a median 1.37 s on 4 slow vCPUs [research:quality §6], so 2 s is within reach on R7.
- **Rust hot paths** are also gated by instruction counts (Gungraun 0.20.1; more than +3% fails the PR). Wall-clock trends are tracked only in the lab, on pinned cores [research:quality R1, R7].
- **Row 14:** if M1 measures lower, the measured value plus 10% becomes the new ceiling. Ceilings rise only through an ADR.

## 3. Test strategy

### 3.1 Pyramid and suites

**Shares by count:**
- about 70% unit and property tests (a whole PR run takes ≤ 60 s of test time);
- 20% integration and golden tests;
- 8% browser end-to-end tests;
- 2% installed-app and device tests [research:quality R3].

Fuzzing, mutation testing, soak runs and failure injection run alongside the pyramid. **Baseline to beat:** 0.3 had 46 Rust tests, about 49 Node tests and one Ubuntu job. It had no property tests, fuzzing, performance gates or screenshot comparisons (`/home/user/kladde/.github/workflows/tests.yml:13-44`).

| Crate / package | Unit and property tests (PR) | Integration and golden tests (PR) | Nightly and weekly |
|---|---|---|---|
| `model` | codec round trip (proptest), quantisation bounds, UUIDv7 order within a session | decode fixtures from every released format version, forever | fuzzing; mutation testing |
| `ink` | 1€ filter; pressure curve; outline is closed with no NaN; hit test equals brute force; precise erase keeps all points it does not erase; 60% lasso rule; snap thresholds | insta snapshots of outlines for 50 recorded strokes; native and WASM outputs identical | Gungraun counts (these run on PRs too) |
| `layout` | thresholds relative to S; band splitting; table union-find; shape fits | 0.3's `tests/analysis.test.mjs` ported; synthetic pages → block trees (insta); diagram F1 | fuzzing (no panic, ≤ 100 ms for 2,000 strokes); F1 trend |
| `core` | Loro operations, undo, search tokenizer (umlauts, ae/oe/ue, typos), FSRS test vectors, clock offset | SQLite migrations; `kill -9` harness (100 runs); 0.3 importer on fixtures; backup and restore | soak with a 1,000-page library; mutation testing |
| `sync` | state machine, 256 cases | turmoil: partitions, duplicates, reordering, server restart; access-list matrix; resumed uploads | 100k cases nightly, 1M weekly; protocol fuzzing; netem with 3 devices |
| `recognize` | scheduler (priority, aging, cancel, dedupe, one job per CPU host); manifest SHA checks | replay of recorded llama-server answers; pinned prompt versions; parsing confidence | golden-set evaluation on R7; model comparisons |
| `export` | LaTeX and Typst escaping; document structure → every format | ~120 insta goldens; Typst compile in-process; every formula parses in KaTeX | pdfLaTeX and LuaLaTeX in the TeX Live container; PDF → PNG compare; escaper fuzzing |
| `api` | serde round trips; ts-rs 12.0.1 types up to date | one contract suite run against both the Tauri and the HTTP backend | – |
| `server` | handlers | route table: every route answers 401 without a token; WebSocket rooms; pairing; TeX sandbox; Docker smoke test (as in `/home/user/kladde/.github/workflows/apps.yml:154-166`) | 90-min soak; restart under load; backup verification |
| `app` (Rust, Kotlin) | plugin unit tests (Kotlin on the JVM) | tauri-driver smoke test (Linux, Windows); @wdio/tauri-service 1.5.1 (macOS) | Android emulator: start time, memory, FrameTimeline, `chrome://crash`, camera round trip, low-memory kill |
| `ui` | Vitest 5.1.2: stores; registry rules (visible-control budgets, no rare control visible, every gesture has a visible route); German/English key parity; theme contrast | Playwright 1.66.0 in Chromium and WebKit: core tasks with step counts, CDP pen events, budget rows 1, 2, 4, 5, 7, 9, 12; axe-core 4.14.1 (MPL-2.0, tests only, unmodified); screenshot subset | full screenshot matrix; Firefox; pseudo-locale |
| `xtask themes` | resolver; contrast gate: text 4.5:1, controls 3:1, every ink 4.5:1 on every paper and highlight | – | – |

Policies: line coverage is tracked but not gated (cargo-llvm-cov). A flaky test is quarantined within 24 h and must be fixed or replaced within 7 days.

### 3.2 Property-based sync tests

**State machine** (proptest 1.12.0 with turmoil 0.7.2, MIT): 2–5 devices, 1–3 users, one server.

**Operations:**
- strokes: add, erase, partial erase, transform, recolour;
- pages: add, delete, move;
- notebooks: move within the tree;
- typed text, recognition results and overrides;
- cards and reviews;
- access-list changes and device revocation.

**Faults:**
- messages dropped and retried, duplicated, or reordered;
- network partitions and heals;
- server restart from snapshot plus log;
- clock skew of ±1 h, and a clock jumping backwards;
- a process killed between two write steps.

**Volume:** 256 cases per PR, 100k nightly, 1M weekly. Failing seeds are committed to `proptest-regressions/`.

**Invariants:**
- **I1** Convergence: after full delivery, the canonical JSON export of every replica is byte-identical.
- **I2** Idempotence: applying an update twice equals applying it once.
- **I3** Commutativity: the delivery order of concurrent updates does not change the result.
- **I4** No ink lost: every stroke that was added and never deleted survives. A page comes back from the trash only through the rule "ink arrived after it was trashed".
- **I5** No duplicates: stroke ids are unique, also across two windows on one device and two browsers on the server. Page order is always a permutation of the live pages.
- **I6** The library tree stays acyclic, and after concurrent moves every notebook has exactly one parent.
- **I7** Logical clocks never go backwards. Wall-clock skew affects only which lecture an item lands in, never merge order.
- **I8** Updates from viewers, revoked devices or unauthorised users are never accepted and never reach another replica.
- **I9** A recognition result is shown as current only if its input hash equals the hash of the block's current strokes.
- **I10** Undo on device A never removes B's strokes.
- **I11** No flashcard review event is ever lost, and every card's state is the same function of its sorted events on every replica.
- **I12** A crash at any write step recovers to a consistent version with no partial stroke.
- **I13** A phone holding only part of the library never creates deletions for pages it never loaded.
- **I14** Every referenced file matches its BLAKE3 hash, and garbage collection never deletes a referenced file.

### 3.3 Fuzz targets

All run with cargo-fuzz 0.13.2, Linux only, in the lab.

| Target | Input | What must hold |
|---|---|---|
| `stroke_decode` | arbitrary bytes | no panic; a decode-then-encode round trip is stable |
| `page_update_import` | Loro update bytes | no panic; page invariants hold |
| `protocol_decode` | sync messages, batch ids, fragments up to 256 KB | no panic; the 10 s reassembly limit is respected |
| `apply_sequence` | structured operation sequences on N replicas | I1, I5, I6 |
| `blob_upload` | chunk boundaries, ranges, wrong hashes | file rejected or stored intact |
| `latex_escape` | hostile strings | output contains no `\write18`, `\input` or `\openout`; braces balanced; the compile terminates |
| `typst_escape` | hostile strings | no `#read`/`#import` escapes outside the virtual root |
| `analyze` | arbitrary strokes | no panic; ≤ 100 ms for 2,000 strokes |
| `model_output` | model text | the sanitised LaTeX parses in KaTeX or is marked broken |
| `ipc_command` | JSON from the webview | typed error, never a panic |
| `import_v03` | 0.3 notebook JSON | no panic; ids preserved |
| `photo_pipeline` | JPEG/PNG bytes | no panic and no memory blow-up (pixel limit enforced) |

Nightly: four targets for 20 minutes each, in rotation. Weekly: 8 hours over all targets. Release: 48 hours with no new crash. Minimised crashes join the corpus.

### 3.4 Golden tests
- **Export.** About 120 document fixtures cover every block type and escape case, snapshotted with insta 1.49.0 as LaTeX, Typst, Markdown and HTML.
  - Typst compiles them on every PR.
  - pdfLaTeX and LuaLaTeX compile them nightly in a TeX Live container; pages are rendered with `pdftoppm` and compared with at most 0.5% differing pixels.
  - Mermaid output is parsed nightly.
- **Recognition.** The private golden set (v0 from M0, v1 from M4) is stored as stroke data plus gold LaTeX and replayed through the real pipeline (layout → rasteriser → model) every night on R7.
  - PRs replay recorded model answers, which is deterministic and needs no model.
  - MathWriting (CC BY-NC-SA) is used only for private evaluation on R7. A CI check rejects its files anywhere in the repo.
- **Layout and ink.** Block trees for synthetic and recorded pages; outlines for recorded strokes; a rendered reference page compared between Chromium and WebKit.

### 3.5 Screenshot matrix
- **Screens:** about 26 by 1.0. Every state each screen can be in counts: empty, loading, error, offline.
- **Viewports (8):** 360×800, 412×915, 915×412, 800×1280, 1280×800 (touch), 1366×768 (touch), 1920×1080, and 884×1104 (an unfolded foldable, approximate). 0.3 had four (`/home/user/kladde/tools/beauty-shots.mjs:16-21`).
- **Themes:** house light and dark on every screen. Each of the 17 other variants on home and writing, at 412×915 and 800×1280.
- **Languages:** German everywhere. English and the 35%-longer pseudo-locale on 360×800 and 1280×800.
- **Volume:** about 560 images nightly. On PRs: the changed screens (found through `ui/screens.map.json`) at 412×915 and 1280×800 in house light and dark, compared with `toHaveScreenshot` inside the official Playwright container (at most 0.1% pixels may differ).
- **Baselines** change only in PRs labelled `ui-baseline`, with before/after images attached.

### 3.6 Device tests
- **At every milestone exit and release,** on R1–R5: camera latency, 10 minutes of writing with the palm resting, eraser end and buttons, finger mode, rotating mid-stroke, split screen (Android), offline → online, sync, camera round trip, a 1-hour battery run (release only), crash recovery.
- **Semi-automated** by `tools/devicecheck`: `adb` scripts on Android; on Linux, the helper's log, the latency route and `grim` screenshots.
- **Linux in the lab (unverified that this works):** pen replay through a virtual uinput tablet in GNOME and KDE VMs. If it does not work, the Linux pen stays a manual test on R1.

### 3.7 CI matrix

| Lane | Trigger | Runner | Contents | Limit |
|---|---|---|---|---|
| `pr-fast` | every PR and push to `main` | ubuntu-24.04 | fmt; clippy `-D warnings`; nextest 0.9.152 (unit and property, 256 cases); Vitest; key parity; contrast gate; cargo-deny 0.22.3 licence allowlist plus an npm licence script; `ui-ux-behaves:audit` ratchet; insta goldens and Typst compile; Gungraun; size-limit; `regression-proof` on `bug` PRs (§4) | 12 min |
| `pr-e2e` | every PR | ubuntu-24.04 | Playwright in Chromium and WebKit: core tasks, PR budget rows, axe, screenshot subset, step counts | 15 min |
| `desktop` | PRs touching Rust or `ui/` | windows-latest, macos-latest | build, unit tests, app smoke test | 20 min |
| `android` | PRs touching `app/`, `ink/` or input code | ubuntu-24.04 | debug build (arm64, x86_64), Kotlin unit tests. Emulator only if KVM works on hosted runners (unverified) | 25 min |
| lab nightly | 02:00 on R7 | lab container, pinned cores | measurements first (golden-set accuracy and latency, wall-clock benchmarks, Android emulator API 29 and latest: start time, FrameTimeline, memory, camera, renderer crash); then fuzz rotation, 100k property cases, mutation testing on changed files, 3-device netem sync, 90-min soak, full screenshot matrix, TeX compiles, Linux packages installed in Fedora and Arch containers | 4 h |
| lab weekly | Saturday | R7 | 8-hour fuzz campaign, 1M property cases, full mutation run on `model`, `core` and `sync`, model comparisons | 10 h |
| release | tag `v*` | hosted builders, then R7, then devices | signed builds, SBOM, provenance; 48-hour fuzz (started at rc), camera and battery runs, full beauty matrix | 1–2 days |

**The lab runs by pulling, not as a GitHub Actions runner.** GitHub warns that self-hosted runners "should almost never be used for public repositories", because any pull request could run code on them (github/docs `content/actions/reference/security/secure-use.md`, checked today). The lab therefore works like this:
1. A systemd timer on R7 fetches `main` only.
2. It runs `lab/nightly.sh` in a throwaway rootless container, with CPU quotas and no access to the production data volume.
3. It appends the metrics and renders the dashboard.
4. On a regression it files or updates a GitHub issue, using a fine-grained token with Issues: write that exists only on R7.

## 4. Bug hunting

**Weekly hunt: 90 minutes, run by agents; the owner reads a five-line summary.** The focus rotates over six weeks:

| Week | Focus | Attacks |
|---|---|---|
| 1 | Sync and data | offline edits on both sides; delete against edit; clock skew; two windows, two browsers; restore from backup; revoked device |
| 2 | Pen and input | resting palm; eraser end; barrel button; two fingers mid-stroke; rotating mid-stroke; split screen; finger-mode switch; helper on GNOME and KDE |
| 3 | Recognition and export | hostile handwriting; empty or huge crops; LaTeX and Typst injection; missing or corrupt model; queue starvation; stale results (I9) |
| 4 | Resources | 1,000-page notebook; full disk; low memory; camera on a 4 GB phone; huge PDF; slow storage; battery saver |
| 5 | Server and web | Firefox and WebKit; expired session; Tailscale down; DERP relay; server restart mid-sync; image upgrade; backup and restore |
| 6 | States, language, access | every container's loading, empty, error and offline state; German and pseudo-locale overflow; keyboard only; screen reader; reduced motion |

**Each session:**
1. 15 minutes: triage the crash folder and the performance dashboard.
2. 45 minutes: an adversary agent gets the week's diff, the invariants (§3.2) and the focus area. It must produce failing tests, not opinions.
3. 30 minutes: triage each finding by severity, owner and milestone.

**Severity:**
- **P0:** data loss, or a crash on the pen path. Stop the line.
- **P1:** a crash elsewhere, a lost renderer, a wrong merge, or a security bug. Fix within the week.
- **P2:** a functional bug. Fix within the milestone.
- **P3:** a cosmetic issue. Goes to the beauty backlog.

**Regression test before every fix.**
- A PR for a `bug` issue must contain a test that fails on the merge base and passes on its own head.
- The `regression-proof` job checks this by running the PR's new or changed Rust and Vitest tests against the base build.
- Bugs that only Playwright can reproduce attach a link to the failing run instead.
- Minimised crash inputs join the fuzz corpus; failing property-test seeds are committed.

**Crash-folder triage.**
- Apps write `crashes/crash-<ts>.json`: version, OS and the last 200 tracing events, never note content. Native crashes also get a minidump from crash-handler 0.8.1 and minidumper 0.11.0 [research:quality R5].
- On Android, every start reads `getHistoricalProcessExitReasons`.
- Users can choose to send reports to their own server, which groups them by stack hash.
- Each night the lab pulls the owner's own Diagnostics and keeps one `crash` issue per stack hash.

**Adversarial review at the end of each milestone.** Fresh agents see only the milestone diff, the ADRs and the invariants:
- `/code-review max`, the costliest level; this plan, and the repo's `CLAUDE.md`, explicitly request it for this step;
- `/security-review`;
- a red-team agent that must write at least five failing property, fuzz or end-to-end tests, or explain why it could not.

Open findings block the milestone until they are fixed or the owner accepts them.

**Monthly failure-injection day (first week of the month).** Expected outcome every time: no data loss, a visible state, and recovery. Results go to `docs/failure-days/YYYY-MM.md`.
- **Process and disk:** `kill -9` during save, sync and migration; a full disk; a corrupted SQLite page; a truncated file.
- **Network and time:** partitions; 10% packet loss; clock jumps (faketime); a server restart during WebSocket traffic.
- **Models and export:** a corrupt model file; a TeX or Typst timeout.
- **Android:** `am kill`; `chrome://crash`; airplane mode during a photo upload.

The same day covers the dependency and licence audit (`engineering:tech-debt`) and a review of the mutation-testing report.

## 5. Beauty and practicality round

**When**
- **On every UI PR:** the automatic checks and the pixel diff. A PR labelled `ui` also gets a non-blocking mini round with one rater.
- **At every milestone end:** every screen the milestone added or changed, plus five unchanged screens as a regression sample. Blocking.
- **Before every release tag:** the full matrix (§3.5) and the hands-on checklist. Blocking.

**Inputs**
- **Screenshots:** `tools/beauty-shots` v2, ported from `/home/user/kladde/tools/beauty-shots.mjs`, takes the screenshots from the web build.
- **`metrics.json`:**
  - visible controls, each with its registry frequency;
  - targets under 48 px (touch) or 32 px (mouse); spacing under 8 px;
  - overflow; text under 12 px; font sizes per screen and per bar; colours; corner radii;
  - the share of the screen showing the page;
  - contrast computed from the tokens;
  - step counts from scripted tasks, run once more with touch only;
  - console errors.
- **App-only states** come from real devices during the owner's device session: `adb exec-out screencap` (edge-to-edge insets, S Pen hover, camera crop, model download) and `grim` on niri (Linux helper states).
- **Anchors:** two frozen screenshots rated 9 and 5, chosen in M1.

**Automatic checks.** Any failure caps Praktikabilität at 7 [research:ux, checks 1–8, adjusted by critic]:
- **Controls:** at most 8/12/12 controls visible on phone/tablet/desktop; no "rare" control permanently visible; no action with two visible routes on one screen.
- **Touch:** targets of 48 px with 8 px spacing.
- **Phone reach:** every control used every minute sits in the bottom 40% of the screen; nothing draggable in the back-gesture zones.
- **Step budgets:**

  | Task | Max steps |
  |---|---|
  | Switch pen | 1 |
  | Change colour | 2 |
  | Undo | 1 |
  | Erase | 0–1 |
  | New notebook | 2 |
  | Insert a diagram | 2 |
  | Go to a page | 2 |
  | Search | 2 + typing |
  | Correct a reading | 2 + typing |
  | Export | 3 |
  | Pair a device | 4 |
  | Photo from the lecture screen | 4 |

- **Fingers only:** every core task can be done with touch alone.
- **Page share:** ≥ 80% on phones, ≥ 88% on tablets, ≥ 90% on desktop with TeX hidden.
- **Visual consistency:** at most 3 font sizes per screen and 2 per bar; no text under 12 px; one icon family; at most 2 corner radii per screen.
- **Contrast:** text 4.5:1, controls 3:1, ink 4.5:1.
- **Motion:** no animation longer than 300 ms; ink, pan and zoom are never animated; reduced motion is respected.
- **Robustness:** no overflow, no console errors, every state captured.

**Rating**
- **Setup.** For each screen group (one screen across its viewports), two independent rater agents run `schoenheitsbewerter` v2 in fresh contexts. They get only the screenshots, the metrics, the anchors and a one-line change note; the 0.3 skill already keeps the builder's opinion out (`/home/user/kladde/.claude/skills/schoenheit/SKILL.md:13-15`).
- **Changes from 0.3.** v2 uses budgets of 8/12/12 instead of 8/14/18 (`/home/user/kladde/.claude/agents/schoenheitsbewerter.md:32-33`), 48 px instead of 44 px, and adds the pass gate the 0.3 skill lacked [critic §1].
- **Order.** The rater first answers "Ist zu viel auf dem Bildschirm?". Then, for each control, it asks the owner's questions:
  - Is it used often enough to earn its place?
  - Could it be combined with another control?
  - Is it in the right place?
  - Can a finger hit it?
  - Would a newcomer guess what it does?
  - Will it crowd the screen as features grow?

**Pass rule.**
- For every screen × viewport, in house light and dark, each of Minimalism, Gesamtwirkung and Praktikabilität must be at least 9. The score is the lower of the two raters'.
- The answer to "zu viel?" must be Nein.
- All automatic checks pass, and no metric may be worse than at the last pass.
- The other themes must pass on home and writing.

**Loop.**
1. Fix the five changes with the most effect for the least effort, within the design system (`ui-design-review:ui-polish`).
2. Take new screenshots and rate again.
3. Repeat at most three times.

If a screen is still below 9 after the third loop, it is **blocked**: the milestone cannot close, and no screen that depends on it starts, until the owner decides. The options are to accept it with a written exception and an issue, to cut the feature, or to redesign it. This is stricter than [research:ux]'s "the rest goes to the owner", as [critic] asks.

**Keeping the raters calibrated**
- Keep the lower of the two scores. If they differ by more than 2, a third rater runs.
- Every round starts by re-rating the anchors. If a rater gives the 9-anchor less than 8.5 or the 5-anchor more than 6, its results are discarded and it is re-run in a fresh context.
- Every report prints the hash of the rubric it used.
- A score that rises by 2 or more without a pixel change of at least 1% or a metric change is re-rated.
- Once a month the owner rates 10 random screens blind. If the owner and the raters differ by 2 or more on 3 or more screens, the rubric or the anchors are revised, and the change is logged.

**What screenshots can't judge** [critic §1]
- At every milestone end and release, the owner runs a hands-on checklist on R1–R3 and R5: latency feel, palm rejection, pen buttons, finger mode, offline, sync, camera.
- Each item is pass or fail. A fail blocks, just like a score below 9.
- Five students test the app at M3 and M8 (targets: SUS ≥ 80, SEQ ≥ 6/7).

## 6. Skill map

| Step | Installed skills | Output |
|---|---|---|
| Milestone planning | `system-design-skills:requirements-scoping`, `engineering:testing-strategy`, `design:user-research` (M0, M3, M8), `design:research-synthesis` | scope, test plan, "not now" list |
| ADRs and architecture | `engineering:architecture`, `engineering:system-design`, `system-design-skills:design` with `consistency-coordination`, `data-storage`, `blob-store`, `api-design`, `sequencer`, `task-scheduling`, `caching`, `distributed-search`, `resilience-failure`, `back-of-the-envelope`, `scaling-evolution`, `observability`, `architecture-diagram` | ADR with numbers and a diagram |
| Before designing a screen | `vectorlab-ux-skills:page-patterns`, `surfaces`; `ui-ux-behaves:ui-ux` with the matching `ui-ux-active/-passive/-dialog/-form/-table/-tabs/-date/-chart`; `ui-design-review:ui-compare`; `frontend-design:frontend-design`; `design:design-system`; `design:ux-copy`, VectorLab `labels`, `verbs`, `errors`; `unslop:unslop` (German and English); `design:design-handoff` | `docs/screens/<id>.md`: pattern, job, states, registry actions with frequency, acceptance criteria, German/English copy |
| An open design question | three concepts → `design:design-critique` → recommendation | chosen concept |
| Building | VectorLab `typography`, `spacing`, `colour-palette`, `icon-buttons`, `keyboard`, `defaults`, `forms`, `motion`, `transitions`, `reduced-motion`, `empty-states`, `loaders`, `viewports`; `run` | screen |
| After building a screen | project skill `schoenheit` v2 with 2× `schoenheitsbewerter`; `ui-design-review:ui-review`; `ui-ux-behaves:review`, `:walkthrough` (core tasks), `:copy-check`; `design:accessibility-review`; `vectorlab-ux-skills:ux-audit`, `anti-slop` | ratings, findings, acceptance criteria |
| Fix loop | `ui-design-review:ui-polish`; `design:design-system` (audit for hard-coded values); `ui-ux-behaves:audit` as a CI ratchet (`ui-ux-audit.json`, baseline 0: no `confirm(`/`alert(`/`prompt(`, which 0.3 used four times [research:current §3]; no "Are you sure"/"Sind Sie sicher", no "OK" buttons, no `innerHTML`, no hex colours outside `themes/`, no font size under 12 px) | counts can only fall |
| Code review | `/code-review` (`high` for ink, model, core, sync, server; `medium` otherwise; `max` at milestone end); `engineering:code-review` (performance checklist); `/simplify` before a milestone closes | review |
| Security | `/security-review` on PRs touching the server, auth, sync, IPC, importers, TeX/Typst or the photo pipeline; the full surface at M8 | findings |
| Bugs and debt | `engineering:debug`; `engineering:testing-strategy`; `engineering:tech-debt` (monthly) | failing-first test plus fix |
| Performance dashboards | `dataviz`, `system-design-skills:observability`, `ui-ux-behaves:ui-ux-chart` | lab dashboard, per-PR delta comments, release report |
| Copy and docs | `design:ux-copy`, VectorLab voice skills, `unslop:unslop`, `ui-ux-behaves:copy-check`, `engineering:documentation` | strings, guides, notes |
| Release | `engineering:deploy-checklist`, `/security-review`, `unslop:unslop` | checklist, release notes |

**Recurring multi-agent workflows**

| Workflow | Agents (fresh contexts) | Cadence |
|---|---|---|
| PR review | the builder never reviews its own PR: one reviewer runs `/code-review`, plus `/security-review` when paths match | every PR |
| Screen spec | a designer agent writes the spec; for open questions, three concepts and a critique | before each new screen |
| Beauty round | a shooter, two raters per screen group (run in parallel), a fixer | every milestone end and release; mini round on `ui` PRs |
| Bug hunt | a triager, an adversary, a fixer | weekly, 90 minutes |
| Adversarial milestone review | three agents (`/code-review max`, `/security-review`, red team) | every milestone end |
| Failure-injection day, debt and licence audit | 1–2 agents plus the lab | monthly |
| Model comparison | one agent plus the lab | whenever a new candidate model appears |

The new repo's `CLAUDE.md` writes down these rules: no screen PR without a spec and a beauty round, a regression test before every fix, budgets as gates, and the explicit permission to use `/code-review max` at milestone ends.

## 7. Release and distribution

| Item | Decision |
|---|---|
| **Versions** | SemVer; one version for apps, server and image. Pre-releases: `alpha.N` for M1–M4, `beta.N` for M5–M7, `rc.N` for M8. Data formats carry their own versions: a codec version byte, a schema version in each Loro document, SQLite `user_version`. `/hello` reports `protocol` and `min_client`; the server accepts protocol N and N−1. Migrations only go forward, with a `VACUUM INTO` backup taken first, and are tested on fixtures from every release |
| **Android `versionCode`** | Set explicitly from the tag (`bundle > android > versionCode`, at most 2,100,000,000; Tauri's default is major·10⁶ + minor·10³ + patch, so 0.3.0 was 3000; checked in tauri-utils `config.rs` today): code = ((MAJOR·100 + MINOR)·100 + PATCH)·1000 + S, with S = 100+n for alpha.n, 300+n for beta.n, 500+n for rc.n and 900 for the final release. 1.0.0-alpha.1 → 10,000,101; 1.0.0 → 10,000,900 |
| **Android signing** | Keystore secrets only in the `release` environment, which needs the owner's approval. Same mechanism as 0.3 (`/home/user/kladde/.github/workflows/apps.yml:100-121`). One key for all future versions, kept in the owner's password manager and in an offline backup. If 0.3's key from `tools/android-key.sh` exists, reuse it, so that 1.0 installs over 0.3 |
| **Artifacts** | AppImage, deb, rpm (x86_64); MSI and NSIS (x64); unsigned universal DMG (opened with right-click → Open, as in 0.3); APKs for arm64 and universal; `SHA256SUMS`; a CycloneDX SBOM made with syft (Apache-2.0); provenance through `actions/attest-build-provenance` |
| **Flow** | The agent opens a release PR (version bump, changelog). The owner merges it and pushes the tag (or creates it in the Releases UI). `release.yml` builds everything, waits for approval in `release`, signs, and publishes a draft release. The owner publishes it, and the publish event pushes the images |
| **Docker tags** | `ghcr.io/sirjulss/paigares:1.0.0`, `:1.0`, `:1`, and `:latest` for final releases only. Pre-releases get `:1.0.0-beta.2`; nightly builds of `main` get `:edge` and `:sha-<short>`. Images are multi-arch and signed with cosign (keyless, no secret needed). Compose pins `:1.0`; the llama.cpp image is pinned by digest; the optional `paigares-latex:<texlive-year>.<n>` image ships the TeX Live licences and a source offer. 0.3 builds its image locally (`/home/user/kladde/compose.yaml:9-10`), so `:latest` never surprises a 0.3 server |
| **Update notices** | The server checks GitHub Releases once a day (`UPDATE_CHECK=off` disables it) and reports through `/hello`. Devices without a server check at most daily, with a switch in Settings. A notice is a dot on Settings plus a "Version X available · What's new" row, never a popup; nothing installs automatically. A client too old for the server pauses sync and shows a quiet banner "Update Paigares to keep syncing" |
| **Changelog** | Keep a Changelog format. Every user-visible PR adds a line under "Unreleased"; CI enforces this unless the PR carries `no-changelog`. Release notes come from that section, in German and English, with an `unslop` pass. The in-app "What's new" shows the top 5 entries |
| **Rollback** | Docker: go back to the previous tag and `paigares restore`. Android cannot downgrade, so the documented path is uninstall and sync again. `deploy-checklist` lists the triggers: any data loss, crash-free sessions under 99.5% during the rc weeks, or a missed release budget |
| **Later (1.x)** | F-Droid, Flathub, AUR, Windows signing through an open-source signing service; Play Store if the owner wants it |

## 8. New repository

**Owner steps, in this order** (the agent environment cannot create repos, push tags or set secrets):
1. **Rename** SirJulss/Paigares → `Paigares-0.3` (Settings → General).
2. **Point every 0.3 clone at the new name** before creating the new repo. That means the convertible, the home server and the agent workspace `/home/user/kladde`, whose `origin` is still `SirJulss/Paigares.git`. Run `git remote set-url origin https://github.com/SirJulss/Paigares-0.3.git` in each.
3. **Optionally, add a notice to 0.3.** A one-line README notice pointing to 1.0, and fixed clone URLs in `README.md:77`, `docs/home-server.md:22` and `Cargo.toml:11`. Archive Paigares-0.3 only after 1.0 ships, since it is still the testbed.
4. **Create** `SirJulss/Paigares`: public (free hosted CI on all three operating systems), empty with no README or licence, default branch `main`.
5. **Actions settings:**
   - read-only workflow permissions;
   - "Require approval for all external contributors";
   - allow only GitHub-made actions, verified creators and a named list: `dtolnay/rust-toolchain`, `Swatinem/rust-cache`, `softprops/action-gh-release`, `docker/*`, `sigstore/cosign-installer`, `taiki-e/install-action`.
6. **Rulesets:**
   - on `main`: PR required; checks `pr-fast`, `pr-e2e`, `desktop` required; no force pushes; linear history;
   - on tags `v*`: only the owner may create, move or delete them.
7. **Environment `release`** with the owner as required reviewer. Add its secrets with `gh secret set NAME --env release`: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`.
8. **Security:** turn on Dependabot alerts and updates, secret scanning with push protection, and private vulnerability reporting.
9. **GHCR.**
   - If `ghcr.io/sirjulss/paigares` already exists, add the new repo with Write under the package's Manage Actions access. Workflows need explicit access to a package (github/docs, checked today). The local 0.3 clone has no tags, so the package probably does not exist.
   - After the first publish, set the package to public: packages inherit access from their repo, but not its visibility.
10. **Lab on R7:** a `paigares-lab` user or VM with Podman and KVM, the units from `lab/`, a fine-grained token (Issues: write, Metadata: read) stored only there, and a read-only deploy key for the private golden repo.
11. **Private repo `SirJulss/paigares-golden`** for the handwriting samples, which are personal data.
12. **Tailscale admin:** turn on MagicDNS and HTTPS certificates, and use ACLs so only the owner's devices, and later invited users, reach the server. Note that certificate names appear in public Certificate Transparency logs [research:sync].
13. **Record the reference devices** in `docs/devices.md` (§9).

**What the agent scaffolds in M0:**
- **Rust workspace:** Rust 1.92 or newer (Typst and krilla need it [research:stack]), edition 2024, crates `model`, `ink`, `layout`, `core`, `sync`, `recognize`, `export`, `api`, `server`, `app`.
- **`ui/`:** Svelte 5, TypeScript, Vite.
- **`themes/`** with the licence and source of each palette, and **`xtask`** (theme resolver, contrast gate, golden runner).
- **`tools/`:** latency, beauty-shots v2, synth, devicecheck. **`lab/`.**
- **`docs/`:** `adr/`, `screens/`, `budgets.md`, `devices.md`, `process.md`.
- **`.github/`:** the four workflows plus `release.yml`, templates (bug reports ask for the crash file; the PR checklist covers budgets, beauty, tests and changelog), CODEOWNERS, `labels.yml`, `dependabot.yml`.
- **Process files:**
  - `.claude/skills/schoenheit` v2 and `.claude/agents/schoenheitsbewerter.md` v2;
  - `CLAUDE.md`;
  - `.ux-profile.md`: house look; a ban list (glass effects, gradients, emoji icons, all-caps labels, shadows above 0.08 alpha); WCAG 2.2 AA; 48 px touch / 32 px mouse; plain voice; the editor recorded as the Detail pattern with view modes;
  - `ui-ux-audit.json` and `ui-ux-baseline.json`.
- **Repo files:** `deny.toml`, LICENSE (MIT), generated THIRD_PARTY_NOTICES, CHANGELOG, SECURITY, README (German and English), `compose.yaml` with profiles `ai` and `latex`, Dockerfile.

**What the rename and the new repo change:**
- **The old URL stops redirecting.** Once a new repo takes the old name, redirects to Paigares-0.3 break (github/docs "Renaming a repository", checked today). Old clones, bookmarks and the 0.3 clone instructions then reach the 1.0 repo, and a push from an unconverted 0.3 clone would land 0.3 history in it. That is why step 2 comes before step 4.
- **History stays behind.** Stars, issues and releases stay with Paigares-0.3; the new repo starts at zero.
- **Secrets and packages don't move.** The new repo needs the keystore secrets again. 0.3's workflow would now publish to `ghcr.io/sirjulss/paigares-0.3`, because it derives the image name from `github.repository` (`apps.yml:171`).
- **App identity is kept on purpose.**
  - 1.0 keeps `io.github.sirjulss.paigares` (`tauri.conf.json:5`). With the same key it installs over 0.3, and the importer reads 0.3's local data.
  - Alphas and betas use `io.github.sirjulss.paigares.dev`, so 0.3 stays usable next to them.
  - 1.0 never writes to `~/Paigares`.
- **Servers run side by side until M8.** The 0.3 hub and the 1.0 server use different tailnet names (`paigares` and `paigares-next`). 1.0 listens on a Unix socket behind `tailscale serve`. Its optional TCP port is not 8765, which AnkiConnect and 0.3 use [research:stem E]; the exact port is fixed in ADR-0006.

## 9. Reference devices

| Id | Device | Role | Tests | Status |
|---|---|---|---|---|
| R1 | Owner's Linux convertible, CachyOS + niri on Wayland; Fedora GNOME and KDE from live USB | main writing device; local recognition in mode (b) | camera latency, GTK helper, 90-min replay, RAPL energy, local recognition budget | model, CPU/GPU, panel refresh rate and pen type to be recorded in M0 |
| R2 | Owner's Android phone | reading, search, flashcards, board photo, small corrections | start time, memory, camera round trip, finger-only tasks, battery | model to be recorded |
| R3 | Android tablet with an active pen (S Pen or USI) | writing on Android | camera latency at its refresh rate, S Pen button, palm rejection, edge gestures | if the owner has none, borrow one for S2, the M1 exit and the release; otherwise Android writing is "best effort" in the 1.0 notes |
| R4 | 4 GB Android: emulator profiles at API 29 and the latest API, 4 GB RAM; a physical 4 GB phone if one is at hand | memory budget, low-memory kills, renderer loss | nightly emulator suite | needs KVM on R7 (unverified) |
| R5 | Windows device with a pen (Windows Ink) | WebView2 with Delegated Ink Trail | camera latency, pen buttons, forced colours | if none: CI build and smoke test only; pen marked "best effort" |
| R6 | macOS | build and mouse smoke test | `macos-latest` in CI with WebdriverIO | no pen in 1.0; unsigned |
| R7 | Owner's home server | sync server, mode (a) worker, lab | recognition budget (≥ 8 threads assumed), soak runs, emulators | CPU, RAM, GPU and KVM to be recorded; with fewer than 8 threads, row 10 needs a GPU or R1 as the worker (ADR-0004) |
| R8 | iPad with Apple Pencil, through the web UI | browser target | pen in Safari | if none: Playwright WebKit as a stand-in |

The web UI runs nightly in Chromium, Firefox and WebKit.

## 10. Definition of done for 1.0

**Features**
- Everything in M1–M7 works on Linux, Windows, Android phones and tablets, macOS (mouse) and the web UI.
- Both server modes and all four "Read handwriting" settings work, and switching between them migrates nothing.
- The owner's complete 0.3 data is imported with stroke counts and ids verified, and 0.3 is left untouched.

**Budgets**
- Every row in §2 meets its gate on the reference devices; release-gate rows were measured within 7 days before the tag.

**Beauty and usability**
- Every screen × viewport, in house light and dark, scores at least 9 on all three scales, with "zu viel" = Nein.
- Every theme passes on home and writing.
- No exception is open without the owner's written sign-off.
- Five students: SUS ≥ 80, and SEQ ≥ 6/7 on every core task.
- The owner used the rc for at least one lecture week with no data loss.

**Tests**
- 1M property-test cases pass, and the 48-hour fuzz campaign finds no new crash.
- Mutation score is at least 80% on `model`, `core` and `sync`.
- The golden-set gates pass.
- No test has been quarantined for more than 7 days.

**Bugs**
- No open P0 or P1 bugs.
- Crash-free sessions are at least 99.5% on the owner's devices during the rc weeks.

**Security**
- `/security-review` of the whole surface has no open high findings.
- The route table shows every endpoint requires authentication.
- The CSP is strict, the TeX and Typst sandbox tests pass, and no app contains an HTTP server.

**Licences**
- cargo-deny and the npm licence script are clean, and THIRD_PARTY_NOTICES is complete.
- No bundled model was trained on non-commercial data, and the MathWriting check is clean.

**Data safety**
- Backup → restore → verify passes on the server.
- "Download everything" (handwriting PDF, `.tex`, JSON) and restoring an older page version both work.

**Documentation**
- User guide, home-server guide, privacy note and troubleshooting exist in German and English.
- The ADRs and the CHANGELOG are current.

**Release**
- The APK is signed with the key future versions will use; checksums, SBOM and provenance are published, and the images are signed.
- The update notice works from rc to final.
- The release notes are in German and English.
- The owner signs off.
