# Beauty and practicality reviews

Evidence of the beauty and practicality rounds (plan, "Qualität", "Schönheits- und Praktikabilitätsrunde"; ADR-0034). The round itself is run by the project skill `.claude/skills/schoenheit/SKILL.md`.

## What CI checks

`.github/scripts/pr-checks.sh` (tested by `pr-checks.test.sh`) fails a pull request that:

- changes UI files (`packages/ui/src/screens/`, `components/`, `styles/`, `packages/ui/index.html` or `packages/design/`) without the label `ui` or `no-visual-change`;
- carries `ui` and changes a screen `packages/ui/src/screens/<Name>.svelte` (id: `<Name>` in kebab case, `CourseList` is `course-list`) without `docs/screens/<id>.md` and a new round folder `docs/reviews/<id>/<YYYY-MM-DD>/`;
- carries `ui`, changes only shared components, styles or tokens, and adds no round for any screen they affect;
- adds a round folder that lacks one of `summary.md`, `ux-audit.md`, `walkthrough.md`, `copy-check.md`, `accessibility-review.md`, `ui-review.md`, `anti-slop.md`, `rater-1.md`, `rater-2.md`, or whose `summary.md` has no line `Result: pass` (or `Result: pass (uncalibrated)` before the anchors exist).

Editing this README or an old round never counts as a round.

## Layout

```
docs/reviews/
├─ README.md
├─ _anchors/                    the two frozen calibration screens, chosen by the owner in M1
│  ├─ anchor-9/                 a finished screen the owner rated 9: PNGs, metrics.json, note.md
│  └─ anchor-5/                 a screen the owner rated 5: PNGs, metrics.json, note.md
├─ _calibration/<YYYY-MM>.md    the owner's monthly blind rating of 10 random screens
├─ <screen-id>/<YYYY-MM-DD>/    one round of one screen
└─ milestone-<Mn>/<YYYY-MM-DD>/ the full matrix and the hand checklist at a milestone end or a release
```

`<screen-id>` is the file name of the screen's spec in `docs/screens/` (without `.md`). The date is the day the round started; a second round on the same day adds `-2`.

## One round: `<screen-id>/<YYYY-MM-DD>/`

| File | Written by | What it holds |
| --- | --- | --- |
| `summary.md` | the `schoenheit` skill | Commit, the one-line change note, loop number (1 to 3), viewports and themes rated, the caps that applied, every rater's scores, the score that counts, the rubric hash, where the screenshots are kept, and one line with the result for CI: `Result: pass`, `Result: pass (uncalibrated)`, `Result: fail` or `Result: blocked` |
| `metrics.json` | `tools/beauty-shots` v2 | Per screenshot: controls at rest with their registry frequency, target sizes, font sizes per screen and per bar, weights, radii, page share, contrast, overflow, text under 12 px, console errors, step counts with pen events and with touch only |
| `rater-1.md`, `rater-2.md` | two `schoenheitsbewerter` agents in fresh contexts | Anchor scores first; then per screen and viewport "Ist zu viel auf dem Bildschirm?", the owner's eight questions per control, and the scores Minimalismus, Gesamtwirkung (light and dark) and Praktikabilität with reasons |
| `rater-3.md` | a third rater | Only when two scores differ by more than 2 |
| `ux-audit.md` | `vectorlab-ux-skills:ux-audit` | The hard gate and every VectorLab skill's checklist, scored against `.ux-profile.md` |
| `walkthrough.md` | `ui-ux-behaves:walkthrough` | Each core task the screen touches, step by step from a newcomer's view |
| `copy-check.md` | `ui-ux-behaves:copy-check` | Repeated words in nearby elements, German and English |
| `accessibility-review.md` | `design:accessibility-review` | WCAG 2.2 AA: contrast, keyboard, focus, names and roles, targets, screen reader |
| `ui-review.md` | `ui-design-review:ui-review` | Findings ranked by importance: hierarchy, layout, consistency, copy, platform conventions, missing states |
| `anti-slop.md` | `vectorlab-ux-skills:anti-slop` | Banned visuals found or none, checked against the ban list in `.ux-profile.md` |
| `polish-<n>.md` | `ui-design-review:ui-polish` | Only after a failed loop: the five changes with the most effect for the effort, and what changed |
| `decision.md` | the owner | Only when the screen is blocked after the third loop: accept with an exception (and an issue), cut, or redesign; decided within 48 h |

Screenshots are not committed. They can be made again from the commit with `tools/beauty-shots` and are kept as CI or lab artifacts; `summary.md` names the artifact. The anchors are the only committed screenshots.

## Milestone and release: `milestone-<Mn>/<YYYY-MM-DD>/`

- `summary.md`: the full matrix (sizes 360×800, 412×915, 915×412, 800×1280, 1280×800, R1 landscape, 1920×1080; about 30 screens and states; German, English and the 35 % longer pseudo-locale on two sizes; the other 17 themes on Bibliothek and Schreiben) with the score that counts per screen.
- `hand-checklist.md`: the owner's pass or fail on R1 to R3 and R5 for latency feel, palm rejection, pen buttons, finger mode, rotation, offline, sync and camera. A fail blocks like a score below 9.
- The milestone review reports (`/code-review max`, `/security-review`, red team) go to the milestone's pull request, not here.

## Rules

- A round passes when the lower score of both raters is at least 9 everywhere, "zu viel" is Nein and no cap applies (plan, step 6).
- Every metric is a ratchet: `summary.md` compares with the last passing round of the same screen.
- A blocked screen blocks every screen that builds on it until `decision.md` exists.
