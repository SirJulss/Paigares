Rubric ea3574be2877
Anchors: none

Images read: ready, menu, empty, create, create-menu, create-keyboard, loading and error at 412x915, plus a sample in both themes at 800x1280, 1280x800 and r1. metrics.json: every capture has `consoleErrors: []`, `overflow: 0`, `unregistered: []` and `caps: []`. The smallest font is 14 px everywhere except the ⋮ menu at 1280x800, which has a 12 px shortcut hint ("Strg+,"). That is at the limit, not under it. The skill passed no caps, and I see none that apply. `pageShare` is null (the library shows no page).

### library, 412x915

Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (⋮ `more.open`); 2 in empty and error (⋮ plus "Kurs anlegen" or "Erneut versuchen"); 4 in create (⋮, the name field, "Kurs anlegen", "Abbrechen"). All are well under the compact budget of 8. Course rows are content.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open: Kurs anlegen, Papierkorb, Einstellungen…) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Three W/R actions behind one button. Top right is out of thumb reach, which is acceptable for W/R. |
| Kurs anlegen (empty state, bottom) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only useful action when there are no courses. Full width in the thumb zone. |
| Name des Kurses (create field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Label and example are clear. The field is 48 px high. |
| Kurs anlegen (create submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Stays above the keyboard (create-keyboard). |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button under the primary, takes little space. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only shown in the error state. The text below reassures ("Deine Notizen sind auf diesem Gerät sicher."). |

- No console errors, no overflow, no text under 12 px (smallest 14 px); every target is 48 px.
- Ready: the list is anchored to the bottom for the thumb, but sorted newest first. "Theoretische Informatik" (last opened 12.12.2026), the course most likely to be opened next, is the top row at y≈388–460, outside the bottom 40 % (from y≈549). The oldest course sits closest to the thumb. This affects use.
- Ready: there is no capture with more courses than fit on screen. With a bottom-anchored list it is open where the list starts scrolling and whether the newest course ends up off screen. This state is missing.
- Ready: the empty band of about 300 px between "Kurse" and "7 Kurse" makes the first impression look unfinished. The header and the list read as two unrelated pieces.
- Loading: the skeleton has 3 rows without dividers and no slot for the "7 Kurse" label. The loaded list has 7 rows with dividers, so the list grows upwards and shifts when it arrives.
- Dates in the meta line use a slashed zero ("Ø7.12.2026"), which reads as Ø in a plain meta line. Cosmetic, all viewports.
- The chevron on every row repeats what the row already says (it opens). Decoration without a job, all viewports.

### library, 800x1280

Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (⋮), 2 in empty and error, 4 in create; the medium budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One button for three W/R actions. The menu has 48 px rows. |
| Kurs anlegen (empty card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the empty card, right where the eye goes. |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inline at the top of the list card. |
| Kurs anlegen (create submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Next to "Abbrechen", 48 px. |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the error card. |

- No console errors, no overflow; targets 48 px, smallest font 14 px.
- Create-menu: the inline form goes between the "7 Kurse" label and the rows, so the count no longer sits next to the list it counts. Cosmetic.
- Slashed zeros in the dates and chevrons on every row, as on the phone.

### library, 1280x800

Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (⋮), 2 in empty and error, 4 in create; the expanded budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The menu shows the shortcut "Strg+," for Einstellungen, which fits a fine pointer. |
| Kurs anlegen (empty card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px with a mouse, allowed. |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inline form. |
| Kurs anlegen (create submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Clear primary. |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the error card. |

- No console errors, no overflow. The smallest target is 40 px (fine pointer, allowed).
- The ⋮ menu adds a fourth type size: the 12 px shortcut "Strg+," (sizes 12/14/16/26). That is inside the limit of 5 and not under 12 px.
- Create-menu: the inline form pushes "Programmieren" to the bottom edge, and the list moves down by about 190 px. Acceptable for a W action. The same label separation as at 800.

### library, r1

Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (⋮), 2 in empty and error, 4 in create; the expanded budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px, top right of the centred column. |
| Kurs anlegen (empty card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px. |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The field runs the full column width. |
| Kurs anlegen (create submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px. |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px. |

- No console errors, no overflow; targets 48 px. The 776 px column, the header and the list share one left edge.
- On 1920 px the chevron sits about 740 px right of the course name. It is far from the text it belongs to and has no job. Cosmetic.

**Five most important changes**

1. Course rows, 412x915: put the most recently used course closest to the thumb. Either reverse the order in the bottom-anchored list, or drop the bottom anchoring and keep newest first at the top. Today the most likely next tap is the row farthest from the thumb.
2. Long list, 412x915: capture a state with more courses than fit on screen and decide where scrolling starts, so the newest course is always visible without scrolling.
3. Loading skeleton, all viewports: match the loaded list (row height, dividers, the slot for the "7 Kurse" label, and on the phone the bottom anchoring), so the list does not shift when it arrives.
4. Inline create form, 800x1280, 1280x800, r1: put the form above the "7 Kurse" label or hide the label while the form is open, so the count stays next to its list.
5. Row chevrons and slashed zeros, all viewports: remove the chevron from the course rows and turn off the slashed zero in the date meta line ("07.12.2026", not "Ø7.12.2026").
