# UI review: latex-panel (second loop)
Purpose: check and correct what the reader made of the handwriting, beside the page. Main task: fix one wrong block in two taps. About 30 of 164 shots viewed (all states at 412x915, check/block/edit/fullscreen/slides at 1280x800, ready at 800x1280).

## Works well
Quiet typeset column, a clear open block (outline, handwriting crop, one primary action), labelled "Andere Lesarten" with a check on the chosen one, place and count above each check row, visible "Lesart korrigiert.", honest skeleton, empty and offline states, a model row that offers one button.

## First loop, rechecked
Fixed: no-reader and model dead ends (latex-panel-no-reader / -model shots); phone sheet focus; handwriting beside a read block (latex-panel-block-412x915-paigares-light); check rows with place (latex-panel-check-412x915-paigares-light); chips with a visible label; 800 wide is now a bottom pane under the page, not a cover over the right 360 dp (latex-panel-ready-800x1280-paigares-light).
Open: same-fix bar, empty band in the edit state, Vollbild header width.

## Must fix
1. **defect** The manual model command needs a data folder nobody shows (latex-panel-model-command-412x915-paigares-light).

## Should fix
2. **cosmetic** Edit state: empty band between error text and buttons (latex-panel-edit-error-412x915-paigares-light).
3. **cosmetic** Same-fix offer is a pastel-teal bar that reads as a status (latex-panel-same-fix-412x915-paigares-light, also -dark).
4. **cosmetic** Vollbild: header row and count run the full width over a narrow column (latex-panel-fullscreen-block-1280x800-paigares-light); "Reinschrift" and "7 Lesarten prüfen" sit far apart.
5. **cosmetic** The "Lesen als…" menu opens on top of the block it changes and hides the formula (latex-panel-read-as-412x915-paigares-light).
6. **cosmetic** 17 px text in the phone Reinschrift (metrics) is off the type scale.
7. **cosmetic** In the phone sheet the page behind is fully hidden; the correction cannot be undone visibly.

## Nice to have
8. Status row text wraps to three lines at 412 before the button (latex-panel-model-command-412x915-paigares-light); shorter copy would keep the command in view.
9. Dark skeleton bars are plain grey and carry no shimmer: good.

States seen: ready, uncertain, check, check-decided, block, paragraph, edit, edit-error, read-as, same-fix, empty, loading, error, offline, no-reader, model, model-command, model-fail, slides, fullscreen. Missing: model downloading with progress.
Open: 1 defect, 6 cosmetic items here.

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
