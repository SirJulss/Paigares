# Copy check: course (round 2)
Texts from `packages/i18n/messages/{de,en}.json` and `shots-B/course-*`. Result now: 0 defects, 3 cosmetic open.

## Ready
```
Theoretische Informatik / 8 Vorlesungen
Vorlesung 8 / 13.12.2026, 3 Seiten / Seite 2 / Seite 3
Vorlesung 7 / 06.12.2026, 5 Seiten / ... / Mitschreiben (today: Weiterschreiben)
```
The meta line is now the count only; the paper moved to ⋮ (**fixed**, round 1 "mixes counting and paper"). "Vorlesung" and "Seite" repeat as record names: no change needed.
## Menu
`PDF importieren… / Neue Vorlesung (today) / Umbenennen / Papier… / Kurs in den Papierkorb`
1. **cosmetic** "Papier…" and "Papierkorb" in adjacent rows (de.json:19, 22). After: "Papierart…" (EN "Paper…" has no clash).
## Rename
`Name des Kurses (label) / Enter speichert, Esc bricht ab. (keyboard only) / Gib dem Kurs einen Namen.` Clean.
## Empty
`Noch keine Vorlesung / Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite. / Mitschreiben`
2. **cosmetic** "Mitschreiben" twice and "Vorlesung" twice in three lines (de.json:90, 142-143). After body: "Die erste Seite öffnet sich sofort." EN "No lectures yet / The first page opens at once. / Take notes".
## Button
3. **cosmetic** "Mitschreiben" creates a lecture but does not say so; the empty text is the only place that does. Acceptable once "Weiterschreiben" covers the repeat; kept as a note.
## Toasts and errors
"Vorlesung 1 liegt im Papierkorb. Rückgängig" (`course-empty-*`) and "Der Kurs lässt sich nicht öffnen / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen" read cleanly. Rename errors: "Gib dem Kurs einen Namen." fine.

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
