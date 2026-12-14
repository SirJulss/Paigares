Rubric ea3574be2877
Anchors: none

I read all 22 metrics records per viewport and looked at the ready, blank, pen, eraser, selection, more, pages, toast, endless, error and redo states. The metrics have no console errors, no overflow and no text under 12 px. The page share is 0.93 to 0.956. The smallest target is 48 (40 at 1280x800). No caps were passed, and I saw none myself. `metrics.json` has no frequency per control, so I judged frequency from the labels. Every control counted at rest reads as M or L.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen). Budget 8. Only pens, eraser, undo, back and ⋮ are visible, and all sit in the bottom bar.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller, dot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker, yellow) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when possible) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Q6: the menu already holds 7 rows (Lasso, Seitenübersicht, Seitenbreite, Mit dem Finger schreiben, Seite in den Papierkorb, Einstellungen…, Vorlesung in den Papierkorb). With dividers it reaches almost half the screen height; more entries would make it a long list |

- ⋮ menu, row "Seitenbreite": it has a magnifier-minus icon on the left and a separate magnifier-plus on the right. A newcomer cannot tell whether the row fits the page to the width or zooms out, or that the right icon is a second button. This affects use (Q3).
- Seitenübersicht: the dashed last tile is labelled "Leere Seite" in grey. It does not say that tapping it adds a page, so it reads as an existing empty page. This affects use (Q3).
- Selection bar (5 context controls, within 6): the icon showing a page with an arrow (move or send) cannot be guessed without a label or tooltip. The active lasso inside the bar works only as a way to exit, which is fine.
- ⋮ menu: every row has a divider. Seven rules give no extra grouping beyond spacing. Cosmetic.
- At rest nothing names the lecture. The page indicator appears only briefly (visible in the toast state). This is acceptable for a canvas and not scored.
- Toast "Seite 2 liegt im Papierkorb. Rückgängig ×" now sits directly above the bar, inside thumb reach, and does not cover the tools. This has to survive.
- Error state: one clear sentence, a reassurance and "Erneut versuchen". This is good and has to survive.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen). Budget 12. The top bar holds title and back, 4 pens, eraser, lasso, undo and ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back with "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 (blue) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 (red pencil) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Q6: 6 rows with dividers, the same growth risk as on the phone |

- The "Seitenbreite" row with two zoom icons is ambiguous, as on 412x915.
- The "Leere Seite" tile in Seitenübersicht does not say that it adds a page.
- Tool and edit groups have the same gaps: lasso and undo are as far apart as two pens, so the bar reads as one row of 8 icons. Cosmetic.
- The toast in the dark theme is a light pill at the bottom edge. It is calm and readable.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen). Budget 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none. The 40 px targets are allowed with a mouse; on a convertible in touch use they would be below 48.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back with title | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Tooltip "Rückgängig Strg+Z" |
| edit.redo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Q6 as above |

- ⋮ menu "Seitenbreite Strg+0" with the extra zoom-in icon: two actions in one row, and the left icon contradicts the label.
- The shortcut hints in the menu ("G", "Strg+0", "Strg+,") and the tooltip are set at 12 px, exactly at the limit. This adds a third type size (12, 14 and 16 in the redo and more states). Cosmetic.
- "Leere Seite" tile in Seitenübersicht: same finding as on the other viewports.
- Selection popover (4 context controls): the icon showing a page with an arrow needs a tooltip to be understood.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen). Budget 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back with title | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 to pen.4 (4 rows) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Q6 as above |

- At 1920 px every tool sits in the left 30 % and ⋮ sits on the far right edge, about 1,300 px away. The pen-to-⋮ path is long on a large screen. Cosmetic: ⋮ is a rare-use control.
- The toast is centred at the bottom over the ink, where it covers writing for a few seconds. Acceptable while it can be undone and dismissed.
- The "Seitenbreite" and "Leere Seite" findings apply here as well.

**Five most important changes**
1. ⋮ menu, row "Seitenbreite" (all viewports): split it into one clear action. Either use a fit-width icon with the label "Seitenbreite", with zoom left to pinch, Ctrl+wheel and the shortcut, or make the row an explicit zoom segment (−, %, +). Do not keep a minus icon on a row that means "fit width".
2. Seitenübersicht, tile "Leere Seite" (all viewports): label it as an action ("Seite hinzufügen", with a + icon) so it no longer reads as an existing empty page.
3. Selection bar or popover, the icon showing a page with an arrow (all viewports): use a clearer icon or a short label, and on desktop make sure a tooltip names it.
4. ⋮ menu (all viewports): remove the per-row dividers and keep one divider before the two Papierkorb entries and Einstellungen…, so the menu stays short as entries are added.
5. Desktop bar (1280x800, r1 and also 800x1280): add a slightly larger gap between the tool group (pens, eraser, lasso) and Rückgängig and Wiederholen so the bar reads as two groups.
