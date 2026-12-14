Rubric 7895750d2a4c
Anchors: none

Evidence read: 192 screenshots (12 states × 4 viewports × 2 themes; I opened a representative set of every state on every viewport, both themes) and metrics.json. metrics.json has no console errors (`consoleErrors: []` everywhere), no overflow, no caps and no unregistered controls. It does **not** contain the promised labels, frequencies or step counts (only action ids). I inferred the frequencies from the ids (pens, eraser, undo M; back, lasso, Ansicht, ⋮ L), and I cannot check the Schritte cap. That is a gap in the evidence, not a pass. The captured states are ready, blank, redo, pen, eraser, selection, view, more, pages, toast, endless and error. Loading and offline were not captured.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen) against a budget of 8. Only M and L actions are in the bottom bar. Lasso, zoom, Seitenübersicht, finger mode, trash and Einstellungen are in ⋮.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (pageShare 0.93 ≥ 0.80, smallest target 48, smallest font 14)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (Zurück) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller, Tinte) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker gelb) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser (Radierer) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo (Rückgängig) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M action in the bottom 40 % |
| edit.redo (Wiederholen) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Appears only after an undo |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 6: the menu already has 9 rows on the phone (Lasso, Seitenübersicht, 3 zoom rows, finger mode, 2 trash rows, Einstellungen) and grows with every feature |

- Selection state (editor-selection): Lasso is only in ⋮ on the phone, and when it is active no tool in the bar is highlighted (the pen loses its highlight). There is no visible way out of lasso mode and no sign of which tool is active.
- Selection bar: four bare icons (palette, copy, a file-with-arrow icon, trash). The third icon cannot be guessed: move to page, export or something else. I cannot tell what it does.
- Pen field (editor-pen): the hint "Der Füller reagiert auf Druck." is a first-day hint. The 7 colours wrap 6 + 1, which leaves the grey swatch alone in its own row.
- Page indicator "Seite 1 von 1" (editor-redo) sits beside a visible second page. The trailing blank page is not counted, which is confusing.
- Error state: one sentence and a back arrow. There is no "Erneut versuchen" and no visible heading (the named heading is not visible in the image).
- Dark: the yellow marker turns into a muddy olive block that reads as a smudge rather than a highlight.
- Seitenübersicht is full screen on the phone, and its close × sits top right, out of thumb reach (a rare action, so this is minor).

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12. All are M or L. Zoom and Seitenübersicht are in Ansicht, and rare actions are in ⋮.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (pageShare 0.956, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (Zurück) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | No label here, although desktop shows the course name |
| pen.1 (Füller schwarz) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker gelb) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 (Füller blau) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 (Bleistift rot) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 6: every extra preset widens the bar, so the number of presets needs a fixed limit |
| tool.eraser (Radierer) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso (Lasso) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo (Rückgängig) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (Wiederholen) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only after an undo |
| view.menu (Ansicht, eye icon) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: an eye suggests show/hide or reading mode, not zoom and the page overview |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The Ansicht button uses an eye icon, but its menu holds Seitenübersicht, Verkleinern, Seitenbreite and Vergrößern. A newcomer will not find zoom there.
- Pen popover: the same 6 + 1 colour wrap and the same first-day hint as on the phone.
- "Seite 1 von 1" chip (editor-redo) sticks out about 2 px past the page's right edge at x≈783 (the page ends at 781).
- No lecture or course title on the tablet, while desktop shows "Theoretische Informatik". The bar is inconsistent across sizes.
- Error state: no retry and no visible heading, as on the phone.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (pageShare 0.93 ≥ 0.90, smallest target 40 with a fine pointer, smallest font 12 in the tooltip and menu shortcut hints, not below 12)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back ("Theoretische Informatik") | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 6: as on the tablet |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Tooltip "Rückgängig Strg+Z" |
| edit.redo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.menu (eye) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: eye icon, as on the tablet |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The page is flush with the left window edge (x≈2) but leaves a ~30 px grey strip on the right. The edges are asymmetric and do not line up with the bar's padding (back arrow at x≈20). This is the first thing that looks unfinished.
- The redo state uses 3 type sizes (12/14/16) across the tooltip, the page chip and the bar. That is acceptable, but the tooltip at 12 px is at the limit.
- Toast "Seite 1 liegt im Papierkorb. Rückgängig ×" covers the top centre of the page, where writing starts. It would be better near the bottom edge, as on the phone.
- Error state: one long centred line across the whole width, with no heading and no retry.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (pageShare 0.948, smallest target 48, smallest font 14)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back ("Theoretische Informatik") | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 6: as on the tablet |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.menu (eye) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: eye icon |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | 7 and 4: Ansicht and ⋮ sit ~1,850 px from the tools. On a 1920 px convertible the pen travels across the whole bar for zoom and the page overview |

- Same asymmetric page edge as 1280x800: flush left, a grey strip on the right.
- At page width on 16:9 only the top ~40 % of an A4 page is visible. Seitenbreite is a valid choice, but there is no sign of where you are on the page (the page chip appears only after scrolling).
- Seitenübersicht panel: 480 px wide with two thumbnails and a large empty area. Fine for a rare action, but the scrim greys the page heavily in light mode.
- Error state: no heading and no retry.

**Good, keep through changes:** the phone bar at the bottom with undo in thumb reach; tools only, with no title, frames or dividers on phone and tablet; the context popovers (pen field, eraser segments) attach to their tool.

**Five most important changes**
1. Pen field: remove the hint "Der Füller reagiert auf Druck." and lay out the 7 colours in one row (smaller gaps or a 7-column grid), on all viewports.
2. view.menu (Ansicht): replace the eye icon with a zoom or page-grid icon that matches its contents, on 800x1280, 1280x800 and r1.
3. Page canvas: centre the page or give it equal gutters that line up with the bar padding, on 1280x800 and r1.
4. Error state: add a visible heading and an "Erneut versuchen" action next to Zurück, on all viewports.
5. Selection on the phone: when lasso is active, show the active tool in the bar (or a close action in the selection bar) so lasso mode can be seen and left, on 412x915. Give the third selection-bar icon (file with arrow) a clearer icon or a tooltip label.
