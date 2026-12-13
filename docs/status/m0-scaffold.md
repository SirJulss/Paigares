# Status: the scaffold

State on 13.12.2026, after five parts were built in parallel, integrated, reviewed, and the 21 review findings (F01 to F21) were worked through. Every local gate passes. Nothing has run on GitHub yet and nothing is committed.

Since the owner's decision of 13.12.2026 the rebuild ships in releases (plan, "Releases statt großem Wurf"): Test 1 on 20.12.2026, Test 2 on 27.12., Test 3 on 31.12., the base 0.4 on 01.01.2027, then 0.5 to 0.9 and 1.0 at the end of March 2027. The milestone blocks M0 to M8 keep their content and acceptance; their dates no longer hold.

## The plan

`docs/plan.md` is a byte-for-byte copy of the approved plan (`cp`, then `cmp`), including the section "Releases statt großem Wurf" and the decisions taken during the build ("Entscheidungen beim Bau").

| File | SHA-256 |
| --- | --- |
| `docs/plan.md` | `b2af91307d43f4abf5eb62b22667e72aaabfb85cd3d25762948ad128872fa651` |

An integration check compares `sha256sum docs/plan.md` with this value and with the approved plan. Decisions that this pass needs in the plan are listed under "Decision lines owed to the plan"; they go into the approved plan first and reach `docs/plan.md` with the next copy, so the two never differ.

## What exists

