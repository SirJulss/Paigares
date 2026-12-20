Rubric ea3574be2877
Anchors: none (no anchor folder exists yet; the owner chooses anchors later). Anchor check skipped.

Screen `editor` (frequent, bar 9). Change: one pen ("Stift", popover with Füller/Kugelschreiber/Bleistift, 7 inks, width) and one highlighter ("Textmarker", 5 colours, width) instead of four stored pens, second build after review fixes. Looked at all 96 editor shots (12 states × 4 viewports × light/dark) and metrics.json.

Note on the inputs: metrics.json carries control ids, counts, targets, type sizes, weights, page share, overflow and console errors, but no labels, no frequencies, no contrast results and no step counts. Labels below come from the images and tooltips; the Kontrast and Schritte caps cannot be checked from the metrics and are not applied.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 while Wiederholen is available), budget 8; all M or L; the selection bar has 5 (limit 6).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics.json: 0 of 136 shots capped; page share 0.93 ≥ 0.80, smallest target 48, overflow 0, no console errors; I see none myself)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; bottom-left, in thumb reach |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; kind, ink and width live in the popover; the ink dot shows the current ink |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: the yellow dot covers most of the highlighter glyph; at 20 px the icon reads as a slash and a dot |
| Radierer (tool.eraser) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: has a popover (Radierart, Größe) but shows no caret when active, unlike Stift and Textmarker |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only after an undo, in a reserved slot: nothing jumps |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; holds Lasso, Seitenübersicht, Seitenbreite, Finger, trash |

- errors: none (0 console errors); overflow 0; smallest text 14 px (Seitenübersicht labels, toast); smallest target 48.
- Radierer: the caret that tells "tap again for options" appears on Stift and Textmarker when active, but not on Radierer, which also opens a popover (editor-eraser-412x915).
- Textmarker (and to a lesser degree Stift): the colour dot sits on the lower half of the glyph and hides the tip; the highlighter is recognisable only by its yellow dot.
- ⋮ menu, "Seitenbreite": the − and + buttons are 32 px boxes (editor-more-412x915), below 48 dp on touch. metrics.json measures only controls at rest, so this is not in the numbers.
- Selection bar: the fourth icon (an arrow pointing into two stacked boxes) does not say what it does; no label, no tooltip captured. I cannot tell its function.
- Three popovers, two shapes: Stift and Textmarker open full-width sheets (x 17–395), Radierer opens a 247 px card anchored right (x 148–395).
- Swatch rhythm differs between the two popovers: 7 inks at 51 px pitch, 5 marker colours spread to 78 px pitch in the same width.
- Minimalismus: the colour name ("Tinte", "Gelb") repeats what the ring on the swatch already shows; one cosmetic point. One type size in the bar, icons only, page share 0.93.
- Changing the ink now takes two taps (open popover, pick swatch) where four stored pens took one. Acceptable for the gain in quiet, but metrics.json has no step counts, so the Schritte cap cannot be checked.
- Dark: sheets and the selection bar are rgb(37,39,44) on a page of rgb(31,33,37) with a 1 px border rgb(47,50,56); they barely lift off the page.
- Must survive: one Stift plus one Textmarker keeps the phone bar at 6 controls, and Wiederholen's reserved slot keeps the bar from shifting.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12; all M or L; selection bar 4 (limit 6).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.956 ≥ 0.88, smallest target 48, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück „Theoretische Informatik“ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; the course name says where back leads |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; popover opens under the button, left edges aligned |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: dot hides the highlighter glyph |
| Radierer (tool.eraser) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: popover without the caret Stift and Textmarker show |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; select, recolour, move during the lecture |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | appears after Rückgängig; ⋮ stays pinned right |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |

