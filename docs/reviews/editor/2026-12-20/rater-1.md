Rubric ea3574be2877
Anchors: none (no anchor folder exists yet; the owner chooses the anchors later, so the anchor check is skipped)

Rater 1, editor, 20 December 2026. Change: one Stift (popover with Stiftart Füller/Kugelschreiber/Bleistift, 7 inks, Breite) and one Textmarker (5 colours, Breite) replace the four stored pens; second build after review fixes. Tier: frequent, bar 9.

Inputs read: all 96 editor shots (12 states × 4 viewports × 2 themes: ready, blank, endless, pen, marker, eraser, selection, more, pages, toast, redo, error) and `metrics.json`. All 12 Test 2 states in `docs/screens/editor.md` are captured. `metrics.json` has no frequency, label, contrast or step-count fields: the frequencies below are my reading, and the step-count cap cannot be checked from it. Caps: none from `metrics.json` (0 of 136), and I add none. `consoleErrors` is empty in all 96 editor shots, overflow is 0 everywhere, and the smallest text is 12 px (shortcut hints in the 1280 ⋮ menu and tooltip), so nothing is under 12 px.

Owner's questions: 1 Verdient es den Dauerplatz? 2 Lässt es sich vereinfachen oder kombinieren? 3 Errät ein Neuling, was es tut? 4 Hat es den richtigen Platz? 5 Geht es nur mit Fingern? 6 Wird es zu viel, wenn Funktionen dazukommen? 7 Ist es übersichtlich? 8 Will ich es hier auf dem Screen haben?

### editor, compact 412×915 (phone)
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen), budget 8. All are M or L (Zurück, Stift, Textmarker, Radierer, Rückgängig, ⋮). There is no second route at rest and no text in the bar.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.80; smallest target 48; no overflow; no console errors; all states captured)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L. Bottom left, in thumb reach. A mis-tap loses nothing. |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M. One button for three kinds, 7 inks and Breite. The dot shows the ink and the caret shows the popover. |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L/M. The yellow dot carries the meaning more than the small chisel glyph, which the dot half covers. |
| Radierer (tool.eraser) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: tapping the active Radierer opens Radierart and Größe, but no caret says so, unlike Stift and Textmarker. |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo, after Rückgängig) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Appears in the reserved gap. Nothing else moves (positions match the ready shot). |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Q6: the menu already has 7 rows from y 497 to 843 (38 % of the height). Every new phone function lands here. |

- Errors: none (`consoleErrors` empty in all 24 phone shots).
- Radierer is the odd one out of the three tools. Active, it has no caret. Its popover is a narrow card anchored at the right (x 148–396), while Stift and Textmarker open full-width sheets (x 16–396) in the same place. Three sibling tools use two frames.
- The active button carries four signals in 48 dp: accent tint, hairline, colour dot and caret. On the Textmarker the dot covers the lower half of the glyph (cosmetic).
- Dark: the Stift, Textmarker and Radierer popovers and the ⋮ menu have a fill of 1.08:1 against the page. Their edge is 1.25:1, fainter than the paper grid (1.31:1), so the edge reads as one more grid line and the sheet sinks into the paper.
- ⋮ › Seitenbreite: the label sits between two framed zoom buttons. A newcomer cannot tell whether "Seitenbreite" is a button (fit to width) or only the row's name.
- Selection toolbar: the fourth icon, an arrow into two stacked boxes, is Auf Seite verschieben…. Without the long-press tooltip, a newcomer cannot guess it.
- Blank lecture: Rückgängig is drawn pixel-identical to the state with history. I cannot tell whether it is disabled when there is nothing to undo.
- Seitenübersicht (full screen): Schließen is at the top right, out of thumb reach, and the lower 30 % of the sheet is empty. Context surface, rare.
- Keep: Wiederholen does not shift ⋮; the trash entries sit at the far end of ⋮ from the thumb; Lasso sits next to the button; the toast with Rückgängig sits right above the bar.

### editor, medium 800×1280 (tablet)
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12, all M or L. The course name is the back button's label and the only title on screen.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.956 ≥ 0.88; smallest target 48; no overflow; no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ Theoretische Informatik (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L. The course name gives orientation. |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M. The caret points down to the popover. |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L/M |
| Radierer (tool.eraser) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: has a popover but no caret, unlike the two pens. |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L. The selection toolbar docks below the selection when there is no room above. |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Added at the end. Nothing moves. |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 6 entries, trash last. |

