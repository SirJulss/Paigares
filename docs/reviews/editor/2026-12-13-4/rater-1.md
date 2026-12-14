Rubric ea3574be2877
Anchors: none

Change: Editor, loop 0 of a fresh round after a rework (toast moved to the bottom, cosmetic fixes, separate lecture-trash entry).

Checks from metrics.json, all states and both themes: no console errors, overflow 0, no text under 12 px (the smallest is 12 px, the tooltip and shortcut hints at 1280x800), page share 0.93 / 0.956 / 0.93 / 0.948 (every one above its cap), smallest target 48 (40 at 1280x800, which has a mouse), caps [] everywhere. States captured: ready, blank, redo, pen, eraser, selection, more, pages, toast, endless, error.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 when Wiederholen is available); only M and L actions, all in one bottom bar
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 7 entries now including Lasso; a few more and the menu is long and runs close to the top |

- Menu ⋮, row "Seitenbreite": a zoom-out icon sits on the left and a separate zoom-in icon on the right of the same row. A newcomer cannot tell whether tapping the label fits the page to the width or zooms out, and the zoom-in on the right is a second target inside a menu row. This affects use.
- Seitenübersicht: the dashed tile "Leere Seite" does not say whether it adds a page or shows an existing blank page. It needs an add verb ("Neue Seite") or a plus. This affects use.
- Menu ⋮: "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" have nearly the same icons (file with x, square with x). Splitting them by "Einstellungen…" helps, but the lecture entry is the last row, right above the thumb's ⋮ button. Trash is not destructive here (undo toast), so this is cosmetic.
- The toast "Seite 2 liegt im Papierkorb. Rückgängig ×" sits just above the tool bar, in thumb reach, and covers no tool. Keep it there.
- Pen field and eraser field: segments and swatches are clear and in reach. "0,5 mm" shows the slashed zero, which the owner decided is not a finding.
- Error state: one plain sentence, a reassurance and "Erneut versuchen", with Back still there. Good.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen) against a budget of 12; all M or L
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course title) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The same "Seitenbreite" row with two zoom icons (affects use).
- The same "Leere Seite" tile in the Seitenübersicht (affects use).
- The pen field opens under its button and covers the page's left half, but it closes on the next stroke. Acceptable.
- Tool bar: the title, pens and tools share one left-aligned line, with gaps that hold. The top bar is calm in both themes.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen); all M or L
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course title) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 to pen.4 (one row each, same answers) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Tooltip "Rückgängig Strg+Z" |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Menu ⋮: "Seitenbreite" has "Strg+0" and then a zoom-in icon, so a shortcut and a second action share one row. This is the same ambiguity and it is the most crowded row (affects use).
- "Leere Seite" in the Seitenübersicht (affects use).
- The selection bar (4 actions) floats above the selection and does not cover it. Good.
- "Einstellungen…": the ellipsis is the only one in the menu, although the entry opens a screen, not a dialog. Cosmetic.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen); all M or L
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course title) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 to pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 1,300 px from the tools, at the far right edge |

- At 1920x1080 "Seitenbreite" stretches the page to about 1,890 px. The ink becomes poster-sized and only about a third of a page is visible, so reading and finding one's place take more scrolling. The page should stop at a maximum width and centre. This affects use and the first impression in both themes.
- The tools sit at the far left and ⋮ at the far right, with an empty stretch of about 1,300 px between them. Cosmetic.
- The same "Seitenbreite" row with two zoom icons, and "Leere Seite" (affect use).
- The toast is centred at the bottom over the ink, readable, with "Rückgängig" underlined. Fine.

**Five most important changes**
1. Menu ⋮, "Seitenbreite": make it one action ("An Seitenbreite anpassen") and move zoom in and out to pinch or Strg+plus and Strg+minus. Alternatively make it a clearly segmented "− 100 % +" row. All viewports.
2. Seitenübersicht, the tile "Leere Seite": label it as an action ("Neue Seite", with a plus icon) and give it a solid hover or press state. All viewports.
3. Page width on r1 and wide desktops: cap the page at a maximum reading width and centre it, so "Seitenbreite" does not blow the ink up to poster size. r1, and 1280x800 if the page grows past about 1,100 px.
4. Menu ⋮, "Vorlesung in den Papierkorb": give it an icon that clearly differs from the page-trash icon (for example a notebook with x), and keep it as the last entry. All viewports.
5. Menu ⋮, "Einstellungen…": drop the ellipsis, because it opens a screen and no other entry uses one. All viewports.
