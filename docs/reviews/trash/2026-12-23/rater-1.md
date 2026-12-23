Rubric ea3574be2877
Anchors: none (the owner has not chosen them yet; the anchor check is skipped)

Screen: trash (Papierkorb). Tier: rare. Change: a smaller fix.
Metrics for all 56 rows of this screen: no console errors, no overflow, smallest text 14 px, smallest target 48 px (40 px at 1280x800 with a mouse), at most 4 text sizes and 3 weights, no unregistered controls. Page share does not apply (no page on this screen).
Only a trash with one entry was captured, so how a long list looks is judged from the rows of the loading state.

Questions 1 to 8 in the tables: 1 Verdient es den Dauerplatz? 2 Lässt es sich vereinfachen oder kombinieren? 3 Errät ein Neuling, was es tut? 4 Hat es den richtigen Platz? 5 Geht es nur mit Fingern? 6 Wird es zu viel, wenn Funktionen dazukommen? 7 Ist es übersichtlich? 8 Will ich es hier auf dem Screen haben?

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (back, ⋮); the row adds "Wiederherstellen" and a ⋮ as list content
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Back (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the header (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | stands beside the title instead of at the right edge as in Kurse and in the course; holds only "Papierkorb leeren" |
| Wiederherstellen (row, not counted) | Ja | Ja | Ja | Ja | Ja | Ja | Ja | Ja | the word costs a third line per entry; an icon with tooltip would fit into the row |
| ⋮ in the row (not counted) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | a menu with a single entry: nobody sees that deleting is behind it, and it costs a tap before the question that follows anyway |
| Endgültig löschen / Abbrechen (trash-confirm) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| Erneut versuchen (trash-error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |

- errors in metrics.json: none, in all states and both themes.
- Reasons for the scores: Minimalismus 8 because the word "Wiederherstellen" costs a third line per entry and "1 Eintrag" says nothing new; Gesamtwirkung hell 8 and dunkel 8 because of the ⋮ that floats beside the title and its menu over the text, otherwise very calm in both themes; Praktikabilität 8 because every check passes, but both menus hold a single entry and the days left have to be worked out.
- The ⋮ of the header is at x = 222 px, next to the title; in Kurse and in the course it is at x = 372 px, at the right edge. The hand looks for it in the wrong place on this one screen, and the header looks unfinished.
- trash-menu: the menu opens to the left, covers "1 Eintrag" except for its first digit and starts at 20 px while the content starts at 16 px.
- The text "Wiederherstellen" does not fit next to the lines and gets a third line of its own: 110 px per entry instead of 73 px on the wider screens. With ten entries that is 370 px more to scroll.
- trash-row-menu: the menu of the row has one entry, "Endgültig löschen". With one deleted lecture it does the same as "Papierkorb leeren" in the other ⋮: two identical icons, two menus with one entry each.
- "1 Eintrag" above a single row says what can be seen anyway.
- The row gives a date ("wird am 22. Januar 2027 gelöscht"), and the reader has to count the days. The library writes dates as "19.12.2026", so there are two date forms in one app.
- No picture shows what follows after "Wiederherstellen" or the question before "Papierkorb leeren". If the row only disappears, a line that says where the lecture went, with "Öffnen", is missing; I cannot tell from the pictures.
- To keep: "Wiederherstellen" open in the row and deleting not; the question names the lecture and its button says what it does; the empty state explains the 30 days; the error state says that the notes are safe.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (back, ⋮); the row adds "Wiederherstellen" and a ⋮ as list content
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Back (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the header (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | stands beside the title instead of at the right edge as in Kurse and in the course; holds only "Papierkorb leeren" |
| Wiederherstellen (row, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the row (not counted) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | a menu with a single entry: nobody sees that deleting is behind it, and it costs a tap before the question that follows anyway |
| Endgültig löschen / Abbrechen (trash-confirm) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| Erneut versuchen (trash-error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |

- errors in metrics.json: none, in all states and both themes.
- Reasons for the scores: Minimalismus 9 because only "1 Eintrag" can go; Gesamtwirkung hell 8 and dunkel 8 because of the ⋮ that floats beside the title and its menu over the text, otherwise very calm in both themes; Praktikabilität 8 because every check passes, but both menus hold a single entry and the days left have to be worked out.
- The ⋮ of the header is at x = 230 px, next to the title; in Kurse and in the course it is at x = 752 px, at the right edge. The hand looks for it in the wrong place on this one screen, and the header looks unfinished.
- The menu of this ⋮ opens to the left over "1 Eintrag" (seen at 412x915 and 1280x800).
- One row, one line for the actions, both at the right edge: easy to scan.
- trash-row-menu: the menu of the row has one entry, "Endgültig löschen". With one deleted lecture it does the same as "Papierkorb leeren" in the other ⋮: two identical icons, two menus with one entry each.
- "1 Eintrag" above a single row says what can be seen anyway.
- The row gives a date ("wird am 22. Januar 2027 gelöscht"), and the reader has to count the days. The library writes dates as "19.12.2026", so there are two date forms in one app.
- No picture shows what follows after "Wiederherstellen" or the question before "Papierkorb leeren". If the row only disappears, a line that says where the lecture went, with "Öffnen", is missing; I cannot tell from the pictures.
- To keep: "Wiederherstellen" open in the row and deleting not; the question names the lecture and its button says what it does; the empty state explains the 30 days; the error state says that the notes are safe.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (back, ⋮); the row adds "Wiederherstellen" and a ⋮ as list content
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Back (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the header (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | stands beside the title instead of at the right edge as in Kurse and in the course; holds only "Papierkorb leeren" |
| Wiederherstellen (row, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the row (not counted) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | a menu with a single entry: nobody sees that deleting is behind it, and it costs a tap before the question that follows anyway |
| Endgültig löschen / Abbrechen (trash-confirm) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| Erneut versuchen (trash-error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |

- errors in metrics.json: none, in all states and both themes.
- Reasons for the scores: Minimalismus 9 because only "1 Eintrag" can go; Gesamtwirkung hell 8 and dunkel 8 because of the ⋮ that floats beside the title and its menu over the text, otherwise very calm in both themes; Praktikabilität 8 because every check passes, but both menus hold a single entry and the days left have to be worked out.
- The ⋮ of the header is at x = 450 px, next to the title; in Kurse and in the course it is at x = 1008 px, at the right edge. The hand looks for it in the wrong place on this one screen, and the header looks unfinished.
- trash-menu: the menu opens to the left, covers "1 Eintrag" completely and sticks out 8 px beyond the left edge of the content (244 instead of 252 px).
- One row, one line for the actions, both at the right edge: easy to scan.
- trash-row-menu: the menu of the row has one entry, "Endgültig löschen". With one deleted lecture it does the same as "Papierkorb leeren" in the other ⋮: two identical icons, two menus with one entry each.
- "1 Eintrag" above a single row says what can be seen anyway.
- The row gives a date ("wird am 22. Januar 2027 gelöscht"), and the reader has to count the days. The library writes dates as "19.12.2026", so there are two date forms in one app.
- No picture shows what follows after "Wiederherstellen" or the question before "Papierkorb leeren". If the row only disappears, a line that says where the lecture went, with "Öffnen", is missing; I cannot tell from the pictures.
- To keep: "Wiederherstellen" open in the row and deleting not; the question names the lecture and its button says what it does; the empty state explains the 30 days; the error state says that the notes are safe.

### trash, r1 (1920x1080)
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (back, ⋮); the row adds "Wiederherstellen" and a ⋮ as list content
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Back (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the header (more.open) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | stands beside the title instead of at the right edge as in Kurse and in the course; holds only "Papierkorb leeren" |
| Wiederherstellen (row, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| ⋮ in the row (not counted) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | a menu with a single entry: nobody sees that deleting is behind it, and it costs a tap before the question that follows anyway |
| Endgültig löschen / Abbrechen (trash-confirm) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |
| Erneut versuchen (trash-error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja |  |

- errors in metrics.json: none, in all states and both themes.
- Reasons for the scores: Minimalismus 9 because only "1 Eintrag" can go; Gesamtwirkung hell 8 and dunkel 8 because of the ⋮ that floats beside the title and its menu over the text, otherwise very calm in both themes; Praktikabilität 8 because every check passes, but both menus hold a single entry and the days left have to be worked out.
- The ⋮ of the header is at x = 778 px, next to the title; in Kurse it is at x = 1324 px and in the course at x = 1534 px, both at the right edge. The hand looks for it in the wrong place on this one screen, and the header looks unfinished.
- The menu of this ⋮ opens to the left over "1 Eintrag" (seen at 412x915 and 1280x800).
- One row, one line for the actions, both at the right edge: easy to scan.
- trash-row-menu: the menu of the row has one entry, "Endgültig löschen". With one deleted lecture it does the same as "Papierkorb leeren" in the other ⋮: two identical icons, two menus with one entry each.
- "1 Eintrag" above a single row says what can be seen anyway.
- The row gives a date ("wird am 22. Januar 2027 gelöscht"), and the reader has to count the days. The library writes dates as "19.12.2026", so there are two date forms in one app.
- No picture shows what follows after "Wiederherstellen" or the question before "Papierkorb leeren". If the row only disappears, a line that says where the lecture went, with "Öffnen", is missing; I cannot tell from the pictures.
- To keep: "Wiederherstellen" open in the row and deleting not; the question names the lecture and its button says what it does; the empty state explains the 30 days; the error state says that the notes are safe.

## Five most important changes

1. ⋮ in the header: move it to the right edge of the content, as in Kurse and in the course; then its menu no longer covers "1 Eintrag" and no longer sticks out on the left. All viewports.
2. ⋮ in the row: replace the menu with one entry by a trash icon with the tooltip "Endgültig löschen"; the question that follows stays. One tap less, same number of controls. All viewports.
3. "Wiederherstellen" on the phone: use an icon with tooltip, so that the entry fits into two lines (73 instead of 110 px). 412x915.
4. Second line of the row: "Programmieren, noch 30 Tage" instead of the written-out date. All viewports.
5. "1 Eintrag": remove it as long as all entries fit on the screen. All viewports.
