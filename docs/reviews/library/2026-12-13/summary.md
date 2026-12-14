# Library (Bibliothek), beauty round, 13 December 2026

Screen: `library` (docs/screens/library.md)
Date: 13 December 2026
Loops: 4 run (0 to 3); the final loop is 3
Tier: frequent, bar 9 (ADR-0036). It rests on `more.open` at frequency L, the only M or L action at rest (at rest 1 control, 2 on first start). The registry actions are more.open (L), course.create (R), trash.open (R) and app.settings (R). ADR-0036 also names Bibliothek as frequent.
Rubric hash: 7895750d2a4c
Anchors: none (uncalibrated)
Viewports and themes: 412x915, 800x1280, 1280x800 and R1 (1920x1080), light and dark; states ready, empty, create, menu, loading, error (48 shots in the final loop)
Result: blocked

## Counted scores of the final loop (loop 3)

Order: Minimalismus / Gesamtwirkung hell / Gesamtwirkung dunkel / Praktikabilität. The count is the lower score of the two raters.

| Viewport | Rater 1 | Rater 2 | Counted |
| --- | --- | --- | --- |
| 412x915 | 9/8/8/9 | 8/8/8/9 | 8/8/8/9 |
| 800x1280 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |
| 1280x800 | 9/9/9/9 | 9/9/9/8 | 9/9/9/8 |
| R1 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |

"Ist zu viel auf dem Bildschirm?": Nein on every viewport. Below the bar of 9: 412x915 Gesamtwirkung hell and dunkel (8) and Minimalismus (8, rater 2), and 1280x800 Praktikabilität (8, rater 2).

## History

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings | Polish |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 8/7/7/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | none | 5 | polish-1.md |
| 1 | fail | 8/8/8/7 | 8/7/7/7 | 8/8/8/7 | 8/8/8/7 | Praktikabilität 7 (behave-audit rawPxLength, 1 hit at Editor.svelte, not a library file) | 3 | polish-2.md |
| 2 | fail | 8/8/8/8 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | none | 6 | polish-3.md |
| 3 | fail | 8/8/8/9 | 9/9/9/9 | 9/9/9/8 | 9/9/9/9 | none | 5 | none (third loop failed; the screen is blocked) |

Loop 2 note: in the error state the type sizes went from 2 to 3 (16, 20, 26) because the error heading was added to match the empty state; far inside the limit of 5, so no cap. Loop 1 ratchet: no metric got worse in any of the 48 shots against loop 0.

## Caps and pending audit items

- Caps in the final loop: none. All 48 shots report caps []: controls at rest 1, smallest target 48 px with touch and 40 px with a mouse, no overflow, no text under 12 px, no console errors, at most 4 type sizes and 3 weights.
- The loop 1 cap (rawPxLength at Editor.svelte) is fixed; it was not a library file.
- `node tools/behave-audit/index.mjs` was run again on 13 December 2026: 85 files, all 15 counts 0, no count above the baseline. No hits remain in `packages/ink/src/render/theme.ts` or `packages/ink/src/engine.ts`, so nothing is listed as open there.
- Open from the reports: the date still shows the font's slashed zero (finding 1 of ux-audit.md).
- Core flows with pen, keyboard and touch passed (chromium e2e). axe-core: no violations at 412x915 and 1280x800, light and dark, on demo, empty and error.

## The five most important changes the final raters still name

1. Phone empty, error and create states (412x915): move the message card up under the title "Kurse" and keep only the button pinned at the bottom, so the top 60 to 75 % is no longer empty (both raters).
2. Create state: remove the separate "Noch keine Kurse" card while the form is open, or merge it with the form into one surface as on 800x1280. Drop the hint "Zum Beispiel Theoretische Informatik" or use it as the placeholder.
3. Turn off the slashed zero in the date meta line ("06.12.2026"), keep tabular figures if wanted (both raters).
4. Remove the "7 Kurse" count line above the list, or show it only once the list paginates above 50 rows (both raters).
5. Give the course name field a registered label so metrics.json no longer lists it as "" (rater 1), and enlarge the "Strg+," shortcut hint in the menu from 12 px to 14 px at 1280x800, deciding whether R1 shows it too (rater 2).

Notes: findings 2 and the placement of finding 1 pull in opposite directions between the raters (rater 2 in loop 2 asked for the error card at the bottom). The count line and the card grouping follow the spec and `.ux-profile.md` E3; changing them needs an owner decision.

## Screenshots

Not committed. They are at `/tmp/claude-0/s/148651424614/scratchpad/rounds/library/loop-<n>/shots` for n = 0 to 3 (final loop: loop-3/shots, with metrics.json copied here). They can be made again from the commit with `tools/beauty-shots`.

## Files

metrics.json, rater-1.md, rater-2.md, ux-audit.md, walkthrough.md, copy-check.md, accessibility-review.md, ui-review.md, anti-slop.md, polish-1.md, polish-2.md, polish-3.md.

## Issues to open

Drafts only; no issue is opened by this run.

1. Title: Library: phone empty, error and create states leave the top 70 % of the screen empty
   Body: At 412x915 the card and button of the empty, error and create states sit at the bottom, so the area under the title "Kurse" is empty. Both final raters score Gesamtwirkung 8 for it. Move the message under the title and keep only the primary button in the bottom 40 %. Round: docs/reviews/library/2026-12-13/.
2. Title: Library: merge the "Noch keine Kurse" card with the create form
   Body: While the form is open the card stays above it as a second framed block on the phone (rater 2: Minimalismus 8). Merge them as on 800x1280 and drop or move the example hint into the placeholder.
3. Title: Library: date meta line shows a slashed zero
   Body: "06.12.2026" renders as "Ø6.12.2Ø26". Disable the slashed-zero font feature in the row meta line and keep tabular figures if needed.
4. Title: Library: remove the "7 Kurse" count line below the pagination threshold
   Body: The line repeats what the rows show. Show it only once the list paginates (above 50 rows, .ux-profile.md E3). Needs a spec change in docs/screens/library.md.
5. Title: Library: name the course field in the registry and enlarge the menu shortcut hint
   Body: metrics.json lists the create field with an empty label. The "Strg+," hint is 12 px at 1280x800 and is missing at R1; make it 14 px and decide whether it follows the input mode.
