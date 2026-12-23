# Walkthrough: export (round 2)
Group (assumption): a student before an exam who wants a printable PDF. Built UI with the mock. Shots `shots-B/`.

## Flow A: lecture as Lern-PDF
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 Editor ⋮ then "Exportieren…" | yes | yes | yes | yes | |
| 2 Sheet "Vorlesung 8 exportieren", Lern-PDF preselected, all pages ticked | yes | yes | yes | yes | `export-ready-*`, focus on the format |
| 3 "PDF exportieren" | yes | yes | yes | yes | save dialog, then card |
| 4 Card "Seite 0 von 3", bar, Abbrechen | yes | yes | yes | partly | starts at 0 (**cosmetic**) |
| 5 Toast "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" | yes | yes | yes | yes | name repeated, no way to open the file (**cosmetic**) |
Passed 4 of 5 fully.

## Flow B: single pages as PNG
Pick "Bild (PNG)": the button changes to "N Bilder exportieren" (`export-png-mixed-*`), "Alles exportieren" shows the mixed state "2 von 3 Seiten", thumbnails toggle with click, Shift extends, arrows move. Nothing ticked: press shows "Wähle mindestens eine Seite." (`export-none-*`) and the button stays enabled. Passed 4 of 4.

## Flow C: export while readings are unchecked
Note at the foot: "7 Lesarten sind ungeprüft und erscheinen als Handschrift." with "Zuerst prüfen" (`export-unchecked-*`). Right and noticed; the word "Lesarten" is internal (**cosmetic**), and on the phone the note and link cost two rows so the grid shows one row (**cosmetic**). The export itself is not blocked; unchecked text goes out as handwriting. Passed 3 of 4 (connect).

## Flow D: failures and a second export
Write error: "Die Datei ließ sich nicht speichern. / Deine Notizen sind unverändert. …" with Erneut versuchen; typeset error offers "Als Handschrift-PDF exportieren" (the line above repeats it, **cosmetic**). A second export while one runs now answers "Es läuft schon ein Export. Warte, bis er fertig ist." (`export-running-*`): round 1 defect **fixed**. Esc closes failure cards.

## Round 1 acceptance criteria
1 running message: **met**. 2 the unchecked note explains the word: **not met**. 3 Esc closes the failed card: **met** (focus return to the previous place not seen without a live run).
Defects 0, cosmetic 4. A test with real users should confirm.

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
