# Library (Bibliothek), fresh beauty round, 13 December 2026

Screen: `library` (docs/screens/library.md)
Date: 13 December 2026
Round: the fresh round after the owner's decision on the first round (see [../2026-12-13/decision.md](../2026-12-13/decision.md)). The screen was reworked, including the paths the first loops could not reach.
Loops: 4 run (0 to 3); the final loop is 3
Tier: frequent, bar 9 (ADR-0036). The registry actions are more.open (frequency L, header, always at rest), course.create (R, at rest only as the listed empty-state exception), trash.open (R, menu) and app.settings (R, menu). more.open is navigation that every screen carries and does not decide the tier, but ADR-0036 names Bibliothek as frequent, so it keeps the frequent tier.
Rubric hash: ea3574be2877
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; states ready, empty, loading, error, menu, create, create-menu and create-keyboard
Result: pass (uncalibrated; written exception by the owner on 13 December 2026 after three loops, see [decision.md](decision.md); the open points become issues)

## Counted scores of the final loop (loop 3)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters.

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 8/9/9/8 | 9/9/9/8 | 8/9/9/8 |
| 800x1280 | 8/9/9/9 | 8/8/8/8 | 8/8/8/8 |
| 1280x800 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 |
| R1 | 8/9/9/9 | 8/9/9/8 | 8/9/9/8 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (both raters). Below the bar of 9: Minimalismus 8 on every viewport, Gesamtwirkung hell and dunkel 8 on 800x1280 (rater 2), and Praktikabilität 8 on 412x915, 800x1280, 1280x800 and R1.

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/8/8/8 | 9/8/8/9 | 9/8/8/8 | 9/8/8/9 | none | 0 not cosmetic, 1 cosmetic | polish-1.md |
| 1 | fail | 9/8/8/8 | 9/9/9/9 | 9/8/8/8 | 9/8/8/9 | none | 2 not cosmetic, 0 cosmetic | polish-2.md |
| 2 | below the bar only for cosmetic findings | 8/9/9/9 | 8/8/8/9 | 8/9/9/9 | 8/9/9/9 | none | 0 not cosmetic, 0 cosmetic | polish-3.md |
| 3 | fail | 8/9/9/8 | 8/8/8/8 | 8/9/9/8 | 8/9/9/8 | none | 0 not cosmetic, 0 cosmetic | none (third loop failed; the screen is blocked) |

Loop scores are the counted scores of the loop (lower of the raters). Loop 3 raised Praktikabilität findings on a mouse-sized target at 1280x800 and on the create form on the phone; the raters' scores moved between 8 and 9 without a consistent direction across loops 2 and 3, so the round did not converge on the bar.

## Caps and checks

- Caps in the final loop: none. metrics.json reports caps [] on every entry: no overflow, no text under 12 px, no console errors, at most 4 type sizes and 3 weights, no unregistered controls.
- `node tools/behave-audit/index.mjs` on the final loop: all counts 0, no count rose above the baseline.
- axe-core on the final loop: no violations in the captured states (see the axe run of loop 3).
- The ratchet compares with the final metrics of the first round (docs/reviews/library/2026-12-13/metrics.json).

## The five most important changes the final raters still name

1. Phone create from ⋮ (412x915): "Kurs anlegen" sits at the foot, 7 course rows away from its field. Put the buttons directly under the field, or hide the list while the form is open (both raters).
2. Hint "Zum Beispiel Theoretische Informatik" repeats an existing course name: remove it or use another example (rater 1).
3. Frame around the empty and error messages on 800x1280, 1280x800 and R1: remove it so the messages are frameless as on the phone (both raters).
4. Missing states of the submit: no disabled look or inline message for an empty or duplicate name, and none was captured (rater 2). Also the "7 Kurse" count line, which rater 1 would remove (it follows the spec and E3, so it needs an owner decision).
5. Targets of 40 px at 1280x800 with a fine pointer and no coarse-pointer capture (rater 1); the list width at 800x1280 puts chevrons far from titles; the ellipsis in the ⋮ menu is inconsistent ("Einstellungen…" but "Kurs anlegen") (rater 2).

## Screenshots

Not committed. They are at `/tmp/claude-0/s/148651424614/scratchpad/fresh/library/loop-<n>/shots` for n = 0 to 3 (final loop: loop-3/shots, with metrics.json copied here). They can be made again from the commit with `tools/beauty-shots`.

## Files

metrics.json, rater-1.md, rater-2.md, ux-audit.md, walkthrough.md, copy-check.md, accessibility-review.md, ui-review.md, anti-slop.md, polish-1.md, polish-2.md, polish-3.md.

## Issues to open

Drafts only; no issue is opened by this run.

1. Title: Library: phone create from the menu separates the field from its submit
   Body: At 412x915 the field sits at y 65 to 205 and "Kurs anlegen" at y 795 to 843, with seven course rows between them (both raters, Praktikabilität 8). Put the buttons under the field or hide the list while the form is open. Round: docs/reviews/library/2026-12-13-2/.
2. Title: Library: remove or change the example hint under "Name des Kurses"
   Body: "Zum Beispiel Theoretische Informatik" repeats the name of a course already in the list (rater 1, Minimalismus 8). Remove it or use another example.
3. Title: Library: frameless empty and error messages on all viewports
   Body: On 800x1280, 1280x800 and R1 the messages sit in a bordered card; the phone has none (both raters, Minimalismus 8). Drop the card on all viewports.
4. Title: Library: empty-name and duplicate-name states of Kurs anlegen
   Body: No disabled look or inline message was captured (rater 2). Add the states and capture them in beauty-shots.
5. Title: Library: count line "7 Kurse" below the pagination threshold
   Body: Rater 1 sees a line with no job at 7 rows. The spec and `.ux-profile.md` E3 require it; needs an owner decision and a change of docs/screens/library.md if the owner agrees.
6. Title: Library: coarse-pointer capture and 48 px targets at 1280x800
   Body: smallestTarget is 40 px with a fine pointer at 1280x800 (rater 1, Praktikabilität 8). Capture this viewport with a coarse pointer as well and confirm 48 px.
7. Title: Library: list width at 800x1280 and the ellipsis in the menu
   Body: The list spans 750 px and the chevrons sit about 480 px from the titles (rater 2). Limit the width as on the expanded viewports. Make the ellipsis in the ⋮ menu consistent ("Kurs anlegen…" opens a form; "Einstellungen…" has one).
