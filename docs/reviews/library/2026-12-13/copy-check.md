# copy-check, Bibliothek, loop 3 (uncalibrated; German shots in shots/, English in shots-en/)

Text rendered (de): Kurse / 7 Kurse / course names / "8 Vorlesungen, zuletzt am 06.12.2026" / Noch keine Kurse / Lege für jede Vorlesungsreihe einen Kurs an. Die Notizen bleiben auf diesem Gerät. / Kurs anlegen / Name des Kurses / Zum Beispiel Theoretische Informatik / Abbrechen / Gib dem Kurs einen Namen. / Die Kurse ließen sich nicht laden / Deine Notizen sind auf diesem Gerät sicher. / Erneut versuchen / menu: Kurs anlegen, Papierkorb, Einstellungen… Strg+,
English: Courses / 7 courses / "8 lectures, last changed 06/12/2026" / No courses yet / Create a course for each lecture series. Your notes stay on this device. / Create course / Course name / For example, Linear Algebra / Cancel / Give the course a name. / The courses could not be loaded / Your notes are safe on this device. / Try again.

Stutter (the same word in elements close together):
- Ready, de: H1 "Kurse" directly above the count line "7 Kurse"; en: "Courses" / "7 courses". The count line is required by E3 and acceptance criterion 1.
- Empty, de: H1 "Kurse", title "Noch keine Kurse", body "einen Kurs an", button "Kurs anlegen" (four hits within one screen height); en: "Courses", "No courses yet", "Create a course", "Create course".
- Create form, de: "Kurs anlegen" in the button after the sentence "einen Kurs an", then "Name des Kurses".
- Error, de: H1 "Kurse" and heading "Die Kurse ließen sich nicht laden" (the heading says what failed, so it stays).

Other checks: buttons name the action (no OK), no middle dots, no "Bitte", no exclamation marks, "du" form, glossary terms used, the error says what happened, what is safe and one way out. German and English differ in the retry label ("Erneut versuchen", "Try again"), both verbs. English date "06/12/2026" is day first and ambiguous to US readers; the spec example does not settle the order (not counted).

Findings: the stutter in the ready and empty states (cosmetic; unchanged since loop 2).
