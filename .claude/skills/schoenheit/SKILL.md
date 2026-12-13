---
name: schoenheit
description: Beauty and practicality round (Schönheits- und Praktikabilitätsrunde, v2) for a Paigares screen, the merge gate for every screen PR. Checks the screen spec, takes screenshots and metrics with tools/beauty-shots v2, applies the caps, has two schoenheitsbewerter agents rate in fresh contexts (the lower score counts, "Ist zu viel auf dem Bildschirm?" first), loops at most three times with ui-polish, and writes the evidence to docs/reviews/<id>/<date>/. Use before a pull request that adds or changes a screen merges, at every milestone end, before every release tag, or when the owner asks how a screen looks.
argument-hint: "<screen id> [...] | --milestone <Mn>"
---

# Schönheits- und Praktikabilitätsrunde (v2)

The round of the plan (`docs/plan.md`, "Qualität", steps 1 to 11; ADR-0034). A frequent screen continues only at 9 of 10, a rare one at 8 (ADR-0036, step 7).

Changes from v1 in Paigares 0.3: control budgets 8/12/12 instead of 8/14/18, targets 48 dp instead of 44 px, two raters plus anchors instead of one rater, a tiered pass rule, at most three loops, and the evidence kept in the repository.

## 1. When

- Before a pull request that adds or changes a screen merges (label `ui`). Independent screens run in parallel.
- At every milestone end: the full matrix is rated again.
- Before every release tag: the full matrix plus the owner's hand checklist (step 10).

## 2. Preconditions

- `docs/screens/<id>.md` exists, made from `docs/screens/_template.md`: pattern, behaves, compare, copy, registry actions, states, acceptance criteria. Without it the round does not start.
- The skills before a screen ran (`CLAUDE.md`, skill map).
- The anchors exist in `docs/reviews/_anchors/anchor-9/` and `anchor-5/`. The owner chooses them in M1. Until then the raters skip the anchor check, `summary.md` marks the result "uncalibrated", and the owner confirms or rejects such results when choosing the anchors.

## 3. Screenshots and metrics

1. `tools/beauty-shots` v2 builds `@paigares/ui` and serves it with `vite preview` on a loopback port, with the MockBackend's fixed demo data (`?mock=demo`; `?mock=empty` and `?mock=fail` for the empty and error states). It stops the server itself.
2. Run it for the screen (`node tools/beauty-shots/shoot.mjs --screens <id> --out <scratch folder>`): house theme light and dark, at 412×915, 800×1280, 1280×800 and R1's resolution (`docs/devices.md`), plus `metrics.json`. Shots go to the scratch folder or a CI artifact, never into the repository. The round measures at `--scale 1`; pictures for the owner use `--scale 2`.
3. App-only states (edge-to-edge insets, pen hover, camera, model download, Linux helper) come from the owner's devices through `adb exec-out screencap` and `grim`. Ask the owner when a state needs one.
4. **Full matrix** (milestone end, release): 360×800, 412×915, 915×412, 800×1280, 1280×800, R1 landscape and 1920×1080; about 30 screens and states, among them "Diagramm prüfen", "Blatt abgeben" and "Folie mit Tinte, dunkles Thema"; German, plus English and the 35 % longer pseudo-locale on two sizes; the 17 other themes on Bibliothek and Schreiben.

## 4. Caps

Read `metrics.json` and work out the caps before any rater runs. A cap always wins over a score. Every metric is a ratchet: compare it with the last passing round in `docs/reviews/<id>/`; a value that got worse fails the round even inside its cap.

| Cap | Measure | Consequence |
| --- | --- | --- |
| Bedienelemente | ≤ 8 compact, ≤ 12 medium, ≤ 12 expanded by the counting rule; only M and L actions at rest; context surfaces ≤ 6 | Minimalismus ≤ 7, „zu viel“ = Ja |
| Seitenanteil | ≥ 80 % compact, ≥ 88 % medium, ≥ 90 % expanded | Minimalismus ≤ 7 |
| Ziele, Reichweite | 48 dp on touch and pen, 40 px with a mouse only; on the phone every M action in the bottom 40 % | Praktikabilität ≤ 7 |
| Robustheit | No overflow, nothing under 12 px, no console errors, every state of the spec captured | Praktikabilität ≤ 6 |
| Schritte | The core flows run by Playwright with pen events and with touch only, within the plan's step counts | Praktikabilität ≤ 7 |
| Kontrast, Konsistenz | The contrast gate; ≤ 5 type sizes per screen and 2 per bar, 3 weights, ≤ 2 radii per surface, no layout shifts | Gesamtwirkung ≤ 7 (contrast) or ≤ 8 (consistency) |
| axe, Behaves-Audit | No serious or critical axe findings; the counts of `tools/behave-audit` never rise | Praktikabilität ≤ 7 |

## 5. Rating

