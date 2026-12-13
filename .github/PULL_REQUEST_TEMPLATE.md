## What and why

<!-- One or two sentences. Link the issue or the milestone item. -->

## Checklist

- [ ] **Budgets:** no row in `docs/budgets.md` gets worse; a new hot path has a measurement.
- [ ] **Screens:** if UI files change (`packages/ui/src/{screens,components,styles}/`, `packages/ui/index.html`, `packages/design/`), the label `ui` is set, `docs/screens/<id>.md` exists and the beauty round passed (lower score of both raters at least 9, "zu viel?" Nein), with its reports in a new `docs/reviews/<id>/<date>/`. If no screen looks or behaves differently, the label `no-visual-change` instead.
- [ ] **Bug fix:** the label `bug` is set and the regression test came first: it fails without the fix (Rust in `crates/<crate>/tests/`, or Vitest). Bugs only Playwright shows: link the failing run.
- [ ] **Changelog:** one line under `## [Unreleased]` in `CHANGELOG.md` and the same in German in `CHANGELOG.de.md`, or the label `no-changelog`.
- [ ] **Texts** are in German and English (`packages/i18n/messages/{de,en}.json`) and follow the glossary.
- [ ] **Screenshot baselines** changed only with the label `ui-baseline`, before and after images attached.

## How it was tested

<!-- Commands, devices (R1-R8), screenshots. Leave out note content. -->
