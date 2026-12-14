# Walkthrough, Kurs, loop 3 (cognitive walkthrough, newcomer's view)

Run with the demo data in Chromium at 412x915 with touch and 1280x800 with mouse, plus a CDP pen (pointerType pen) at 800x1280; e2e chromium: 159 passed, 0 failed. Scripts: scratchpad tools/walk.mjs, tools/pen.mjs; output in walk.txt and pen.txt.

| Flow | Steps | Touch 412 | Mouse 1280 | Pen 800 | Notes |
| --- | --- | --- | --- | --- | --- |
| Start a lecture (Mitschreiben) | 1 tap from the course | opens a new lecture's first page | same | same | primary button at the foot on compact, header otherwise; 48 px on touch |
| Continue an earlier lecture | 1 tap on a tile | opens the lecture at its last page with ink | same | same | spec rule (1) to (3) |
| Open a page of the newest lecture | 1 tap on its sheet | opens that page | same | n/a | on the phone the row shows pages 2 and 3 of 3, so page 1 of the newest lecture has no sheet there (spec: last pages) |
| Back from the editor | Alt+Left, browser back | focus returns to the sheet that opened the editor | same | n/a | |
| Rename | menu, Umbenennen, type, Enter or the tick | works, name "Logik" shown | works | works (tick by pen) | the tick is the visible commit; Esc and the back chevron cancel (e2e) |
| Change paper | menu, Papier..., pick | meta line and sheets change at once | same | n/a | Ctrl+Z after the popover undoes it (AC4 passes) |
| Move course to trash and undo | menu, item, Rückgängig in the toast | library shows the course again (7 rows) | same | same | AC5 passes |

Question per step (will they know what to do, see it, understand feedback): yes for all steps; the primary action is the only accent colour; every control has a visible label or an icon with a tooltip name; feedback after every change is immediate.
Friction a newcomer may meet (not defects against the spec): the first row is not a tile, so it has a different shape from the tiles; the sheets have no visible hint that a tap opens them (convention of note apps).