| Area | Paths | Contents |
| --- | --- | --- |
| Rust workspace | `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (1.97.0), `.cargo/config.toml`, `deny.toml`, `clippy.toml`, `rustfmt.toml` | 16 crates, edition 2024, MSRV 1.92, version `0.4.0-alpha.0`. Dependencies point only downwards as in the plan; `cargo xtask` is an alias. |
| `crates/ink` | | Stroke codec v1: encoder, strict decoder, validator, quantisation. Header 22 B; each further point 4.01 B with pressure and time, 6.01 B with tilt too. Property, rejection and size tests, golden vectors that pin the byte layout. |
| `crates/model` | | Ids (UUIDv7 and derived UUIDv8 in Crockford base32, a generator whose ids always rise), BLAKE3 hash type, frequency and block enums, `Capabilities`, error envelope, the hello answer with `instance`, `name` and `time`; TypeScript export behind the `ts` feature. |
| `crates/{geom,doc,store,sync,recognize,export,core,import-v03,testkit}` | | Skeletons with their first real types and tests: a self-delimiting region hash; the four document kinds on Loro `=1.20.0`; store traits with SQLite in WAL and `synchronous=FULL` and a BLAKE3 blob store; sync frames and clock offset; recogniser trait and job priorities; exporter traits and a LaTeX escaper; the `Core` entry point; deterministic 0.3 import ids (one per part of a split stroke, pinned by a test), colour mapping and stroke conversion; seeded synthetic strokes. |
| `crates/server` | | Binary `paigares serve`: config file with `PAIGARES_<SECTION>_<KEY>` overrides, `/api/v1/hello`, `/livez`, TCP on loopback or a unix socket with mode 0660, an instance id in `<data_dir>/instance-id`. Refuses `0.0.0.0`, port 8765, unknown keys, Tailscale headers without the socket, `tls_listen` until TLS is built, and any listen path that exists but is not a socket. |
| `crates/app`, `crates/plugin-pen-gtk`, `crates/plugin-android` | | Tauri 2.13.1 shell "Paigares Next" (binary `paigares-next`, id `io.github.sirjulss.paigares.dev`, Android minSdk 29) with the plan's CSP, a least-privilege capability without `core:default` (checked by `tests/capabilities.rs`) and `call`/`subscribe` placeholders; the two plugins as skeletons, each compiled only for its own platform. |
| `crates/xtask` | `themes/` | `cargo xtask themes`: palette, slot and token layers for the 19 variants, OKLCH repair with ΔL log, the contrast gate, `themes.css` and `themes.json`. `codegen`, `licenses` and `sprite` exit with code 2 ("not implemented yet") until M1. |
| `fuzz/` | | Own workspace with the target `stroke_decode` (needs nightly to run). |
| `spikes/` | `spikes/sp-pdf/` | The code, corpus and results of SP-PDF as they ran on the build machine; a record, not built or linted. |
| JS workspace | `package.json`, `pnpm-workspace.yaml`, `pnpm-lock.yaml`, `eslint.config.js`, `tsconfig.base.json` | pnpm 10.28.0, Svelte 5.60.2, TypeScript 6.0.3, Vite 8.4.2, Vitest 5.1.2, Paraglide JS 3.5.1, KaTeX 0.19.1, Playwright 1.66.0, Tauri CLI 2.13.1. Every pinned version resolved. ESLint enforces the import rules. |
| `packages/ui` | | The first screen, Bibliothek on the first start, in German and English, following the system theme live; the action registry with the budget check, which now counts every control at rest except list rows (compact writing 6 at rest, 7 with Redo; medium and expanded 11 and 12; first start 3, or 4 with the 0.3 import); the npm licence gate. Build: 67.2 KB JS (24.9 KB gzip), 8.5 KB CSS gzip. Buttons have no handlers until the core commands exist. |
| `packages/{api,ink,preview,i18n,design}` | | Typed `Backend` interface; framework-free ink package; KaTeX preview; 84 messages per language with glossary check; design tokens and the generated themes. |
| `e2e/` | | Playwright smoke test of the Bibliothek: both languages, language choice, theme following the system, keyboard order, 360 px with 48 px targets, thumb reach, axe in light and dark. |
| CI and release | `.github/` | `ci.yml` with the lanes `pr-fast`, `pr-e2e`, `desktop` (Linux, Windows, macOS), `android` and the required check `ci-ok`; `test-build.yml` for test versions as CI artefacts; `release.yml` with release gates, a weekly dry run and a dry run for pull requests that change it; issue and PR templates, CODEOWNERS, labels, Dependabot. Actions pinned to commit SHAs. |
| Process checks | `.github/scripts/` | `pr-checks.sh` (changelog in English and German; the beauty-round gate; screenshot baselines) with its test `pr-checks.test.sh`; `regression-proof.sh`; `release-version.sh` with its self-test; `release-gates.sh`; `changed.sh`. |
| Home server | `deploy/` | `compose.yaml` with the profiles `tailscale`, `ai` and `latex` and no default version; Dockerfile; example config with `data_dir` and `name`; health check; Tailscale serve config. Image `ghcr.io/sirjulss/paigares`, tailnet name `paigares-next` until M8. |
| Lab and tools | `lab/`, `tools/behave-audit`, `ui-ux-audit.json`, `ui-ux-baseline.json`, `models/manifest.toml` | Nightly script, container and systemd timer for R7; the behave audit with its ratchet (15 checks, all counts at 0, now also colour functions, named colours and raw px lengths); the model manifest with hashes still marked TODO. |
| Documents | `docs/` | The plan; the four drafts, two reviews and 13 research reports under `docs/design/`; ADR-0001 to ADR-0035 with an index; `spikes.md`, `budgets.md`, `devices.md`; the screen template and `docs/screens/library.md`; READMEs for reviews, research, failure days; the runbooks `invite-classmate.md` and `test-1.md`. |
| Process files | `CLAUDE.md`, `.ux-profile.md`, `.claude/skills/schoenheit/`, `.claude/agents/schoenheitsbewerter.md`, `README.md`, `README.de.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `CHANGELOG.de.md`, `LICENSE`, `THIRD_PARTY_NOTICES.md` | Process rules, the product profile waiting for the owner's signature, the beauty round v2 and its rater. |

## Verification

Run on 13.12.2026 in a Linux x86_64 container (4 vCPU, 15 GB RAM) from `/home/user/paigares-next` with Rust 1.97.0, Node 22, pnpm 10.28.0, cargo-deny 0.22.3, cargo-nextest 0.9.152, actionlint 1.7.12, shellcheck 0.12.0, zizmor 1.33.1 and Docker Compose. Cargo ran with `CARGO_BUILD_JOBS=4`. Every command exited with 0 unless the table says otherwise.

