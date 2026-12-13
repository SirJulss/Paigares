Rubric ea3574be2877
Anchors: none

Files I looked at: all 8 states × 4 viewports in light and dark, in `/tmp/claude-0/s/148651424614/scratchpad/fresh/library/loop-3/shots/`, plus `metrics.json`.

`metrics.json` reports no console errors, no overflow, no text under 12 px and no unregistered controls on any viewport. It does not include action frequencies, step counts or contrast results, so I could not check those. I took frequencies from the screen's job: opening a course is L, creating a course is W (once a semester), Papierkorb and Einstellungen are R. All three sit in the ⋮ menu, and that is the right place for them.

Controls counted per state: `more.open` (⋮); in empty, `course.create` (button); in create and create-menu, `course.create` twice (field and submit) plus "Abbrechen"; in error, "Erneut versuchen". The ⋮ menu is a context surface with 3 entries, under its limit of 6.

### library, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (ready), at most 4 (create, create-menu); only ⋮ is chrome, and the course rows are content.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only chrome; it gathers the W/R actions |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Pinned in the bottom 40 %, full width, 48 px |
| Name des Kurses (course.create, field) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | In create-menu the field is at the top and its submit at the bottom, with 7 course rows between them |
| Kurs anlegen (course.create, submit) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | Far from its field when the list is showing; reads as a separate action |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button under the submit, in reach |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Pinned bottom, same spot as the empty-state button |

- library-create-menu: the form card sits at y 65–205 and "Kurs anlegen" at y 795–843, with the whole course list between them. Field and submit do not read as one form.
- Hint "Zum Beispiel Theoretische Informatik" repeats the name of a course that already exists in the list below it. It is a hint nobody reads after the first day; the label "Name des Kurses" is enough.
- "7 Kurse" count line above the list: an extra line and type size with no job at 7 rows.
- Course rows run from y 100 to 612. Only the last row reaches the bottom 40 % (y > 549), so opening a course is a top-half reach on the phone. Rows are content, so this is borderline, not a failure.
- Empty and error messages are frameless and their button is pinned to the bottom: this is right for the phone and should stay.
- Loading skeleton puts its rows at the same y as the ready list, so the list does not jump when it loads.

### library, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (ready), at most 4 (create, create-menu).
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the message card |
| Name des Kurses (course.create, field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Field, hint and buttons form one block above the list |
| Kurs anlegen (course.create, submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Empty and error messages sit in a bordered card. A frame around a single message has no job here, and the phone has already dropped it.
- The same hint ("Zum Beispiel Theoretische Informatik") and the same "7 Kurse" line as on the phone.
- Placing the form above the list is right on this viewport; it is the fix that the phone create-menu still needs.

### library, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (ready), at most 4 (create, create-menu).
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px target; fine on a mouse, too small if this landscape size is a convertible used with fingers |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px |
| Name des Kurses (course.create, field) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px field height |
| Kurs anlegen (course.create, submit) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px |
| Abbrechen | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px |

- `smallestTarget` is 40 here, while r1 has 48. The capture measured a fine pointer. 1280x800 is also the landscape size of the tablets and convertibles Paigares is built for, so I count this check as borderline until this viewport is captured with a coarse pointer as well.
- The ⋮ menu shows "Strg+," next to "Einstellungen…" at 12 px, which brings this viewport to 4 type sizes (12, 14, 16, 26). It is at the limit but passes.
- The same framed empty and error cards, hint and "7 Kurse" line as on the other viewports.

### library, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (ready), at most 4 (create, create-menu).
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (course.create, field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (course.create, submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The 776 px centred column keeps the rows readable at 1920 px. The empty space on both sides is calm, not unfinished.
- The same framed empty and error cards, hint and "7 Kurse" line as on the other viewports.

**Five most important changes**

1. Hint "Zum Beispiel Theoretische Informatik" under "Name des Kurses": remove it, or at least never show the name of a course that already exists. All viewports.
2. "Kurs anlegen" submit in library-create-menu: move it next to its field. Either keep the form and its buttons together as one block above the list, as on 800x1280, or hide the list while the form is open. 412x915.
3. Card frame around the "Noch keine Kurse" and "Die Kurse ließen sich nicht laden" messages: remove it, so they match the frameless phone version. 800x1280, 1280x800, r1.
4. "7 Kurse" count line above the list: remove it (bring it back only if the list paginates above 50 rows). All viewports.
5. ⋮, "Kurs anlegen", "Abbrechen", "Erneut versuchen" and the menu entries: enlarge them to 48 px when the pointer is coarse, and capture 1280x800 with a coarse pointer as well. 1280x800.
