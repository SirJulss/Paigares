# CLAUDE.md

Rules for agents working in this repository. Paigares 1.0 is a pen-first, offline-first notebook for computer science lectures and their maths: the handwriting is the source, a typeset LaTeX view (Reinschrift) is derived from it, and a self-hosted home server syncs the devices. The owner is SirJulss.

## 1. The plan decides

- **`docs/plan.md` is binding.** It is German and approved by the owner. Read the sections that concern your task before you write code or docs.
- **Where the plan is silent** and the design documents in `docs/design/` contradict each other, one document decides per topic:
  - `architecture.md`: crates, data formats, ADR numbers;
  - `process.md`: gates, budgets, spikes;
  - `ux-design-system.md`: tokens, fonts, inks, texts;
  - `product-spec.md`: flows.

  Record every such decision as one line in `docs/plan.md`, in the same pull request.
- **Decisions live in `docs/adr/`** (ADR-0001 to ADR-0036, index in its README). An Accepted ADR changes only through a new ADR that supersedes it. A Proposed ADR waits for its spike (`docs/spikes.md`); do not build on a fallback before the spike has decided.
- **Scope:** the plan's scope table ("Umfang") is the only source for what ships when (v1, v1.1, später, nie). Build nothing marked v1.1, später or nie, and add nothing the table does not list; ask the owner instead.
- **Collaboration with other people** (more accounts, roles, presence, writing together) comes after v1.0 (decided 13 December 2026). v1.0 syncs only the owner's own devices. Author per stroke, peer binding and access checks stay in the data model, so nothing has to migrate later.
- **Paigares 0.3** lives on the branch `v0.3`. Port its behaviour and proven code where the plan's section "Übernahme aus 0.3" says so, never its architecture. Never change 0.3.

## 2. Where things live

| Path | What |
| --- | --- |
| `crates/` | The Rust workspace: edition 2024, MSRV 1.92, toolchain pinned in `rust-toolchain.toml`; `crates/hypher` is a patched copy of a published crate and no member |
| `packages/ui` | `@paigares/ui`, the Svelte 5 app; builds to `packages/ui/dist`, which Tauri embeds |
| `packages/{ink,api,design,i18n,preview}` | Ink engine, typed `Backend`, design tokens and generated themes, messages with glossary, KaTeX and diagram preview |
| `e2e/` | Playwright: flows, budgets, axe, screenshots |
| `themes/` | Upstream palettes with licence and source; `cargo xtask themes` turns them into `packages/design/generated/` |
| `tools/` | `behave-audit`, and from M0 and M1 `latency`, `devicecheck`, `beauty-shots` v2, `synth` |
| `lab/`, `deploy/`, `fuzz/` | Nightly lab on R7; compose, image and server config; cargo-fuzz targets |
| `spikes/` | Code of finished spikes, kept as a record; never built, linted or shipped |
| `licenses/` | What `cargo xtask licenses` cannot read from a manifest: ported code, fonts, the npm packages in the UI, licence texts |
| `models/manifest.toml` | Models and llama-server runtimes, pinned by hash, with licences |
| `docs/plan.md` | The plan (German) |
| `docs/design/` | The drafts, their two reviews and the research reports; history, never edited |
| `docs/adr/`, `docs/spikes.md` | Decisions; spikes and UX studies with exit criteria |
| `docs/budgets.md`, `docs/devices.md` | The 20 performance budgets; the reference devices R1 to R8 |
| `docs/screens/` | One spec per screen, from `_template.md` |
| `docs/reviews/` | Evidence of the beauty rounds |
| `docs/research/`, `docs/runbooks/`, `docs/failure-days/` | Interviews and usability tests; runbooks; failure-injection reports |
| `docs/status/` | Where a milestone stands: what exists, how it was verified, what is open |
| `.ux-profile.md` | The product profile the UI skills read; the owner signs it |
| `.claude/skills/schoenheit/`, `.claude/agents/schoenheitsbewerter.md` | The beauty round and its rater |
| `ui-ux-audit.json`, `ui-ux-baseline.json` | Patterns and ratchet of `tools/behave-audit` |

