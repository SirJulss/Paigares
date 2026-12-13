# copy-check: Kurs, loop 3 (uncalibrated)
Rendered German (shots) and English (shots-en) text of ready, menu, rename, paper, empty, error, plus the toast.

Stutter scan (same word in close elements):
- Ready: "Theoretische Informatik" / "8 Vorlesungen, Kariert 5 mm, A4" / rows "Vorlesung 8": "Vorlesungen" and "Vorlesung 8" are the count and the kind; no hidden list heading is visible. No stutter.
- Empty: "Noch keine Vorlesung" and "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite." next to the button "Mitschreiben": the verb repeats once in body text and button; it names what the button does, so it is understandable. The meta line no longer says "0 Vorlesungen" (fixed in polish 3).
- Error: heading "Der Kurs lässt sich nicht öffnen", body "Deine Notizen sind auf diesem Gerät sicher.", buttons "Erneut versuchen", "Zurück". No repeated word.
- Toast: "Vorlesung 1 liegt im Papierkorb." and "„Theoretische Informatik“ liegt im Papierkorb." with Rückgängig. No stutter.
- English: "8 lectures, Grid 5 mm, A4" / "Lecture 8" / "06/12/2026, 1 page"; empty "No lectures yet"; error "The course can’t be opened"; "Take notes" matches the spec.

Findings
1. English dates are day first for both en-GB and en-US ("06/12/2026"); the spec's English copy is "12/15/2026" (month first). Ambiguous for US readers (6 December reads as 12 June).
2. Cosmetic: the slashed zero in German and English row dates makes "2026" and "06" read like a technical label next to the proportional title; open since polish 2 (font limit, owner decision).
Voice check against .ux-profile.md: du, no "Bitte", no exclamation marks, buttons name the action, no middle dots, "Vorlesung 9" never "Termin". Pass.
