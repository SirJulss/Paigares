Rubric ea3574be2877
Anchors: none

Basis: all 11 states (ready, blank, redo, pen, eraser, selection, more, pages, toast, endless, error) × 4 viewports × 2 themes in `/tmp/claude-0/s/148651424614/scratchpad/fresh/editor/loop-0/shots/`, plus `metrics.json`. `metrics.json` has no console errors, no overflow, no text under 12 px (the smallest is 12 px, in the tooltip and shortcut hints at 1280x800), no unregistered controls and no caps. Page share is 0.93, 0.956, 0.93 and 0.948. `metrics.json` has no frequency field per control, so the frequencies below come from the action ids and the spec, not from the metrics.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen); nav.back, pen.1, pen.2, tool.eraser, edit.undo and more.open are all M or L. Lasso, zoom and Seitenübersicht sit in ⋮. Nothing at rest is W or R, and no action has two routes.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none (8-control budget kept, page share 0.93 against 80 %, every target 48, all M actions in the bottom bar)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller, colour dot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker, yellow dot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only after an undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The ⋮ menu row "Seitenbreite" has a zoom-out icon in the slot where the other rows have a plain leading icon. Its label also sits about 5 px to the right of the other labels (about 179 px against 174 px). A newcomer cannot tell that the label is the current zoom level, or whether tapping it resets the zoom. This is inside a menu, not at rest.
- "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" sit next to each other in ⋮ with near-identical icons. One mis-tap moves the whole lecture to the trash. Trash is not destructive (undo toast), but it disturbs the work.
- Seitenübersicht opens full screen with its close X at the top right, outside the bottom 40 %. It is not an M action, so this does not set a cap, but one-handed use is awkward.
- Erneut versuchen in the error state sits at about 50 % of the height. It is an R action, so this is only a note. The error state keeps the back route; the toast with Rückgängig, the blank page and the endless paper are captured.
- At rest nothing names the lecture; only the brief page indicator does ("Vorlesung 8, Seite 2 von 2"). That is acceptable for a reading phone and is a note, not a deduction.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen) against a budget of 12. All are M or L, and Ansicht is gone as intended.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none (page share 0.956, targets 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with the course title "Theoretische Informatik") | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only after an undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Same ⋮ findings as on the phone: the "Seitenbreite" row is ambiguous and its label sits about 3 px off the other labels; the two Papierkorb rows sit next to each other.
- The selection bar has 4 context controls (limit 6) and sits just above the selection frame without covering it. In dark, the halo on selected strokes is heavy. That is cosmetic.
- The bar back title shows the course, not the lecture. That is acceptable and not a deduction.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen) against a budget of 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none (40 px targets with a mouse are allowed, page share 0.93)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (course title) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo (tooltip "Rückgängig Strg+Z") | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only after an undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- In the pen popover, the label of the "Kugelschreiber" segment runs to within a few px of the frame's right edge, while the other segments have more padding. This is cosmetic and is the only visual flaw at this width.
- The ⋮ menu shows shortcut hints for Seitenübersicht (G) and Einstellungen (Strg+,) but none for zoom in or out. The hints are inconsistent; this is a note.
- Same ⋮ findings as above: the "Seitenbreite" row and the two Papierkorb rows.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen) against a budget of 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.948, targets 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (course title) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only after an undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Use finding: at Seitenbreite the page fills about 1888 px, so handwriting renders roughly 2.5× life size. One screen shows only the title, the automaton, the table and one bullet, about a third of an A4 page. Reading or reviewing a lecture at R1 means constant scrolling, and the only fix is two steps away in ⋮ (zoom out). This keeps Praktikabilität at 8.
- The tool cluster ends at x ≈ 580 and ⋮ sits at x ≈ 1888. With a mouse that is a 1300 px trip for every menu action. This is a note.
- With a dark theme, the inverse (light) toast at the top centre is the brightest patch on screen. The toast is brief, so this is cosmetic.

**Five most important changes**
1. Default zoom at r1 (and any window wider than about 1400 px): cap the rendered page width, or open at a "ganze Seite"-like fit, instead of filling the window to Seitenbreite. Mark it as a decision for the owner, because the spec sets Seitenbreite as the default.
2. ⋮ menu, all viewports: move "Vorlesung in den Papierkorb" away from "Seite in den Papierkorb", to the end of the menu behind its own separator or to the lecture row in Kurs/Bibliothek. A one-tap mix-up costs the whole lecture view.
3. ⋮ menu row "Seitenbreite", all viewports: make the label read clearly as a reset-to-page-width button (or show the zoom level), and align its leading icon and label with the other rows (3 to 5 px off today).
4. Seitenübersicht on 412x915: move its close control to the bottom, or present the overview as a bottom sheet, so the phone keeps thumb reach.
5. Pen popover segmented control at 1280x800 and r1: even out the inner padding so "Kugelschreiber" no longer touches the frame. In dark, also weaken the selection halo on selected strokes (all viewports).
