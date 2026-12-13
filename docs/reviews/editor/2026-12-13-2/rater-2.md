Rubric ea3574be2877
Anchors: none (the owner has not chosen anchors yet)

Evidence notes: I looked at all 12 states (ready, blank, redo, pen, eraser, selection, view, more, pages, toast, endless, error) in both themes on all four viewports. The light and dark metrics match. `consoleErrors` is empty everywhere, `overflow` is 0 everywhere and the smallest font is 12 px (the tooltip at 1280x800), so nothing is under 12 px. `metrics.json` has no labels, no frequencies, no contrast results and no step counts. I took labels and frequencies from `docs/screens/editor.md` (registry table). I could not check the Schritte and Kontrast caps from the metrics, so I applied neither. All 12 states the spec lists were captured.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen), budget 8; only M and L actions in the bottom bar (Zurück L, Stift 1/2 M, Radierer M, Rückgängig M, Wiederholen L, Mehr L). Selection bar has 5, within the 6 for context surfaces.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.80, all targets 48 px, no errors, no overflow)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Appears in its slot; nothing moves (redo shot) |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Already holds 7 rows (Lasso, Seitenübersicht, zoom row, Finger, two trash rows, Einstellungen) with a divider after almost every row; Einfügen and later functions make it longer still |

- The ⋮ menu (editor-more/view, 412) has a divider after Lasso, Seitenübersicht, Seitenbreite, Finger and Vorlesung in den Papierkorb. Most of them separate single rows and do nothing. The "Seitenbreite" label starts about 3 px right of the other labels.
- At page width on the phone the ink is very small (x-height around 5 px in editor-ready-412). The phone is mostly for reading, so the default view needs a pinch before anything is legible. This affects use.
- Selection bar: "Auf Seite verschieben…" uses the file-input icon. A newcomer cannot guess that it moves the selection to another page, and on touch the name only shows after a 500 ms long press. This affects use.
- Good, and has to survive: every M action sits in the bottom 64 dp, the selection bar docks above the bottom bar within thumb reach, and the pen popover opens from the bottom.
- The error state (editor-error) is calm and clear, with only Zurück left. The toast sits above the bar with Rückgängig.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12; all M or L. The selection bar has 4.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.956 ≥ 0.88, targets 48 px)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (Theoretische Informatik) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The course name is the only orientation on the screen |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Stift 1 and 3 differ only by the dot colour, which is acceptable for saved pens |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | The bar is at 11 of 12 with Wiederholen. Inhalt and + in Test 3 push it over budget, and Stift 4 is the first one squeezed |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Holds only Seitenübersicht (W) and the zoom row, which ⋮ could carry. Its file-search icon reads as "search in document" |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht (view.menu) is a permanent control for two rows (editor-view-800). Its file-search icon does not say "view or zoom", so a newcomer will guess search. One control that could go, and a misleading icon. This affects use.
- The selection bar's "Auf Seite verschieben…" icon (file-input) has the same guessing problem as on the phone.
- In the Ansicht menu, "Seitenbreite" starts 4 px right of "Seitenübersicht" (563 vs 567 px). This is cosmetic.
- The pen popover holds Stiftart as one 2×2 segment frame, 7 swatches in one row and the width slider. It is compact and covers only the top left of the page.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12; all M or L.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.90, smallest target 40 px, fine pointer)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (Theoretische Informatik) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Tooltip "Rückgängig Strg+Z" at 12 px |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Two rows only, and the file-search icon reads as search |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht: same finding as on 800x1280. The menu shows the shortcut G for Seitenübersicht but no shortcuts for the zoom row (Strg+-, Strg+0, Strg+=), which is inconsistent and cosmetic.
- "Auf Seite verschieben…" (file-input icon) in the selection bar cannot be guessed. Hover shows the tooltip, so the effect is smaller with a mouse.
- The toast sits at the top centre and the page indicator at the top right. Both float without overlapping the bar. The Seitenübersicht slide-over (editor-pages) dims the page and marks the current page clearly.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12; all M or L.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.948 ≥ 0.90, targets 48 px)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (Theoretische Informatik) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Two rows only, and the file-search icon reads as search |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht: same finding as on the other wide sizes. The tools are grouped left and Ansicht and ⋮ sit at the far right edge, about 1,250 px away. That is acceptable for L actions with a pen on R1, but every trip to zoom crosses the whole screen.
- "Auf Seite verschieben…" (file-input icon): same as above.
- At page width on 1920 px, one screen shows only about a third of an A4 page (editor-ready-r1), so the student scrolls often while reading back. Zoom is one tap away in Ansicht, so this is not a failure.
- Dark: the toast is an inverted light chip (editor-toast-r1-dark). It is transient and reads as a toast. The selection frame crosses the unselected table rules without tinting them, as the spec intends.

## Five most important changes
1. Ansicht (view.menu), 800x1280, 1280x800, r1: replace the file-search icon with one that reads as view or zoom. If Test 3 does not add the reading modes to it, fold its two rows into ⋮ and remove the button.
2. Selection bar "Auf Seite verschieben…" (sel.move), all viewports: replace the file-input icon with one that shows moving to another page. If no icon reads that way, put the action in a short overflow and keep Farbe, Kopieren and Löschen as icons.
3. ⋮ menu on 412x915: move the zoom row (Verkleinern, Seitenbreite, Vergrößern) to the top. The phone is mostly for reading and the page-width ink is about 5 px high, so zoom must be the nearest entry.
4. ⋮ menu on 412x915: remove the dividers between single rows. Keep only the group breaks (tools and view, input, trash, Einstellungen).
5. The "Seitenbreite" row in Ansicht and ⋮ (412x915, 800x1280): align its label with the other labels (3 to 4 px off). Show the zoom shortcuts the same way as G for Seitenübersicht on 1280x800 and r1.
