# Beauty round: Koppeln (pair), not rated yet

- Screen: `pair` (spec `docs/screens/pair.md`, section "As built in Test 2"): the form Mit Heimserver verbinden (`#/pair`), the surface Gerät koppeln and the section Heimserver of Einstellungen
- Date: 20 December 2026
- Change note: first build of the Koppeln flow for Test 2, browser build against the MockBackend's home server scenarios (`?mock=demo&server=…`)
- Tier: rare screen, bar 8 (ADR-0036 names Koppeln; every registry action of the spec has frequency R, and `nav.back` does not decide the tier)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 18 states (`tools/beauty-shots/states.mjs`, screen `pair`)
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/shots/round1b` (144 shots, not in the repository); `metrics.json` is beside this file
- Raters: **none yet.** The round needs two `schoenheitsbewerter` agents in fresh contexts. The session that built the screen could not start agents, and whoever builds a screen does not rate it, so no score exists. The steps before the raters are done and recorded here.

Result: not rated (the two raters and the six review reports of step 6 are still to run; until then the pull request does not merge)

## Caps (from `metrics.json`, 144 shots)

None applies.

| Cap | Measured | Applies |
| --- | --- | --- |
| Bedienelemente | 0 to 2 counted controls at rest (‹; the form's fields and its one button are form content, the section's rows are rows); context surfaces at most 2 controls (limit 6) | no |
| Seitenanteil | not an editor screen | – |
| Ziele | smallest target 48 px on touch sizes, 40 px with the mouse at 1280x800 | no |
| Robustheit | overflow 0, smallest text 14 px, no console errors, every state of the spec captured except `sheet.codeUsed`, which is not built (spec, "As built in Test 2") | no |
| Schritte | `e2e/tests/pair.spec.ts`: pairing from the library in four steps plus typing, by keyboard alone | no |
| Konsistenz | at most 4 type sizes and 3 weights on a shot | no |
| axe, Behaves-Audit | `e2e/tests/pair.spec.ts` finds nothing serious or critical, light and dark; the behave audit's counts did not rise | no |

## The builder's own look (not a rating)

`ui-review.md` lists what the builder saw in the shots and changed before any rater ran: the phone's bottom sheet now hugs its content instead of filling the screen, and after a failure the form has one button (Erneut versuchen) instead of two that did the same.

## Open

- Two raters in fresh contexts, then the combined scores and the result line.
- The reports `ux-audit.md`, `walkthrough.md`, `copy-check.md`, `accessibility-review.md`, `anti-slop.md`.
- By the owner's decision of 20 December 2026, a miss on cosmetic findings alone ships with a `decision.md` here and the findings as issues.
