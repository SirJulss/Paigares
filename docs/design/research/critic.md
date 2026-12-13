# Completeness critique of the Paigares rebuild briefs

**Method.** I read all ten briefs and re-checked the claims that decide the architecture. This run had no web searches left, so I fetched primary sources directly and read local code. ✔ marks a claim I re-checked myself, with its source. `depts.washington.edu` is blocked from this session and would have to be allowed, so the $Q licence is still unverified.

## Findings

### 1. Which owner requirements are covered, and what is missing

| Requirement | Coverage | What is missing |
|---|---|---|
| Plan everything up front | Partial | There is no combined phase plan. Seven items can only be settled by measuring: Linux pen input, Android latency, Loro memory, the PDF engine, the models, AI on the phone, and transcription. Planning up front therefore needs a short, fixed-length test phase (spikes) with written exit criteria. The list of things not to build is scattered across extras ("never") and lecture ("leave out"). |
| Use the installed UI skills repeatedly | **Weak** | Only design and ux name any skills, and nothing ties a skill to a phase or gate. Relevant skills that no brief uses: `vectorlab-ux-skills:page-patterns`, `ui-ux-behaves:ui-ux-passive`/`-active`/`-dialog`, `ui-design-review:compare`/`polish`, `design:design-system`, `design:ux-copy`, `ui-ux-behaves:audit`, `vectorlab-ux-skills:ux-audit`, `dataviz`. |
| Architecture planned from the start | Strong, but split | stack and sync agree on Loro and the crate layout. current and extras still build on the existing op log. Two questions are open: which PDF engine, and whether llama.cpp runs in-process or as a separate server. |
| Research what everyone wants | Partial | The secondary evidence is good (competitors). Missing: interviews or tests with students, a German or English interface, how the apps are distributed (Play Store, F-Droid, sideloading), and how app updates reach users. |
| Beauty/practicality rounds that only proceed at 9/10 | Partial | ux defines the checks and scores. But it ends with "after three loops, whatever is left goes to the owner", which is softer than the owner's rule. The existing `schoenheit` skill only reports and has no pass gate (`/home/user/kladde/.claude/skills/schoenheit/SKILL.md`). Screenshots cannot judge how the ink feels. |
| Performance and bug hunting | Strong | quality and current cover it, but the budgets conflict (§2) and no reference devices are fixed. |
| Minimal, unified design | Strong | design and ux. |
| Lecture content | Strong for each part | No brief describes a complete flow for the main content types (draw → recognise → correct → export) with a step limit. Over 35 content types threaten the minimal goal unless they are filtered by course. |
| Every button questioned | Strong | ux's central action list and step counts cover it. Conflicts remain (§2). |
| Themes | Strong | Missing: colours for code syntax highlighting, and per-theme colours for diagrams and rendered maths (KaTeX). |
| Server does everything, or AI on each device | The architecture is strong; the edge cases are weak | Three cases are uncovered: a student with only an Android tablet in mode (b), since AI on the phone is unmeasured and 7–24 % battery per lecture is only an estimate; iPad use through the web without offline support; and the download experience for 1–5.3 GB of models per device. |

### 2. Where the briefs contradict each other

