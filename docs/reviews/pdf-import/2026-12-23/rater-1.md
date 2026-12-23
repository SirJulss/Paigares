Rubric ea3574be2877
Anchors: none

### pdf-import, 412x915
Zu viel auf dem Bildschirm? Nein: 0 own controls at rest; dialog 1 button plus the course rows, progress 1, error 2, result 3 (limit 6)
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Course row in "In welchen Kurs?" (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 56 px high, whole row |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out, bottom right |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card about 86 px high |
| Öffnen (result) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Vorlesung 8 is already open; what opens is unclear |
| Rückgängig (result) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Right moment, right word |
| PDF wählen… / Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Leads straight on instead of only naming the error |
| × (result and error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Closes the message |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights.
- Result "12 Seiten zu Vorlesung 8 hinzugefügt" with "Öffnen": the import started from inside the editor and Vorlesung 8 is the lecture on screen (the drop card there says "in Vorlesung 8"), so there is nothing to open. That it leads to the new pages has to be guessed.
- "In welchen Kurs?" offers only existing courses. Whoever drops the first slides of a new course has to cancel, create the course and drop the file again.
- The dialog has a line under every row plus one under the head and above the foot; the rows are 56 px high and would hold without them. Cosmetic.
- Two kinds of surface for one process: progress and error are cards in the page colour from 16 to 396, result and "Ein anderer Import läuft noch." are inverted toasts; in pdf-import-busy both lie on top of each other with different widths (69 to 343 above 16 to 396).
- no-text: "Die Suche findet darin nichts." leaves "nichts." alone on a third line.
- Several files: "Lege eine PDF nach der anderen ab." with the button "PDF wählen…". The text speaks of dropping, the button of choosing, and nothing says that none of the files was imported.
- Must survive a change: dialog and cards sit at the bottom above the tool bar, in reach of the thumb; every error that needs another file leads to "PDF wählen…"; the size error names both numbers (600 and 256 MB).
- `contextControls` is 0 for all cards and toasts, although they show 1 to 3 buttons. The numbers above are counted in the pictures.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### pdf-import, 800x1280
Zu viel auf dem Bildschirm? Nein: 0 own controls at rest; dialog 1 button plus the course rows, progress 1, error 2, result 3 (limit 6)
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Course row in "In welchen Kurs?" (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 56 px high, whole row |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out, bottom right |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card about 86 px high |
| Öffnen (result) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Vorlesung 8 is already open; what opens is unclear |
| Rückgängig (result) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Right moment, right word |
| PDF wählen… / Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Leads straight on instead of only naming the error |
| × (result and error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Closes the message |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights.
- Result "12 Seiten zu Vorlesung 8 hinzugefügt" with "Öffnen": the import started from inside the editor and Vorlesung 8 is the lecture on screen (the drop card there says "in Vorlesung 8"), so there is nothing to open. That it leads to the new pages has to be guessed.
- "In welchen Kurs?" offers only existing courses. Whoever drops the first slides of a new course has to cancel, create the course and drop the file again.
- The dialog has a line under every row plus one under the head and above the foot; the rows are 56 px high and would hold without them. Cosmetic.
- Two kinds of surface for one process: progress and error are light cards at the lower right, result and "Ein anderer Import läuft noch." are inverted toasts in the middle. The answer to "is it done?" appears somewhere else than where one was looking.
- Must survive a change: the drop frame reads in both themes and the card says where the file goes ("neue Vorlesung", "in Vorlesung 8").
- `contextControls` is 0 for all cards and toasts, although they show 1 to 3 buttons. The numbers above are counted in the pictures.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### pdf-import, 1280x800
Zu viel auf dem Bildschirm? Nein: 0 own controls at rest; dialog 1 button plus the course rows, progress 1, error 2, result 3 (limit 6)
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Course row in "In welchen Kurs?" (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 56 px high, whole row |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out, bottom right |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card about 86 px high |
| Öffnen (result) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Vorlesung 8 is already open; what opens is unclear |
| Rückgängig (result) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Right moment, right word |
| PDF wählen… / Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Leads straight on instead of only naming the error |
| × (result and error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Closes the message |

- `errors`: none. Overflow 0, smallest target 40, smallest text 14 px (12 only for shortcuts such as "Strg+O"), 3 weights.
- Result "12 Seiten zu Vorlesung 8 hinzugefügt" with "Öffnen": the import started from inside the editor and Vorlesung 8 is the lecture on screen (the drop card there says "in Vorlesung 8"), so there is nothing to open. That it leads to the new pages has to be guessed.
- "In welchen Kurs?" offers only existing courses. Whoever drops the first slides of a new course has to cancel, create the course and drop the file again.
- The dialog has a line under every row plus one under the head and above the foot; the rows are 56 px high and would hold without them. Cosmetic.
- Two kinds of surface for one process: progress and error are cards at the lower right (880 to 1264), result and "Ein anderer Import läuft noch." are inverted toasts in the middle (401 to 879). The answer to "is it done?" appears somewhere else than where one was looking.
- no-text: the toast is 576 px wide, yet the text wraps in a narrow column and leaves "nichts." alone on a third line.
- Several files: "Lege eine PDF nach der anderen ab." with the button "PDF wählen…". The text speaks of dropping, the button of choosing, and nothing says that none of the files was imported.
- Three verbs for one action: "PDF importieren…" (course menu), "PDF hinzufügen…" (editor), "PDF wählen…" (error card).
- The tooltip "PDF hinzufügen…" stays open while import, result and errors run, because the pointer rests on +. It belongs to the editor and is not counted here.
- Must survive a change: "PDF wählen…" on every error that only another file solves; "Es wurde nichts hinzugefügt." on a failed save.
- `contextControls` is 0 for all cards and toasts, although they show 1 to 3 buttons. The numbers above are counted in the pictures.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### pdf-import, r1
Zu viel auf dem Bildschirm? Nein: 0 own controls at rest; dialog 1 button plus the course rows, progress 1, error 2, result 3 (limit 6)
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Course row in "In welchen Kurs?" (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 56 px high, whole row |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out, bottom right |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card about 86 px high |
| Öffnen (result) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Vorlesung 8 is already open; what opens is unclear |
| Rückgängig (result) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Right moment, right word |
| PDF wählen… / Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Leads straight on instead of only naming the error |
| × (result and error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Closes the message |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, 3 weights.
- Result "12 Seiten zu Vorlesung 8 hinzugefügt" with "Öffnen": the import started from inside the editor and Vorlesung 8 is the lecture on screen (the drop card there says "in Vorlesung 8"), so there is nothing to open. That it leads to the new pages has to be guessed.
- "In welchen Kurs?" offers only existing courses. Whoever drops the first slides of a new course has to cancel, create the course and drop the file again.
- The dialog has a line under every row plus one under the head and above the foot; the rows are 56 px high and would hold without them. Cosmetic.
- Two kinds of surface for one process: progress and error are light cards at the lower right, result and "Ein anderer Import läuft noch." are inverted toasts in the middle (717 to 1203). On 1920 px that is a long way for the eye.
- "In welchen Kurs?" lies over the same seven courses, dimmed but legible. The dialog tells the task apart from opening a course; the double list is its price, not counted.
- Must survive a change: the drop frame reads in both themes and the card says where the file goes.
- `contextControls` is 0 for all cards and toasts, although they show 1 to 3 buttons. The numbers above are counted in the pictures.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

## Five most important changes, pdf-import

1. **"Öffnen" in the result toast**: rename it to what it does (for example "Zu den neuen Seiten") when the lecture is already on screen. All viewports.
2. **Result toast**: move it to the place and surface of the progress card, so progress, result and error are one card that changes. All viewports, most visible on 800x1280, 1280x800, r1.
3. **"In welchen Kurs?"**: add "Kurs anlegen" as the last row, the same words as in the library, so a PDF for a new course need not be dropped twice. All viewports.
4. **Card "Lege eine PDF nach der anderen ab."**: change the text so it says that nothing was imported and fits the button ("Wähle nur eine PDF."). Pictured at 412x915 and 1280x800.
5. **Toast "Die PDF enthält keinen Text. Die Suche findet darin nichts."**: combine it into one short sentence that fits one line. Pictured at 412x915 and 1280x800.
