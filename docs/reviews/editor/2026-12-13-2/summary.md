# Beauty round: Editor (editor), fresh round

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 13 December 2026
- Change note: the fresh round after the owner's decision on the first round ([decision.md](../2026-12-13/decision.md)). The screens were reworked, including the paths the first loops could not reach. Browser build against the MockBackend demo data (`?mock=demo`), Test 1 on 20 December 2026.
- Loops: 4 (loop 0 to loop 3; the final loop is loop 3, after three polish passes, `polish-1.md` to `polish-3.md`)
- Tier: frequent screen, bar 9 (ADR-0036 names the Editor as frequent). The tier rests on Stift 1 to 4 (M), Radierer (M) and Rückgängig (M) at rest. Lasso, Ansicht, Wiederholen, the selection actions and ⋮ are L. Zurück and ⋮ do not decide the tier.
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark; 12 states
- Raters: two `schoenheitsbewerter` agents in fresh contexts (`rater-1.md`, `rater-2.md`); no third rater, no two scores differ by more than 2
- Note for the raters: the round captures 1280x800 with a mouse, so the smallest target there reads 40; the e2e proves 48 px with touch at that size.
- Screenshots: `/tmp/claude-0/s/148651424614/scratchpad/fresh/editor/loop-<n>/shots` (English shots in `loop-<n>/shots-en`); they stay out of the repository.

Result: pass (uncalibrated; written exception by the owner on 13 December 2026 after three loops, see [decision.md](decision.md); the open points become issues)

## Scores of the final loop (loop 3)

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | Nein |
| 800x1280 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 | Nein |
| 1280x800 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 | Nein |
| R1 landscape | 8/8/8/8 | 8/9/9/8 | 8/8/8/8 | Nein |

Against the bar of 9: Gesamtwirkung reaches it on the three sizes up to 1280x800. Minimalismus is 8 on the three wide sizes (Ansicht beside the overflow menu), Praktikabilität is 8 everywhere (the unguessable selection icon, the Seitenbreite row), and R1 is 8 in all four scores (rater 1: the page opens at 2.5 times tablet size and the tools sit far from Ansicht). The round fails and the screen is blocked pending the owner.

## Loop history

| Loop | Result | 412x915 | 800x1280 | 1280x800 | R1 | Caps | Findings |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | fail | 9/8/8/8 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 (rater 1) | none | 3 not cosmetic, 1 cosmetic; `polish-1.md` written |
| 1 | fail | 9/9/9/8 | 8/9/9/8 | 8/9/9/8 | 8/9/9/8 | none | 0 not cosmetic, 1 cosmetic; `polish-2.md` written |
| 2 | fail | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | none | 0 not cosmetic, 0 cosmetic; `polish-3.md` written |
| 3 | fail | 9/9/9/8 | 8/9/9/8 | 8/9/9/8 | 8/8/8/8 | none | 0 not cosmetic, 0 cosmetic |

Loop 2 was the best loop: Minimalismus and Gesamtwirkung 9 everywhere, Praktikabilität 8. Loop 3 (fresh raters, after `polish-3.md`) scored Minimalismus 8 on the wide sizes again and R1 at 8 in all scores. The scores move by one point between rater pairs; the blockers are the same each time: Ansicht as a bar button for two entries, the selection icon, the Seitenbreite row. Ratchet against the final metrics of the first round: no regression in overflow, console errors, target size or page share. In loop 3 the e2e run through the shared lock passed for every editor spec; the 10 failures were all in `tests/course-polish-3.spec.ts` (Kurs, written by the concurrent course round).

## Caps

None in the final loop. Page share 0.93 (412x915), 0.956 (800x1280), 0.93 (1280x800), 0.948 (R1); smallest target 48, and 40 at 1280x800 only because the capture uses a mouse. No overflow, no console errors, no text under 12 px. The metrics file has no contrast or step-count fields, so the raters could not check those two caps.

## The five most important changes the final raters still name

