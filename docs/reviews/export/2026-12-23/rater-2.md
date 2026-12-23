Rubric ea3574be2877
Anchors: none (the owner chooses them later; anchor check skipped)

### export, 412x915
Zu viel auf dem Bildschirm? Nein: 2 to 4 context controls (limit 6), format and pages are content choices; the editor behind the sheet is not counted here
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none; metrics: Seitenanteil behind the sheet 93 %, no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✕ (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | closes the sheet; the only control at its top |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice; one line each says what comes out |
| Alles exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice with a mixed state; its box sits 4 px right of the page boxes below |
| Page boxes 1, 2, 3 | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Ja | with one page (export-ready) there is nothing to choose; taking the tick away only leads to an error |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | names format and number; full width at the bottom edge |
| Zuerst prüfen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only while readings are unchecked; the right place, directly above the button |
| Schließen (empty) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | does the same as ✕ about 160 px above it |
| Abbrechen (progress) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | beside the text, card stays low |
| ✕ (done, errors) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | puts the message away |
| Erneut versuchen / Als Handschrift-PDF exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | one way out per error |

- The sheet has four left edges: title and options at 16 px, "Format" at 18 px, page boxes and previews at 20 px, the box of Alles exportieren at 24 px. The two kinds of tick boxes stand below each other and miss by 4 px. (Gesamtwirkung)
- export-ready: a lecture with one page still gets a ticked box and a preview; the only thing one can do there is a mistake. (Minimalismus)
- export-empty: Schließen repeats ✕, and the text is centred while everything else in the sheet is left-aligned. (Minimalismus, Gesamtwirkung) On the phone a whole screen opens to say it.
- export-error-typeset: the sentence "Exportiere die Seiten als Handschrift-PDF." and the button "Als Handschrift-PDF exportieren" say the same. (Minimalismus)
- export-loading: the title reads "Exportieren" and changes to "Vorlesung 8 exportieren" when the pages arrive. (Gesamtwirkung)
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names the file, not where it lies, and offers no way to it; the import message has Öffnen. (Praktikabilität)
- export-running: PDF exportieren stays fully coloured under "Es läuft schon ein Export. Warte, bis er fertig ist."; note, error and button stack up in the footer. (Praktikabilität)
- export-progress starts with "Seite 0 von 3". (Praktikabilität)
- Has to survive: three previews per row, "Wähle mindestens eine Seite." in the footer next to the button it concerns.

### export, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 to 4 context controls (limit 6)
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none; metrics: Seitenanteil behind the sheet 95.6 %, no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✕ (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | closes the sheet; the only control at its top |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice; one line each says what comes out |
| Alles exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice with a mixed state; its box sits 4 px right of the page boxes below |
| Page boxes 1, 2, 3 | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Ja | with one page (export-ready) there is nothing to choose; taking the tick away only leads to an error |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | names format and number; in the footer of the sheet, always visible |
| Zuerst prüfen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only while readings are unchecked; the right place, directly above the button |
| Schließen (empty) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | does the same as ✕ about 160 px above it |
| Abbrechen (progress) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | beside the text, card stays low |
| ✕ (done, errors) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | puts the message away |
| Erneut versuchen / Als Handschrift-PDF exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | one way out per error |

- The sheet has four left edges: title and options at 16 px, "Format" at 18 px, page boxes and previews at 20 px, the box of Alles exportieren at 24 px. The two kinds of tick boxes stand below each other and miss by 4 px. (Gesamtwirkung)
- export-ready: a lecture with one page still gets a ticked box and a preview; the only thing one can do there is a mistake. (Minimalismus)
- Progress and errors stand at the bottom right, "PDF gespeichert" at the bottom centre: the eye waits in one place and the answer comes in another. (Gesamtwirkung) The export card itself is not pictured at this size; its place is read from pdf-import-progress, which uses the same card.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names the file, not where it lies, and offers no way to it; the import message has Öffnen. (Praktikabilität)
- The other states are not pictured at this size. metrics.json shows the same controls and type sizes there, so what concerns wording and controls counts here too: the second Schließen, the doubled sentence in export-error-typeset, the coloured button in export-running, "Seite 0 von 3".

### export, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 to 4 context controls (limit 6)
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none; metrics: Seitenanteil behind the sheet 93 %, no overflow, no console errors, smallest text 14 px, smallest target 40

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✕ (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | closes the sheet; the only control at its top |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice; one line each says what comes out |
| Alles exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice with a mixed state; its box sits 4 px right of the page boxes below |
| Page boxes 1, 2, 3 | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Ja | with one page (export-ready) there is nothing to choose; taking the tick away only leads to an error |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | names format and number; in the footer of the sheet, always visible |
| Zuerst prüfen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only while readings are unchecked; the right place, directly above the button |
| Schließen (empty) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | does the same as ✕ about 160 px above it |
| Abbrechen (progress) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | beside the text, card stays low |
| ✕ (done, errors) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | puts the message away |
| Erneut versuchen / Als Handschrift-PDF exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | one way out per error |

- The sheet has four left edges: title and options at 16 px, "Format" at 18 px, page boxes and previews at 20 px, the box of Alles exportieren at 24 px. The two kinds of tick boxes stand below each other and miss by 4 px. (Gesamtwirkung)
- export-ready: a lecture with one page still gets a ticked box and a preview; the only thing one can do there is a mistake. (Minimalismus)
- export-empty: Schließen repeats ✕, and the text is centred while everything else in the sheet is left-aligned. (Minimalismus, Gesamtwirkung)
- export-error-typeset: the sentence "Exportiere die Seiten als Handschrift-PDF." and the button "Als Handschrift-PDF exportieren" say the same. (Minimalismus)
- export-loading: the title reads "Exportieren" and changes to "Vorlesung 8 exportieren" when the pages arrive. (Gesamtwirkung)
- Progress and errors stand at the bottom right, "PDF gespeichert" at the bottom centre, the centres 430 px apart: the eye waits in one place and the answer comes in another. (Gesamtwirkung)
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names the file, not where it lies, and offers no way to it; the import message has Öffnen. (Praktikabilität)
- export-running: PDF exportieren stays fully coloured under "Es läuft schon ein Export. Warte, bis er fertig ist."; note, error and button stack up in the footer. (Praktikabilität) At this height the footer grows to 152 px and starts 5 px below the previews.
- export-progress starts with "Seite 0 von 3". (Praktikabilität)
- Gesamtwirkung has four findings here, one more than the scale names for an 8. It stays at 8 because none of them fails a check: the edges miss by 2 to 4 px, the other three concern single moments.

### export, r1
Zu viel auf dem Bildschirm? Nein: 2 to 4 context controls (limit 6)
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none; metrics: Seitenanteil behind the sheet 94.8 %, no overflow, no console errors, smallest text 14 px, smallest target 48

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ✕ (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | closes the sheet; the only control at its top |
| Lern-PDF, Handschrift-PDF, Bild (PNG), LaTeX-Projekt | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice; one line each says what comes out |
| Alles exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | content choice with a mixed state; its box sits 4 px right of the page boxes below |
| Page boxes 1, 2, 3 | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Ja | with one page (export-ready) there is nothing to choose; taking the tick away only leads to an error |
| PDF exportieren / 2 Bilder exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | names format and number; in the footer of the sheet, always visible |
| Zuerst prüfen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only while readings are unchecked; the right place, directly above the button |
| Schließen (empty) | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | does the same as ✕ about 160 px above it |
| Abbrechen (progress) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | beside the text, card stays low |
| ✕ (done, errors) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | puts the message away |
| Erneut versuchen / Als Handschrift-PDF exportieren | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | one way out per error |

- The sheet has four left edges: title and options at 16 px, "Format" at 18 px, page boxes and previews at 20 px, the box of Alles exportieren at 24 px. The two kinds of tick boxes stand below each other and miss by 4 px. (Gesamtwirkung)
- export-ready: a lecture with one page still gets a ticked box and a preview; the only thing one can do there is a mistake. (Minimalismus)
- Progress and errors stand at the bottom right, "PDF gespeichert" at the bottom centre, the centres about 750 px apart: the eye waits in one place and the answer comes in another. (Gesamtwirkung) The export card itself is not pictured at this size; its place is read from pdf-import-progress, which uses the same card.
- export-done: "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" names the file, not where it lies, and offers no way to it; the import message has Öffnen. (Praktikabilität)
- The other states are not pictured at this size. metrics.json shows the same controls and type sizes there, so what concerns wording and controls counts here too: the second Schließen, the doubled sentence in export-error-typeset, the coloured button in export-running, "Seite 0 von 3".
- The sheet takes a quarter of the width and leaves the page in view; the right size for a rare action.

## Five most important changes

1. Bring all left edges of the sheet to one line: "Format", Alles exportieren, page boxes and previews (all viewports).
2. export-done: add Öffnen to the message (or the folder), as the import message has it (all viewports).
3. One page: leave out the box, show the preview alone or nothing (all viewports).
4. export-empty: remove Schließen, keep ✕, align the text left (all viewports).
5. Show "PDF gespeichert" where the progress card stood, at the bottom right (800x1280, 1280x800, r1).
