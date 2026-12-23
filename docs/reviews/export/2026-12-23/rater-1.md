Rubric ea3574be2877
Anchors: none

### export, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls of the sheet at rest (× and "PDF exportieren"), 4 at most with "Alles exportieren" and "Zuerst prüfen" (limit 6). "Schließen" beside × in the empty state is the one doubled route; it is a single state, not the resting sheet
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| × (close) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right, where one looks for it |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One plain line under each says what comes out |
| Alles exportieren (from 2 pages) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Count line at the right says how many are chosen |
| Checkbox per page (content choice) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | With a single page it has no job: unticking it only leads to "Wähle mindestens eine Seite." |
| Zuerst prüfen (only with open Lesarten) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says what happens if one does not; underlined while "Abbrechen" is not |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One coloured button, label follows the choice |
| Schließen (only when empty) | Nein | Ja | Ja | Nein | Ja | Nein | Ja | Nein | Second visible way to close, 140 px below × |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card stays low |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, sizes 14/16/20, 3 weights.
- Left edges in the sheet: title, format box and button 16, "Format" 18, pages 20, radios and "Alles exportieren" 24; right: pages 392, count line 396. Four edges within 8 px read as unaligned, above all where the checkbox of "Alles exportieren" stands 4 px right of the page checkboxes below it.
- One page (export-ready, Vorlesung 5): a ticked checkbox with "1" above the only page, although there is nothing to choose.
- export-empty: × and "Schließen" do the same, and `contextControls: 2` are exactly these two. The sentence is centred in a sheet that is left-aligned everywhere else.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names neither the folder nor a way to open the file; the toast of the PDF import offers "Öffnen".
- export-running: "Es läuft schon ein Export. Warte, bis er fertig ist." stands in red under the note about 7 Lesarten and above a button that still looks active. Waiting is not an error, and three messages compete in the footer.
- export-error-typeset: the text "Exportiere die Seiten als Handschrift-PDF." says the same as the button "Als Handschrift-PDF exportieren" right below it.
- export-progress: the card is titled "Vorlesung 8 exportieren" like the sheet, reads as a command and starts at "Seite 0 von 3".
- Surfaces: progress and error are light cards from 17 to 396, the result is a dark toast from 19 to 393 in the same place.
- Must survive a change: the title names the lecture; "Wähle mindestens eine Seite." stands directly above the button; the formats are explained in words of a student.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### export, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls of the sheet at rest (× and "PDF exportieren"), 4 at most with "Alles exportieren" and "Zuerst prüfen" (limit 6). "Schließen" beside × in the empty state is the one doubled route; it is a single state, not the resting sheet
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| × (close) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right, where one looks for it |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One plain line under each says what comes out |
| Alles exportieren (from 2 pages) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Count line at the right says how many are chosen |
| Checkbox per page (content choice) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | With a single page it has no job: unticking it only leads to "Wähle mindestens eine Seite." |
| Zuerst prüfen (only with open Lesarten) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says what happens if one does not; underlined while "Abbrechen" is not |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One coloured button, label follows the choice |
| Schließen (only when empty) | Nein | Ja | Ja | Nein | Ja | Nein | Ja | Nein | Second visible way to close, 140 px below × |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card stays low |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, sizes 14/16/20, 3 weights.
- Left edges in the sheet: title and format box 417, "Format" 419, pages 421, radios about 425. Four edges within 8 px read as unaligned, above all where the checkbox of "Alles exportieren" stands 4 px right of the page checkboxes below it.
- One page (export-ready, Vorlesung 5): a ticked checkbox with "1" above the only page, although there is nothing to choose.
- export-empty: × and "Schließen" do the same, and `contextControls: 2` are exactly these two. The sentence is centred in a sheet that is left-aligned everywhere else.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names neither the folder nor a way to open the file; the toast of the PDF import offers "Öffnen".
- The result is an inverted toast in the middle; the card style of progress and error is pictured for the export only at 412x915 and 1280x800, so the change of place is judged there.
- With one page about 650 px stay empty between page and button. A consequence of the full-height sheet, not counted.
- Must survive a change: the title names the lecture; "Wähle mindestens eine Seite." stands directly above the button; the formats are explained in words of a student.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### export, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls of the sheet at rest (× and "PDF exportieren"), 4 at most with "Alles exportieren" and "Zuerst prüfen" (limit 6). "Schließen" beside × in the empty state is the one doubled route; it is a single state, not the resting sheet
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| × (close) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right, where one looks for it |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One plain line under each says what comes out |
| Alles exportieren (from 2 pages) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Count line at the right says how many are chosen |
| Checkbox per page (content choice) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | With a single page it has no job: unticking it only leads to "Wähle mindestens eine Seite." |
| Zuerst prüfen (only with open Lesarten) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says what happens if one does not; underlined while "Abbrechen" is not |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One coloured button, label follows the choice |
| Schließen (only when empty) | Nein | Ja | Ja | Nein | Ja | Nein | Ja | Nein | Second visible way to close, 140 px below × |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card stays low |

