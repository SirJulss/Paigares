# Copy check (ui-ux-behaves:copy-check): Editor, loop 0 of the fresh round after a rework (short confirming round 13 December 2026, no polish loop).

Method: visible text, aria-labels and tooltips of the 11 states at 412x915 and 1280x800 in de-DE and en-GB, extracted from the rendered page (loop-0/text.txt); English shots in shots-en/.

## Stutter (same word in elements close together)

| Place | Text | Verdict |
| --- | --- | --- |
| Bar, medium and expanded | "Theoretische Informatik" and its aria-label "Theoretische Informatik, zurück" | One element; the accessible name starts with the visible text. No stutter. |
| ⋮ menu | "Seite in den Papierkorb" / "Vorlesung in den Papierkorb" (English "Move page to trash" / "Move lecture to trash") | Different kind first, now separated by Einstellungen… and a separator. No stutter. |
| Page indicator and toast | "Vorlesung 8, Seite 2 von 2" and "Seite 2 liegt im Papierkorb." | Two facts. No stutter. |
| Pen bar and popover | "Stift 1" with "Füller, Tinte"; heading "Stiftart" with values | Description and heading, not repeated labels. |
| Error | H1 "Die Vorlesung lässt sich nicht öffnen"; "Vorlesung" is only the screen's accessible name | Not visible twice. |

Other checks: German uses du, no OK, no Bitte, no exclamation marks; English matches the catalogue (The lecture can’t be opened, Your notes are safe on this device., Try again, Page 1 moved to trash.); shortcut text follows the language (Strg+0, Ctrl+0).

## Findings

None.