| # | Command | Result |
| --- | --- | --- |
| 1 | `cargo fmt --all --check` (also `cargo fmt --check` in `fuzz/`) | clean |
| 2 | `cargo clippy --workspace -- -D warnings` | no warnings |
| 3 | `cargo clippy --locked --all-targets -- -D warnings` | no warnings (CI, default members) |
| 4 | `cargo clippy --locked --all-targets -p paigares-app -p tauri-plugin-paigares-pen -p tauri-plugin-paigares-android -- -D warnings` | no warnings (CI, desktop lane, Linux leg) |
| 5 | `cargo test --workspace` | 153 passed, 0 failed |
| 6 | `PROPTEST_CASES=256 cargo nextest run --locked --no-fail-fast` | 148 passed (CI, default members) |
| 7 | `cargo nextest run --locked --no-fail-fast -p paigares-app -p tauri-plugin-paigares-pen -p tauri-plugin-paigares-android` | 5 passed, the capability check included (CI, desktop lane, Linux leg) |
| 8 | `cargo test --locked --doc` | passed; no doc tests yet |
| 9 | `cargo build --locked --target wasm32-unknown-unknown -p paigares-ink -p paigares-model -p paigares-geom -p paigares-doc` | built |
| 10 | `cargo build --locked --target wasm32-unknown-unknown -p paigares-core --no-default-features --features web` | built |
| 11 | `cargo run -p xtask -- themes --check` and `cargo xtask themes --check` | 19 variants pass, generated files up to date, the 10 entries approved by the owner on 13.12.2026 |
| 12 | `cargo xtask themes --check --strict` | exit 0 after the owner approved the 10 entries on 13.12.2026 |
| 13 | `cargo deny check licenses bans sources` | `bans ok, licenses ok, sources ok`, with 22 duplicate-version warnings (`multiple-versions = "warn"`) |
| 14 | `cargo deny --locked check` | `advisories ok, bans ok, licenses ok, sources ok` |
| 15 | `bash .github/scripts/release-gates.sh` | exit 1, as intended: only the placeholder `THIRD_PARTY_NOTICES.md` fails (licences and themes decided on 13.12.2026; no theme licence is marked as changed any more) |
| 16 | `pnpm install --frozen-lockfile` | lockfile up to date |
| 17 | `pnpm -r build`, `pnpm run build` | all packages built, `@paigares/design` through `cargo xtask themes`; UI 67.2 KB JS (24.9 KB gzip), 8.5 KB CSS gzip |
| 18 | `pnpm run test` | 67 Vitest tests passed: api 5, preview 5, i18n 11, ui 46 |
| 19 | `pnpm run check` | tsc for api, ink, preview, e2e; svelte-check 0 errors, 0 warnings; i18n check; licence gate: 24 shipped packages allowed |
| 20 | `pnpm i18n:check` | 84 messages in de and en, keys and inputs match, glossary clean |
| 21 | `pnpm lint` | ESLint and Prettier clean |
| 22 | `node tools/behave-audit/index.mjs` | 26 files, 15 checks, no count above the baseline |
| 23 | `node --test 'tools/**/*.test.mjs'` | 24 passed |
| 24 | `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/opt/pw-browsers/chromium pnpm e2e --project=chromium` | 11 passed. This machine's Chromium is revision 1243; Playwright 1.66.0 expects 1259, which CI installs. |
| 25 | `shellcheck -x` on every `*.sh` outside `spikes/` | clean (8 scripts) |
| 26 | `bash .github/scripts/release-version.sh --self-test` | all examples pass, `v0.4.0` gives versionCode 400900 |
| 27 | `bash .github/scripts/pr-checks.test.sh` | all 12 cases pass |
| 28 | YAML of `.github/`, `deploy/compose.yaml`, `pnpm-workspace.yaml` through PyYAML | 11 files parse |
| 29 | `actionlint` with shellcheck | clean (`ci.yml`, `labels.yml`, `release.yml`, `test-build.yml`) |
| 30 | `zizmor --offline --min-severity medium .github/workflows` | no findings |
| 31 | `docker compose --env-file deploy/.env.example -f deploy/compose.yaml --profile ai --profile latex --profile tailscale config --quiet` | valid; resolves `ghcr.io/sirjulss/paigares:0.4.0`; without `PAIGARES_VERSION` it stops with "set PAIGARES_VERSION in deploy/.env" |
| 32 | Dockerfile builder uses the Rust version of `rust-toolchain.toml` | `rust:1.97.0-slim-trixie` |
| 33 | `paigares serve --listen unix:<dir>/paigares.sqlite` with a regular file at that path (F02) | refused with "exists and is not a socket"; the file keeps its content |
| 34 | `PROPTEST_CASES=1024 cargo test -p paigares-ink --test roundtrip -- long_strokes_round_trip` (F09) | 0.35 s (82.6 s before) |
| 35 | `cmp` of `docs/plan.md` with the approved plan, `sha256sum docs/plan.md` | identical; SHA-256 as above |

