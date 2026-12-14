# ADR-0036: Tiered beauty gate

**Status:** Accepted. Supersedes only the pass rule of [ADR-0034](0034-quality-process.md); the rest of ADR-0034 stays in force.

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

ADR-0034 requires every score of every screen to be at least 9 of 10 and blocks the screen after three failed loops. The owner reviewed the project on 13 December 2026 and decided that screens used every lecture deserve that bar, while screens opened a few times a month should not hold a release back. With releases every one to two weeks (ADR-0035), a rare screen at 8 would otherwise stop a release that the owner can use in a lecture.

## Decision

- **Frequent screens need 9.** A screen is frequent when it shows at rest at least one registry action of frequency M or L: Editor, Bibliothek, Kurs, the reader, "Zu prüfen" and card study. The lower score of two raters is at least 9 in Minimalismus, Gesamtwirkung (light and dark) and Praktikabilität, "Ist zu viel auf dem Bildschirm?" is Nein, and no cap applies. After three failed loops the screen is blocked, and so is every screen that builds on it, until the owner decides within 48 h.
- **Rare screens pass with 8.** A screen is rare when every action it shows at rest has frequency W or R: Einstellungen, Papierkorb, Export and Koppeln. The same criteria apply with the bar 8. A rare screen still below 8 after three loops never blocks a release; its open findings become issues.
- **The round decides the tier** from the frequencies of the registry actions the screen shows at rest, as listed in `docs/screens/<id>.md`, and records the tier in `summary.md`.
- **Unchanged:** the caps and the ratchets, the two raters with anchors, the third rater above a gap of 2, the at most three loops, the evidence folder and the hand checklist. The 17 other themes still need Gesamtwirkung 9 on Bibliothek and Schreiben, which are frequent screens.

## Options considered

- **9 for every screen** (ADR-0034): rare screens cost loops and can stall a release for polish nobody sees in a lecture.
- **8 for every screen:** lowers the bar where the owner works every day.
- **Two tiers by action frequency** (chosen): the frequency is already a field of every registry action, so the tier needs no new data.

## Consequences

- Effort goes to the screens used in every lecture.
- Rare screens can ship with known findings; the issues keep them visible.
- `.github/scripts/pr-checks.sh` and `docs/screens/_template.md` still assume one bar. They need a follow-up change that reads the tier before the check can pass a rare screen at 8.

## Links

- [ADR-0034: Quality process](0034-quality-process.md)
- [ADR-0022: Action registry](0022-action-registry.md)
- [Plan: Qualität, steps 6 and 9; Entscheidungen beim Bau](../plan.md)
- [Beauty round skill](../../.claude/skills/schoenheit/SKILL.md)