- `errors`: none. Overflow 0, smallest target 40, smallest text 14 px, sizes 14/16/20, 3 weights.
- Left edges in the sheet: title and format box 817, "Format" 819, pages 821, radios and "Alles exportieren" 825; right: pages 1260, count line 1264. Four edges within 8 px read as unaligned, above all where the checkbox of "Alles exportieren" stands 4 px right of the page checkboxes below it.
- One page (export-ready, Vorlesung 5): a ticked checkbox with "1" above the only page, although there is nothing to choose.
- export-empty: × and "Schließen" do the same, and `contextControls: 2` are exactly these two. The sentence is centred in a sheet that is left-aligned everywhere else.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names neither the folder nor a way to open the file; the toast of the PDF import offers "Öffnen".
- export-running: "Es läuft schon ein Export. Warte, bis er fertig ist." stands in red under the note about 7 Lesarten and above a button that still looks active. Waiting is not an error, and three messages compete in the footer. The extra line also pushes the footer up until it nearly touches the page previews (643 against 648).
- export-error-typeset: the text "Exportiere die Seiten als Handschrift-PDF." says the same as the button "Als Handschrift-PDF exportieren" right below it.
- export-progress: the card is titled "Vorlesung 8 exportieren" like the sheet, reads as a command and starts at "Seite 0 von 3".
- Result in another place and surface than the progress: card at the lower right, inverted toast in the middle (457 to 823).
- Must survive a change: the title names the lecture; "Wähle mindestens eine Seite." stands directly above the button; the formats are explained in words of a student.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

Rubric ea3574be2877
Anchors: none

### export, r1
Zu viel auf dem Bildschirm? Nein: 2 controls of the sheet at rest (× and "PDF exportieren"), 4 at most with "Alles exportieren" and "Zuerst prüfen" (limit 6). "Schließen" beside × in the empty state is the one doubled route; it is a single state, not the resting sheet
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| × (close) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right, where one looks for it |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt (content choice) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One plain line under each says what comes out |
| Alles exportieren (from 2 pages) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Count line at the right says how many are chosen |
| Checkbox per page (content choice) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | With a single page it has no job: unticking it only leads to "Wähle mindestens eine Seite." |
| Zuerst prüfen (only with open Lesarten) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says what happens if one does not; underlined while "Abbrechen" is not |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | One coloured button, label follows the choice |
| Schließen (only when empty) | Nein | Ja | Ja | Nein | Ja | Nein | Ja | Nein | Second visible way to close, 140 px below × |
| Abbrechen (progress card) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the text, card stays low |

- `errors`: none. Overflow 0, smallest target 48, smallest text 14 px, sizes 14/16/20, 3 weights.
- Left edges in the sheet: title and format box 1457, "Format" 1459, pages 1461, radios about 1465. Four edges within 8 px read as unaligned, above all where the checkbox of "Alles exportieren" stands 4 px right of the page checkboxes below it.
- One page (export-ready, Vorlesung 5): a ticked checkbox with "1" above the only page, although there is nothing to choose.
- export-empty: × and "Schließen" do the same, and `contextControls: 2` are exactly these two. The sentence is centred in a sheet that is left-aligned everywhere else.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names neither the folder nor a way to open the file; the toast of the PDF import offers "Öffnen".
- The result is an inverted toast in the middle; the card style of progress and error is pictured for the export only at 412x915 and 1280x800, so the change of place is judged there.
- With one page about 410 px stay empty between page and button. Not counted.
- Must survive a change: the title names the lecture; "Wähle mindestens eine Seite." stands directly above the button; the formats are explained in words of a student.
- Not measured in `metrics.json`: page share (`pageShare: null`), contrast values, axe, step counts. No score below rests on them.

## Five most important changes, export

1. **"Schließen" in the empty state**: remove it (× stays) and align the sentence to the left edge of the title. All viewports.
2. **Checkbox "1" with a single page**: remove it and show only the page. All viewports.
3. **Left edges in the sheet**: combine them into two, 16 for title, "Format", pages and button, 24 for what lies inside the format box; put the checkbox of "Alles exportieren" on the edge of the page checkboxes. All viewports.
4. **Message "Es läuft schon ein Export."**: show it in the normal text colour in place of the note about the Lesarten and make "PDF exportieren" inactive until then. Pictured at 412x915 and 1280x800.
5. **Toast "PDF gespeichert: …"**: add the place or an "Öffnen", as the import toast has, and show it where the progress card stood. All viewports.
