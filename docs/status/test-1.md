# Status: Test 1

State on 14 December 2026, six days before Test 1 (20 December 2026: writing and saving on R1, plan section "Releases statt großem Wurf"). Everything is on `main` since pull request #10 was merged that night: the API contract, the core, the ink engine, the five screens, the Linux pen helper and the app shell with its real-app tests. Every CI lane passed on GitHub's runners, the real-app tests included, and the test build of `6e8dc4f` ([run 49220473795](https://github.com/SirJulss/Paigares/actions/runs/49220473795)) is the one for R1. Nothing has run on R1 or on a pen.

The agents that built a part did not review it. Two final reviews by fresh agents ran on 13 and 14 December 2026, the beauty rounds are done, and the fixes of both are in the tree. The pen helper also got a second rule for failures, settled by a simulator; it is in the tree too (see "What is open").

## What exists

| Part | Paths | Contents |
| --- | --- | --- |
| Contract | `docs/api/test1.md`, `docs/api/test1-vectors.json`, `crates/model/src/{ops,wire,codegen}.rs`, `crates/xtask/src/codegen.rs`, `packages/api` | 29 operations and their types (sessions, library, courses, lectures, pages, ink, undo and redo, preferences, trash, reading position), the events and topics, the call frame `PGC1` and the ink batch `PGIB`, generated TypeScript (`cargo xtask codegen --check`), `TauriBackend`, `MockBackend` with demo data, shared test vectors written by an independent Python encoder. |
| Core | `crates/{doc,store,core,testkit}`, `docs/core/` | Four document kinds on Loro, SQLite with append-only updates and snapshots, one transaction per group, a journal of keys for undo (a move or a cut is one unit of its step), caps of 16 sessions and 64 subscriptions per window, a data directory readable only by its owner, a crash harness that kills the core with SIGKILL, and the budget example for rows 7 and 9. |
| App shell | `crates/app`, `packages/api/src/tauri.ts`, `packages/ui/src/lib/pen-source.ts`, `e2e/app` | The four Tauri commands `call`, `call_bin`, `subscribe`, `unsubscribe`, `PAIGARES_DATA_DIR`, a window that stays on the app's own pages, the permission file of the pen plugin for Linux only, and nine real-app tests with tauri-driver under Xvfb (also in the Linux leg of the CI lane `desktop`; `docs/runbooks/test-1.md`). `crates/app` is 854 lines with its tests (`src/lib.rs` alone is 694), under the 1,000-line limit. |
| Ink engine | `crates/ink`, `crates/ink/wasm`, `packages/ink`, `docs/ink/engine.md` | The outline pipeline (1€ filter, pressure curve, causal perfect-freehand port), grid index, eraser, lasso, and `LiveStroke`; a WASM module with 19 raw exports (131,594 bytes, 55 KB gzip in the bundle); the TypeScript engine with a live layer, tile worker, a thumbnail painter for the course tiles, paper, input controller with palm rejection, contacts that always end (a cancelled pen or mouse stroke is kept), and a Playwright bench. |
| Screens | `packages/ui`, `packages/i18n`, `docs/screens/{library,course,editor,settings,trash}.md`, `tools/beauty-shots`, `e2e` | Bibliothek, Kurs (lectures as tiles with page previews), Editor, Einstellungen and Papierkorb against the MockBackend or the real core, with the real ink engine mounted; the registry cut to the Test 1 actions; 233 messages in German and English; Lucide icons built into the bundle; `tools/beauty-shots` v2; e2e flows with pen events, keyboard alone and touch alone. |
| Linux pen helper | `crates/plugin-pen-gtk`, `packages/ink/src/input/linux-helper.ts`, `docs/spikes/sp-pen-linux.md` | A GTK event handler on the WebView for pressure, tilt, eraser end and barrel buttons, wire format v1 over a Tauri channel, the receiver with its fallback to Pointer Events, the owner checklist. ADR-0002 stays Proposed. |
| Decisions | `docs/adr/0037` to `0039`, `docs/plan.md` ("Entscheidungen beim Bau") | Three ADRs for what contradicts ADR-0003, ADR-0006 and ADR-0017; one plan line per decision, the six newest cover (course events with their session, cancelled contacts, the app shell, undo and permanent delete, position and preview in Kurs, real-app tests in CI). |
| Notices and notes | `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, `CHANGELOG.de.md`, `docs/budgets.md`, `tools/README.md` | Notices for perfect-freehand, Lucide and the Atkinson fonts with their licence texts; the changelog lines in both languages; the measured values of budget rows 1, 2, 5, 7, 9, 12 and 14. |

## Verification

### The beauty rounds

Each screen had a first round on 13 December 2026 and a fresh round the same day (`docs/reviews/<id>/2026-12-13-2/`). No screen reached its bar with a calibrated rater; every result says "uncalibrated". The lower score of two raters counts.

| Screen | Tier and bar | Final loop | Result |
| --- | --- | --- | --- |
| Bibliothek | frequent, 9 | 4 loops, counted 8/9/9/8 to 8/8/8/8 | below 9; the owner let it into Test 1 with a written exception (`library/2026-12-13-2/decision.md`) |
| Kurs | frequent, 9 | 4 loops, 9/9/9/9 on three sizes, 9/8/8/8 on the phone (412x915) | below 9 on the phone only; written exception (`course/2026-12-13-2/decision.md`) |
| Editor | frequent, 9 | 4 loops, then two confirming rounds (`-3`, `-4`) after the owner's decisions "Ansicht bis Test 3" and "Hinweise unten" | 9 in Minimalismus and in Gesamtwirkung up to 1280x800, 8 in Praktikabilität everywhere; the first confirming round found a toast over the top of the page, which is fixed; written exception (`editor/2026-12-13-2/decision.md`) |
| Einstellungen | rare, 8 | 2 loops, every counted score 8 or 9 | pass |
| Papierkorb | rare, 8 | 1 loop, 9/8/8/8 | pass |

No cap applied in any final loop (Einstellungen had one in loop 0 of the round 2026-12-13-2: axe, serious, Praktikabilität at most 7), and "Ist zu viel auf dem Bildschirm?" was Nein on every size. The `ui-compare` skill could not reach UXKIN, so the specs compare with platform conventions only. The open points of each screen are the issues #5 to #9 (one per screen, titles in the list below).

### The two final reviews

Fresh agents reviewed the diff in five areas (core, pen-native, security, ui-save, ui-screens). A second agent tried to refute each finding, a fixer wrote a failing test first, and a last agent put the old code back to see each test fail. 26 findings came in and 23 were confirmed. 15 were fixed (core-2 with security-1, and ui-save-3 with ui-screens-2, each pair share one fix); the other 8 are P3 and open.

| Area | Confirmed and fixed | How each was proven |
| --- | --- | --- |
| Core and UI save path | P0 core-1: a stroke written on a new page while the undo of that page's first stroke runs was refused and lost. P2 ui-save-1 (filed as P0, confirmed as P2): an undo pressed under the pen ran ahead of the stroke. | Failing e2e and unit tests on the old code; the stroke now names its page, and undo and trash under the pen take their turn at the lift. |
| Core and security | core-2 and security-1: a page with more than 10,000 strokes could not be read. | A core test with 10,001 strokes fails on the old code with `error.internal`; the TypeScript decoder threw `too_many`. Requests keep the limit, answers have none. |
| Pen helper (native and receiver) | P0 pen-native-1: every pen contact in the whole window was a stroke, also on a bar. P1 pen-native-2: the helper never heard that the pen left. P2 pen-native-3: a late subscriber was not told that the pen was near. | 4 of 28 receiver tests fail on the old code; the Xvfb test fails without the toplevel handler; a bench test in Chromium shows a tap on a bar drawing nothing. |
| Save and trash | ui-save-2 (a page back from the trash showed empty), ui-save-3 and ui-screens-2 (the toast's undo took back the newest step), ui-save-4 (a stroke waiting for its save missing after reopening), ui-save-5 (the saving error shown once), ui-save-6 (a refused stroke called safe and left on the screen) | e2e tests fail first for each, with the old code swapped in. |
| Screens | ui-screens-1 (Kurs kept the old course after an undo into another), ui-screens-3 (the newest row did not follow the newest lecture) | e2e tests fail on the old code. |

The recheck of the second review found one regression: the fix of ui-save-6 wiped a saved stroke from the screen when the next stroke followed a refused one. It was fixed the same night (the decision about "no such page" now happens while the read's own watch is open). Two new tests fail on the old code, and the third recheck passed. Those two tests and the whole save path of a refused stroke run against the mock only; the real-app tests have no refused stroke.

Three limits of this evidence. The core test of core-1 and the mock tests are contract pins, not fail-first. The review fixes were not reviewed again by a third round. And for the pen helper, nothing was tried with a pen.

The 8 confirmed findings that stay open (P3): core-3 (a course id equal to its first page's id is accepted), security-3 (`own_page` accepts `tauri.localhost` on Linux and macOS), ui-save-7 (undoing a page's only stroke can close the editor) and ui-screens-4 to 8 (the newest lecture without a page cannot be opened, the grid's tab stop, undo after a restore leaves the Papierkorb, two quick paper choices, a failed setting keeps the clicked value).

### The gates

Every gate ran in one go on 14 December 2026 before the pull request was opened, on the tree that became pull request #10 (a Linux x86_64 container with 4 vCPUs). The three commits added after it change CI, tests and one round decision, not product code. Every command returned 0.

| # | Command | Result |
| --- | --- | --- |
| 1 | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo xtask codegen --check`; `cargo xtask themes --check`; the wasm32 builds of the ink engine and of the core with `--features web` | clean |
| 2 | `cargo test --workspace` (the pen plugin under Xvfb) | pass: model 37 unit and 6 vectors, pen plugin 25, and the rest of the workspace |
| 3 | `cargo test -p paigares-testkit --test crash` (part of row 2) | 100 kills while writing in 48.6 s (8 of them during a start), 2,589 resolved calls, 0 resolved strokes lost, 0 damaged documents |
| 4 | `cargo deny check` | advisories, bans, licences and sources ok, with gtk and webkit2gtk as direct dependencies |
| 5 | `pnpm run test` | api 52, i18n 11, preview 5, ink 184 (1 skipped), ui 153 |
| 6 | `pnpm run check`, `pnpm run lint`, `pnpm run i18n:check` (236 messages), `node tools/behave-audit/index.mjs`, `bash .github/scripts/pr-checks.test.sh` | 0 errors; nothing above the baseline; every case passes |
| 7 | `PEN_SIM_FULL=1`, the pen helper simulator's full grid | pass |
| 8 | `pnpm run e2e -- --project=chromium` | 202 passed |
| 9 | `pnpm --filter @paigares/ink bench` | 39 passed; row 1 paced p95 0.2 ms, p99 0.2 ms, burst p95 2 ms, p99 3.4 ms; row 2 at most 1 frame; row 12 no wake-up |
| 10 | `bash e2e/app/run.sh` | 9 of 9 real-app tests, including the kill test |
| 11 | `bash e2e/app/run.sh budgets` | row 7 p95 100 ms (max 134 ms) of 300; row 5 p95 16 to 31 ms of 100; row 9 p95 2 ms of 50; row 12 no timer and no frame at rest |

