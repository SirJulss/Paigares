# ADR-0034: Quality process

**Status:** Accepted. Partly superseded by [ADR-0036](0036-tiered-beauty-gate.md) (the pass rule of the beauty round: 9 for frequent screens, 8 for rare ones).

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner wants beauty and practicality rounds that only continue at 9 of 10, continuous performance checks and bug hunts, and the installed UI skills used throughout. The design of 0.3 was patched afterwards in three rating rounds.

## Decision

- **Beauty and practicality round:** a PR that adds or changes a screen merges only after a passed round. The spec `docs/screens/<id>.md` comes first; then screenshots and `metrics.json` from `tools/beauty-shots` v2, the caps, two `schoenheitsbewerter` v2 raters in fresh contexts (the lower score counts, a third rater above a gap of 2), anchors rated 9 and 5. Pass: every score ≥ 9 and "zu viel" = Nein. At most three loops with `ui-design-review:ui-polish`; then the screen is blocked until the owner decides within 48 h. Evidence goes to `docs/reviews/<id>/<date>/`; CI fails a pull request that changes UI files without the label `ui` or `no-visual-change`, or a `ui` pull request without a new, complete round folder whose `summary.md` says `Result: pass` (`.github/scripts/pr-checks.sh`). The full matrix runs at every milestone end and before every release, with a hand checklist on R1 to R3 and R5.
- **Performance budgets:** the 20 rows in `docs/budgets.md`. PR rows fail the PR; nightly rows open a `perf-regression` issue, and no `v*` tag is set while it is open.
- **Tests and CI:** lanes `pr-fast` (12 min), `pr-e2e` (15 min), `desktop` (20 min) and `android` (25 min); the lab on R7 nightly (4 h) and weekly (10 h). The only required check is `ci-ok`. Sync property tests (2 to 5 devices, 1 to 3 people, fault injection) with invariants I1 to I17: 256 cases per PR, 100k nightly, 1M weekly. Fuzz targets, about 120 export goldens, the handwriting golden set nightly.
- **Bug hunting:** weekly 90 minutes by agents, focus rotating over 6 weeks, a five-line report to the owner; an adversary agent has to deliver failing tests; triage from P0 to P3. Every fix brings a test that fails before the fix (`regression-proof`). Milestone review by fresh agents: `/code-review max`, `/security-review` and a red team with at least 5 failing tests; open findings block. A monthly failure-injection day with a licence and debt audit.
- **Skills per step** as in the plan, copied into `CLAUDE.md`.

## Options considered

- **Rate only before a release** (0.3's way): flaws pile up and cost rework rounds.
- **Only the owner rates:** the owner has about 3 hours per milestone.
- **Two AI raters with anchors, the owner calibrating monthly** (chosen).

## Consequences

- Each screen takes longer to merge, but does not come back for rework.
- The owner is needed for the anchors (M1), blocked screens, the monthly blind calibration and the hand checklist.

## Links

- [Plan: Qualität (all subsections); Meilensteine](../plan.md)
- [Process §2 to §6](../design/process.md)
- [UX design system §11](../design/ux-design-system.md)
- [Budgets](../budgets.md)
- [Review folder](../reviews/README.md)
- [Beauty round skill](../../.claude/skills/schoenheit/SKILL.md)
