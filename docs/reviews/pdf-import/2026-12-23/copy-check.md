# Copy check: pdf-import (round 2)
Texts from `packages/i18n/messages/{de,en}.json` and `shots-B/pdf-import-*`. Result now: 0 defects, 4 cosmetic open.

## Drop hints, chooser, progress, result
```
PDF hier ablegen: in Vorlesung 8 / neue Vorlesung / PDF hier ablegen, dann Kurs wählen
In welchen Kurs? / Folien_VL3.pdf, 36 Seiten / Theoretische Informatik ... / Abbrechen
Folien_VL3.pdf / Seite 7 von 12 / Abbrechen
12 Seiten eingefügt / Öffnen / Rückgängig
8 Seiten eingefügt / Die PDF enthält keinen Text. Die Suche findet darin nichts. / Öffnen / Rückgängig
Ein anderer Import läuft noch. / Versuche es gleich noch einmal.
```
No stutter. Busy text appears in the toast and the drop pill (**fixed** from round 1, where it never showed). The no-text toast now has a headline and one detail line, so the old second sentence no longer repeats "Vorlesung" and "Seiten".
## Errors
```
Die PDF ist zu groß. / Die PDF hat 600 MB, erlaubt sind 256 MB. / Teile die PDF in kleinere Dateien.
Die PDF ist mit einem Passwort geschützt. / Entferne den Schutz und importiere sie erneut.
Paigares kann diese PDF nicht lesen. / Öffne sie in einem PDF-Programm und speichere sie neu.
Das ist keine PDF. / Paigares importiert hier nur PDFs.
Paigares konnte die Seiten nicht speichern. Es wurde nichts hinzugefügt. / Gib Speicher frei und versuche es erneut.
Lege eine PDF nach der anderen ab.
```
1. **cosmetic** Too-large: "PDF" four times, "Die PDF" opens three lines (de.json:242-245). After: "Zu groß: 600 MB / Erlaubt sind 256 MB. Teile die Datei in kleinere." EN "Too large: 600 MB / The limit is 256 MB. Split it into smaller files."
2. **cosmetic** "Das ist keine PDF. / … nur PDFs." says it twice (de.json:238-239). After: "Das ist keine PDF. / Nur PDFs lassen sich importieren."
3. **cosmetic** "Lege eine PDF nach der anderen ab." has no what-happened or what-is-safe (de.json:236). After: "Es wurde nichts importiert. / Lege die PDFs einzeln ab." EN "Nothing was imported. / Drop the PDFs one at a time."
4. **cosmetic** Encrypted and unreadable cards do not say that nothing was added (de.json:232-233, 246-247); only the save error does.
Doc drift on the size limit (512 vs 256 MB): **fixed** (docs/screens/pdf-import.md:76, 240).

## After this report

Changed after these reports: the choice of the course is a modal dialog over a dimmed list, the drop frame has a second line in the background colour (its contrast in the light theme was 1.25:1), the cards have Abbrechen beside their text, an error that only another file solves offers "PDF wählen…", and the result names the lecture.