**CI on GitHub's runners**, pull request #10 at its last commit, 14 December 2026:

| Lane | Time (limit) | Result |
| --- | --- | --- |
| `pr-fast` | 5 min (12) | pass |
| `pr-e2e` | 11 min 50 s (15) | Chromium and WebKit: 359 passed, 45 skipped; ink bench 39 passed |
| `desktop`, ubuntu-24.04 | 3 min 20 s (20) | pass, the 9 real-app tests in 27 s |
| `desktop`, Windows and macOS | 4 min 30 s and 4 min (20) | pass |
| `android` | 1 min 30 s (25) | pass (there is no Android project yet) |

The first WebKit run found seven failures. Four specs drive the pen through Chromium's DevTools protocol and now run in Chromium only. Three tests now name a WebKit difference in the spec and are marked there: Kurs AC11 (the page raised its own focus or visibility event inside the 500 ms, so the deferred repaint ran early), the page indicator after six zoom steps with Control and the wheel at 1920x1080 (it did not show), and the pen editor's two-column layout at 800 px (the classic scrollbar puts the column below its 660 px breakpoint, so the narrower layout applies, as designed). The indicator is row 16 of the checks on R1 in `docs/runbooks/test-1.md`. The first real-app run needed one fix in the harness: the app under test gets no session bus, because the single-instance plugin otherwise handed a second start to the first app.

