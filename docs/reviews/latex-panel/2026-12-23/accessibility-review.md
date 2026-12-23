# Accessibility review: latex-panel (WCAG 2.2 AA, second loop)
Method: code, shots, metrics. No screen reader, no axe, no browser run: focus order on a device, speech output and the live-region timing need a live check.
Issues open: 0 critical, 0 major, 4 minor (1 of them the data-folder text).

## First loop, rechecked
| First loop | Now |
| --- | --- |
| Compact sheet without focus, inert, Esc | **fixed**: `box.focus()` when mode is not "open" (TypesetPanel.svelte, `$effect` before the template); stage `inert` (Editor.svelte:1686); Esc (:1452); focus returned to the Σ button (:360-366) |
| LaTeX error not announced | **fixed**: `role="alert"`, `aria-invalid`, `aria-describedby` (TypesetBlock.svelte:517-529) |
| Preview empties silently | **fixed**: last parsed source stays (TypesetBlock.svelte:336) |
| Check toggle with `aria-pressed` and a changing label | **fixed**: plain button, back button "Alle Blöcke" (TypesetPanel.svelte:1000-1030). The Vollbild button keeps `aria-pressed` with a label that changes (:1017-1024): a smaller instance of the same double state, minor |
| Hidden-only confirmation | **fixed** visually; the announce region stays (:1139) |
| Reader status role=status at mount | **open**, minor (`role="status"` on the row at :1043) |
| Handwriting reference on phone | **fixed** (TypesetBlock.svelte:443, 475) |
| Chip shortcut only `aria-keyshortcuts` | **open**, minor |

## Findings
| # | Issue | WCAG | Sev | Source and fix |
| --- | --- | --- | --- | --- |
| 1 | Vollbild button: `aria-pressed` and a label that flips between "Vollbild" and "Vollbild beenden" | 4.1.2 | Minor | TypesetPanel.svelte:1017-1024; keep one label |
| 2 | The reader row is `role="status"` but present at first render, so it may not be spoken; the model-needed state is the one a student must hear | 4.1.3 | Minor | TypesetPanel.svelte:1043; the `announce()` path exists (:365), check live |
| 3 | Shortcuts 1-3, J, K for readings have no visible hint | 3.3.2 | Minor | TypesetBlock.svelte `aria-keyshortcuts` |
| 4 | `--data` folder cannot be found from any screen; the instruction is not completable | 3.3.5 (help) | Minor here, defect in the ux-audit because it blocks a task | de.json:689 |

## Passes
Uncertain parts: dotted underline plus the word "unsicher" (not colour only). Block faces are buttons with `aria-expanded`. Field has a real (hidden) label, `aria-invalid`. Alternatives are a labelled group "Andere Lesarten" and the chosen one has a check mark (latex-panel-check-decided-412x915-paigares-light). Arrow keys and Esc scoped to the panel. Targets 48 touch, 40 at 1280 (metrics).

## Contrast
`--confidence-low` on paper was 5.3:1 by hand in the first loop; CI gate covers themes; not recomputed. Teal "Lesen als…" link and "7 Lesarten prüfen" in accent on the panel's paper look sufficient in the shots; live measurement not done.

## Keyboard
Tab: faces, then tools of the open block; Enter saves, Shift+Enter a line, Esc cancels or collapses; in the sheet Esc closes.
## Screen reader
Not run. Region "Reinschrift", list "Blöcke"; the new "Lesart korrigiert." line is visible text, so it is read in reading mode.
Priority: 4, then 2.

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