## 3. Module rules

- **Crates depend only downwards:** `ink → model → geom → doc → {store, sync, recognize, export} → core → {server, app}`. Beside the chain: `import-v03` (on `ink`, `model`, `doc`), `testkit` (on `ink`, `model`), the two plugins (on nothing of ours; only `app` uses them) and `xtask`. Look at `[dependencies]` in every review until a crate-graph test in CI does it.
- **Network code** only in `sync`, `recognize` and `server`.
- **No business logic in `app` or `server`.** Every feature is a `Command` or `Query` in `paigares-model` with a handler in `paigares-core`. `crates/app` stays at most 1,000 lines.
- **WASM:** `ink`, `model`, `geom`, `doc` and `core --no-default-features --features web` build for wasm32 in every PR. Blocks are derived deterministically: only `libm` for maths, native and wasm32 give the same output.
- **Types:** `cargo xtask codegen --check` keeps the TypeScript types equal to the Rust types (from M1).
- **UI packages:** `ui` imports `api`, `ink`, `design`, `i18n` and `preview`, never the reverse. `ink` imports no Svelte. Only `packages/api/src/tauri.ts` and `packages/ink/src/input/` import Tauri. ESLint enforces this.
- **UI code:** components use semantic tokens only, no raw colours or sizes. Every visible control comes from the action registry in `@paigares/ui` with a frequency. While the pen is down the UI neither calls the core nor writes to the DOM, and an idle screen runs no timer and no animation frame.
- **No HTTP server in the apps.** Tauri IPC and the GET-only `pg://` scheme only (ADR-0017).

## 4. Process rules