The e2e test `flows.spec.ts:171` (create a course with the keyboard alone) failed in 2 of 4 runs in the helper tree and passes alone. It presses Tab right after `goto`, and the first button was not yet focused. It passed in the gate run and in CI on both engines; treat it as open.

### The bug hunt of 14 December 2026

The first weekly bug hunt (CLAUDE.md, section 4) ran on `main` at `a8094e1` with four adversaries, one per focus. Each had to deliver failing tests in its own worktree; an independent agent then tried to refute every finding by running its test; a fixer fixed the confirmed ones with the test first; and a fresh agent rechecked the fix and every gate.

| Focus | Result |
| --- | --- |
| Saving and data | No failing test. The real app saved 24 of 24 fast strokes with the window closed 0 ms after the last lift, kept dots and a stroke on a new A4 page across a restart, and `ink.add` stayed inside row 9 on a page with 9,000 strokes (p95 per 1,000 strokes rose from 0.9 to 15 ms, the known missing cost ceiling). The known stroke after the undo of a new lecture needs the pen to land within about 10 to 30 ms of the press. |
| Pen and input | pen-1: with the helper off, palm rejection rests on the touchscreen alone; a resting palm can pan the page or tap an undo unless libinput's touch arbitration drops touches near the pen. Rated P3 until R1 shows it (step 10 of the R1 checklist now tests it); P1 if it fails there. pen-2 (P3): "Aus" set in Einstellungen leaves the native helper running, so the barrel buttons do nothing at all. The simulator's 4,254 healthy orders showed no ghost and no doubled ink. |
| Resources over a lecture | No failing test. |
| States and language | states-1, fixed (P2): switching the language reloaded the window at once and dropped strokes that were still waiting for a save retry; the reload now waits until they are saved (plan, "Sprachwechsel und Speichern"). states-2 (P3): while a save fails, a lecture opened again hides its waiting stroke until the save works, while the notice says the ink stays visible. states-3 was the known swallowed page-load error, with no worse impact. |