1. Ansicht (view.menu) on 800x1280, 1280x800 and R1: fold Seitenübersicht and zoom into ⋮ as on the phone, or give the button an icon that reads as view or zoom (both raters). Saves a slot and makes the viewports consistent.
2. Selection bar "Auf Seite verschieben…": the file-input icon cannot be guessed (both raters). Use an icon that shows moving to another page, or an overflow, and keep labels on long-press.
3. The "Seitenbreite" row in ⋮ and Ansicht: a label between zoom-out and zoom-in is ambiguous (rater 1), and its label sits 3 to 4 px off the other rows (rater 2). On the phone zoom could sit at the top of ⋮, because the ink at page width is about 5 px high (rater 2).
4. ⋮ menu on the phone: "Vorlesung in den Papierkorb" sits next to "Seite in den Papierkorb" with a near-identical icon (rater 1); single-row dividers add noise (rater 2).
5. R1 layout (rater 1): open wide screens at "Ganze Seite" or a capped page width instead of Seitenbreite, centre the tool group over the page, and use 48 px targets on a coarse pointer at 1280x800.

## Issues to open

Drafts only; no issue has been opened.

1. Title: Editor: fold Ansicht into the overflow menu or give it a clear icon
   Body: On 800x1280, 1280x800 and R1 the Ansicht button holds only Seitenübersicht and zoom, and its file-search icon reads as search. The phone keeps both in ⋮. Both raters name it (Minimalismus 8 on wide sizes). Spec open question 1 in `docs/screens/editor.md` covers it; Test 3 needs the slot for Handschrift/Beides/Reinschrift.
2. Title: Editor: selection toolbar "Auf Seite verschieben…" icon cannot be guessed
   Body: The file-input icon does not say that the selection moves to another page, and on touch the name shows only after a 500 ms long press. Options: a clearer icon, or a short overflow with Farbe, Kopieren and Löschen kept as icons. Praktikabilität 8 on all viewports.
3. Title: Editor: the Seitenbreite row is ambiguous and its label is misaligned
   Body: In ⋮ and Ansicht a label sits between zoom-out and zoom-in, so it is unclear whether it is a button. Options: a labelled fit button plus separate minus and plus buttons with tooltips, or two entries ("Ganze Seite", "Seitenbreite"). The label starts 3 to 4 px right of the other rows. The zoom shortcuts are not shown while G is shown for Seitenübersicht.
4. Title: Editor: ⋮ menu on the phone mixes kinds and puts two trash entries side by side
   Body: "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" have near-identical icons; one mis-tap trashes a whole lecture. Move the lecture entry to the course or Bibliothek row. Remove dividers between single rows, and consider zoom at the top of the menu.
5. Title: Editor: default view on the phone and on R1
   Body: At Seitenbreite on 412x915 the ink x-height is about 5 px, so reading needs a pinch. On R1 the page fills 1,888 px (about 2.5 times tablet size, about 40 percent of a page on screen) and the tool group sits at the left edge, about 1,250 px from Ansicht. Options: open wide screens at "Ganze Seite" or a capped width, centre the tool group over the page.
6. Title: Editor: 48 px targets at 1280x800 and capture with a coarse pointer
   Body: The round captures 1280x800 with a mouse (smallest target 40). If this size stands for a landscape tablet or a convertible, it needs 48 px with a coarse pointer; the e2e proves it, the shots do not. `tools/beauty-shots` should take the 1280x800 shots with touch as well.
7. Title: Editor: toast position and small type sizes
   Body: The toast "Seite 1 liegt im Papierkorb" sits at the top over the handwriting on 800x1280, 1280x800 and R1, but at the bottom on the phone. The shortcut hint and the tooltip use 12 px, a third type size next to 14 and 16. Both cosmetic. The ellipsis in "Einstellungen…" marks a navigation, not a dialog.
8. Title: Beauty shots: metrics carry action ids only
   Body: `metrics.json` has no labels, frequencies, contrast results or step counts, so the Schritte and Kontrast caps cannot be checked from the data. Add them, and shots of loading and offline.
