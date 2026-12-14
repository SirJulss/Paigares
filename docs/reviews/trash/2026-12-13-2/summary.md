# Papierkorb (trash), fresh beauty round, 13 December 2026

Screen: `trash` (docs/screens/trash.md)
Date: 13 December 2026
Round: the fresh round after the owner's decision on the first rounds of the other screens (docs/reviews/{editor,library,course}/2026-12-13/decision.md). The first round of this screen is in [../2026-12-13/](../2026-12-13/summary.md); it has no decision.md. The ratchet compares with its final metrics.
Loops: 1 run (loop 0); it passed, so no polish loop was needed.
Tier: rare, bar 8 (ADR-0036 names Papierkorb as rare). At rest the screen shows nav.back (L) and more.open (L), which every screen carries and which do not decide the tier, plus trash.restore (R), trash.purge (R, row ⋮) and trash.empty (R, header menu). Only W and R actions remain. Controls at rest: 2.
Rubric hash: ea3574be2877
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; 56 shots (ready, menu, row-menu, confirm, empty, loading, error).
Result: pass (uncalibrated)

## Counted scores of the final loop (loop 0)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters. No third rater was needed (no pair differs by more than 2).

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 9/9/9/9 | 9/8/8/8 |
| 800x1280 | 9/8/8/8 | 9/9/9/9 | 9/8/8/8 |
| 1280x800 | 9/8/8/8 | 9/8/8/9 | 9/8/8/8 |
| R1 | 9/8/8/8 | 9/8/8/9 | 9/8/8/8 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (2 controls at rest; rater 1 counts 4 with the row actions).

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | pass | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | none | 0 not cosmetic, 3 cosmetic |

## Caps

None. No console errors, no overflow, smallest font 14 px, smallest target 48 px (40 px at 1280x800 with a mouse).

## The five most important changes the final raters still name

1. Move the header ⋮ (more.open) to the trailing edge of the content column, on the same axis as the row ⋮ (both raters, all viewports).
2. Capture and rate the missing states: after "Wiederherstellen", a list with several rows and one above 50 rows, a long title, and the English strings (both raters).
3. Show "1 Eintrag" only above a threshold, and keep the header popover from covering the count (rater 1; rater 2 asks for the popover anchor).
4. At 1280x800 enlarge the targets to 48 px, or record in `metrics.json` that this size is mouse-only (both raters).
5. Keep either the border or the lighter fill on the row card (rater 1); give the row ⋮ an accessible name that says what it holds, and switch off the slashed zero in prose digits (rater 2).

## Screenshots

Kept outside the repository: /tmp/claude-0/s/148651424614/scratchpad/fresh/trash/loop-0/shots (no polish loop, so no later loops). Per-state files and `metrics.json` are there; `metrics.json` is copied here.
