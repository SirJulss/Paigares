# UI review: editor (second loop)
Purpose: put ink on paper without the chrome in the way. Shots: ready, blank, endless, pen, marker, eraser, more, pages, panel, selection, toast, error, redo, slide in 412x915, 800x1280, 1280x800, R1, light and dark (sampled, about 25 viewed).

## Works well
Quiet one-row bar, ink the only colour, active tool tinted with a hairline, page about 93 % of the screen, a zoom row with its percentage, popovers that name Stiftart, Farbe, Breite, a Wiederholen slot that does not move the bar, a toast with the action first.

## First loop, rechecked
Fixed: zoom row with percentage and an open menu (editor-more-1280x800-paigares-dark); "+" runs the PDF import itself; the course name wraps (editor-slide-1280x800-paigares-light); failed lecture has heading, note and button (editor-error-412x915-paigares-light); the dark selection is a crisp outline (editor-selection-1280x800-paigares-dark).
Open: undo on a blank page, no width sample, failed screen without the lecture's name.

## Must fix
1. **defect** No keyboard way to scroll the canvas (Editor.svelte, see accessibility-review 1). Code-only.

## Should fix
2. **cosmetic** No stroke sample under the width slider (editor-pen-1280x800-paigares-light); the student cannot tell 0,5 mm from 5 mm.
3. **cosmetic** Undo is lit on an empty page (editor-blank-1280x800-paigares-dark).
4. **cosmetic** The failed-lecture screen is a heading on empty ground with only "‹" in the bar; it does not name the lecture (editor-error-412x915-paigares-light).
5. **cosmetic** Inactive pen tools give no hint that they have options (caret only when active).
6. **cosmetic** Phone ⋮ lists 11 rows; "Vorlesung in den Papierkorb" is the top row and next to "Seite in den Papierkorb" (editor-more-412x915-paigares-light).

## Nice to have
7. The marker popover has only Farbe and Breite (editor-marker-1280x800-paigares-light) and the eraser Radierart and Größe: consistent and short.
8. Dark ⋮ rows look dim against the panel (editor-more-1280x800-paigares-dark); measure live.

States seen: ready, blank, endless, pen, marker, eraser, redo, more, pages, panel, selection, toast, error, slide, slide-pen. Missing: PDF import progress (pdf-import screen), the failed-lecture screen at 1280.
Open: 1 defect, 5 cosmetic (items 2-6).

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
