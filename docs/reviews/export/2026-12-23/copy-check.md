# Copy check: export (round 2)
Texts from `packages/i18n/messages/{de,en}.json` and `shots-B/export-*`. "Alles exportieren" is the owner's name, not checked. Result now: 0 defects, 5 cosmetic open.

## Sheet
```
Vorlesung 8 exportieren / Format
Lern-PDF / Reinschrift mit Gliederung.
Handschrift-PDF / Deine Tinte auf dem Papier, Folien darunter.
Bild (PNG) / Eine Bilddatei pro Seite.
LaTeX-Projekt / ZIP mit LaTeX-Dateien für Overleaf.
Alles exportieren / 3 von 3 Seiten
7 Lesarten sind ungeprüft und erscheinen als Handschrift. / Zuerst prüfen
PDF exportieren
```
Round 1's repeated sentence in hint and note is **fixed** (de.json:287).
1. **cosmetic** "exportieren" in title, checkbox, button (de.json:258, 288). Title could be "Vorlesung 8"; kept because the title names the dialog.
2. **cosmetic** "Lesarten" jargon (de.json export_unchecked). After: "7 erkannte Textstellen sind noch nicht bestätigt." EN "7 recognised passages are not confirmed yet."
3. **cosmetic** Bild / Bilddatei / Bilder for one thing (de.json:282-283, action_export_png). After hint: "Ein Bild pro Seite."
## Errors
```
Die Datei ließ sich nicht speichern. / Deine Notizen sind unverändert. Wähle einen anderen Ordner oder gib Speicher frei. / Erneut versuchen
Das Lern-PDF ließ sich nicht erstellen. / Exportiere die Seiten als Handschrift-PDF. / Als Handschrift-PDF exportieren
```
4. **cosmetic** Second card: "PDF" three times, "Handschrift-PDF" in way line and button (de.json:206-208, 33). After: drop the way line or write "Die Handschrift lässt sich noch exportieren."
## Progress, toast, empty, running
"Vorlesung 8 exportieren / Seite 0 von 3 / Abbrechen": clean. "Es läuft schon ein Export. Warte, bis er fertig ist.": plain, shows now (**fixed**).
5. **cosmetic** Toast "PDF gespeichert: Digitaltechnik, Vorlesung 5.pdf" repeats what the user chose (de.json:577).
Empty: "In Vorlesung 9 steht noch nichts. Schreib zuerst etwas, dann kannst du sie exportieren." with Schließen: clean. EN keeps one term per concept; the two languages differ for the select-all name by the owner's choice.

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