Every command that `pr-fast` and `pr-e2e` run is in this table, except `pr-checks.sh` on a real pull request (its test covers it), `regression-proof.sh`, the browser installation, the WebKit project and the image build. Two commands differ only by machine: CI finds the shell scripts with `git ls-files`, and zizmor runs online there with the workflow token.

### What could not run here

- **WebKit:** this container has no WebKit build for Playwright, and the browser download host is not reachable. `pr-e2e` installs Chromium and WebKit and runs both.
- **Windows, macOS and Android:** the `desktop` lane needs hosted runners; the `android` lane needs an NDK, and its APK and Kotlin steps wait for `crates/app/gen/android` (SP-INK-ANDROID).
- **Server image and test builds:** `deb.debian.org` is blocked, so neither the image nor `test-build.yml` could run here; budget row 14 (image ≤ 120 MB) is unmeasured. The bundles (`tauri build --bundles deb,rpm,pacman`) were not built locally either; their first run is the first push to `main`.
- **Model hashes and revisions:** Hugging Face is blocked; `models/manifest.toml` marks them TODO and the downloader must refuse such entries.
- **Lane times (F14):** `pr-fast` must finish in 12 min. The Linux app's lints and tests moved to the `desktop` lane (20 min) beforehand, so `pr-fast` no longer installs WebKitGTK or compiles Tauri; the first cold and warm runs on GitHub still have to be measured.

## Open until 0.4

The plan's exit for M0 (every spike decided, golden baseline, five interviews) no longer gates anything: spikes run where a release needs them, and interviews, UX studies and usability test 1 follow after 0.4. Until 0.4 each test has the plan's acceptance:

| Release | Target | Contents | Acceptance | Still missing |
| --- | --- | --- | --- | --- |
| Test 1 | 20.12.2026 | Writing and saving on R1: Bibliothek, course with lectures, editor with 4 pens, eraser, lasso, undo across all pages, paper types, page overview, trash, settings, house theme light and dark, German and English; Linux pen helper with fallback to Pointer Events | 100 `kill -9` lose at most the last stroke; round ≥ 9 for every screen; budget rows 1, 2, 5, 9, 12; the owner's test on R1 | The core commands, the ink engine, the store, every screen but the first start of the Bibliothek, SP-PEN-LINUX, `tools/beauty-shots` v2 and the official rounds, the kill harness, the latency tools. Checklist: [`docs/runbooks/test-1.md`](../runbooks/test-1.md); builds: `test-build.yml`. |
| Test 2 | 27.12.2026 | Home server with accounts, pairing, sync and backups; Android app (phone reads, tablet writes); PDF slides with writing space; search; all 19 themes; import of the owner's 0.3 notes | 2 devices converge after an offline phase without loss (property tests I1 to I5, I12, I14); backup, restore, `verify`; import with equal counts; the owner's test on R1 and R2 | Sync, accounts and backups, SP-LORO, the Android project, the importer's wiring, the 10 theme entries (approved). |
| Test 3 | 31.12.2026 | Reading with the 0.3 model (Qwen3-VL-2B) on the home server or R1; views Handschrift, Beides, Reinschrift; check list; study PDF with Typst and the own formula converter from SP-PDF; handwriting PDF; LaTeX project | Budget row 10; ≥ 99 % of the formulas convert; correction ≤ 2 taps, export ≤ 3; the owner's test | Recognition, the converter in `crates/export`, the SP-PDF owner decisions (made). |
| 0.4 | 01.01.2027 | Tests 1 to 3 | No open P0 or P1 bug; the owner's approval | `release-gates.sh` green: every licence, theme and notice decision made, `THIRD_PARTY_NOTICES.md` generated. |

### Spikes

- **SP-PDF passed** (`docs/spikes.md`, ADR-0015 Accepted, code in `spikes/sp-pdf/`): the own converter converts 655 of 656 formulas (99.85 %; MiTeX 0.2.4 none as published, 90.2 % patched); 30 pages in 237.7 ms on the build machine. Decided by the owner on 13.12.2026: text font NewCM10-Book (NewCM10-Regular is GPL-3.0 with font exception), the W3C and CC0 data inside Typst allowed, the 15 MB limit means the download (11.97 MB as xz). Open with the owner: the visual check of 200 formulas on the contact sheet, which stays on the build machine (`/home/user/paigares-spikes/sp-pdf/contact-sheet/`) and is rebuilt with the commands in `RESULTS.md` section 11. Phone speed and APK growth are measured once the Android app exists.
- **SP-MODELS is paused** until after 0.4; Qwen3-VL-2B reads as in 0.3. Its first runs on synthetic data stay on the build machine.
- **SP-PEN-LINUX** runs as part of Test 1, **SP-LORO** as part of Test 2. The others run when a release needs them, otherwise their fallback applies.
- **UX-TNUM**, the golden set v0, the five interviews and the budget measurements follow after 0.4 or with the release that needs them.

