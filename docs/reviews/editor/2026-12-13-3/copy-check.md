# Copy check (ui-ux-behaves:copy-check): Editor, loop 0 of the confirming round

Method: all visible text, aria-labels and tooltips of the 11 states, extracted from the rendered page at 412x915 and 1280x800 in German (de-DE) and English (en-GB); English shots in `shots-en/`. The extraction is `text.txt` in the loop folder.

## Stutter (the same word in elements close together)

| Place | Text | Verdict |
| --- | --- | --- |
| Bar, medium and expanded | "Theoretische Informatik" (visible) and "Theoretische Informatik, zurück" (aria-label of the same button) | One element, WCAG 2.5.3 name starts with the visible text. No stutter. |
| ⋮ menu | "Seite in den Papierkorb", "Vorlesung in den Papierkorb" | The repeated word names the target; the kind (Seite, Vorlesung) is first, so the entries differ at the start. No stutter. |
| Page indicator and toast together | "Vorlesung 8, Seite 2 von 2" and "Seite 2 liegt im Papierkorb." | Two different facts (position, change). No stutter. |
| Pen bar | "Stift 1" ... "Stift 4" with "Füller, Tinte" and so on | Description, not repeated label. |
| Pen popover | heading "Stiftart" and the option "Füller", "Kugelschreiber" ... | Heading and values, no repeat. |
| Error | "Die Vorlesung lässt sich nicht öffnen" and the back button named "Vorlesung" (accessible name of the screen) | Screen name only, not visible twice. |
| English | "Theoretical Computer Science, back"; "Move page to trash", "Move lecture to trash"; "Page 2 moved to trash." | No stutter. |

## Other copy checks against the spec and the profile

- German uses "du" ("Deine Notizen sind auf diesem Gerät sicher."), no "OK", no "Bitte", no exclamation marks, no middle dots, sentence case. English matches the catalogue keys of the spec table (`editor_error_title`: "The lecture can’t be opened", `editor_blank_page`: "Blank page", `trash_page_moved`).
- "Vorlesung 8" and "Lecture 8" name the kind; no "Termin".
- Buttons name the action: Erneut versuchen / Try again, Rückgängig / Undo.
- The shortcut text follows the platform language (Strg+Z, Strg+, in German; Ctrl+Z in English).
- Eraser popover: "Radierart" with "Ganze Striche" and "Genau"; English "Eraser type" with "Whole strokes" and "Precisely". Matches the spec.

## Findings

None.