- **No screen without a spec and a passed beauty round.** A pull request that adds or changes a screen needs `docs/screens/<id>.md` first and merges only after the round passed: the lower score of two raters is at least the tier's bar in Minimalismus, Gesamtwirkung (light and dark) and Praktikabilität, and "Ist zu viel auf dem Bildschirm?" is Nein. Run the skill `schoenheit`; the evidence goes to a new `docs/reviews/<id>/<date>/` whose `summary.md` says `Result: pass`. Label the pull request `ui`. CI (`.github/scripts/pr-checks.sh`) fails a pull request that touches `packages/ui/src/{screens,components,styles}/`, `packages/ui/index.html` or `packages/design/` without the label `ui` or `no-visual-change`, and a `ui` pull request without that round. After three failed loops a frequent screen is blocked until the owner decides.
- **The beauty gate has two tiers** (ADR-0036). Screens with actions of frequency M or L (Editor, Bibliothek, Kurs, the reader, "Zu prüfen", card study) need 9. Rare screens with only W and R actions (Einstellungen, Papierkorb, Export, Koppeln) pass with 8, never block a release, and their open findings become issues.
- **Use before build.** Every version survives one of the owner's real lectures before the next feature block starts. The owner's verdict after it outweighs any rating round.
- **Lecture tests as a normal student.** In the lecture the owner only writes, never debugs. Whatever fails there is a product bug, and every lost stroke is P0. After each lecture the owner answers three questions: what disturbed the writing, was anything lost, and was everything searched for found.
- **The three biggest annoyances first.** The three things that disturb writing most in a lecture test become the next release; new features wait until they are fixed.
- **A dependency needs a reason.** A library enters the product only when it meets a concrete need better than our own code would. Its ADR names that need and how updates, failures and compatibility are handled.
- **No infrastructure in advance.** The lab, `tools/devicecheck`, the camera rig and nightly runs come only when a release needs them.
- **Models are interchangeable.** Recognition goes only through the `Recognizer` interface; prompts and models live in `models/manifest.toml`. Switching a model changes no product code.
- **Uncertain readings export as ink** until the owner confirms them.
- **Notation:** versions always with v (v0.4, v1.0); dates written out ("1 January 2027").
- **A regression test before every fix.** A `bug` pull request contains a test that fails on the base and passes with the fix; the `regression-proof` job checks it. Bugs only Playwright can show link the failing run. Minimised crash inputs join the fuzz corpus.
- **Budgets are gates.** The rows in `docs/budgets.md` never get worse. A PR row that is missed fails the pull request; a nightly row opens a `perf-regression` issue, and no `v*` tag is set while it is open. A new hot path brings its measurement.
- **The only required check is `ci-ok`.** It passes when every lane (`pr-fast`, `pr-e2e`, `server-image`, `desktop`, `android`) passed or had nothing to do.
- **Milestone-end review.** At the end of every milestone, fresh agents review the milestone's diff: `/code-review max`, `/security-review`, and a red team that has to deliver at least 5 failing tests. This file explicitly asks for `/code-review max` at this step, and only here. Elsewhere use `high` for the core and sync code (process §6 names `ink`, `model`, `core`, `sync` and `server`) and `medium` for the rest. Open findings block the milestone.
- **Weekly bug hunt.** 90 minutes by agents, the focus rotating over six weeks: sync and data, pen and input, recognition and export, resources, server and web, states and language. An adversary agent has to deliver failing tests, not opinions. Triage: P0 data loss or a crash on the pen path stops all other work; P1 within the week; P2 within the milestone; P3 to the beauty backlog. The owner gets a five-line report.
- **Monthly failure-injection day** in the first week, with a licence and debt audit; the report goes to `docs/failure-days/<YYYY-MM>.md`.
- **Spikes** are time-boxed, end in their ADR with the measured values, and their code stays under `spikes/`. Since 13.12.2026 a spike runs only when a release needs it; otherwise its fallback applies (`docs/spikes.md`).
- **Property tests:** `PROPTEST_CASES` sets the case count (256 per pull request, 100k nightly, 1M weekly), and the `proptest!` macro lets it override any count in the test. A property whose single case takes more than about 10 ms runs with a fixed count through `TestRunner` in a plain `#[test]` instead (`crates/ink/tests/roundtrip.rs`, `long_strokes_round_trip`), so the nightly run stays inside its time. The sync property tests follow this rule.
- **Reviews:** whoever built a change never reviews it. `/security-review` for every change to the server, sync, IPC, importers, TeX or Typst, and the photo pipeline.
- **Changelog:** a change users notice adds a line under `## [Unreleased]` in `CHANGELOG.md` and the same line in German in `CHANGELOG.de.md` (release notes come in both languages); anything else carries the label `no-changelog`.
- **Releases and test versions** (plan, "Releases statt großem Wurf"; ADR-0035): test versions are CI artefacts of `.github/workflows/test-build.yml` on every push to `main`; the owner tags `v0.4.0` to `v0.9.0`, then `v1.0.0`. 0.x installs as "Paigares Next" (`io.github.sirjulss.paigares.dev`) next to 0.3. `.github/scripts/release-gates.sh` blocks a release while an owner decision is pending: a licence exception, a theme entry in `themes/gate.toml`, or an incomplete third-party notice.
- **Agents by task** (owner's rule, 13.12.2026): pick the model and effort for each agent by its task. Haiku or Sonnet at low effort for mechanical work and check runs; Sonnet or Opus at medium effort for normal features and screens; Fable at high effort only for the hard parts (sync, ink engine, crash safety, the pen path) and for final reviews.
- **Working mode:** branches and pull requests; merge when `ci-ok` is green and changed screens passed their round. The owner is needed for blocked screens, release tags, secrets and device tests, not for approving pull requests.

### Skills per step

From the plan ("Skills pro Schritt"):

| Step | Skills |
| --- | --- |
| Planning | `system-design-skills:requirements-scoping`, `engineering:testing-strategy`, `design:user-research`, `design:research-synthesis` |
| Architecture | `engineering:architecture`, `system-design-skills:design` with `consistency-coordination`, `data-storage`, `blob-store`, `api-design`, `task-scheduling`, `caching`, `distributed-search`, `resilience-failure`, `back-of-the-envelope`, `observability`, `architecture-diagram` |
| Before a screen | `vectorlab-ux-skills:page-patterns`, `surfaces`; `ui-ux-behaves:ui-ux` with the matching sub-skill; `ui-design-review:ui-compare`; `frontend-design:frontend-design`; `design:design-system`, `design:ux-copy`; `unslop:unslop` |
| An open design question | Three concepts, `design:design-critique`, a recommendation |
| Building | VectorLab `typography`, `spacing`, `colour-palette`, `icon-buttons`, `keyboard`, `forms`, `motion`, `reduced-motion`, `empty-states`, `loaders`, `viewports`; `run` |
| After a screen | `schoenheit` v2, `ui-design-review:ui-review`, `ui-ux-behaves:review`, `:walkthrough`, `:copy-check`, `design:accessibility-review`, `vectorlab-ux-skills:ux-audit`, `anti-slop`; fixes with `ui-design-review:ui-polish` |
| Code | `/code-review` (`high` for core and sync, `max` at the milestone end), `/simplify`, `/security-review` for server, sync, IPC, importers, TeX and photos |
| Operations, texts | `engineering:debug`, `engineering:tech-debt`, `dataviz`, `engineering:documentation`, `engineering:deploy-checklist` |

Read `.ux-profile.md` before any UI work; its exceptions (trash is not destructive, the editor is a canvas, lists paginate above 50 rows, and others) override the skills' defaults.

## 5. Commits

- Author every commit as SirJulss with the account's GitHub noreply address, the same author as on the branch `v0.3` (`git log -1 --format='%an <%ae>' origin/v0.3`). This repository never spells out an e-mail address.
- No `Co-Authored-By` or other trailers for Claude or Anthropic, and no mention of them in commit messages.
- Do not name the coding assistant or its model in code, comments or commits. Recognition models such as Qwen3.5-2B are product data and are named where the code needs them.
- Never force-push `main`, and never create, move or delete `v*` tags; only the owner does that.
- Never commit secrets, note content, handwriting samples (they belong to the private golden-set repository) or anyone's personal data.

## 6. Licences

- Paigares is MIT. Bundled dependencies may use MIT, Apache-2.0, BSD, ISC, Zlib and OFL. The owner also allowed on 13.12.2026: Unicode-3.0 (data only), CC0-1.0 (only as an alternative licence), the SQLite public-domain dedication, and the GUST Font License for unmodified New Computer Modern fonts.
- MPL-2.0 only as a named, unmodified exception: axe-core (tests only) and the Tauri dependencies option-ext, cssparser, selectors and dtoa-short.
- Anything else is a named exception for one crate or package in `deny.toml` or `packages/ui/scripts/check-licences.mjs`, never an entry in the global allow list. The owner approved these exceptions on 13.12.2026, each named per crate in `deny.toml`: MPL-2.0 for imbl, imbl-sized-chunks and cssparser-macros (used unmodified); BSL-1.0 for xxhash-rust, clipboard-win and error-code; Unicode-3.0 for the ICU4X code crates that url brings in; CC0-1.0 alone for tiny-keccak (build time only); Apache-2.0 WITH LLVM-exception alone for target-lexicon (build time only). On 20.12.2026 the owner approved, again each named per crate: Unicode-3.0 for the ICU4X crates Typst brings (icu_collator, icu_collator_data, icu_locale, icu_locale_data, icu_locale_fallback, icu_locale_fallback_data, icu_provider_blob, icu_segmenter, icu_segmenter_data) and for the tables of unicode-properties and unicode-normalization; Apache-2.0 WITH LLVM-exception alone for ar_archive_writer (build time only); 0BSD for roman-numerals-rs. On 24.12.2026 the owner approved for parts that no manifest names, each named in `licenses/extra.toml`: in `llama-server` MIT-0 (miniaudio), the Unlicense (base64.hpp) and public domain (two hash files); in Typst's crates LPPL (translated words of Babel and cleveref), CC-BY-SA-3.0 (unmodified citation styles and locales), FSFAP (English hyphenation patterns) and, for syntax definitions, WTFPL, the Unlicense and the terms of Sublime Text's default packages. The block "pending owner decision" of `deny.toml` is empty and stays for later finds; `.github/scripts/release-gates.sh` cuts it out, so a release never ships an undecided licence.
- Typst data, under the same rule (notice only): the W3C Document License (HTML, ARIA and MathML data) and CC0-1.0 (ICC profiles) are allowed.
- PDF text font: NewCM10-Book (GUST Font License), not NewCM10-Regular (GPL-3.0 with font exception). CI downloads it from CTAN, pinned by SHA-256. If Book turns out not to be under GUST, the PDF uses Libertinus Serif (OFL).
- Nothing GPL or LGPL in a bundle: no CeTZ, no AppImage; TeX Live only in the optional `latexd` container. rustls uses `rustls-platform-verifier`, never `webpki-roots`.
- Model weights trained on non-commercial data are never bundled or mirrored; they are an opt-in download behind a licence notice (ADR-0013).
- `cargo deny check`, the npm licence script and `cargo xtask licenses` (crates, npm packages, fonts, ported code, data inside crates, the model manifest) are the gate. `cargo xtask licenses` also writes `THIRD_PARTY_NOTICES.md`, which every package carries; never edit that file by hand. Ported code, fonts and data that no manifest names get an entry in `licenses/extra.toml`, a new npm package in the UI a line in `licenses/npm.json`. A licence the owner has not decided on is `pending` there: pull requests pass, a release does not.

## 7. Language and privacy

- Code, comments, docs and ADRs in English. `docs/plan.md` stays German. `README.md` is English, `README.de.md` German.
- The UI speaks German and English: `packages/i18n/messages/{de,en}.json` change together and follow `packages/i18n/glossary.json`. German uses "du"; buttons name the action ("PDF exportieren"), never "OK"; no middle dots in meta lines; the UI names the kind ("Vorlesung 9", "Blatt 5"), never "Termin".
- Prose is plain: no marketing tone, no em dashes. Run `unslop:unslop` on user-facing text.
- Never write the owner's or any other private person's e-mail address or real name. The only identity of the owner in this repository is the public handle SirJulss, with its GitHub noreply address in the commit author (section 5). Copyright and licence notices of third-party projects are the exception: they are copied verbatim where their licences require it (`themes/*/LICENSE`, `THIRD_PARTY_NOTICES.md`). Logs, crash reports, issues and reviews never contain note content. Participants in user research are P1 to P5.

## 8. Commands

```sh
cargo test                          # Rust workspace (CI: cargo nextest run --locked)
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all --check
cargo xtask themes --check          # theme tokens and the contrast gate
cargo deny check                    # licences, advisories, bans, sources
pnpm install
cargo xtask licenses                # writes THIRD_PARTY_NOTICES.md (--check compares); run it after a dependency change
pnpm run build && pnpm run test     # the Svelte UI and its packages, Vitest
pnpm run check && pnpm run lint     # svelte-check and tsc; ESLint and Prettier
pnpm run i18n:check                 # German and English key parity, glossary
pnpm run e2e                        # Playwright, Chromium and WebKit
pnpm run e2e -- --project=chromium  # Chromium only (PLAYWRIGHT_CHROMIUM_EXECUTABLE for a local Chromium)
node tools/behave-audit/index.mjs   # behave audit against ui-ux-baseline.json
bash .github/scripts/pr-checks.test.sh       # the pull-request process checks
bash .github/scripts/release-gates.sh        # what a release needs beyond ci-ok (owner decisions)
```
