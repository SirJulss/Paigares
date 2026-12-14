# Course (Kurs), fresh beauty round, 13 December 2026

Screen: `course` (docs/screens/course.md)
Date: 13 December 2026
Round: the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)). The screen was reworked, including the paths the first loops could not reach, and now shows lectures as tiles (variant B, docs/plan.md "Kurs mit Seitenvorschau"). Loops run: 4 (0 to 3); the final loop is 3.
Tier: frequent, bar 9 (ADR-0036 names Kurs frequent). It rests on lecture.start (Mitschreiben, frequency L). nav.back (L) and more.open (L) are navigation every screen carries and do not decide the tier. course.rename, course.paper and the trash action are R and live in the menu; course.rename.save is R and only shows inside the rename field.
Rubric hash: ea3574be2877
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; 11 states, 88 shots in the final loop.
Screenshots: /tmp/claude-0/s/148651424614/scratchpad/fresh/course/loop-3/shots (not in the repository)
Result: pass (uncalibrated; written exception by the owner on 13 December 2026 after three loops, see [decision.md](decision.md); the open points become issues)

## Counted scores of the final loop (loop 3)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters. No third rater was needed (no two scores differ by more than 2).

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 9/9/9/8 | 9/8/8/8 | 9/8/8/8 |
| 800x1280 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |
| 1280x800 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |
| R1 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (3 controls at rest). Caps: none. Only 412x915 stays below the bar of 9: Gesamtwirkung hell and dunkel (8, rater 2) and Praktikabilität (8, both raters). That is why the round is blocked.

## Evidence of the final loop

- beauty-shots took 88 shots and none hit a cap: 3 controls at rest, no console errors, no overflow, smallest font 14 px, smallest target 48 px on touch and 40 px with a mouse, all 11 spec states captured including course-loading, course-error and course-rename-invalid.
- Chromium e2e through the shared lock: 159 of 159 passed. The same flows by pen (CDP pen pointer, 800x1280) and by touch only (412x915) pass.
- axe: no serious or critical finding in 44 runs (11 states, 412x915 and 1280x800, light and dark); only minor or moderate items (region on the menu, empty heading while loading and in the invalid-name state).
- behave-audit: 98 files, all 15 counts 0, none above the baseline.
- Ratchet against loop 2: all 88 shots are identical in every metric, so nothing got worse. Against the first round's final metrics, no cap-relevant metric got worse.

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | none | 3 not cosmetic, 3 cosmetic | polish-1.md |
| 1 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/9 | 9/8/8/9 | none | 0 not cosmetic, 2 cosmetic | polish-2.md |
| 2 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/9 | 9/8/8/8 | none | 0 not cosmetic, 1 cosmetic | polish-3.md |
| 3 | fail | 9/8/8/8 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | none | 0 not cosmetic, 3 cosmetic | none |

Loop 2 notes: the number of type sizes per screen went from 3 to 4 because the spec changed after loop 1 (newest-lecture caption in --type-h3, phone name in --type-h2); both stay inside the limits (at most 5 sizes, 3 weights). Scores in the history are the counted ones as recorded by the loop log (rater 1 for loops 0 to 2).

## Five most important changes the final raters still name

1. Newest row, 412x915 (both raters): Vorlesung 8 shows only Seite 2 and Seite 3 on the phone and nothing hints that page 1 exists. Show it, or add a cue ("Seite 2 bis 3 von 3", "+1" or "Alle Seiten").
2. Rename field (rater 1, all viewports; rater 2, 412x915): when empty or invalid the field shrinks to about 200 px, and on the phone the selected title wraps onto two lines and makes the header taller. Keep the field at the title width on one line.
3. Loading skeleton (rater 2, all viewports): it has no divider, different row offsets and, on R1, five tiles for a three-page lecture, so the content jumps when it arrives. Draw it with the ready-state layout.
4. Sticky header (rater 1, 800x1280, 1280x800, R1): the meta line "06.12.2026, 3 Seiten" is cut in half under it when scrolled. Add a clean edge or scroll to a line boundary.
5. Paper popover (both raters): it uses all 6 context slots, and on the phone its left and right margins (about 24 px and 5 px) do not match the 16 px page edge. Align the margins; before any new paper option is added, collapse Muster into one choice list.

Smaller points: the rename check mark is focusable but not counted in `counted`; the hint "Enter speichert, Esc bricht ab." can go; smallest target is 40 px with a mouse at 1280x800.

## Issues to open

1. Title: Kurs 412x915: page 1 of the newest lecture is not visible and nothing hints that it exists
   Body: Vorlesung 8 (3 Seiten) shows only "Seite 2" and "Seite 3" on the phone. Show Seite 1 as well, or add a cue ("Seite 2 bis 3 von 3", "+1", "Alle Seiten"). Both raters; Praktikabilität 8 at 412x915.
2. Title: Kurs rename: keep the field at the title width and on one line
   Body: An empty or invalid field shrinks to about 200 px on all viewports. On 412x915 the selected two-line title makes the header taller and moves the meta line. Keep one line (scroll inside the field) at the full title width. Count the check mark in `counted` or drop it in favour of Enter and blur.
3. Title: Kurs: loading skeleton does not match the ready layout
   Body: The skeleton has no divider, the second row starts at about y=467 instead of 506 at 412x915, and on R1 it draws five tiles for a three-page lecture. Draw the real page count and the ready-state row offsets so nothing jumps.
4. Title: Kurs 800x1280, 1280x800, R1: sticky header cuts the meta line in half
   Body: In course-lecture-blank the line "06.12.2026, 3 Seiten" is half hidden under the sticky header. Add a hairline at the scroll edge or scroll to a line boundary.
5. Title: Kurs: paper popover margins and context budget
   Body: At 412x915 the popover has about 24 px on the left and 5 px on the right instead of the 16 px page edge. It uses all 6 context slots; collapse Muster into one choice list before adding any paper option, and consider dropping the hint "Gilt für alle Seiten des Kurses. Die Tinte bleibt, wo sie ist." after first use.
6. Title: Kurs: drop the rename hint "Enter speichert, Esc bricht ab."
   Body: Shown on 1280x800 and R1 while renaming; Enter and Esc are expected and the check mark shows how to save. Remove it or move it to the field's tooltip.
7. Title: Kurs 1280x800: smallest target is 40 px
   Body: Passes for a mouse only. If a convertible is used by touch at this size, 48 px is needed; metrics.json records only the fine-pointer run.
