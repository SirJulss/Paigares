Rubric ea3574be2877
Anchors: none

Data note: `metrics.json` gives the counted action ids, target sizes, type sizes, weights, overflow and console errors. It does not give labels with frequencies, contrast results, step counts or radii, so I could not check those from the data. The frequencies below are my own reading (nav.back L, lecture.start L, more.open opens R actions). In every capture `errors`/`consoleErrors` is empty, overflow is 0, the smallest text is 14 px and the smallest target is 48 (40 at 1280x800, which has a fine pointer). States captured: ready, thumbs-pending, long, lecture-blank (scrolled), menu, paper, rename, rename-invalid, empty (with undo toast), loading skeleton, error.

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (Zurück, Mitschreiben, ⋮); 4 in rename mode with the name field. The budget is 8. The rare actions (Umbenennen, Papier…, Kurs in den Papierkorb) sit behind ⋮.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way back to Bibliothek on screen; not sticky, so it scrolls away (lecture-blank shows only Mitschreiben) |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full-width, bottom, inside the thumb zone; icon plus verb |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Three R actions behind one button, with the destructive one set apart |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | No visible way to save or cancel; on touch only the keyboard's Enter, and a newcomer cannot tell how to leave the field |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One clear action; the reassurance line does its job |

- Vorlesung 8 (3 Seiten) shows only "Seite 2" and "Seite 3" on the phone. The "Seite 2" tile has the stacked edge that elsewhere means "a lecture with several pages". Seite 1 cannot be seen or tapped, while 800, 1280 and r1 show Seite 1, 2 and 3. I cannot tell whether this is a collapsed stack or a bug; either way it affects use.
- In the same block, a stacked "Seite 2" tile looks exactly like the older lecture tiles below it ("Vorlesung 7"), so the two tile meanings are hard to tell apart.
- A 60 px empty gutter under the back arrow on the left narrows the tiles to about 152 px. The phone layout is the tablet layout made smaller; a phone mostly reads, and bigger tiles would help.
- rename-invalid: the field shrinks from two lines to one and the meta line is replaced by "Gib dem Kurs einen Namen.", so the whole list jumps about 16 px up. That is a layout shift.
- Dates use a slashed zero ("Ø6.12.2Ø26") in a calm meta line.
- What should survive a change: the bottom Mitschreiben, everything else behind ⋮, the empty state that says what Mitschreiben does, the Rückgängig toast, the skeleton that matches the final layout.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (Zurück, Mitschreiben, ⋮); budget 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right, next to the title; with a pen on a portrait tablet the way is short |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Papier… opens as a popover under the button, 6 segments, at the context limit of 6 |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | No visible save or cancel on a touch device |

- Two caption positions: the newest lecture has its heading above the tiles and "Seite n" below them, while older lectures have their heading below the tile. The "Seite 1/2/3" row and the "Vorlesung 7/6/5" row read as the same level.
- Slashed zero in the dates.
- In dark mode the bright grid on all nine full-height thumbnails makes the screen busier than in light mode; the page still comes first.
- Rename has no visible commit on touch (see above).

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest; budget 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px, enough for a fine pointer |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Enter and Escape work with a keyboard, but nothing shows that |

- Same two caption positions and slashed zero as at 800x1280.
- rename-invalid keeps the layout steady here (the error takes the meta line's place).
- The column is about 730 px wide and centred, and the edges are shared: back arrow, title, meta line and the tile column line up. Keep that.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest; budget 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The menu at the right edge of the column, three entries, Papierkorb set apart in red |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | No visible commit |

- The Vorlesung 8 row holds 3 tiles beside an empty right half, while the rows below are full (5 tiles). Together with the heading-above pattern, the newest lecture looks like a different component.
- Slashed zero in the dates.
- Vorlesung 3 (1 Seite) shows a blank grid page without any mark that it is empty. That is acceptable, but it reads like a missing thumbnail next to the thumbs-pending state.

## Five most important changes
1. Vorlesung 8 page tiles, 412x915: show Seite 1 (scroll horizontally with a visible edge, or show all pages in rows). Do not collapse it under a stacked "Seite 2" tile that looks like a lecture tile.
2. Name des Kurses (rename), all viewports, especially 412x915 and 800x1280: add a visible way to commit (a check button inside the field, or saving on blur with a hint). Keep the field height when it is empty, so rename-invalid does not shift the list on the phone.
3. Newest-lecture block, all viewports: give it the same caption position as the other tiles (caption under the tiles, or the lecture heading clearly styled as a section header above all rows), so "Seite n" and "Vorlesung n" no longer read as the same level.
4. Left gutter under Zurück, 412x915: remove the 60 px indent on the phone and let the tile grid start at the screen margin, so the thumbnails get wider.
5. Date digits in the meta lines, all viewports: switch off the slashed-zero font feature ("Ø6.12.2Ø26" becomes "06.12.2026").