### Needs devices

| Spike | Devices | Release |
| --- | --- | --- |
| SP-PEN-LINUX | R1 under niri, GNOME and KDE; the 240-fps camera rig | Test 1 |
| SP-INK-ANDROID | R3 and R5, borrowed if needed; the camera rig | when the Android writing needs it (Test 2) |
| SP-RENDERER, SP-IPC-ANDROID, SP-LLAMA-ANDROID | an emulator (R4 on R7); R2 for one confirming run of SP-RENDERER | when a release needs them |
| SP-BG-UPLOAD | R2 and R1 | with the board photo (0.6) |
| SP-PHONE-AI | R2 during one lecture | when a release needs it |
| SP-TAILNET | the owner's tailnet with MagicDNS and HTTPS certificates | with the home server (Test 2) |
| SP-IPAD | R8, or Playwright WebKit without pressure | when a release needs it |

### Needs the GitHub repository

- **Publishing:** the rebuild goes into `SirJulss/paigares` on top of the 0.3 history, without force-push. The first commit replaces the 0.3 tree with `docs/plan.md` and `docs/design/`; the second brings the scaffold. This repository has no commits yet.
- **The owner's steps 1 to 8** of the plan: visibility, Actions permissions, a ruleset with `ci-ok` required, the `release` environment with the Android keystore secrets, Dependabot and secret scanning, the lab on R7 with its token, Tailscale settings, the devices. The labels workflow creates the new label `no-visual-change`.
- **First runs:** `ci-ok` on a pull request (with lane times), `test-build.yml` on the first push to `main`, the weekly release dry run, the `labels` workflow, zizmor's online audits, the image build in `pr-e2e`.

### Owner decisions

1. **Licence exceptions (F06). Decided by the owner on 13.12.2026:** all approved as named, per-crate exceptions, now above the (empty) block "pending owner decision" in `deny.toml`. The Typst data licences (W3C Document License, CC0-1.0) are allowed under the same notice-only rule; GPL and LGPL stay out of every bundle. Found in the dependency graph, none can go without replacing Loro or Tauri. The result is a line in the approved plan.

   | Licence | Crates | Comes from | In the binaries? |
   | --- | --- | --- | --- |
   | MPL-2.0 | imbl, imbl-sized-chunks | Loro | yes |
   | MPL-2.0 | cssparser-macros | Tauri (cssparser) | no, build time |
   | BSL-1.0 | xxhash-rust | Loro | yes |
   | BSL-1.0 | clipboard-win, error-code | Tauri clipboard plugin | Windows only |
   | Unicode-3.0 for code | icu_collections, icu_locale_core, icu_normalizer, icu_properties, icu_provider, litemap, potential_utf, tinystr, writeable, yoke, zerofrom, zerotrie, zerovec; the derive crates yoke-derive, zerofrom-derive, zerovec-derive | url through idna (Tauri, reqwest) | yes; the derive crates no |
   | CC0-1.0 as the only licence | tiny-keccak | Tauri deep-link plugin on Linux (const-random) | no, build time |
   | Apache-2.0 WITH LLVM-exception as the only licence | target-lexicon | GTK sys crates (system-deps) | no, build time |

   Pinning `idna_adapter` 1.1.0 (unicode-rs back end) would drop icu_normalizer, but urlpattern (Tauri) still needs icu_properties, so the ICU exception cannot disappear completely.