1. Compute the rubric hash: `sha256sum .claude/agents/schoenheitsbewerter.md | cut -c1-12`.
2. Spawn two `schoenheitsbewerter` agents at the same time, each in a fresh context. Give each only the screenshot folder, `metrics.json`, the anchor folder, the caps from step 4, the rubric hash and one line that names the change. Add no opinion of your own, no praise and no hint at an expected score. If the agent type is not loaded yet (agents load at session start), spawn general-purpose agents whose prompt is the body of `.claude/agents/schoenheitsbewerter.md`, followed by these inputs.
3. **Anchor check.** Each rater rates the anchors first. A rater that gives the 9-anchor less than 8.5 or the 5-anchor more than 6 is discarded and replaced by a new one in a fresh context.
4. **Combine**, for every screen × viewport and every score:
   - „Ist zu viel auf dem Bildschirm?“ is Ja if either rater says Ja.
   - The lower score of the two raters counts.
   - If two scores differ by more than 2, a third rater runs in a fresh context. The lower of the two scores that lie closest together then counts (on a tie, the lower pair), and all three are recorded. The plan does not say how the third score is combined; this rule keeps the round strict without letting a single outlier decide.
   - A score that rose by 2 or more since the last round, without a pixel change of at least 1 % or a changed metric, is rated again.

## 6. Review skills

In the same round, run these and save each report in the round's folder:

| Skill | Report |
| --- | --- |
| `vectorlab-ux-skills:ux-audit` | `ux-audit.md` |
| `ui-ux-behaves:walkthrough`, for each core flow the screen touches | `walkthrough.md` |
| `ui-ux-behaves:copy-check`, on rendered German and English | `copy-check.md` |
| `design:accessibility-review` | `accessibility-review.md` |
| `ui-design-review:ui-review` | `ui-review.md` |
| `vectorlab-ux-skills:anti-slop` | `anti-slop.md` |

Their findings count for the 9: a 9 allows at most one cosmetic finding in total.

## 7. Pass rule

**Tier.** The round decides the tier before the raters run, from the frequencies of the registry actions the screen shows at rest, as listed in its `docs/screens/<id>.md`:

- **Frequent:** at least one of them has frequency M or L (Editor, Bibliothek, Kurs, the reader, "Zu prüfen", card study). The bar is 9.
- **Rare:** all of them have frequency W or R (Einstellungen, Papierkorb, Export, Koppeln). The bar is 8.

Navigation that every screen carries (`nav.back`, `more.open`) does not decide the tier; otherwise every screen would be frequent. The screens ADR-0036 names keep the tier it gives them: Editor, Bibliothek, Kurs, the reader, „Zu prüfen“ and card study are frequent; Einstellungen, Papierkorb, Export and Koppeln are rare.

Write the tier and the actions it rests on into `summary.md`. If the spec lists no actions, the round does not start. The caps of step 4 and the loop apply to both tiers.

A screen passes when, for every screen × viewport:

- the counted Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel and Praktikabilität are all ≥ the bar of its tier (9 frequent, 8 rare);
- „Ist zu viel auf dem Bildschirm?“ is Nein;
- no cap applies and no metric got worse;
- in the full matrix, the 17 other themes reach Gesamtwirkung ≥ 9 on Bibliothek and Schreiben (both are frequent screens).

## 8. Loop

If the screen fails, `ui-design-review:ui-polish` makes the five changes with the most effect for the effort, inside the design system (semantic tokens, the action registry; no raw values). Write `polish-<n>.md`, take new screenshots and rate again with new raters. At most three loops.

## 9. Blocked

**A rare screen** still below 8 after the third loop is never blocked and never holds a release: turn its open findings into issues and list them with their links in `summary.md`. No owner decision is needed.

**A frequent screen** still below 9 after the third loop is blocked, and so is every screen that builds on it; no dependent UI work starts. Report to the owner in German: screenshots, scores, the remaining findings and two or three options with their consequences (accept with a written exception and an issue, cut the feature, or redesign). The owner decides within 48 h. The decision goes into `decision.md` in the round's folder.

## 10. Evidence

Write `docs/reviews/<id>/<YYYY-MM-DD>/` as `docs/reviews/README.md` describes: `summary.md`, `metrics.json`, `rater-1.md`, `rater-2.md` (and `rater-3.md`), the six reports of step 6, and `polish-<n>.md` or `decision.md` where they apply. `summary.md` ends its header with one line for CI: `Result: pass`, `Result: pass (uncalibrated)` (before the anchors exist), `Result: fail` or `Result: blocked`. Screenshots stay out of the repository; `summary.md` names the artifact. Fill in the table "Beauty round" in `docs/screens/<id>.md`. CI (`.github/scripts/pr-checks.sh`) fails a pull request that changes a screen without a new folder with all these reports and `Result: pass`.

At a milestone end and before a release, the owner also runs the hand checklist on R1 to R3 and R5: latency feel, palm rejection, pen buttons, finger mode, rotation, offline, sync, camera. Each item passes or fails, and a fail blocks like a score below 9. The evidence goes to `docs/reviews/milestone-<Mn>/<YYYY-MM-DD>/`.

## 11. Calibration

Once a month the owner rates 10 random screens blind, from the latest rounds and without the raters' scores. If the owner differs from the counted score by 2 or more on 3 or more screens, revise the rubric (`.claude/agents/schoenheitsbewerter.md`) or the anchors, and log it in `docs/reviews/_calibration/<YYYY-MM>.md`. A revised rubric has a new hash.

## 12. Report

Give the owner the result in German, with the five most important changes on top. Do not soften the answer to „Ist zu viel auf dem Bildschirm?“. Stop the demo server if you started it.
