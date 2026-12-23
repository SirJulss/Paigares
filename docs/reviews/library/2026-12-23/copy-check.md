# Copy check: library (round 2)
Texts from `packages/i18n/messages/{de,en}.json` and the shots in `shots-B/library-*`. Rule: a content word of 4+ letters three times with each hit under four lines after the last. Count lines are the owner's decision, not checked.
Result now: 0 defects, 3 cosmetic open.

## First start (DE; EN in brackets)
```
Kurse (Courses) / Noch keine Kurse (No courses yet)
Lege für jede Vorlesungsreihe einen Kurs an. (Create a course for each lecture series.)
Deine Notizen werden auf diesem Gerät gespeichert. (Your notes are saved on this device.)
Kurs anlegen (Create course)
```
1. **cosmetic** "Kurs" in 4 of 5 lines (de.json:18, 370-376). Still as in round 1. Rewrite: body "Eine Vorlesungsreihe pro Kurs." EN "One lecture series per course." The heading keeps the term.
## Create form
`Kurse / Name des Kurses / Zum Beispiel Theoretische Informatik / Kurs anlegen / Abbrechen`
2. **cosmetic** "Kurs" 3 times in 4 lines (de.json:18, 159). Label "Name" is enough under the frame. The example no longer collides with a list row: it shows only when the list is empty (**fixed**, CourseCreateForm.svelte:97).
## Ready
`Theoretische Informatik / 8 Vorlesungen, zuletzt am 19.12.2026 / Webengineering / 3 Vorlesungen, ...`
3. **cosmetic** "Vorlesungen, zuletzt am" on all seven rows (de.json course_meta). List data, density only.
## Error, menu, drop
Error "Die Kurse ließen sich nicht laden / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen": clean (what, what is safe, one way). Menu "Kurs anlegen / Papierkorb / Einstellungen…": no stutter; the ellipsis on a page link is an interaction note (see ux-audit). Drop pill "PDF hier ablegen, dann Kurs wählen" (de.json:471): clean.
## Checked and fixed since round 1
Error line on Abbrechen: fixed. No DE/EN mismatch seen in the library keys.

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