2. **Themes (F07). Decided by the owner on 13.12.2026:** all 10 entries are approved in `themes/gate.toml`; `--strict` passes. They were: 7 token moves above ΔL 0.08 (catppuccin-latte syn-*, nord danger and hl-*, rose-pine syn-keyword, rose-pine-dawn warning and syn-*, kanagawa-lotus syn-*) and the highlighter bands on Latte, Gruvbox Light and Lotus, which reach about 1.13 to 1.2:1 against the 1.3:1 row. The release gates and the weekly dry run run `--strict`.
3. **Theme licence notices (F17).** The Nord and Kanagawa licence files name the project instead of the person in the copyright line, because of the identity rule; the MIT licence asks for the notice itself. The release gates fail while these files say they changed the upstream line. Proposed: exempt verbatim third-party copyright and licence notices from the identity rule (`CLAUDE.md` §7), then restore the upstream lines here and in `THIRD_PARTY_NOTICES.md`. Gruvbox has no licence file; its README says MIT/X11. Tokyo Night (folke) is Apache-2.0, as the plan's decision line says.
4. **The exercise sheet's budget (found while fixing F20).** With "Abgeben" counted, the editor on an exercise sheet has 13 controls at medium and expanded width, one above the plan's 12. Either one bar action moves into ⋮ on the sheet, or the sheet header is exempted. Recorded in `OPEN_VIOLATIONS` (`packages/ui/src/actions/states.ts`); decided when the sheet is designed (block M4, release 0.6).
5. **SP-PDF. Decided by the owner on 13.12.2026:** text font NewCM10-Book (GUST; CTAN download pinned by SHA-256 in CI; Libertinus Serif if Book is not GUST), Typst's W3C and CC0 data allowed, budget row 14 measures the download size for installers and APK (Typst adds about 12 MB compressed, 34 MB installed). Open: the visual check (see Spikes).
6. **`.ux-profile.md`:** sign (exceptions E1 to E6).
7. **Distribution channels** (ADR-0035).
8. **Bibliothek copy and header:** the open questions in `docs/screens/library.md` ("Kurs" four times; search, filter and ⋮ left out until they work).

### Decision lines owed to the plan

`docs/plan.md` must stay identical to the approved plan, so these lines are proposed here for "Entscheidungen beim Bau" in the approved plan; the next copy brings them into the repository.

- **13.12.2026, Testversionen:** Der Workflow „Test builds“ baut bei jedem Push auf `main` deb, rpm und ein Arch-Paket für R1, das Server-Image und, sobald es das Android-Projekt gibt, eine Debug-APK; die Artefakte bleiben 30 Tage.
- **13.12.2026, Release-Gates:** Ein Release entsteht erst, wenn keine Lizenz-, Theme- oder Hinweis-Entscheidung mehr offen ist (`release-gates.sh`); Pull Requests laufen mit den offenen Ausnahmen weiter. Der Release-Workflow läuft wöchentlich und bei Änderungen an ihm als Trockenlauf.
- **13.12.2026, Versionen:** Der Workspace trägt bis zum ersten Tag `0.4.0-alpha.0`; `min_client` ist `0.4.0-alpha.0`. Image-Tags `X.Y`, `X` und `latest` gibt es erst ab 1.0, 0.x trägt nur seine volle Version; `deploy/.env` nennt sie.
- **13.12.2026, Release-Notizen:** Sie kommen aus `CHANGELOG.md` und `CHANGELOG.de.md`; jeder Pull Request mit Changelog-Zeile ändert beide.
- **13.12.2026, CI:** Die Linux-App wird in der Spur `desktop` geprüft (ubuntu-24.04 neben Windows und macOS), damit `pr-fast` in 12 Minuten bleibt.
- **13.12.2026, Schönheitsrunde im CI:** Ein Pull Request, der Screens, Komponenten, Styles oder `packages/design` ändert, braucht das Label `ui` oder `no-visual-change`; mit `ui` braucht jeder geänderte Screen seine Spezifikation und einen neuen Rundenordner mit allen Berichten und „Result: pass“.
- **13.12.2026, Bibliothek:** Der erste Start kommt ohne offizielle Runde ins Gerüst; seine Runde läuft vor Test 1 mit `tools/beauty-shots` v2 und gilt bis zur Ankerwahl als „unkalibriert“.
- **13.12.2026, Zählregel:** Bedienelemente im Inhalt zählen mit, nur Listenzeilen nicht. Die Aktionen des ersten Starts (3, mit 0.3-Import 4 von 8) stehen trotz Frequenz R in Ruhe; das ist die einzige Ausnahme von „in Ruhe nur M und L“.
- **13.12.2026, Hello:** `/api/v1/hello` liefert dazu `kernel`. `name` kommt aus der Einstellung `server.name` (Standard „Paigares“), `instance` aus `<data_dir>/instance-id`, bis der Speicher die ID in `meta` übernimmt.
- **13.12.2026, Regionen-Hash:** Anders als Architektur §4.5 gehen die Zahl der Striche und pro Strich ein Byte „Transformation vorhanden“ in den Hash ein, damit verschiedene Strichlisten nie dieselben Bytes ergeben.
- **13.12.2026, 0.3-Importer:** Ein 0.3-Strich mit mehr als 65.535 Punkten wird zu mehreren Strichen; jeder Teil bekommt seine eigene ID (Teilnummer in der Ableitung).

