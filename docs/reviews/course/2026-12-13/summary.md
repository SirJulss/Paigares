# Course (Kurs), beauty round, 13 December 2026

Screen: `course` (docs/screens/course.md)
Date: 13 December 2026
Loops: 4 run (0 to 3); the final loop is 3
Tier: frequent, bar 9 (ADR-0036). It rests on lecture.start (Mitschreiben, frequency L). nav.back (L) and more.open (L) are navigation and do not decide. course.rename, course.paper and course.trash are R and live in the menu.
Rubric hash: 7895750d2a4c
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; 48 shots in the final loop. course-loading and the invalid-name state are not in beauty-shots; the loading state was taken by hand (412 and 1280, light only).
Result: blocked

## Counted scores of the final loop (loop 3)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters. No third rater was needed.

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 8/8/8/5 | 8/8/8/6 | 8/8/8/5 |
| 800x1280 | 8/8/8/5 | 8/8/8/6 | 8/8/8/5 |
| 1280x800 | 8/8/8/5 | 8/8/8/6 | 8/8/8/5 |
| R1 | 8/8/8/5 | 8/8/8/6 | 8/8/8/5 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (3 controls at rest). Below the bar of 9: Minimalismus, Gesamtwirkung hell and dunkel (8) and Praktikabilität (5) everywhere.

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 8/7/7/5 | 8/8/8/6 | 8/8/8/6 | 8/8/8/6 | none | 11 | polish-1.md |
| 1 | fail | 8/8/8/7 | 8/8/8/7 | 8/8/8/7 | 8/8/8/7 | Praktikabilität 7 (behave-audit rawPxLength, 1 hit at Editor.svelte line 1088, not a course file) | 8 | polish-2.md |
| 2 | fail | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | none | 5 | polish-3.md |
| 3 | fail | 8/8/8/5 | 8/8/8/5 | 8/8/8/5 | 8/8/8/5 | see below | 10 | none (third loop failed; the screen is blocked) |

Loop 0 and loop 1 scores are those of rater 1 in the history record. Loop 1 notes: axe found nothing in 24 runs, e2e chromium passed 14 of 14, no metric got worse against loop 0. course-loading and the invalid-name state were captured by hand (shots-extra), as beauty-shots has no entry for them.

## Caps and pending audit items

- Robustheit, Praktikabilität at most 6, all viewports: beauty-shots does not capture course-loading. The hand-taken shots cover only 412 and 1280 in light. Loop 2 did not count it; loop 3 reads the rule strictly.
- Ziele, Praktikabilität at most 7, at 800x1280, 1280x800 and R1: the rename textarea is 32 px high, below 48 (touch, pen) and 40 (mouse).
- Spec acceptance criteria that still fail (findings, not caps, but both raters score them down): AC3 (Esc saves the typed name instead of cancelling), AC4 (Ctrl+Z inside the Paper popover does nothing), AC5 (Rückgängig in the trash toast does not restore the course; the library still has 6 rows).
- Ratchet against loop 2: course-error has 2 controls instead of 1, 3 type sizes (16, 26) instead of 1 and weights 400, 500, 600 instead of 400, 500 (added on purpose by polish 3, within the caps); course-rename smallest target is 32 instead of 48 or 40, which is worse.
- Behave audit, run again on 13 December 2026 with `node tools/behave-audit/index.mjs`: 85 files, all 15 counts 0, no count above the baseline. No hits remain in `packages/ink/src/render/theme.ts` or `packages/ink/src/engine.ts`, so nothing is open there.
- Axe: no serious or critical findings; moderate only (`region` on the menu, `page-has-heading-one` in course-rename while the field is open). Console errors: none. Overflow: 0. Smallest font 14 px.

## The five most important changes the final raters still name

1. Make Rückgängig in the toast after "Kurs in den Papierkorb" restore the course, with an e2e assertion (AC5). Both raters rank this first.
2. Fix the rename field: textarea at least 48 px (40 px mouse only), Esc cancels and restores the old name (AC3), and the hint text is the same true text on every viewport.
3. Add course-loading to beauty-shots for all viewports and both themes; show Mitschreiben and the menu as disabled or hidden while loading.
4. Route Ctrl+Z inside the Paper popover to the course undo (AC4). Also make the error state use the ready header (chevron at the same x, no extra card frame, no second Zurück).
5. Header spacing and edges: top padding equal to the side gutter (16 compact, 24 medium and expanded), and one shared left edge for the chevron, H1, meta and row text. Smaller items: plain tabular figures instead of slashed zeros in row dates, drop the toast close X.

## Screenshots

Not committed. They are in `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/loop-<n>/shots` for each loop n from 0 to 3 (loop 3: `.../loop-3/shots`, hand-taken loading shots in `.../loop-3/shots-extra`). They can be made again with `tools/beauty-shots`.

## Files in this round

`metrics.json` (final loop), `rater-1.md`, `rater-2.md`, the six reports (`ux-audit.md`, `walkthrough.md`, `copy-check.md`, `accessibility-review.md`, `ui-review.md`, `anti-slop.md`) of the final loop, and `polish-1.md`, `polish-2.md`, `polish-3.md`.

## Issues to open

Drafts only; none has been opened.

### 1. Course: Rückgängig in the trash toast does not restore the course

The toast after "Kurs in den Papierkorb" offers Rückgängig, but the course stays in the trash and the library still shows 6 rows (spec AC5). Make the handler restore the course so the library shows 7 rows again. Add an e2e assertion. Regression test first (CLAUDE.md, section 4).

### 2. Course: rename field is 32 px high, Esc saves instead of cancelling

The rename textarea is 32 px, below 48 (touch, pen) and 40 (mouse), at 800x1280, 1280x800 and R1. The frame around it is taller than the field, so the visible box promises more hit area than exists. Esc saves the typed name (AC3), while the hint on desktop says "Esc bricht ab". Raise the field to the frame height, make Esc restore the old name, and use one correct hint everywhere. Keep 4 px more room above the frame at the top edge.

### 3. Course: Ctrl+Z does nothing inside the Paper popover

Changing Muster or Format in the Paper popover and pressing Ctrl+Z leaves the setting as it is (AC4). Route the shortcut to the course undo so Liniert returns to Kariert 5 mm.

### 4. Course: course-loading is not captured by beauty-shots and looks live

beauty-shots has no entry for course-loading or the invalid-name state, so the Robustheit cap applies to every viewport. Add both states for all viewports and both themes. While loading, Mitschreiben and the menu look active over skeletons; show them as disabled or hide them.

### 5. Course: header spacing, shared left edge and error header

The header sits 8 px from the top edge with 16 or 24 px side gutters. The chevron, H1 and meta, and row text start at three different x positions (for example 16, 33 and 60 at 412 px). The error state drops the chevron, moves the H1 to the card edge and adds a Zurück button inside a framed card. Align on one left edge, set the top padding to the gutter, and reuse the ready header in the error state.

### 6. Course: row dates use slashed zeros, toast has a redundant close X

Row dates render with slashed-zero figures, which read as a diameter sign. Use plain tabular figures. The toast close X duplicates the timeout. The English date format on EN-US shows "06/12/2026" while the spec's copy is "12/15/2026"; check the locale format. The row hover tint can stay on the pointer after a capture and reads as a selection; clear it in the shot tool.
