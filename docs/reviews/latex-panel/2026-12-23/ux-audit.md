# UX audit: latex-panel (Split Pane panel of E2), second loop
Shots `l2/shots-A` (164 latex-panel shots, 22 states), TypesetPanel.svelte, TypesetBlock.svelte, lib/typeset.ts. No browser run.
Metrics: overflow 0, console errors 0, no unregistered controls, targets 48 touch and 40 at 1280, at most 4 type sizes, weights 400/500/600.

## Hard gate
1 Banned list: pass (dotted underline plus the word "unsicher", no colour-only mark). 2 Modal vs inline: pass; correction happens inside the block. 3 Single-field edit without shift: the field replaces the buttons row and grows; accepted. 4 Destructive: n/a, corrections are undoable (`app.noteUndo`, TypesetPanel.svelte:645-786). 5 Copy: pass with notes. 6 Validation: the error shows while typing (`typed()`, TypesetBlock.svelte:523-526) and the preview keeps the last good formula (:336). 7 Motion: pass. 8 Pattern: Split Pane, sheet on compact. 9 Overflow: pass. 10 Finish: pass.

## First loop, rechecked
| # | First loop | Now |
| --- | --- | --- |
| 1 | No reader leads to a Settings screen without a reader option | **fixed**: "Handschrift lesen" row with focus target `#reading` (Settings.svelte:395-419; TypesetPanel.svelte:954-958; shots latex-panel-no-reader-412x915-paigares-light, settings-reading-412x915-paigares-light) |
| 2 | Model command with an unfillable `<Datenordner>` | **partly fixed**: "Modell laden (1,6 GB)" runs the download (TypesetPanel.svelte:906-917; latex-panel-model-412x915-paigares-light); where the core cannot, a copy button shows the command (latex-panel-model-command-412x915-paigares-light). **Still open**, see 1 |
| 3 | Phone sheet takes no focus, no Esc, page not inert | **fixed**: panel takes focus (TypesetPanel.svelte:~1000 effect), stage `inert` (Editor.svelte:1686), Esc closes (:1452), focus returns (:360-366) |
| 4 | Syntax error not announced | **fixed**: `role="alert"` (TypesetBlock.svelte:529) and `aria-invalid` |
| 5 | No handwriting beside a read, uncertain block on phone | **fixed**: the expanded block shows its crop (TypesetBlock.svelte:443, 475; latex-panel-block-412x915-paigares-light) |
| 6 | Check toggle double state | **fixed**: the header link is a plain button; in check mode a back button "Alle Blöcke" (TypesetPanel.svelte:1000-1030) |
| 7 | Check rows without a place | **fixed**: "Seiten 1, 2  3x" above identical readings, which now share one entry (typeset.ts:190-200; latex-panel-check-412x915-paigares-light) |
| 8 | Corrections confirm only through a hidden region | **fixed**: visible "Lesart korrigiert." with a check mark (latex-panel-check-decided-412x915-paigares-light) |

## Open findings
1. **defect** The manual command asks the student to add `--data` with "den Ordner von Paigares" (de.json:689) but no screen names that folder: Settings has no data-folder line, the mock sends only `paigares models fetch` (mock.ts:1186) and the core the same (crates/core/src/engine/reader.rs:339). Tablet and phone users have no terminal either.
2. **cosmetic** The preview area stays an empty band between the error and the buttons when no source has parsed yet (latex-panel-edit-error-412x915-paigares-light).
3. **cosmetic** The correction has no visible undo in the phone sheet; the bar is hidden under it and only Ctrl+Z (or the editor bar behind) undoes it.
4. **cosmetic** The same-fix offer is still a tinted bar that looks like a status (latex-panel-same-fix-412x915-paigares-light).
5. **cosmetic** Vollbild: header and count row run across the window while the column is narrow (latex-panel-fullscreen-block-1280x800-paigares-light).
6. **cosmetic** Reinschrift text measures 17 px (metrics, 22 phone shots), off the 12-26 scale; probably the typeset em scale (cause not found in the CSS), tolerated for the Reinschrift (E4 covers weights only).

## Domain skills
page-patterns pass; surfaces pass (sheet now modal); keyboard pass in code; errors pass; empty-states pass; loaders pass (three plain bars, latex-panel-loading-412x915-paigares-dark); labels pass.
## Unproven
Download progress with real bytes, keys 1-3, J, K, focus order on a device.
Open: 1 defect, 5 cosmetic here; 14 cosmetic in total across the six reports (adds the copy items, the read-as menu over the block, and the three minor accessibility items).

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