## Review findings

| Id | Severity | What was done | Status |
| --- | --- | --- | --- |
| F01 | blocker | Plan copied byte for byte, SHA-256 above. `docs/spikes.md` (column "When", SP-PDF passed with its numbers, SP-MODELS paused), ADR-0015 Accepted with the spike result, ADR-0035 rewritten for 0.4 to 1.0 and test builds, ADR-0002, 0006, 0013 and the ADR index updated, "Open in M0" replaced by the Test 1 to 3 rows. SP-PDF's code in `spikes/sp-pdf/`. | fixed |
| F02 | major | `bind()` replaces only a socket; a regular file, a directory or any symlink at the listen path is an error (`AlreadyExists`). Two regression tests, which fail on the old code and pass with the fix; the original command now stops with "exists and is not a socket" and leaves the file intact. | fixed |
| F03 | major | `meta` requires the `.dev` id for every 0.x version and every pre-release; "Paigares Next" and `paigares-next`; version `0.4.0-alpha.0` everywhere; `MIN_CLIENT` 0.4.0-alpha.0 with a test that it never exceeds the server's version; `v0.4.0 400900` and more in the self-test; `X.Y`, `X` and `latest` only from 1.0 on; compose requires `PAIGARES_VERSION`, the example names 0.4.0; ADR-0028, ADR-0035 and the runbook updated. | fixed |
| F04 | major | `.github/workflows/test-build.yml`: deb, rpm and an Arch package, the server image as a Docker archive after a smoke test, the debug APK once the Android project exists; 30 days, names with the commit. Linked from the Test 1 checklist. | fixed |
| F05 | major | `pr-checks.sh` fails UI changes without `ui` or `no-visual-change`, and `ui` pull requests without spec, a new complete round folder and `Result: pass`; 12 cases in `pr-checks.test.sh`, run in `pr-fast`. The official round for the Bibliothek could not run in this pass (no `tools/beauty-shots` v2, no anchors, no fresh rater agents); the exception is a proposed decision line, and the round is part of Test 1. | fixed; round owed |
| F06 | major | Pending exceptions marked in `deny.toml`; `release-gates.sh` checks the licences without them, in the release workflow before anything is published. | fixed; owner decision made on 13.12.2026 |
| F07 | major | `cargo xtask themes --check --strict` in the release gates and in the weekly dry run. | fixed; owner decision made on 13.12.2026 |
| F08 | minor | `ids::stroke(slug, page, stroke, part)`; `stroke_from_v03` returns `(StrokeId, Stroke)` pairs; tests for a 65,545-point stroke and for the frozen derivations. | fixed |
| F09 | minor | `long_strokes_round_trip` runs 8 fixed cases through `TestRunner`: 0.35 s with `PROPTEST_CASES=1024` (was 82.6 s). Convention in `CLAUDE.md`. | fixed |
| F10 | minor | `crates/ink/tests/golden.rs`: three strokes with their exact bytes, written from the README's table by a separate encoder; the crate's encoder agrees. | fixed |
| F11 | minor | The stubs exit with code 2; the CLI test asserts it. | fixed |
| F12 | minor | The pen plugin is a Linux-only and the Android plugin an Android-only dependency of the app. | fixed |
| F13 | minor | actionlint in `pr-fast`; the release workflow runs as a dry run every Monday and for pull requests that change it or its scripts. | fixed |
| F14 | minor | The Linux app moved to a `desktop` leg on ubuntu-24.04. Not done: one shared cache key per OS, because the lanes build different targets and a cache key cannot be overwritten, so one lane would restore another lane's unusable cache. The measurement waits for GitHub. | partly; measurement open |
| F15 | minor | `core:default` removed; `crates/app/tests/capabilities.rs` fails on any `core:` permission and on anything outside architecture §12. | fixed |
| F16 | minor | `instance`, `name` and `time` in the hello; settings `server.data_dir` and `server.name`; the instance id is created once and kept. | fixed |
| F17 | minor | Not restored: the identity rule of this repository forbids the names, so only the owner can exempt the notices. The release gates fail while the notices are changed. | rejected until the owner decides |
| F18 | minor | `CHANGELOG.de.md`; the release notes carry both languages; `pr-checks.sh` requires both when Unreleased changes. | fixed |
| F19 | minor | Three audit checks: colour functions, named colours on colour properties, raw px lengths (allowed: 0px, 1px, media and container queries). Baseline 0. | fixed |
| F20 | minor | Content counts against the budget and the frequency rule; only list rows (`row`) do not. The first-start exception is an asserted list. This found the exercise-sheet breach (owner decision 4). | fixed |
| F21 | minor | The region hash takes the member count and a presence byte before `xf`; tests for the presence and for parsing the input back. | fixed |

