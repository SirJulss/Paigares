# Status: Test 1

State on 13 December 2026, seven days before Test 1 (20 December 2026: writing and saving on R1, plan section "Releases statt großem Wurf"). Five parts were built and verified on their own: the API contract, the core, the ink engine, the five screens and the Linux pen helper. Nothing is committed here and nothing has run on R1, on a pen, or on GitHub.

Two other pieces of work run in parallel and have no result in this file: the app integration (`crates/app`, the Tauri bridge, `packages/ink/src/input`, `e2e/app`) and the beauty rounds of the five screens. The official beauty round has not passed for any screen; every claim about screens below is about the builder's own checks.

## What exists

| Part | Paths | Contents |
| --- | --- | --- |
| Contract | `docs/api/test1.md`, `docs/api/test1-vectors.json`, `crates/model/src/{ops,wire,codegen}.rs`, `crates/xtask/src/codegen.rs`, `packages/api` | 29 operations and their types (sessions, library, courses, lectures, pages, ink, undo and redo, preferences, trash, reading position), the events and topics, the call frame `PGC1` and the ink batch `PGIB`, generated TypeScript (`cargo xtask codegen --check`), `TauriBackend`, `MockBackend` with demo data, shared test vectors written by an independent Python encoder. |
| Core | `crates/{doc,store,core,testkit}`, `crates/app`, `docs/core/` | Four document kinds on Loro, SQLite with append-only updates and snapshots, one transaction per group, a journal of keys for undo, the four Tauri commands `call`, `call_bin`, `subscribe`, `unsubscribe`, a crash harness that kills the core with SIGKILL, and the budget example for rows 7 and 9. `crates/app` source is under the 1,000-line limit (566 lines when checked, still changing with the app integration). |
| Ink engine | `crates/ink`, `crates/ink/wasm`, `packages/ink`, `docs/ink/engine.md` | The outline pipeline (1€ filter, pressure curve, causal perfect-freehand port), grid index, eraser, lasso, and `LiveStroke`; a WASM module with 19 raw exports (131,594 bytes, 55 KB gzip in the bundle); the TypeScript engine with a live layer, tile worker, paper, input controller with palm rejection, and a Playwright bench. |
| Screens | `packages/ui`, `packages/i18n`, `docs/screens/{library,course,editor,settings,trash}.md`, `tools/beauty-shots`, `e2e` | Bibliothek, Kurs, Editor, Einstellungen and Papierkorb against the MockBackend with the real ink engine mounted; the registry cut to the Test 1 actions; about 130 new messages in German and English; Lucide icons built into the bundle; `tools/beauty-shots` v2; e2e flows with pen events, keyboard alone and touch alone. |
| Linux pen helper | `crates/plugin-pen-gtk`, `packages/ink/src/input/linux-helper.ts`, `docs/spikes/sp-pen-linux.md` | A GTK event handler on the WebView for pressure, tilt, eraser end and barrel buttons, wire format v1 over a Tauri channel, the receiver with its fallback to Pointer Events, the owner checklist. ADR-0002 stays Proposed. |
| Decisions | `docs/adr/0037` to `0039`, `docs/plan.md` ("Entscheidungen beim Bau") | Three ADRs for what contradicts ADR-0003, ADR-0006 and ADR-0017; one plan line per decision. |
| Notices and notes | `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, `CHANGELOG.de.md`, `docs/budgets.md`, `tools/README.md` | Notices for perfect-freehand, Lucide and the Atkinson fonts with their licence texts; ten changelog lines in both languages; the measured values of budget rows 1, 2, 7, 9, 12 and 14. |

## Verification

Run by the builders and re-run by a separate verifier on 13 December 2026 in a Linux x86_64 container (4 vCPU), with the shared cargo target directory. I copied the numbers from their reports; I did not re-run them, because other workflows are changing the same tree. The one command I ran myself is the last row.

| # | Command | Result |
| --- | --- | --- |
| 1 | `cargo test -p paigares-model -p paigares-doc -p paigares-store -p paigares-core -p paigares-testkit` | pass: model 36 unit and 6 vectors, doc 16, store 10, core 3 unit, 28 contract and 4 property tests, testkit 3 |
| 2 | `cargo test -p paigares-testkit --test crash` | 100 kills while writing, 2,683 to 2,927 calls resolved, 0 resolved strokes lost, 0 documents damaged; the call in flight was whole or absent; 12 more kills within 25 ms of a first start. A 400-kill run lost 0 of 2,594 calls |
| 3 | `PROPTEST_CASES=3000 cargo test -p paigares-core --test properties` | 4 pass (restarts, I4 and I5, I10, I12); they found three real undo bugs, now fixed |
| 4 | `cargo test -p paigares-ink -p paigares-ink-wasm` | pass: ink 63 unit, 1 determinism, 6 engine, 4 golden, 15 reject, 4 roundtrip, 2 size; wasm 5 ABI tests. Native and wasm32 digests match over 4 seeds and 4,800 strokes |
| 5 | `cargo test -p tauri-plugin-paigares-pen` and under `xvfb-run -a` | 23 pass, including the GTK test with synthetic events |
| 6 | `cargo test -p paigares-app` | pass (2 unit, 2 capability tests); `crates/app` 514 lines with tests |
| 7 | `cargo clippy --all-targets -- -D warnings` for model, xtask, doc, store, core, testkit, app, ink, ink-wasm and the pen plugin; `cargo fmt --all --check` | clean |
| 8 | `cargo build --target wasm32-unknown-unknown` for model, doc, ink, ink-wasm and `core --no-default-features --features web` | built |
| 9 | `cargo xtask codegen --check`; `cargo deny check licenses` | 3 files up to date; ok, no new Rust crates |
| 10 | `pnpm --filter @paigares/api test`, `@paigares/ink test`, `@paigares/ui test` | 45, 72 and 61 tests pass |
| 11 | `pnpm run check`, `pnpm run lint`, `pnpm run i18n:check` | 0 errors in 199 Svelte files; ESLint and Prettier clean; 216 messages per language, glossary clean; licence gate: 24 shipped packages allowed |
| 12 | `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium pnpm run e2e --project=chromium`; `pnpm --filter @paigares/ink bench` | 14 of 14 pass; 7 of 7 pass |
| 13 | `cargo run --release -p paigares-testkit --example budgets -- --check` | exit 0, rows 7 and 9 inside budget |
| 14 | `node tools/beauty-shots/shoot.mjs` | 256 to 290 shots, 0 capped; controls at rest: editor 7 (412×915), 11 (800×1280, 1280×800, 1920×1080), library and course at most 4, settings and trash at most 2; page share 0.93 to 0.956; smallest target 48 px touch and 40 px at 1280×800; smallest font 12 px; no overflow, no console errors |
| 15 | `node tools/behave-audit/index.mjs` | failed in the screens verifier's run (raw colours in `packages/ink/src/render`); passes now: "No count rose above the baseline" (run by me) |

### Numbers measured (budget rows)

All on a 4 vCPU VM, not on R1. Details and wording are in `docs/budgets.md`.

| Row | Budget | Measured |
| --- | --- | --- |
| 1, app share per pen event | p95 ≤ 4 ms, p99 ≤ 8 ms | headless Chromium, synthetic events, 400 strokes: paced p95 0.2 ms, p99 0.2 ms; unpaced p95 1.5 ms, p99 2.5 ms |
| 2, first dot | ≤ 2 frames | 1 frame in 40 of 40 |
| 7, open a 100-page course | ≤ 300 ms | core alone: p95 5.5 ms first lecture, 5.4 ms latest |
| 9, saving | ≤ 50 ms p95 | p50 0.19 ms, p95 0.30 ms, p99 0.53 ms; fsync on this disk 0.14 ms |
| 12, idle wake-ups | 0 | 0 in 3 s; 0 DOM mutations while the pen is down |
| 14, size | editor JS ≤ 150 KB gzip | app 74 KB plus engine module 55 KB = about 129 KB, under the ceiling |

## What is open

- **Not run on a pen.** The container has no pen and no `/dev/uinput`. Pressure, tilt, barrel buttons, proximity and the WebKitGTK behaviour of the helper are unverified. Raw IPC bodies and event delivery over a real Tauri `Channel` are untested.
- **Beauty rounds.** No screen has passed the two-rater round. The `ui-compare` skill could not reach UXKIN, so the specs compare with platform conventions only. The Editor, Bibliothek and Kurs need 9; Einstellungen and Papierkorb pass with 8 (ADR-0036).
- **Rows not measured.** Row 5 (UI action p95 ≤ 100 ms) has no number, though the Test 1 runbook asks for it. Row 3 (camera) and everything on R1 wait for the owner's device.
- **Power cuts** are not simulated; `kill -9` leaves the page cache intact (`docs/core/crash-safety.md`). A document that fails its check answers `internal`; there is no repair path or UI text. If the database cannot open, the app exits with no window.
- **Pen popover** has no pressure curve (`PenPreset` has no field).
- **Render profile 1** is untuned on the owner's pen. Hold-to-snap and scribble-erase are not Test 1.
- **Contract text.** `docs/api/test1.md` §5 still names a Loro `UndoManager`; the core uses a key journal (ADR-0038). The mock does not yet follow the core's last-editor rule or its "last page of the section" location.
- **CI.** Needs `cargo xtask codegen --check`, the budgets example with `--check`, Rust with the wasm32 target before `pnpm run build`, the ink bench in `pr-e2e`, and `crates/ink/wasm` in the crate-graph rule and the wasm32 list. `cargo deny check advisories` has not run since gtk and webkit2gtk became direct dependencies.
- **Process.** `THIRD_PARTY_NOTICES.md` is still a placeholder for the generator, so `release-gates.sh` blocks a release (not a test version). The `/code-review high` of core and ink, a `/security-review` of the IPC surface and of the pen helper, and the milestone-end reviews have not run, and a fresh agent has to do them.
- **Shared disk.** The shared target directory filled the disk several times (25 to 32 GB). Keep at least 5 GB free before building.
- **Skill.** `schoenheit` still says `paigares serve --demo`; the shots come from `vite preview` with `?mock=demo`.

## What the owner does on R1

The runbook `docs/runbooks/test-1.md` has the steps to install the test build. After that:

1. **The 15-minute pen checklist** of `docs/spikes/sp-pen-linux.md` on R1 under niri, and, if you can, on GNOME and KDE. It covers tablet present, pressure, tilt, eraser end, barrel buttons, palm, latency feel, taps on the UI and the fallback. Write the results into that file; they decide ADR-0002.
2. **The budget rows on the device.** Rows 1 and 2 with the helper (the app's share per event, first dot), row 7 (open a 100-page course, end to end), row 9 (save, with the real SSD), row 12 (energy half) and row 5 (UI actions). The values replace the VM numbers in `docs/budgets.md`.
3. **The lecture test.** Take one real lecture with Paigares Next and only write, no debugging. Anything that does not work is a product defect, and every lost stroke is P0. Afterwards answer three questions: What disturbed you while writing? Did anything get lost? Did you find what you looked for?

The three biggest disturbances of the lecture test become the next release, and new features wait for them (plan, "Releases statt großem Wurf").
