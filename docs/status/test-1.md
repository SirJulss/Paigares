# Status: Test 1

State on 13 December 2026, seven days before Test 1 (20 December 2026: writing and saving on R1, plan section "Releases statt großem Wurf"). Everything is built and runs in the real Linux app under Xvfb on the branch `wip/test1`: the API contract, the core, the ink engine, the five screens, the Linux pen helper and the app shell with its real-app tests. Nothing has run on R1, on a pen, or on a GitHub runner.

The agents that built a part did not review it. The fresh beauty round of the five screens is running and its results are not in this file yet. No screen has passed a two-rater round: the first round of 13 December 2026 ended blocked for Bibliothek, Kurs and Editor, and with an uncalibrated pass below the bar for Einstellungen and Papierkorb.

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

The numbers come from the build and verify agents' reports of 13 December 2026, in a Linux x86_64 container with 4 vCPUs. The last two stages (editor data, editor view) were each re-run by a separate verifier, who swapped the old code back in for the specs that could run against it. Some tests were never seen failing on the old code: the `ops.ts`, ink-saver and bench specs, because their files did not exist before, and the real-app reopen test. I did not re-run the commands for this file, because other workflows are changing the same tree; I checked the claims I wrote into the changelog, the contract and the engine notes against the code.

| # | Command | Result |
| --- | --- | --- |
| 1 | `cargo test --locked` for `paigares-model`, `-core` and `-app` (editor-data stage) | pass: model 36 unit and 6 vectors; core 6, 29 contract, 4 property and 15 regression tests; app 6 and 3 |
| 2 | `cargo test -p paigares-testkit --test crash` (M0 run) | 100 kills while writing, 0 resolved strokes lost, 0 documents damaged; a 400-kill run lost 0 of 2,594 calls |
| 3 | `cargo fmt --all --check`; `cargo clippy --locked --all-targets -- -D warnings` for model, core, app | clean |
| 4 | `cargo build --target wasm32-unknown-unknown` for model and `core --no-default-features --features web`; `cargo xtask codegen --check`; `cargo xtask themes --check --strict` | built; 3 files up to date; pass |
| 5 | `pnpm run test` | api 50, ink 147, ui 104, i18n 11, preview 5 |
| 6 | `pnpm run check`, `pnpm run lint`, `pnpm run i18n:check` | 0 errors; ESLint and Prettier clean; 233 messages per language, glossary clean |
| 7 | `node tools/behave-audit/index.mjs` | no count above the baseline |
| 8 | `pnpm run e2e` (Chromium: `-- --project=chromium`) | 85 of 85 in Chromium; WebKit is not installed in the container |
| 9 | `pnpm --filter @paigares/ink bench` | 28 of 28, including the thumbnail painter (pixel-equal to the engine's rendering) |
| 10 | `bash e2e/app/run.sh` | 9 of 9 real-app tests, including the kill test (5 rounds, every acknowledged stroke found again); about 25 s for the tests, 34 s with a warm build |
| 11 | `bash e2e/app/run.sh budgets` | rows 5, 7, 9 and 12 inside their budgets (`docs/budgets.md`) |
| 12 | `tsc -p e2e`, `tsc -p e2e/app`; actionlint with shellcheck, zizmor `--offline` on the workflows; `bash .github/scripts/pr-checks.test.sh` | clean; all cases pass |
| 13 | `node tools/beauty-shots/shoot.mjs --screens editor` | 96 shots, 0 caps |

The first review of the app integration (code review, security review) found 15 findings, two of them high (strokes written before the editor listened were never saved; a purge kept half of a move step). Thirteen were fixed; the tests for findings 1 to 7, 10, 11, 14 and the toast part of 8 were seen failing on the base, while those for 12, 13 and 15 only fail to compile there. Finding 15 keeps a gap (see the list below); the editor data and editor view stages closed findings 1, 8 and 9 in the editor. Open parts are under "What is open".

### Numbers measured (budget rows)

All on a 4 vCPU VM, not on R1: the release app under Xvfb (no GPU, no pen), load about 3, and Chromium 1243 for the bench. Details and wording are in `docs/budgets.md`.

| Row | Budget | Measured |
| --- | --- | --- |
| 1, app share per pen event | p95 ≤ 4 ms, p99 ≤ 8 ms | bench: paced p95 0.2 ms, p99 0.2 ms; unpaced p95 1.6 ms, p99 2.7 ms |
| 2, first dot | ≤ 2 frames | 1 frame |
| 5, UI action | p95 ≤ 100 ms | p95 21 ms (switch a tool), 14 ms (menu), 34 ms (page overview), 22 ms (jump to a page) |
| 7, open a 100-page course | ≤ 300 ms | app: p50 78 ms, p95 96 ms, max 115 ms (n = 30); core alone p95 5.2 ms |
| 9, saving | ≤ 50 ms p95 | `ink.add` over IPC: p50 2 ms, p95 3 ms, p99 4 ms (n = 300); core alone p95 0.31 ms |
| 12, idle wake-ups | 0 | 0 timers and 0 animation frames in all four states; 0 DOM mutations while the pen is down |

Row 14 (size) was not measured again; the main chunk of the UI grew by 0.88 KB gzip in the editor-view stage (86.87 to 87.75 KB), and the earlier figure of about 129 KB stays in `docs/budgets.md`. Row 5 and row 7 are measured with software rendering and need R1. An uncached course thumbnail should paint within 300 ms on a desktop; the painter measures p95 101 to 149 ms with the worker (note under row 5 in the budgets).

## What is open

- **The fresh beauty round.** It runs now in `docs/reviews/<id>/2026-12-13-2/` for the five screens. Results follow; this file does not say whether a screen passed. The Editor, Bibliothek and Kurs need 9; Einstellungen and Papierkorb pass with 8 (ADR-0036). The `ui-compare` skill could not reach UXKIN, so the specs compare with platform conventions only. The editor changed visibly after the first round (page placement, indicator, highlighter dot) and needs this round and the label `ui`.
- **Follow-ups of the reviews, not fixed:**
  - The helper source keeps its stroke flag after a contact that the window's blur ended, so three such contacts switch the helper off for the session.
  - `packages/ui/src/lib/app.svelte.ts` writes state while the pen is down on `undo_changed`, `prefs_changed` and the answer of `setPrefs`.
  - Undo bypasses the editor's save queue: during a retry it acts on the step before the stroke the person sees as last.
  - A toast action could run twice while the pen is down.
  - "Works again" (`saved`) closes any toast, not only the save warning.
  - A page that another window adds gets no ink events until the lecture is reopened.
  - Tauri parses the JSON arguments of `call` before our size checks run.
  - Dragging a selection onto a page that does not exist yet is two undo steps in Test 1 (copy, then erase); one step needs `new_page` on `ink.move_to_page` after Test 1.
- **Final reviews.** The `/code-review high` of core, ink and the editor, and the `/security-review` of the IPC surface, the event field and the pen helper have not run on the final tree. A fresh agent has to do them; the milestone-end `max` review and the red team come at the end of the milestone.
- **R1.** Nothing is measured or tried on a pen. Pressure, tilt, barrel buttons, proximity and the WebKitGTK behaviour of the helper are unverified. The checklist in `docs/spikes/sp-pen-linux.md` is the owner's, and it decides ADR-0002 (Proposed). One thing to watch there: if WebKitGTK blurs the window when the pen touches, every stroke would split into a dot and the rest; no ink would be lost. WebKitWebDriver's pen sends no `pointerup`, so the real-app tests write with the mouse. Rows 3, 5 and 7 and the energy half of row 12 wait for R1.
- **CI steps never run on a runner.** The Linux leg of `desktop` (apt archive cache, `tauri-driver` 2.2.0 from crates.io, the cache restore and save steps) was linted with actionlint and zizmor but has not run. The estimate is 9 to 10 minutes warm and 11 to 15 before `main` has saved the caches, against a limit of 20. `cargo deny check advisories` has not run since gtk and webkit2gtk became direct dependencies. Dependabot does not see `TAURI_DRIVER_VERSION` in `.github/workflows/ci.yml`, so a new `tauri-driver` needs a manual bump.
- **Power cuts** are not simulated; `kill -9` leaves the page cache intact (`docs/core/crash-safety.md`). A document that fails its check answers `internal`; there is no repair path or UI text. If the database cannot open, the app exits with no window.
- **Pen popover** has no pressure curve (`PenPreset` has no field). The slashed zero in dates stays and counts as no finding (plan, "Null und Marker im Dunkeln", E7).
- **Render profile 1** is untuned on the owner's pen. Hold-to-snap and scribble-erase are not Test 1.
- **Process.** `THIRD_PARTY_NOTICES.md` is still a placeholder for the generator, so `release-gates.sh` blocks a release (not a test version). The `schoenheit` skill still says `paigares serve --demo`; the shots come from `vite preview` with `?mock=demo`. Keep at least 5 GB free before building: the shared target directory filled the disk several times.

## What the owner does on R1

The runbook `docs/runbooks/test-1.md` has the steps to install the test build. After that:

1. **The 15-minute pen checklist** of `docs/spikes/sp-pen-linux.md` on R1 under niri, and, if you can, on GNOME and KDE. It covers tablet present, pressure, tilt, eraser end, barrel buttons, palm, latency feel, taps on the UI and the fallback. Write the results into that file; they decide ADR-0002.
2. **The budget rows on the device.** Rows 1 and 2 with the helper (the app's share per event, first dot), row 7 (open a 100-page course, end to end), row 9 (save, with the real SSD), row 12 (energy half) and row 5 (UI actions). The values replace the VM numbers in `docs/budgets.md`.
3. **The lecture test.** Take one real lecture with Paigares Next and only write, no debugging. Anything that does not work is a product defect, and every lost stroke is P0. Afterwards answer three questions: What disturbed you while writing? Did anything get lost? Did you find what you looked for?

The three biggest disturbances of the lecture test become the next release, and new features wait for them (plan, "Releases statt großem Wurf").