The fix's regression test is in `packages/ui/src/lib/app.svelte.test.ts` and fails on `a8094e1`. After it every gate passed: `cargo test --workspace` 337 passed, `pnpm run test` (ui 155, ink 184, api 52, i18n 11, preview 5), 202 browser tests in Chromium, 39 bench tests, 9 of 9 real-app tests.

## What is open

- **Issues #5 to #9 from the beauty rounds**, one per screen; after the lecture test the three biggest annoyances decide what comes first.
  - Bibliothek: create from ⋮ on the phone keeps field and buttons far apart; the example hint repeats a listed course; empty and error messages sit in a card on some sizes only.
  - Kurs: page 1 of the newest lecture is missing on the phone; the rename field shrinks; the loading skeleton does not match the ready layout.
  - Editor: the Seitenbreite row in ⋮ reads as two actions; "Leere Seite" in the page overview does not say it adds a page; the icon of "Auf Seite verschieben…" cannot be guessed.
  - Einstellungen: the skeleton does not match the loaded layout; the controls end on ragged edges on the phone; Back scrolls away while a pen editor is open.
  - Papierkorb: the menus sit outside the landmark (axe, moderate); no shot shows a page or course row; the header ⋮ is not on the axis of the row ⋮.
- **The pen helper's design and its known limits.** The helper takes over a contact by a watchdog (50 ms) and is switched off for the session after three missed contacts. A second rule, chosen by a simulator over about 12,500 fault and healthy orders (the grid test in `packages/ink/src/input/sim/` now plays more than 21,000), adds to it: the app also decides at the lift of the mouse stroke whether the helper has gone silent inside the stroke, and if so switches it off for the session with the same hint and draws the rest from Pointer Events. The watchdog and the three-misses rule stay. Against the old design it cut the orders in which the pen could not write at all from 3,333 to 0 and the lost ink to about a fifth. The plan line "Stifthelfer bei Ausfall" records it. A verifier did not pass it: the rules hold for healthy orders, but some fault orders still break the bounds. The limits are in `packages/ink/README.md` and the R1 checklist looks for them:
  - It trusts `PointerEvent.timeStamp` to be the pen's sample time. By their source, WebKitGTK 2.50 and 2.52 stamp mouse and pointer events with the GDK event time, which is that time (`docs/spikes/sp-pen-linux.md`, item 11). Were it the time of delivery, ink at the one seam could be drawn twice (up to 262 ms in the replays).
  - A mouse that lifts and presses again during a rest can switch a healthy helper off (gaps of 60 ms and more in the replays).
  - A helper that is only held up for more than 250 ms after a lift is switched off too, for the session.
  - Two presses within the watchdog's 50 ms count as one; a late report of the second is drawn again.
  - While the helper is silent inside a stroke there is no live ink; the rest appears up to 250 ms after the lift.
  - With a lost pointer capture, a late or held-up helper can cost up to about 600 ms of ink in rare orders.
  - Switched off means no pressure, tilt or eraser end until the app restarts.
