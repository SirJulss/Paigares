# Beauty round: Einstellungen (settings), the Heimserver section

- Screen: `settings` (spec `docs/screens/settings.md`)
- Date: 20 December 2026
- Change: the only change to Einstellungen in this pull request (#64) is the new section Heimserver (8 lines in `Settings.svelte` that place `HomeServer.svelte`). That section is part of the Koppeln flow and was rated there, in all three rounds, in the states section-none, section-ready, offline and revoked, at the same bar.
- Tier: rare screen, bar 8 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Evidence: the rater reports, the six review reports and `metrics.json` in this folder are copies of the Koppeln round's final files (`docs/reviews/pair/2026-12-20/`), because one round rated both. The raters counted only the section this change adds; the rest of Einstellungen is unchanged here and keeps its round of 13 December 2026.

Result: pass (uncalibrated; rated as part of the Koppeln round, rare screen not blocked after three loops, ADR-0036; see docs/reviews/pair/2026-12-20/summary.md and decision.md)

## Scores of the section (round 3, counted)

Minimalismus 8, Gesamtwirkung hell 8, Gesamtwirkung dunkel 8, Praktikabilität 7 on every viewport; "Zu viel auf dem Bildschirm?" Nein. Open findings that concern the section: #82 (device rows and their chevron) and #80 (the pairing sheet's loopback wording).
