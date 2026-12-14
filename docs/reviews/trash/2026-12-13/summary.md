# Papierkorb (trash), beauty round, 13 December 2026

Screen: `trash` (docs/screens/trash.md)
Date: 13 December 2026
Loops: 4 run (0 to 3); the final loop is 3
Tier: rare, bar 8 (ADR-0036, which names Papierkorb as rare). Its five registry actions at rest: nav.back (L) and more.open (L) are navigation every screen carries and do not decide the tier; trash.restore (R), trash.purge (R, in the row menu) and trash.empty (R, in the header menu) are all R. No action of frequency M or L is specific to this screen. Controls at rest: 2.
Rubric hash: 7895750d2a4c
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; 40 shots in the final loop (5 states each: ready, empty, loading, error, confirm).
Result: pass (uncalibrated; below the bar of 8 after three loops, open findings become issues)

## Counted scores of the final loop (loop 3)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters. No third rater was needed (no pair differs by more than 2).

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 8/8/8/8 | 9/8/8/8 | 8/8/8/8 |
| 800x1280 | 8/9/9/9 | 9/9/9/8 | 8/9/9/8 |
| 1280x800 | 8/9/9/8 | 9/9/9/8 | 8/9/9/8 |
| R1 | 8/8/8/9 | 9/9/9/8 | 8/8/8/8 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport (2 controls at rest in metrics.json; rater 1 counts 4 with the row actions). Minimalismus is 8 everywhere, Gesamtwirkung 8 or 9, Praktikabilität 8. Gesamtwirkung hell and dunkel at 412x915 and R1 is 8, which is the bar; no counted score is below 8. The result line still says "below the bar" because the screen did not pass at the full 9 of a frequent screen and the owner's rule after three loops applies: for a rare screen, open findings become issues and never block a release.

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | none | 4 | polish-1.md |
| 1 | fail | 9/8/8/7 | 9/8/8/7 | 9/8/8/7 | 9/8/8/7 | Gesamtwirkung 8 (type sizes in the error state rose from 2 to 3); Praktikabilität 7 (behave-audit rawPxLength, 1 hit at Editor.svelte line 1088, not a trash file) | 6 | polish-2.md |
| 2 | fail | 8/8/8/8 | 9/9/9/8 | 9/9/9/8 | 9/9/8/8 | none | 5 | polish-3.md |
| 3 | fail | 8/8/8/8 | 8/9/9/8 | 8/9/9/8 | 8/8/8/8 | none | 8 | none (third loop done) |

Loop 1 and 2 rows are those of rater 1 in the history record. Loop 2 notes: e2e chromium passed 14 of 14 on the repeat run (the first run lost 2 library tests to ERR_CONNECTION_REFUSED on port 4173, a test-server problem from another workflow); axe found 0 violations in 16 states; the empty state's font weights rose to 400/500/600, inside the limit of 3.

## Caps and pending audit items

- Loop 3 caps: none. No overflow, no console errors, smallest font 14 px, smallest target 48 px (touch) and 40 px (mouse at 1280x800).
- behave-audit, run again on 13 December 2026: exit 0, 85 files, 15 checks, no count rose, no hits. Pending items in `packages/ink/src/render/theme.ts` and `packages/ink/src/engine.ts`: none open.
- Not measured: metrics.json has no contrast results, step counts or page share (`pageShare: null`); the header and row menus, a list above 50 rows and the "Papierkorb leeren" flow are not captured.

## Five most important changes the final raters still name

1. Phone row layout (412x915, and the 360 px fallback): put "Wiederherstellen" and the row menu under the meta line, so the meta no longer wraps into 3 lines in a 140 px column. Both raters.
2. Header menu and row menu: capture both as states; the two identical menu glyphs stack at the same x, and a one-item row menu hides "Endgültig löschen" behind an extra step. Both raters.
3. Targets at 1280x800: 40 px for nav.back, more.open, Wiederherstellen, the row menu and the dialog buttons; raise them to 48 px for a coarse pointer, as at R1. Both raters.
4. Slashed zero in prose ("2027", "30 Tage"): switch the zero feature off in meta lines, empty text and dialog. Both raters.
5. Loading skeleton height (73 px against the 112 px ready row) causes a jump when loading ends (rater 1); missing captures and metrics, namely many rows, the "Papierkorb leeren" flow, contrast and step counts (rater 2).

## Screenshots

`/tmp/claude-0/s/148651424614/scratchpad/rounds/trash/loop-<n>/shots` (final loop: `loop-3/shots`). They stay out of the repository and can be made again with `tools/beauty-shots`.

## Reports of the final loop

ux-audit.md, walkthrough.md, copy-check.md, accessibility-review.md, ui-review.md, anti-slop.md (copied from `loop-3/reports`); polish-1.md, polish-2.md, polish-3.md (loops 0 to 2).

## Issues to open

Drafts; the orchestrator or the owner opens them. Label: `ui`, `beauty-backlog`.

1. **Title:** Papierkorb: stack the row actions under the meta line on phones
   **Body:** At 412x915 the row puts "Wiederherstellen" and the row menu beside the text. The meta line "Programmieren, wird am 12. Januar 2027 gelöscht" wraps into 3 lines in a 140 px column and 180 px beside it stay empty. Use a real stacked layout below the phone width, with the actions on their own line, right-aligned. Check 360 px too. Source: both raters, loop 3.
2. **Title:** Papierkorb: capture the header menu and the row menu, and reconsider the one-item row menu
   **Body:** Neither menu is in the shots. The header and row menu glyphs sit at the same x and look alike. If the row menu holds only "Endgültig löschen", test a direct action or a merge into the header menu, and add both menus to `tools/beauty-shots` as states. Source: both raters.
3. **Title:** Papierkorb: 48 px targets on coarse pointers at 1280x800
   **Body:** nav.back, more.open, Wiederherstellen, the row menu and the dialog buttons are 40 px at 1280x800 and 48 px at R1. Use 48 px when the pointer is coarse, not by width. Source: both raters.
4. **Title:** Turn off the slashed zero in prose
   **Body:** "2027" and "30 Tage" show a slashed or dotted zero in meta lines, the empty text and the dialog. Keep the feature only for code and IDs. This likely lives in a shared style, so check the other screens. Source: both raters.
5. **Title:** Papierkorb: loading skeleton height and the "1 Eintrag" line
   **Body:** The skeleton row is 73 px and the ready row 112 px, so the list jumps. Match them after the row layout in issue 1 is settled. Consider dropping the "1 Eintrag" count line for short lists and the card frame around a single row. Source: rater 1.
6. **Title:** beauty-shots: add contrast, step counts, many rows and the "Papierkorb leeren" flow
   **Body:** metrics.json has no contrast results, no step counts and no page share. Add a state with more than 50 entries (mixed courses, lectures and pages) to show pagination, and the empty-trash flow. Source: rater 2.
