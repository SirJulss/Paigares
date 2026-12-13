# Course (Kurs), fresh beauty round, 13 December 2026

Screen: `course` (docs/screens/course.md)
Date: 13 December 2026
Round: the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)). The screen was reworked and now shows lectures as tiles (variant B, docs/plan.md "Kurs mit Seitenvorschau"). Loops run: 2 (0 and 1); the final loop is 1.
Tier: frequent, bar 9 (ADR-0036). It rests on lecture.start (Mitschreiben, frequency L). nav.back (L) and more.open (L) are navigation and do not decide the tier. course.rename, course.paper, course.trash and the pager buttons lectures.older and lectures.newer are R; the first three live in the menu.
Rubric hash: ea3574be2877
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark.
Screenshots: /tmp/claude-0/s/148651424614/scratchpad/fresh/course/loop-1/shots (not in the repository)
Result: blocked

## Counted scores of the final loop (loop 1)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters. No third rater was needed.

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 9/9/9/8 | 9/8/8/8 |
| 800x1280 | 9/8/8/8 | 9/9/9/9 | 9/8/8/8 |
| 1280x800 | 9/8/8/9 | 9/9/9/9 | 9/8/8/9 |
| R1 | 9/8/8/9 | 9/9/9/9 | 9/8/8/9 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (3 controls at rest). Caps: none. Below the bar of 9: Gesamtwirkung hell and dunkel (8) on every viewport, and Praktikabilität (8) at 412x915 and 800x1280. Minimalismus reaches 9 everywhere.

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | none | 3 not cosmetic, 3 cosmetic | polish-1.md |
| 1 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/9 | 9/8/8/9 | none | 0 not cosmetic, 2 cosmetic | none |

## Five most important changes the final raters still name

1. Newest lecture, 412x915: the phone shows only Seite 2 and Seite 3; Seite 1 is hidden under a stacked "Seite 2" tile that looks like an older lecture tile. Label the stack (for example "Seite 1–2") or show Seite 1.
2. Rename field, all viewports: no visible way to commit or cancel on touch; the empty-name error also shifts the list by about 16 px on the phone.
3. Newest-lecture block: its caption position differs from the older tiles, so "Seite n" and "Vorlesung n" read as the same level.
4. Phone layout: the 60 px left gutter narrows the tiles to about 152 px; the course name wraps at 26 px where the spec asks for the H2 size.
5. Smaller points: slashed zero in dates, red "Kurs in den Papierkorb" entry although trash is not destructive (E1), sticky header too close to the scrolled sheets.

## Issues to open

1. Title: Kurs 412x915: page 1 of the newest lecture is not reachable or visible
   Body: Vorlesung 8 (3 Seiten) shows only "Seite 2" and "Seite 3" on the phone. The stacked "Seite 2" tile looks like an older lecture tile. Show Seite 1 or label the stack ("Seite 1–2"). Raters: Praktikabilität 8 at 412x915.
2. Title: Kurs: rename has no visible commit or cancel, and shifts the list when the name is empty
   Body: On touch only the keyboard's Enter saves. Add a visible commit (or save on blur with a hint) and keep the field height so rename-invalid does not move the list by about 16 px on the phone.
3. Title: Kurs: unify caption position of the newest lecture with the older tiles
   Body: The newest lecture has its heading above and "Seite n" below the tiles; older ones have the heading below. Make the two levels distinct, and on R1 consider the half-empty newest row.
4. Title: Kurs 412x915: remove the 60 px gutter and set the course name at H2 size
   Body: The gutter under Zurück narrows the tiles to about 152 px. "Theoretische Informatik" wraps to two lines at 26 px; the spec asks for H2 on compact.
5. Title: Kurs: date digits use the slashed zero in meta lines
   Body: "Ø6.12.2Ø26" in calm meta lines. E7 allows the slashed zero where digits are compared; here switch it off or confirm it with the owner.
6. Title: Kurs: "Kurs in den Papierkorb" entry is red
   Body: .ux-profile E1 says trash is not destructive. Use the normal text colour.
7. Title: Kurs: sticky header sits about 8 px above the scrolled sheets
   Body: On 800x1280, 1280x800 and R1 the cut bottom edges and "Seite" labels read as stray rules under the title. Add space under the header controls (for example --space-16).
8. Title: Kurs: consider a permanent place for paper names in the meta line
   Body: Low effect; do it only if the owner agrees. Also: a blank page in Vorlesung 3 reads like a missing thumbnail, and the dark theme's bright grid makes full-height thumbnails busy.