## Deviations from the plan

| # | Deviation | Where | Reason |
| --- | --- | --- | --- |
| 1 | `paigares-app` declares rust-version 1.94 instead of the MSRV 1.92 | `crates/app/Cargo.toml` | The pinned tauri-plugin-dialog 2.9.0 and tauri-plugin-fs 2.8.0 require 1.94 (decision line in the plan). |
| 2 | Licence exceptions beyond the plan's named list, approved by the owner on 13.12.2026 | `deny.toml`, `release-gates.sh` | Owner decision 1. |
| 3 | 11 adjusted theme variants, per-colour highlighter opacity, derived tints lighten up to 8 % before palette colours move, extra gate rows from the interface document | `themes/`, `crates/xtask` | Decision lines in the plan; the 10 gate entries were approved by the owner (decision 2). |
| 4 | 0.3 import ids by BLAKE3 key derivation over length-prefixed parts, with a part index for split strokes | `crates/import-v03` | Decision line in the plan; the part index is a proposed line. |
| 5 | The stroke decoder rejects more than the architecture lists | `crates/ink` | Decision line in the plan. |
| 6 | Tool, ink and highlighter enums live in `ink`; `model` re-exports them | `crates/ink`, `crates/model` | The codec needs them, and `ink` sits below `model`. |
| 7 | The Bibliothek's first start shows no search, filter or ⋮; its four actions count against the budget, and their frequency R is the one listed exception | `packages/ui` | Dead controls would break P3 (decision line in the plan); the exception is a proposed line. |
| 8 | ADR-0017 is Proposed, not Accepted | `docs/adr/` | It waits for SP-IPC-ANDROID (decision line in the plan). |
| 9 | Theme sources: Nord at a develop commit, Gruvbox at a master commit, Dracula and Alucard from `dracula/cursor`; Gruvbox in Medium only | `themes/*/palette.toml` | Upstream state; commits and SHA-256 sums are in each palette file. |
| 10 | Version `0.4.0-alpha.0` and `min_client` 0.4.0-alpha.0 | `Cargo.toml`, `crates/server` | The plan's first release is 0.4; proposed line "Versionen". |
| 11 | `deny.toml` and `CLAUDE.md` treat Unicode-3.0 (data), CC0-1.0 (alternative) and the SQLite dedication as allowed | `deny.toml`, `CLAUDE.md` | The plan records the owner's approval of 13.12.2026. |
| 12 | The hello also carries `kernel`; `name` comes from a setting `server.name` the architecture does not list | `crates/model`, `crates/server` | Proposed line "Hello". |
| 13 | The region hash input differs from architecture §4.5 | `crates/geom` | F21; proposed line "Regionen-Hash". |
| 14 | Test builds also produce an Arch package, beyond the reviewed deb and rpm | `test-build.yml` | R1, the test device, runs CachyOS; proposed line "Testversionen". |
| 15 | The release gates also require a generated `THIRD_PARTY_NOTICES.md` and unchanged third-party notices | `release-gates.sh` | MIT asks for the notices in every copy; owner decision 3. |

## Changes in this pass

Besides the findings: `deploy/paigares.example.toml` documents `data_dir` and `name`; the READMEs describe the release plan and the local server run with `PAIGARES_SERVER_DATA_DIR`; the labels include `no-visual-change`; the PR template asks for both changelogs; `docs/reviews/README.md` and the `schoenheit` skill describe the `Result:` line CI reads; ESLint ignores `spikes/`, and the CI shellcheck skips it.
