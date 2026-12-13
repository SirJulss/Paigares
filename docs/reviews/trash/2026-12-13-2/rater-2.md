Rubric ea3574be2877
Anchors: none

States seen per viewport, light and dark: ready, empty, loading, error, header menu, row menu, confirm. For all 56 shots, `metrics.json` reports: no console errors, no overflow, smallest font 14 px, smallest target 48 (40 at 1280x800 with mouse only), no unregistered controls, no caps. The change line names German and English, but the folder holds only German shots. I could not judge the English strings, which are longer ("Restore", "Delete permanently", "Empty trash").

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open; in the error state nav.back and „Erneut versuchen“; in the empty state only nav.back). The budget is 8. Row actions are list-row content.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out; system back on Android repeats it, which is acceptable |
| more.open (⋮, header) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | Holds a single entry „Papierkorb leeren“ (R). Hiding it is right. It sits glued to the title, not at the trailing edge where the row ⋮ sits |
| „Erneut versuchen“ (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The one recovery path. Outline button, 48 high |
| „Wiederherstellen“ (row, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The trash's main action, as text, which is right because no icon says "restore" unambiguously |
| row ⋮ (not counted) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Holds only „Endgültig löschen“. A newcomer cannot guess that the ⋮ hides permanent delete. Single-entry menu |

- The header ⋮ sits directly after „Papierkorb“ (x about 222), while the row ⋮ sits at the right card edge (x about 363). The same icon appears on two different edges on one screen.
- The header popover „Papierkorb leeren“ covers the count label „1 Eintrag“, and only the „1“ peeks out at the left (trash-menu). Cosmetic.
- On the phone the row card breaks into two lines: title and meta, then an action line with „Wiederherstellen“ and ⋮ right-aligned. That leaves an empty left half on the action line. It is acceptable, and it keeps the meta line unclipped.
- Thumb reach: no M actions here. The destructive confirm comes as a bottom sheet with full-width 48 px buttons, destructive on top and „Abbrechen“ below. Good, and it must survive changes.
- Body digits use a slashed zero („2Ø27“, „3Ø Tage“). In prose this reads like code. Cosmetic.
- Empty state explains the 30-day rule in one sentence. Error state reassures („Deine Notizen sind auf diesem Gerät sicher.“). Loading uses a skeleton that matches the card. All three states are captured.
- Not captured: a long list (the profile says paginate above 50 rows), a long title that has to truncate, and the English strings.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open). The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮, header) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | Single entry; sits next to the title (x about 230) while the row ⋮ is at x about 742 |
| „Erneut versuchen“ (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One-line row; action aligned right |
| row ⋮ (row) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Single entry „Endgültig löschen“ |

- The row is now one line with the action at the right. That is a real tablet layout, not a stretched phone.
- The confirm is a centred dialog: „Abbrechen“ outline on the left, destructive filled on the right. The dark destructive fill is a light salmon with dark text, and it reads clearly.
- The confirm adds a fourth type size (20 px heading): 14, 16, 20, 26. That is within the limit of 5.
- Same ⋮ edge mismatch and the same popover covering „1 Eintrag“ as on the phone.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open). The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px target, enough for mouse-only |
| more.open (⋮, header) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | At x about 450 while the row ⋮ is at x about 998. On a wide column the gap is about 550 px |
| „Erneut versuchen“ (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| row ⋮ (row) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Single-entry menu |

- Gesamtwirkung 8: the content column (x 252 to 1028) is centred, and header and list share its left edge. The header ⋮ hugs the title, though, so the top-right of the column is empty while both ⋮ icons sit on different vertical lines. At this width the mismatch is what the eye catches second, after the row.
- The smallest target is 40 (per `metrics.json`). That passes for a mouse-only width, but this size also runs on convertibles with pen and touch, where 48 is the bar. I could not tell whether the 1280x800 profile is fine-pointer only.
- The dialog's button order and labels are correct („Endgültig löschen“, not "OK").

### trash, r1
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open). The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 target |
| more.open (⋮, header) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | At x about 778; the row ⋮ is at x about 1315 |
| „Erneut versuchen“ (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| row ⋮ (row) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Single-entry menu; the popover „Endgültig löschen“ opens right-aligned under it, which is correct |

- Gesamtwirkung 8 for the same reason as 1280x800: two ⋮ icons on different edges of a 776 px column.
- Calm and dark-correct. Light and dark share the same structure. In dark the card border is visible without a heavy shadow.
- The error state on r1 leaves the whole screen empty below a 160 px block. That is fine for a rare screen.

## Five most important changes
1. Header „⋮“ (more.open): move it to the trailing edge of the content column, on the same vertical line as the row ⋮. All viewports; most visible on 1280x800 and r1.
2. Header „⋮“ popover „Papierkorb leeren“: anchor it so it does not cover the count label „1 Eintrag“ (open below the header row, or right-aligned under the moved ⋮). All viewports.
3. Row „⋮“ with only „Endgültig löschen“: give the ⋮ an accessible name or tooltip that says what is inside („Mehr zu Vorlesung 8“ or similar). Keep it as a menu, so the R destructive action stays hidden. All viewports.
4. Capture the missing states: a list above 50 rows with pagination, a long title that truncates, and the English strings („Delete permanently“ in the row popover and dialog). Do this before the next round, at all four sizes.
5. Body digits: switch off the slashed zero in prose meta lines („12. Januar 2027“, „30 Tage“) and keep it for code and maths only. All viewports.
