Rubric ea3574be2877
Anchors: none (the owner chooses them later; the anchor check is skipped)

Change since the last round: a smaller fix. All 32 pictures were looked at. The main state holds a single entry, so I cannot see how a long trash reads.

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (budget 8), 2 more per row; nothing here is unneeded for restoring or deleting
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| ⋮ (`more.open`) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | 2: a menu for one entry („Papierkorb leeren“); 4: stands behind the title, in library and course at the right edge |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | row content, not counted; 7: does not fit beside the text, the row grows to 110 px |
| ⋮ (row) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; 2: a menu for one entry („Endgültig löschen“), with one row in the trash it does the same as the ⋮ above |
| „Endgültig löschen“ and „Abbrechen“ (`confirm`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| „Erneut versuchen“ (`error`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |

- `errors` in `metrics.json` is empty for all 56 rows of this screen; overflow 0; smallest text 14 px. Smallest target 48 px.
- Minimalismus: two ⋮ on the screen, and each opens a menu with a single red entry. With one entry in the trash both do the same.
- Minimalismus: „1 Eintrag“ above a list of one row; the count only helps when the list is longer than the screen.
- Gesamtwirkung: the ⋮ of the page stands loose behind the title (x 222), in the library it is at the right edge (x 372). The menu opens to the left and covers „1 Eintrag“.
- Gesamtwirkung: the date is written „22. Januar 2027“, the library and the course write „19.12.2026“.
- Praktikabilität: one entry takes 110 px, because „Wiederherstellen“ and ⋮ have a line of their own (73 px on the other sizes). Seven entries fill the screen.
- Praktikabilität, open question: no state shows what happens after „Wiederherstellen“ (where the lecture went, or that it worked), and `confirm` exists only for one entry, not for „Papierkorb leeren“. I cannot rate either.
- Has to survive a change: the confirmation comes from the bottom, names „Vorlesung 8“ and has „Abbrechen“ next to the thumb; the skeleton in `loading` has the height of the real rows.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (budget 12), 2 more per row; nothing here is unneeded for restoring or deleting
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| ⋮ (`more.open`) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | 2: a menu for one entry („Papierkorb leeren“); 4: stands behind the title, in library and course at the right edge |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; no finding |
| ⋮ (row) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; 2: a menu for one entry („Endgültig löschen“), with one row in the trash it does the same as the ⋮ above |
| „Endgültig löschen“ and „Abbrechen“ (`confirm`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| „Erneut versuchen“ (`error`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |

- `errors` in `metrics.json` is empty for all 56 rows of this screen; overflow 0; smallest text 14 px. Smallest target 48 px. Every check passes.
- Minimalismus: two ⋮ on the screen, and each opens a menu with a single red entry. With one entry in the trash both do the same.
- Gesamtwirkung: the ⋮ of the page stands loose behind the title (x 230), in the library it is at the right edge (x 752). The menu opens to the left and covers „1 Eintrag“ (picture of the open menu: 412 and 1280).
- Gesamtwirkung: the date is written „22. Januar 2027“, the library and the course write „19.12.2026“.
- Praktikabilität, open question: no state shows what happens after „Wiederherstellen“ (where the lecture went, or that it worked), and `confirm` exists only for one entry, not for „Papierkorb leeren“. I cannot rate either.
- Has to survive a change: name, course and day of deletion in two lines, „Wiederherstellen“ readable without opening a menu, the final step one level deeper and confirmed.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (budget 12), 2 more per row; nothing here is unneeded for restoring or deleting
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| ⋮ (`more.open`) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | 2: a menu for one entry („Papierkorb leeren“); 4: stands behind the title, in library and course at the right edge |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; no finding |
| ⋮ (row) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; 2: a menu for one entry („Endgültig löschen“), with one row in the trash it does the same as the ⋮ above |
| „Endgültig löschen“ and „Abbrechen“ (`confirm`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| „Erneut versuchen“ (`error`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |

- `errors` in `metrics.json` is empty for all 56 rows of this screen; overflow 0; smallest text 14 px. Smallest target 40 px, enough for the mouse. Every check passes.
- Minimalismus: two ⋮ on the screen, and each opens a menu with a single red entry. With one entry in the trash both do the same.
- Gesamtwirkung: the ⋮ of the page stands loose behind the title (x 450), in the library it is at the right edge (x 1008). The menu opens to the left and covers „1 Eintrag“, and it sticks out 8 px to the left of the list (x 244 against 252).
- Gesamtwirkung: the date is written „22. Januar 2027“, the library and the course write „19.12.2026“.
- Praktikabilität, open question: no state shows what happens after „Wiederherstellen“ (where the lecture went, or that it worked), and `confirm` exists only for one entry, not for „Papierkorb leeren“. I cannot rate either.
- Has to survive a change: `empty` says in two lines what the trash does (30 days), without a picture and without a button.

### trash, r1
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (budget 12), 2 more per row; nothing here is unneeded for restoring or deleting
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| ⋮ (`more.open`) | Ja | Ja | Ja | Nein | Ja | Nein | Ja | Ja | 2: a menu for one entry („Papierkorb leeren“); 4: stands behind the title, in library and course at the right edge |
| „Wiederherstellen“ (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; no finding |
| ⋮ (row) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | row content, not counted; 2: a menu for one entry („Endgültig löschen“), with one row in the trash it does the same as the ⋮ above |
| „Endgültig löschen“ and „Abbrechen“ (`confirm`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |
| „Erneut versuchen“ (`error`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | no finding |

- `errors` in `metrics.json` is empty for all 56 rows of this screen; overflow 0; smallest text 14 px. Smallest target 48 px, right for pen and finger. Every check passes.
- Minimalismus: two ⋮ on the screen, and each opens a menu with a single red entry. With one entry in the trash both do the same.
- Gesamtwirkung: the ⋮ of the page stands loose behind the title (x 778), in the library it is at the right edge (x 1324). The menu opens to the left and covers „1 Eintrag“ (picture of the open menu: 412 and 1280). On this screen the two places are 546 px apart.
- Gesamtwirkung: the date is written „22. Januar 2027“, the library and the course write „19.12.2026“.
- Praktikabilität, open question: no state shows what happens after „Wiederherstellen“ (where the lecture went, or that it worked), and `confirm` exists only for one entry, not for „Papierkorb leeren“. I cannot rate either.

## Five most important changes

1. ⋮ of the page: move to the right edge of the column, as in library and course. All viewports.
2. The two menus with one entry: leave out the ⋮ of the page while the trash holds only one entry, because the ⋮ of the row does the same. All viewports.
3. After „Wiederherstellen“: add a state that says where the lecture is now, and one for the confirmation of „Papierkorb leeren“, and have both rated. All viewports.
4. Row: bring „Wiederherstellen“ and ⋮ beside the text by shortening the second line (for example „Programmieren, bis 22.01.2027“), so that the row gets as low as on the other sizes. 412x915.
5. Date: write it as in library and course (22.01.2027). All viewports.