| Topic | Positions | Better supported |
|---|---|---|
| Pen data on Linux and macOS | ink: the WebKitGTK and WKWebView system webviews pass no pen type, pressure or eraser. stack, quality and ADR-0001 call it unverified or say "all four deliver pressure". | **ink.** ✔ WebKitGTK builds every mouse event with `mousePointerEventType()` and `force = 0` ([WebEventFactory.cpp](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/Shared/gtk/WebEventFactory.cpp)). |
| S Pen side button | ux: it reaches the webview as button 2, so it can erase and open a round menu at the pen tip. ink: it arrives as the main button. | **ink.** ✔ Chromium maps `BUTTON_STYLUS_PRIMARY` to `kLeft` ([blink_event_util.cc](https://github.com/chromium/chromium/blob/main/ui/events/blink/blink_event_util.cc)). So today's side-button erase (`/home/user/kladde/static/js/sheet.js:686`) probably never fires on Android. Confirm on a device. |
| Low-latency ink path | quality: combine the OS ink trail with a `desynchronized` canvas and prediction. ink: don't combine them. | **ink.** ✔ The explainer lists working alongside a desynchronized canvas as a non-goal and says apps "should no longer perform prediction" ([WICG](https://github.com/WICG/ink-enhancement)). |
| Pen-to-screen budget | quality: median ≤ 30 ms. ink: ≤ 40 ms at 60 Hz, and estimates 33–66 ms for a plain canvas. ink suggests measuring with WALT. | **ink's budget**, set per screen refresh rate; 30 ms is less than two frames at 60 Hz. **quality's measuring method**: ✔ WALT uses "a finger-like probe" ([README](https://github.com/google/walt)), so measure pens with a camera. |
| Recognition latency | quality: a line is typeset within 2 s of lifting the pen (median). But recognition waits 1.5–3 s and sync waits ~2 s before even starting, and reading one line takes a measured median of 1.37 s. | These cannot both hold. Either measure the budget from the end of the waiting period, or shorten the wait (the current code waits 700 ms). |
| Sync engine | stack and sync: Loro. current and extras: extend the existing op log. | **Loro.** Today, when two devices reorder pages at once, one reorder is lost. Typed text, the folder tree and page history also need proper merge types. Port the existing sync tests as randomised property tests. |
| PDF engine | stem: Typst built in, TeX optional. stack: Tectonic (XeTeX only) on desktop and server, a Typst draft on Android. lecture: many TeX packages, some needing LuaLaTeX. | Open; see decision 5. |
| Formula model | recognition, lecture and current: keep Uni-MuMER. stem and recognition also say never to ship weights trained on MathWriting. | **These briefs contradict themselves.** ✔ Uni-MuMER's training set includes `mathwriting_train`, `mathwriting_symbols` and `hme100k_train` ([dataset card](https://huggingface.co/datasets/phxember/Uni-MuMER-Data), which itself says "MIT"). The model card still says Apache-2.0 ([card](https://huggingface.co/phxember/Uni-MuMER-Qwen3-VL-2B)). MathWriting is CC BY-NC-SA 4.0. |
| Model workers | sync: separate queues for text and formulas, 2–4 parallel slots. quality: the two models computing at once on the same 4 CPU cores caused 90th-percentile times of 6–15 s. | **Both**, if a CPU-only host runs one job at a time across all models and only GPUs get parallel slots. |
| Correcting a reading | lecture, extras, competitors: a type chip in the page margin is the main control. ux: remove the margin chips because the screen is crowded. | **A mix of both.** No permanent chips. Blocks with low confidence get a quiet dot. The chip appears when a block is tapped in the typeset (TeX) view or lassoed. Marks are set with the lasso or a hand-drawn margin symbol (lecture). |
| Toolbar | Current rater: at most 8 controls on phone, 14 on tablet, 18 on desktop, explicitly "a rule of thumb, not a law" (`/home/user/kladde/.claude/agents/schoenheitsbewerter.md`). ux: 8/12/12. competitors: 7 tools + 3 presets, with zoom window and ruler "never in a menu". | **ux's limits**, plus slots where users can pin the zoom window or ruler. The competitor evidence is about anger when tools users already had were *moved*, not about where to place them first. |
| Ink contrast | ux: ink ≥ 3:1 against the paper. design: ≥ 4.5:1, with a checked colour set whose worst case is 4.74. | **design.** |
| Web UI in mode (b) | ux and current: read-only. sync and stack: editable; the browser is just another participant. | **sync and stack.** The modes are settings, not separate code. |
| Tags | competitors: tags and smart collections (P1). extras: tags later, smart collections never. lecture: marks plus filters by block type (P0). | **lecture.** Filters by block type ("all definitions in course X") already are smart collections; free-form tags can come later. |

Smaller conflicts, with the better-supported side first:
- **Solarized:** ship it later, labelled "adjusted for contrast" (design), not in v1 (ux). Its body text reaches only 3.64:1.
- **Encryption:** no end-to-end encryption in v1 (sync), rather than encrypted relaying in mode (b) (competitors).
- **Summary sheets:** built only from blocks the student pins (stem), not filled automatically (extras).
- **Touch targets:** 48 px on touch screens (quality, lecture), not 44 px.
- **Code editor:** CodeMirror 6 (stack), loaded only when needed, which also meets extras' "no heavy editor".
- **Audio:** in v1 (competitors, extras) rather than P2 (lecture). All briefs agree that timestamps belong in the first data model.

### 3. Claims to check before committing

| Claim | Status | Action |
|---|---|---|
| Uni-MuMER is Apache-2.0 | ✔ Trained on non-commercial data (above). HME100K's licence is unverified. | Never bundle it or mirror it publicly. Offer it as an opt-in download with a licence notice. |
| Linux pen input via a GTK3 helper | An idea only. Merged motion events, coordinate mapping and channel latency are unverified. | Spike first. Fallbacks: Chromium `--app` with a secret that changes at every launch, or Tauri 3's Chromium runtime (alpha). |
| Android webview: `desynchronized` canvas honoured, OS ink trail effective | Unverified | Camera test on the owner's tablet. |
| Android webview renderer crash | ✔ wry 0.58.2's Kotlin code has no `onRenderProcessGone` (`/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wry-0.58.2/src/android/kotlin/`) | Write a plugin before release. |
| Android app-to-core calls carry no request body | ✔ `/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.13.0/scripts/ipc-protocol.js:19` | Keep messages small. The Rust core reads imported files by path. |
| Confidence per token when the input is an image | Likely works: `n_probs` is filled in the generation loop, and for image input the server only disables `ctx_shift` and `cache_reuse` (`/home/user/tools/llama.cpp/tools/server/server-context.cpp:1449-1454`). | Test at runtime and calibrate the 0.75 threshold. |
| Qwen3.5 on handwriting and German; on Vulkan, OpenCL and Android | No published numbers | Pass the golden-set gate before switching. |
| Loro format stability and memory | The README says nothing about format stability ([README](https://github.com/loro-dev/loro)) | Pin the version, test upgrades on saved sample documents, and test a 100-page notebook. |
| Typst as the offline PDF engine | ✔ MiTeX is Apache-2.0 ([LICENSE](https://github.com/mitex-rs/mitex)) but was last released in 2024 (stack). typst-assets bundles New Computer Modern, Libertinus and DejaVu ([fonts](https://github.com/typst/typst-assets/tree/main/files/fonts)). That New Computer Modern uses the GUST font licence is from memory. | Run the conversion test and check the font licences against the permissive list. |
| Trusting Tailscale identity headers (sync) | ✔ `tailscale serve` deletes identity headers sent by clients and can proxy to `unix:` socket targets ([serve.go](https://github.com/tailscale/tailscale/blob/main/ipn/ipnlocal/serve.go)). It uses Go's `httputil.ReverseProxy`, which passes WebSocket upgrades (from memory). | Bind the server to a Unix socket. Test WebSockets once. |
| $Q is New BSD (competitors) | Unverified | Not blocking: ink's own shape fitting covers shapes, and $P/$P+ are New BSD (lecture). |
| Recording law (§201 StGB, §53(7) UrhG) | From memory in three briefs | Get a legal check before shipping audio. |
| iPad Safari with Apple Pencil; phone AI battery cost | Browser data tables and estimates only | Test on devices. |

Also closed by my checks: fsrs-rs is BSD-3-Clause ([LICENSE](https://github.com/open-spaced-repetition/fsrs-rs)), which settles lecture's open question.

## Recommendations for the rebuild

### The 10 decisions the plan must make

1. **App shell and pen input.** Use Tauri 2 with one Svelte 5/TypeScript UI (stack). First build an input layer that decides where pen data comes from:
   - DOM pointer events on Windows, Android and in browsers;
   - a GTK helper on Linux (spike first);
   - an Android helper for the S Pen button, blocking edge swipes, and recovering from a webview crash.

   macOS comes last.
2. **Data and sync.** Use Loro, hidden behind the `core` crate, with one document each for the library, a notebook and a page.
   - Store each stroke as one fixed binary value with a time offset per point.
   - Give strokes UUIDv7 ids, or a 64-bit client id plus a counter. This fixes the bug current found, where two windows on one device overwrite each other's ink.
   - Merge by logical time; use the wall clock, corrected by a measured offset, only to assign items to lectures.
   - Keep data in SQLite (WAL, full-text search) with files stored by BLAKE3 hash, plus a JSON export.
3. **Organisation.** Semester → Course → Lecture (number, date, start and end) → pages.
   - Lecture times are used only to place items that arrive without a page, such as phone photos and audio.
   - One mark system with three marks: ★ important, ? unclear, ☐ to-do. Filters by block type give the smart collections; free-form tags come later.
   - Exercise sheets are a kind of lecture (P1).
   - Audio recording in v1: opt-in, with a consent notice, captured natively. Transcripts come after benchmarking whisper.cpp (has segment timestamps) against Qwen3-ASR (same runtime as the other models, but its endpoint returns no timestamps).
4. **Blocks and corrections.** The ink is the source of truth. Each block stores:
   - its type and stroke ids;
   - the reading, with confidence and alternatives;
   - the user's corrections, anchored to the block's area.

   Corrections start from the typeset view or the lasso. A review queue follows the lecture; nothing pops up during it.
5. **Typesetting engine.** Run Typst and Tectonic on the same golden set.
   - Prefer built-in Typst for the study PDF if at least 99 % of formulas convert from LaTeX and the fonts pass the licence check. Then the PDF works on Android, in the web UI and in mode (b) without TeX, and reuses the diagram SVGs the preview needs anyway.
   - Keep the `.tex` export first-class: it must compile on Overleaf with pdfLaTeX and LuaLaTeX. It can also be compiled on the server by an optional `latex` container, which is the only place the MinecrafTeX pixel font still works.
6. **Recognition.**
   - Jobs are keyed by the content of their strokes, and their results sync like any other data.
   - A Rust geometry module (native and WASM) finds structure: shapes, arrows, tables.
   - The vision model sees only cut-out regions, at 64–256 image tokens. Stroke features decide whether a region goes to the formula model.
   - One scheduler per machine.
   - Default to an Apache-2.0 general reader that passes the golden set. Uni-MuMER becomes an opt-in formula download.
   - Phones use the server by default. An on-device 0.8B model is offered only after a battery test.
7. **Server modes and security.**
   - One server binary. A `/hello` endpoint reports what this server can do, and recognition, web access (off, view, edit) and LaTeX are separate settings.
   - No HTTP server inside the apps; they use Tauri's built-in calls only.
   - The web UI runs over HTTPS through `tailscale serve` to a Unix socket and trusts its identity headers. Otherwise devices use pairing codes and tokens.
   - No passkeys in v1 (the main Rust library, webauthn-rs, is MPL-2.0) and no end-to-end encryption.
   - TeX runs sandboxed and compiles only documents the server generated itself.
8. **Interaction model.**
   - One central list of actions, each tagged by how often it is used, builds the toolbar, sheets, command palette and shortcuts.
   - Saved pens (presets) replace separate colour and width buttons.
   - Bottom bar on phones, top bar on tablets and desktop. At most 8/12/12 controls, with slots users can pin tools to.
   - One "+" button whose templates are ordered by the course.
   - Every gesture has a visible button and can be switched off.
   - Touch targets are 48 px on touch screens.
   - Devices without a pen get a finger-writing mode, decided by the input layer.
9. **Design system and themes.**
   - Themes are data, turned into colour tokens at build time.
   - A contrast check blocks the build: text 4.5:1, controls 3:1, ink 4.5:1 on every paper and highlighter colour.
   - Ink colours are stored by name, not as hex.
   - v1 ships design's 8 theme families with 19 variants. Solarized, Everforest and Ayu come later, labelled "adjusted for contrast".
   - Add colour roles for code syntax and diagrams.
10. **Process.**
    - Phase 0 runs the spikes behind decisions 1, 2, 5 and 6. Each ends in a written decision record (ADR) with its exit criteria.
    - Latency budgets are set per refresh rate and measured with a camera.
    - Sync gets randomised property tests and fuzzing, and the weekly bug hunt from quality runs throughout.
    - A screen passes only when it scores at least 9 on all three ratings. After three loops it stays blocked until the owner decides.

### Which skill to use at each gate

| When | Skills |
|---|---|
| Plan, ADRs | `system-design-skills:requirements-scoping`, `system-design-skills:design`, `engineering:architecture`, `system-design-skills:back-of-the-envelope`, `design:user-research` |
| Before building a screen | `vectorlab-ux-skills:page-patterns`, `ui-ux-behaves:ui-ux` (+ `-active`, `-passive`, `-dialog`), `ui-design-review:compare` |
| After building a screen | `schoenheit`, `ui-design-review:review`, `ui-ux-behaves:walkthrough`, `ui-ux-behaves:copy-check`, `design:accessibility-review`, `vectorlab-ux-skills:ux-audit`, `vectorlab-ux-skills:anti-slop` |
| Fix loop | `ui-design-review:polish`; `ui-ux-behaves:audit` in CI so the counts can only fall |
| Code | `code-review`, `security-review`, `engineering:testing-strategy`, `simplify` |
| Plots, performance dashboard | `dataviz` |

## Open questions/risks

1. **Licence purity against accuracy.** If no permissively licensed formula reader matches Uni-MuMER, the owner has to choose between downloading a model trained on non-commercial data and lower accuracy. Real formulas will often need correcting either way: Uni-MuMER gets 50.66 % exactly right on MathWriting (recognition).
2. **Linux pen input.** If the GTK helper fails, Linux falls back to Chromium. That brings back a local server and adds roughly 100 MB.
3. **Mode (b) on phones** may in practice mean "the server reads, or nothing does".
4. **iPad through the web** without offline support is fragile in lecture halls. Decide whether an offline web app (PWA) comes in v1.x.
5. **Campus networks.** Android allows only one VPN at a time, and campus networks that block UDP push Tailscale onto slower relays. In mode (a), recognition waits until the device can reach the server.
6. **Scope against minimalism.** Over 35 content types, 19 theme variants, audio and flashcards will erode the minimal goal unless they ship in tiers, are filtered by course and pass the gate.
7. **Rater drift.** An AI rater chasing 9/10 can drift. Keep reference screenshots and use the lower of two ratings (ux).
8. **The beauty harness only sees the web UI.** It screenshots the server's web UI (`paigares --no-window --port 8795`). States that exist only in the apps (pen mode, Android system bars, model downloads) need screenshots from real devices.
