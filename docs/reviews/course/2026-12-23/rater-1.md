Rubric ea3574be2877
Anchors: none

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (budget 8); the pages fill the screen and everything rare sits in ⋮
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Left of the title, where one looks for it |
| Mitschreiben / Weiterschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full width at the bottom, in reach of the thumb |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb |
| Name des Kurses (rename) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text below touches the frame; no visible way to cancel; width jumps when emptied |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/20/23.
- The count line repeats what stands below it: "8 Vorlesungen" above "Vorlesung 8". After a deletion the two disagree: "14 Vorlesungen" above "Vorlesung 15" (course-long).
- Rename: the line below the title touches the frame of the field ("8 Vorlesungen", or in red "Gib dem Kurs einen Namen."); it was not moved down for the taller field with 48 px targets. At 1280x800 there is a gap. The field also shrinks to 200 px as soon as it is empty (x 48 to 248), so ✓ jumps under the finger.
- Papier popover off the grid: it runs from x 25 to 407, margins of 25 and 5 px, and hangs 11 px over the right edge of "Mitschreiben" (16 to 396) directly below it.
- Two left edges at rest: course name and count at x 60, "Vorlesung 8" and the pages at x 16. On the wide viewports both share one edge.
- Rename: the field shows only ✓. At 1280x800 "Enter speichert, Esc bricht ab." explains the way out; with coarse targets that line is missing and nothing visible cancels.
- Scrolled down (course-lecture-blank) the header with back, course name and ⋮ is gone; only "Mitschreiben" stays. To go back one has to scroll through the whole course. At 1280x800 the header stays.
- Error: "Erneut versuchen" is small and at the top, while the library puts the same button full width at the bottom.
- Must survive a change: "Seite 2 von 3" explains why the row starts with page 2; "Mitschreiben" stays in reach of the thumb in every state.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (budget 12); the pages fill the screen and everything rare sits in ⋮
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Left of the title, where one looks for it |
| Mitschreiben / Weiterschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right beside ⋮, the only coloured area |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb |
| Name des Kurses (rename) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text below touches the frame; no visible way to cancel |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/20/26.
- The count line repeats what stands below it: "8 Vorlesungen" above "Vorlesung 8". After a deletion the two disagree: "14 Vorlesungen" above "Vorlesung 15" (course-long).
- Rename: the line below the title touches the frame of the field ("8 Vorlesungen": frame ends at y 59, letters start at about 61); it was not moved down for the taller field with 48 px targets. At 1280x800 there is a gap. The only finding against Gesamtwirkung here.
- Rename: the field shows only ✓. At 1280x800 "Enter speichert, Esc bricht ab." explains the way out; with coarse targets that line is missing and nothing visible cancels. That is a gap in use, not a cosmetic one, hence 8.
- Must survive a change: title, count, lecture heading and first page share the edge x 68; the third column ends with the stack at 776.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (budget 12); the pages fill the screen and everything rare sits in ⋮
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Left of the title, where one looks for it |
| Mitschreiben / Weiterschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right beside ⋮, the only coloured area |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb |
| Name des Kurses (rename) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Hint names Enter and Esc; width jumps when emptied |

- `errors`: none. Overflow 0, smallest target 40, smallest text 14 px, 3 weights, sizes 14/16/20/26.
- The count line repeats what stands below it: "8 Vorlesungen" above "Vorlesung 8". After a deletion the two disagree: "14 Vorlesungen" above "Vorlesung 15" (course-long).
- Rename: the field shrinks from 344 to 200 px when the name is emptied (280 to 480 instead of 280 to 624), so frame and ✓ jump while typing. Nothing else moves, so no layout-shift cap; cosmetic.
- thumbs-pending: blank sheets with captions and no sign that they are loading. A really empty page shows its grid, so the difference is there but small.
- Must survive a change: the header stays with a divider when scrolled; the Papier popover is aligned with ⋮.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (budget 12); the pages fill the screen and everything rare sits in ⋮
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Left of the title, where one looks for it |
| Mitschreiben / Weiterschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right beside ⋮; reachable with pen and finger |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb |
| Name des Kurses (rename) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text below touches the frame; no visible way to cancel |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/20/26.
- The count line repeats what stands below it: "8 Vorlesungen" above "Vorlesung 8". After a deletion the two disagree: "14 Vorlesungen" above "Vorlesung 15" (course-long).
- Rename: the line below the title touches the frame of the field ("8 Vorlesungen"); it was not moved down for the taller field with 48 px targets. At 1280x800 there is a gap. The only finding against Gesamtwirkung here.
- Rename: the field shows only ✓. At 1280x800 "Enter speichert, Esc bricht ab." explains the way out; with coarse targets that line is missing and nothing visible cancels. With the pen in the hand and no keyboard folded out this is the owner's own case, hence 8.
- Must survive a change: five columns, all pages of the newest lecture in one row, about 370 px of quiet margin on both sides.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

## Five most important changes, course

1. **Rename field**: add a visible cancel (×) beside ✓, or the line that says how to leave without saving. 412x915, 800x1280, r1.
2. **Line below the rename field** ("8 Vorlesungen", "Gib dem Kurs einen Namen."): move it about 8 px down so it no longer touches the frame, and keep the field at its starting width while it is empty. Gap: 412x915, 800x1280, r1; width: all viewports.
3. **Papier popover**: move it onto the page margins, x 16 to 396, flush with "Mitschreiben". 412x915.
4. **Header with back, course name and ⋮**: keep it in place when scrolling, as at 1280x800. 412x915.
5. **"Erneut versuchen" in the error state**: enlarge to full width and move to the bottom, as in the library. 412x915.