- Errors: none.
- Blank lecture, light: the paper grid shows a tile seam at x ≈ 528 and y ≈ 568. The top-left 512-px tile is drawn with crisper lines, offset by 1 px from its neighbours. This is on the first screen of every new lecture. The dark blank shot is clean.
- Radierer: no caret when active (as on the phone).
- The popovers hang flush from the bar (bar ends at y 56, popover starts at y 57) with rounded top corners, so paper grid shows in the two corner notches (cosmetic).
- Dark: popover and menu edges are fainter than the grid (1.25:1 against 1.31:1, fill 1.08:1).
- ⋮ › Seitenbreite: same ambiguity as on the phone.

### editor, expanded 1280×800 (mouse profile, 40 px)
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12, all M or L.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.90; smallest target 40 with a mouse; no overflow; no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ Theoretische Informatik (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M. 48 wide even with a mouse, so the caret clears the glyph. |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L/M |
| Radierer (tool.eraser) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: no caret for its popover. |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M. Tooltip "Rückgängig Strg+Z" on hover. |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Added at the end. Nothing moves. |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Shows the shortcuts. |

- Errors: none.
- ⋮ menu: the shortcut column is ragged. "G" and "Strg+," end at the menu's edge (x ≈ 1255), but "Strg+0" ends at x ≈ 1219 because the Vergrößern frame takes the edge. The shortcuts are 12 px, at the limit.
- Radierer: no caret when active.
- Dark: popover and menu edges are fainter than the grid (1.25:1 against 1.31:1).
- ⋮ › Seitenbreite: same ambiguity.
- Blank lecture is clean at this size.

### editor, R1 1920×1080 (laptop, touch profile, 48 px)
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12, all M or L.
Minimalismus 9/10, Gesamtwirkung hell 7/10, Gesamtwirkung dunkel 7/10, Praktikabilität 8/10
Caps: none from `metrics.json` (page share 0.948 ≥ 0.90; smallest target 48; no overflow; no console errors). The 7s come from a failed alignment check, not from a cap.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ Theoretische Informatik (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift (pen.main) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Q4: at x ≈ 264 of 1920. Writing on the right half of the 1888-px page, the pen travels up to ~1400 px to change ink. |
| Textmarker (pen.marker) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Q4: same way from the page as Stift. |
| Radierer (tool.eraser) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: no caret for its popover. |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Added at the end. Nothing moves. |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Alone at x 1888. Fine for W/R entries. |

- Errors: none.
- Blank lecture, a failed alignment check: the paper grid is a patchwork. Light: the top-left region (to x ≈ 1040, y ≈ 560) has thin lines and the rest heavier lines offset from them, with visible seams. Dark: the bottom-right tile (x ≥ 1550, y ≥ 565) is drawn heavier. The ready, endless and other states with ink are uniform. On the owner's laptop this is what every new lecture opens with.
- The way of the pen: the tool group hugs the left edge (x 240–500) of a 1920-px bar. See the Stift and Textmarker rows.
- ⋮ shows no shortcuts here (Strg+0 and Strg+, appear at 1280), although R1 has a keyboard (cosmetic).
- Radierer caret, Seitenbreite and the weak dark popover edge: same as on the other viewports.

**Five most important changes**

1. Paper grid on the blank lecture: draw the tiles so they match, with no seams and no line-weight jumps. R1 light and dark, and 800×1280 light. This is the first image of every lecture on the owner's laptop, and the cause is likely one rendering fix.
2. Radierer: when it is active, show the same caret as Stift and Textmarker. On compact, open its popover in the same full-width frame as theirs. All viewports.
3. Dark popovers, ⋮ menu and selection toolbar: raise the surface above the paper, either with an edge clearly stronger than the grid's 1.31:1 or a soft shadow, so it stops reading as a grid line. All viewports, dark.
4. ⋮ › Seitenbreite: make the middle label read as the fit-to-width button (the same frame or hover as the two zoom buttons, or a verb such as "An Breite anpassen"). On 1280, align Strg+0 with the other shortcuts. All viewports.
5. Tool group on R1 (and 1280): move it from the left edge toward the centre of the bar to shorten the pen's way between the page and Stift or Textmarker. Expanded viewports.
