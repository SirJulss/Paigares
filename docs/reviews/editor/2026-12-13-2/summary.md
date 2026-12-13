# Beauty round: Editor (editor), fresh round

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 13 December 2026
- Change note: the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)). The screens were reworked, including the paths the first loops could not reach. Browser build against the MockBackend demo data (`?mock=demo`), Test 1 on 20 December 2026.
- Loops: 2 (loop 0 and loop 1; the final loop is loop 1, after one polish pass, `polish-1.md`)
- Tier: frequent screen, bar 9 (ADR-0036 names the Editor as frequent). At rest it shows pen.1 to pen.4 (M), tool.eraser (M), edit.undo (M), tool.lasso (L, bar on medium and expanded), edit.redo (L, slot after an Undo) and view.menu (L, medium and expanded). nav.back and more.open (both L) are navigation every screen carries and do not decide the tier.
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 12 states
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, no two scores differ by more than 2
- Note for the raters: the round captures 1280x800 with a mouse (beauty-shots turns touch off there), so the smallest target there reads 40; the e2e proves 48 px with touch at that size.
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/fresh/editor/loop-<n>/shots` (English shots of loop 1 in `loop-1/shots-en`); they stay out of the repository.

Result: blocked

## Scores of the final loop (loop 1)

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/9/9 | 9/9/9/8 | 9/9/9/8 | Nein |
| 800x1280 | 8/9/9/8 | 9/9/9/8 | 8/9/9/8 | Nein |
| 1280x800 | 8/9/9/9 | 9/9/9/8 | 8/9/9/8 | Nein |
| R1 landscape | 8/9/9/8 | 9/9/9/8 | 8/9/9/8 | Nein |

Against the bar of 9: Gesamtwirkung hell and dunkel reach it everywhere. Minimalismus is 8 on the three wide sizes (Ansicht next to the overflow menu). Praktikabilität is 8 on every viewport (icon-only selection actions, the unguessable eye and lasso glyphs on touch, a selection toolbar out of thumb reach on the phone). The round fails and the screen is blocked pending the owner.

## Loop history

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/8/8/8 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 (rater 1) | none | 3 not cosmetic, 1 cosmetic; `polish-1.md` written |
| 1 | fail | 9/9/9/8 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 | none | 0 not cosmetic, 1 cosmetic |

Loop 0 to loop 1: Gesamtwirkung on the phone went from 8 to 9 in both themes. Ratchet against the final metrics of the first round: no regression in overflow, console errors, target size or page share.

## Caps

None in the final loop. Page share 0.93 (412x915), 0.956 (800x1280), 0.93 (1280x800), 0.948 (R1); smallest target 48, and 40 at 1280x800 only because the capture uses a mouse. No overflow, no console errors, no text under 12 px. The metrics file has no contrast or step-count fields, so the raters could not check those two caps.

## The five most important changes the final raters still name

1. Ansicht (eye) on 800x1280, 1280x800 and R1: fold it into the overflow menu or replace the eye icon with one that says zoom or page layout. This ends two menus side by side and removes an ambiguous icon (both raters).
2. Selection toolbar: give "Auf Seite verschieben…" an icon that shows moving to a page, show labels on long-press, and on the phone anchor the bar within thumb reach instead of under a selection in the upper half (both raters).
3. Lasso: a plainer glyph or a label on long-press for touch (rater 1); on the phone, move it out of the overflow menu into the bar (rater 2).
4. Pen and eraser popovers: drop the slashed zero in "0,5 mm" and "Strg+0", and rename the grey "Tinte" and the eraser heading "Radiert" (both raters, mostly cosmetic).
5. Dark theme: brighten the Marker band so it does not read as olive dirt (rater 1); Zurück on 800x1280 could show the course name (rater 1). Rater 2 adds missing shots for `status.error`, `status.warning`, `page.loading` and 1280x800 with a coarse pointer.

## Issues to open

1. Title: Editor: fold Ansicht into the overflow menu or give it a clear icon
   Body: On 800x1280, 1280x800 and R1 the eye icon "Ansicht" sits beside the overflow menu and holds Seitenübersicht and zoom, which pinch already covers. Both raters name it (Minimalismus 8 on wide sizes, Praktikabilität 8). Test 3 needs the slot for Handschrift/Beides/Reinschrift. Spec open question 1 in `docs/screens/editor.md` covers it.
2. Title: Editor: selection toolbar actions are icon-only and out of thumb reach on the phone
   Body: "Auf Seite verschieben…" uses an icon that cannot be guessed and has no label on touch. On 412x915 the toolbar sits at about 20 to 25 percent of the screen height under a selection in the upper half. Options: a clearer icon, long-press labels, an anchor at the bottom edge above the bar. Praktikabilität 8 on all touch sizes.
3. Title: Editor: lasso glyph and its state are hard to read on touch
   Body: The lasso-with-cursor glyph is not self-explanatory on touch (no tooltip). On 412x915 the lasso is in the overflow menu and its on state shows only as a pressed overflow button. Options: plainer glyph, label on long-press, lasso in the compact bar (7 at rest, 8 with Wiederholen, within the budget of 8).
4. Title: Editor: popover copy and slashed zero
   Body: "Breite 0,5 mm" and "Strg+0" render a slashed zero, so "0,5" reads as "Ø,5". The grey "Tinte" next to "Farbe" and the eraser heading "Radiert" read unclearly. Turn off the slashed zero in the UI font for these values and reword the labels (German and English together).
5. Title: Editor: dark Marker band reads as olive
   Body: In dark the Marker (Stift 2) band shows as a muddy olive on all viewports. Brighten the dark-theme ink so it reads as a highlight. Cosmetic.
6. Title: Editor: Zurück names no destination on medium
   Body: On 800x1280 the back button shows no course name although about 300 px of the bar are free. Show the name with the same fixed width as on expanded.
7. Title: Beauty shots: cover error toast, warning, loading and a coarse pointer at 1280x800
   Body: The shots lack `status.error`, `status.warning` and `page.loading`, and capture 1280x800 with a mouse (smallest target 40), so the 48 px check on a landscape tablet is proven only by the e2e. Also: on 800x1280 and R1 the toast sits over the first line of the page (minor).
