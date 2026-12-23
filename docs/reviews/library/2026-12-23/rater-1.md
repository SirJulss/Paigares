Rubric ea3574be2877
Anchors: none

### library, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 8); empty 2, create 4, error 2, so every state stays far below it
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control at rest; holds Kurs anlegen, Papierkorb, Einstellungen… |
| Kurs anlegen (`course.create`, states empty and create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The one coloured button of the state |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Hint glued to the button; empty line instead when courses exist |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button beside the coloured one, clear rank |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One way out, and the text says the notes are safe |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/26 (plus 20 in the empty state).
- "zuletzt am 19.12.2026" does not say what happened on that day. For Theoretische Informatik it is 19.12., while the newest lecture inside the course is dated 13.12.2026; for Programmieren both are 14.12. The student cannot tell which date is meant.
- Empty state: "Kurse" (26 px), directly below it "Noch keine Kurse" (20 px), then "einen Kurs an" and "Kurs anlegen": the same word four times in 200 px.
- The hint "Zum Beispiel Theoretische Informatik" stands about 10 px above the button and reads as if it belonged to it. When courses exist, the hint is missing and its place stays as an empty line of about 33 px.
- The dots of ⋮ stand 3 px left of the chevrons of the rows (372 against 375): two right edges that almost meet. Seen only when measured, not counted against the score.
- On the phone "Kurs anlegen" (empty) and "Erneut versuchen" (error) fill the width at the bottom, in reach of the thumb. This must stay.
- Must survive a change: one control at rest; the error text takes the place of the hint, so buttons and list stay where they are; the skeleton keeps the place of the count line and rows.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### library, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); empty 2, create 4, error 2, so every state stays far below it
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control at rest; holds Kurs anlegen, Papierkorb, Einstellungen… |
| Kurs anlegen (`course.create`, states empty and create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The one coloured button of the state |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 752 px wide for a short name; hint glued to the button |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button beside the coloured one, clear rank |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One way out, and the text says the notes are safe |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/26 (plus 20 in the empty state).
- "zuletzt am 19.12.2026" does not say what happened on that day. For Theoretische Informatik it is 19.12., while the newest lecture inside the course is dated 13.12.2026; for Programmieren both are 14.12. The student cannot tell which date is meant.
- Empty state: "Kurse" (26 px), directly below it "Noch keine Kurse" (20 px), then "einen Kurs an" and "Kurs anlegen": the same word four times in 200 px.
- The hint "Zum Beispiel Theoretische Informatik" stands about 10 px above the button and reads as if it belonged to it. When courses exist, the hint is missing and its place stays as an empty line of about 33 px. The name field is 752 px wide for a course name of 15 to 25 letters, while button and hint end after about 235 px.
- The dots of ⋮ stand 3 px left of the chevrons of the rows (752 against 755): two right edges that almost meet. Seen only when measured, not counted against the score.
- Must survive a change: one control at rest; the error text takes the place of the hint, so buttons and list stay where they are; the skeleton keeps the place of the count line and rows.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### library, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); empty 2, create 4, error 2, so every state stays far below it
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control at rest; holds Kurs anlegen, Papierkorb, Einstellungen… |
| Kurs anlegen (`course.create`, states empty and create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The one coloured button of the state |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 776 px wide for a short name; hint glued to the button |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button beside the coloured one, clear rank |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One way out, and the text says the notes are safe |

- `errors`: none. Overflow 0, smallest target 40, smallest text 14 px, 3 weights, sizes 14/16/26 (plus 20 in the empty state).
- "zuletzt am 19.12.2026" does not say what happened on that day. For Theoretische Informatik it is 19.12., while the newest lecture inside the course is dated 13.12.2026; for Programmieren both are 14.12. The student cannot tell which date is meant.
- Empty state: "Kurse" (26 px), directly below it "Noch keine Kurse" (20 px), then "einen Kurs an" and "Kurs anlegen": the same word four times in 200 px.
- The hint "Zum Beispiel Theoretische Informatik" stands about 10 px above the button and reads as if it belonged to it. When courses exist, the hint is missing and its place stays as an empty line of about 33 px. The name field is 776 px wide for a course name of 15 to 25 letters, while button and hint end after about 235 px.
- Loading: three equal rows with bars of about 300 px, wider than any course name in the pictures (up to 220 px). Cosmetic, not counted.
- Must survive a change: one control at rest; the error text takes the place of the hint, so buttons and list stay where they are; the skeleton keeps the place of the count line and rows.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### library, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); empty 2, create 4, error 2, so every state stays far below it
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control at rest; holds Kurs anlegen, Papierkorb, Einstellungen… |
| Kurs anlegen (`course.create`, states empty and create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The one coloured button of the state |
| Name des Kurses (create) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 776 px wide for a short name; hint glued to the button |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button beside the coloured one, clear rank |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One way out, and the text says the notes are safe |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights, sizes 14/16/26 (plus 20 in the empty state).
- "zuletzt am 19.12.2026" does not say what happened on that day. For Theoretische Informatik it is 19.12., while the newest lecture inside the course is dated 13.12.2026; for Programmieren both are 14.12. The student cannot tell which date is meant.
- Empty state: "Kurse" (26 px), directly below it "Noch keine Kurse" (20 px), then "einen Kurs an" and "Kurs anlegen": the same word four times in 200 px.
- The hint "Zum Beispiel Theoretische Informatik" stands about 10 px above the button and reads as if it belonged to it. When courses exist, the hint is missing and its place stays as an empty line of about 33 px. The name field is 776 px wide for a course name of 15 to 25 letters, while button and hint end after about 235 px.
- The dots of ⋮ stand 3 px left of the chevrons of the rows (1324 against 1327): two right edges that almost meet. Seen only when measured, not counted against the score.
- Must survive a change: one control at rest; the error text takes the place of the hint, so buttons and list stay where they are; the skeleton keeps the place of the count line and rows.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

## Five most important changes, library

1. **Row text "zuletzt am …"**: name the event behind the date (last change or last lecture), so it no longer contradicts the lecture dates inside the course. All viewports.
2. **Hint in the create form**: move it closer to the field and leave about 16 px to "Kurs anlegen"; show the same hint when courses already exist, so the reserved line is never empty. All viewports.
3. **Empty state**: remove the heading "Noch keine Kurse" or fold it into the sentence below; "Kurse" already stands directly above it. All viewports.
4. **Field "Name des Kurses"**: limit it to the width of a name (about 400 px). 800x1280, 1280x800, r1.
5. **⋮**: move it 3 px to the right so its dots share the axis of the row chevrons. 412x915, 800x1280, r1.
