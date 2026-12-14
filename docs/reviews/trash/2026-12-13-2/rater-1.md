Rubric ea3574be2877
Anchors: none

Read for every viewport: the ready, menu, row-menu, confirm, empty, loading and error states, light and dark. `metrics.json` has no console errors, no overflow and nothing under 12 px in any of the 56 shots. The smallest text is 14 px. Type sizes are 14/16/26, plus 20 in the dialog, and there are 3 weights. `metrics.json` carries no frequencies, contrast results, radii or step counts, so those checks rest on the images alone. I sampled one contrast by hand: the dark dialog's "Endgültig löschen" has dark text (23,24,27) on salmon (242,118,107), about 6.4:1. It passes.

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open); the row controls "Wiederherstellen" and the row ⋮ are inside a list row, which makes 4 if counted. Either way well under 8, and the destructive R actions are behind ⋮.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Kopfzeile (more.open, holds only "Papierkorb leeren") | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Sits right after the title, not at the trailing edge, so it does not share an axis with the row ⋮ (x≈222 vs x≈363) |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The screen's main job, one tap |
| ⋮ Zeile (holds only "Endgültig löschen") | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | A newcomer cannot tell that a one-entry menu hides the only delete route; acceptable for an R action |
| Erneut versuchen (error state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The phone has its own layout: the row actions wrap to a second line, and the confirm is a bottom sheet with full-width "Endgültig löschen" over "Abbrechen", in thumb reach. This must survive.
- The header ⋮ and the row ⋮ sit on two different vertical axes. The header one hugs the title, so the right edge of the header has no anchor.
- In the menu state, the "Papierkorb leeren" popover covers "1 Eintrag" but leaves a stray "1" visible at x=16.
- "1 Eintrag" repeats what the single card already shows. It only earns its place with many rows.
- The card has both a border and a lighter fill, two signals for one grouping job.
- Not captured: the state after "Wiederherstellen" (feedback or undo), a list with several or more than 50 rows (pagination per `.ux-profile.md`), and the English strings, although the change line promises German and English. None of this can be verified.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open); "Wiederherstellen" and the row ⋮ are inline in the row.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Kopfzeile (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | At x≈230, next to the title, while the row ⋮ is at x≈742. Two ⋮ on two axes |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Zeile | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | One-entry menu hides the delete route |
| Erneut versuchen (error state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The row runs at full width (24 to 776 px), with "Wiederherstellen" about 220 px away from the title it acts on. That is fine for one row; with many rows the eye has to cross the gap on every line.
- The dialog is centred, with "Abbrechen" outlined and "Endgültig löschen" filled. Order and weight are right in light and dark.
- The header ⋮ axis mismatch is as on the phone.
- The uncaptured states (after restore, many rows, English) are as on the phone.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Kopfzeile (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Hugs the title (x≈450); the row ⋮ is at x≈998 |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Zeile | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | One-entry menu |
| Erneut versuchen (error state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `smallestTarget` is 40 here, but 48 at 1920x1080 (r1). 40 is enough only if 1280x800 is mouse-only. If this size also stands for a convertible held as a tablet, it falls short of 48 dp. Borderline.
- The "Papierkorb leeren" popover starts at x≈244, 8 px left of the content column edge (252), so it breaks the shared left edge.
- The column is centred and 776 px wide, with title, count and card on one left edge. That holds.

### trash, r1
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Kopfzeile (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | At x≈778, next to the title; the row ⋮ is at x≈1315 |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ Zeile | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | One-entry menu |
| Erneut versuchen (error state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- In the empty state, the 30-day explanation is one line about 635 px long. It is readable and stays inside the column.
- In the row-menu state, the "Endgültig löschen" popover overlaps the bottom border of the card by a few px. Cosmetic.
- The header ⋮ axis mismatch and the uncaptured states are as on the other viewports.

### Five most important changes
1. Header ⋮ (more.open): move it to the trailing edge of the content column, on the same axis as the row ⋮, so the menu also opens inside the column. All viewports.
2. Capture the missing states and rate them: after "Wiederherstellen" (feedback or undo), a list with several and with more than 50 rows, and the English strings. All viewports.
3. "1 Eintrag": remove it while there is only one row, or show the count only above a threshold. All viewports.
4. Targets at 1280x800: enlarge them to 48 if this size can be a touch convertible; if it is mouse-only, record that in `metrics.json`. 1280x800.
5. Row card: keep either the border or the lighter fill, not both. All viewports, light and dark.