- errors: none; overflow 0; smallest text 14 px; smallest target 48.
- Blank page (light): the grid tiles meet with a 1 px offset at x≈528 and y≈568 (editor-blank-800x1280-paigares-light); faint, but on an empty page it is the only thing to look at. Dark does not show it.
- Radierer without caret; Textmarker glyph hidden by its dot (as on the phone).
- Selection bar: same unexplained fourth icon; the bar floats over the last table row and the first bullet line, covering ink.
- ⋮ menu, "Seitenbreite" − / +: 32 px boxes on a touch viewport.
- Swatch rhythm: 7 inks at 50 px pitch, 5 marker colours at 75 px pitch in popovers of the same width.
- Dark: popovers and selection bar barely separate from the page (same values as on the phone).

### editor, r1 (1920x1080, convertible)
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12; all M or L; selection bar 4 (limit 6).
Minimalismus 9/10, Gesamtwirkung hell 7/10, Gesamtwirkung dunkel 7/10, Praktikabilität 8/10
Caps: none (page share 0.948 ≥ 0.90, smallest target 48, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück „Theoretische Informatik“ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: dot hides the highlighter glyph |
| Radierer (tool.eraser) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: no caret despite its popover |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | after an undo |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; pinned far right, 1400 px from the tools, acceptable for L |

- errors: none; overflow 0; smallest text 14 px; smallest target 48.
- Blank page: the grid is drawn in tiles at two different scales. Light: the top-left 1024×512 tile has thin lines that do not meet the thicker lines of the rest; dark: the bottom-right tile is heavier than the rest (editor-blank-r1-paigares-light/dark). This is the screen every lecture starts with, and it looks patched. A failed calm/alignment check, so Gesamtwirkung 7 in both themes.
- Radierer without caret; Textmarker glyph hidden by its dot.
- ⋮ menu, "Seitenbreite" − / +: 32 px boxes on a touch-and-pen device (48 dp required).
- Selection bar: unexplained fourth icon.
- Swatch rhythm differs between Stift and Textmarker popovers.
- Dark: popovers and selection bar barely lift off the page.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 7 controls at rest (8 with Wiederholen), budget 12; all M or L; selection bar 4 (limit 6).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.90, smallest target 40 with a mouse, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück „Theoretische Informatik“ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift (pen.main) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Textmarker (pen.marker) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: dot hides the highlighter glyph |
| Radierer (tool.eraser) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: no caret despite its popover |
| Lasso (tool.lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig (edit.undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; tooltip "Rückgängig Strg+Z" |
| Wiederholen (edit.redo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | after an undo |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; menu shows shortcuts |

- errors: none; overflow 0; smallest text 12 px (tooltip and menu shortcuts), not under 12; smallest target 40.
- ⋮ menu, "Seitenbreite" − / +: about 28 px boxes, under the 40 px mouse minimum.
- Radierer without caret; Textmarker glyph hidden by its dot.
- Selection bar: unexplained fourth icon.
- Swatch rhythm differs between the two popovers.
- Dark: popovers and selection bar barely lift off the page.

### Five most important changes

1. Blank page grid: draw every tile at the same scale and offset so lines run through tile edges (r1 light and dark, 800x1280 light). It is the only failed check and the first thing seen in every new lecture.
2. ⋮ menu "Seitenbreite" − and +: enlarge to 48 dp on 412x915, 800x1280 and r1, to 40 px on 1280x800.
3. Radierer (tool.eraser): show the same caret as Stift and Textmarker when it is active, on all viewports, so every tool with options says so the same way.
4. Textmarker (pen.marker) and Stift (pen.main): move the colour dot off the glyph (smaller, or below it) so the highlighter and nib stay readable, on all viewports.
5. Selection bar, fourth icon: replace it with an icon that says what it does, or add a tooltip with the action name, on all viewports. Then give the Stift and Textmarker popovers one swatch pitch, and on 412x915 the Radierer popover the same sheet shape as the other two.

Result: lowest score 7 (Gesamtwirkung r1, both themes); bar for `editor` is 9, so the round is not passed. Zu viel auf dem Bildschirm: Nein on all four viewports.