- **Review follow-ups not fixed.** A stroke written right after the undo of `course.create` (and `section.create`) is lost; this needs a product decision. A lasso over more than 10,000 strokes fails with `error.too_many_ids`. `ink.add` has no cost ceiling on huge pages. A purged page is made again by a late stroke. The UI swallows an error on later page loads. X11 never reports the pen out of range. While saving fails, every new stroke brings the notice back and replaces a newer toast (P3). The earlier ops of a split stroke reach the core in reverse order. A late `unsubscribe` of an old start can cancel a newer subscription after a quick off and on of the helper setting. From the 13 December list and not re-checked: a page that another window adds gets no ink events until the lecture is reopened; Tauri parses the JSON arguments of `call` before our size checks; dragging a selection to a new page is two undo steps.
- **From the bug hunt.** pen-1 (#16) waits for the palm check with the helper off on R1. pen-2 (#17) and states-2 (#18) are P3. Closing the window or the app while a stroke waits for a save retry still drops it (#19); this happens only after a save failure, and it needs a decision: warn before closing, or let the app wait for the saves.
- **Plan lines to confirm.** "Rückgängig bei aufliegendem Stift" (14 December 2026) is a semantics choice: an undo pressed under the pen takes back the stroke being written. "Sprachwechsel und Speichern" (14 December 2026): a language switch waits, without a notice, until every waiting stroke is saved.
- **R1, first start (14 December 2026).** With WebKitGTK 2.54.4 on R1's Intel Iris Xe (i915, Mesa 26.3, niri at scale 1.25), painting on the GPU drew the editor's page in shifted and doubled pieces as soon as a canvas changed, and writing stuttered. The owner's tests narrowed it down: the DMA-BUF atlas, linear tile textures, a linear buffer format, buffers without GBM, shared-memory transport and Mesa without render compression did not help; without the DMA-BUF renderer the page was right but slow; painting on the CPU with the GPU compositing was right and smooth. The app now sets `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1` unless the environment chose. Which canvas feature of the ink engine triggers the GPU fault is open (#21).
- **R1.** Nothing is measured or tried on a pen. Pressure, tilt, barrel buttons, proximity and the WebKitGTK behaviour of the helper are unverified. The checklist in `docs/spikes/sp-pen-linux.md` is the owner's, and it decides ADR-0002 (Proposed). WebKitWebDriver's pen sends no `pointerup`, so the real-app tests write with the mouse. Rows 3, 5 and 7 and the energy half of row 12 wait for R1.
- **CI.** `pr-e2e` takes 11 min 50 s of its 15; the next large group of browser tests needs a higher limit or a split. The three WebKit differences above need a look on a real WebKit (R8) when the web UI comes. Dependabot does not see `TAURI_DRIVER_VERSION` in `.github/workflows/ci.yml`, so a new `tauri-driver` needs a manual bump. The first test build on `main` failed: `tauri build` built only the UI, without the ink engine's WASM module; pull request #11 makes the UI build compile it, which also fixes the release workflow. The test builds' Arch package then named an archive that was not in its folder, so `makepkg -si` stopped; pull request #13 fixes that, and every test build now checks it.
- **Power cuts** are not simulated; `kill -9` leaves the page cache intact (`docs/core/crash-safety.md`). A document that fails its check answers `internal`; there is no repair path or UI text. If the database cannot open, the app exits with no window.
- **Pen popover** has no pressure curve (`PenPreset` has no field). The slashed zero in dates stays and counts as no finding (plan, "Null und Marker im Dunkeln", E7). Render profile 1 is untuned on the owner's pen. Hold-to-snap and scribble-erase are not Test 1.
- **Process.** `THIRD_PARTY_NOTICES.md` is still a placeholder for the generator, so `release-gates.sh` blocks a release (not a test version). A dry run of the release workflow on 14 December 2026 ([run 49208693283](https://github.com/SirJulss/Paigares/actions/runs/49208693283)) built every package for Linux, Windows and macOS and the server image; its only failure was that gate, so the generator (`cargo xtask licenses`) is the one thing v0.4 still needs from the release side. The `schoenheit` skill still says `paigares serve --demo`; the shots come from `vite preview` with `?mock=demo`. Keep at least 5 GB free before building: the shared target directory filled the disk several times.

## What the owner does on R1

The runbook `docs/runbooks/test-1.md` has the steps to install the test build. After that:

1. **The R1 checklist** of `docs/spikes/sp-pen-linux.md`, about an hour before the lecture, under niri. It covers pressure, tilt, the eraser end, the barrel buttons, palm rejection, what a pen helper limit looks like, and how to switch the helper off. Write the results into that file; they decide ADR-0002.
2. **The budget rows on the device.** Rows 1 and 2 with the helper, row 7, row 9 (with the real SSD), row 12 (energy half) and row 5. The values replace the VM numbers in `docs/budgets.md`.
3. **The lecture test.** Take one real lecture with Paigares Next and only write, no debugging. Anything that does not work is a product defect, and every lost stroke is P0. Afterwards answer three questions: What disturbed you while writing? Did anything get lost? Did you find what you looked for?

The three biggest disturbances of the lecture test become the next release, and new features wait for them (plan, "Releases statt großem Wurf").
