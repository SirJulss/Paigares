Rubric ea3574be2877
Anchors: none (the owner chooses them later; anchor check skipped)

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open), 1 in the scrolled state; budget 8
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none; metrics: no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | chevron before the title; opens the list of courses |
| Mitschreiben / Weiterschreiben | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | the one L action; full width at the bottom edge, in the thumb zone |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb, and Neue Vorlesung only when today already has one |
| Name des Kurses with ✓ (rename) | Ja | Ja | Ja | Ja | Ja | Nein | Nein | Ja | the frame is as wide as its text and shrinks to about 200 px when empty; it sits 2 px above the line below |
| Erneut versuchen (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | on the phone at the top left, in the list of courses at the bottom edge |

- course-paper: the card Muster/Format runs from x = 24 to 407, so 24 px margin on the left and 4 px on the right, while button and previews keep 16 px. It looks pushed out of place. (Gesamtwirkung)
- course-rename and course-rename-invalid: the frame ends 2 px above "8 Vorlesungen" and "Gib dem Kurs einen Namen." and starts 4 px under the edge of the screen; text and frame stick together. (Gesamtwirkung)
- course-empty and course-error use other sizes than the same states of the list of courses: empty title 16 px and body 14 px here, 20 px and 16 px there. (Gesamtwirkung)
- course-error: Erneut versuchen stands at 121 px from the top; library-error puts it full width at the bottom edge. Same event, two places, and the far one is here. (Praktikabilität)
- The rename field does not have the whole width: 320 px with "Theoretische Informatik", 200 px when empty, so ✓ moves while one types; ⋮ is gone and its place stays empty. (Praktikabilität)
- Has to survive: "Seite 2 von 3" under the previews, the quiet loading sheets, Mitschreiben at the bottom edge.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest, 4 while renaming; budget 12
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none; metrics: no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | chevron before the title; opens the list of courses |
| Mitschreiben / Weiterschreiben | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | the one L action; in the header at the right, stays while scrolling |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb, and Neue Vorlesung only when today already has one |
| Name des Kurses with ✓ (rename) | Ja | Ja | Ja | Ja | Ja | Nein | Nein | Ja | the frame is as wide as its text and shrinks to about 200 px when empty; it sits 2 px above the line below |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | directly under the message |

- course-rename: the frame ends at 59 px, "8 Vorlesungen" begins at about 62 px; line and text stick together in both themes. (Gesamtwirkung)
- course-empty has no 20 px title (metrics: 14, 16, 26), the empty list of courses has one: two styles for the same state. (Gesamtwirkung)
- The frame of the rename field follows the length of the text (352 px here), so ✓ moves while typing. (Praktikabilität)
- The grid holds: title, count, lectures and previews share the edge at 68 px, the back chevron hangs in the margin.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest, 4 while renaming; budget 12
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none; metrics: no overflow, no console errors, smallest text 12 (shortcut in the menu) px, smallest target 40

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | chevron before the title; opens the list of courses |
| Mitschreiben / Weiterschreiben | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | the one L action; in the header at the right, stays while scrolling |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb, and Neue Vorlesung only when today already has one |
| Name des Kurses with ✓ (rename) | Ja | Ja | Ja | Ja | Ja | Nein | Nein | Ja | the frame is as wide as its text and shrinks to about 200 px when empty |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | directly under the message |

- course-empty: title 16 px and body 14 px, where the empty list of courses uses 20 px and 16 px. (Gesamtwirkung)
- course-rename-invalid: the field shrinks from 344 to 200 px as soon as it is empty, ✓ jumps with it. (Praktikabilität)
- Good and to be kept: "Enter speichert, Esc bricht ab." replaces the count only while renaming, and only where a keyboard is.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest, 4 while renaming; budget 12
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none; metrics: no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | chevron before the title; opens the list of courses |
| Mitschreiben / Weiterschreiben | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | the one L action; in the header at the right, stays while scrolling |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | PDF importieren…, Umbenennen, Papier…, Kurs in den Papierkorb, and Neue Vorlesung only when today already has one |
| Name des Kurses with ✓ (rename) | Ja | Ja | Ja | Ja | Ja | Nein | Nein | Ja | the frame is as wide as its text and shrinks to about 200 px when empty; it sits 2 px above the line below |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | directly under the message |

- course-rename: the frame ends 2 px above "8 Vorlesungen" in both themes. (Gesamtwirkung)
- course-empty has no 20 px title (metrics: 14, 16, 26), the empty list of courses has one. (Gesamtwirkung)
- The rename frame follows the length of the text, so ✓ moves under the pen. (Praktikabilität)
- Five previews per row at 210 px width are readable enough to find a page by its picture; three pages and the newest lecture fill the first view.

## Five most important changes

1. Rename field: give it 6 to 8 px of air to the count line and the error message below, now 2 px (412x915, 800x1280, r1).
2. Papier card: 16 px margin on both sides instead of 24 px left and 4 px right (412x915).
3. Rename field: one fixed width, on the phone up to the right margin, so it does not shrink to 200 px when emptied and ✓ stays put (all viewports).
4. course-empty and course-error: take the sizes of the same states in the list of courses, 20 px title and 16 px text (all viewports).
5. course-error: move Erneut versuchen to the bottom edge, full width, as in library-error (412x915).
