# copy-check: editor (fresh round, loop 1)
Build: current tree (the polish round 1 changes included), dist built to the scratchpad, 13 December 2026. 96 shots in loop-1/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors, no metric different from loop 0 (cmp.mjs: no DIFF line). Rendered text, aria-labels and tooltips of all 12 states at 412 and 1280, German (de-DE) and English (en-GB), collected from the dist build (loop-1/text.txt; English shots in loop-1/shots-en). The collected text is identical to loop 0, so the polish round changed no copy. Checked against the spec's copy table, packages/i18n/glossary.json and the profile voice.

Stutter check: none that reads as a stutter.
- "Seite 2 von 2" (indicator) next to the toast "Seite 2 liegt im Papierkorb.": the toast names the page it acted on, the indicator names the position; acceptable.
- "Farbe Tinte" in the pen popover next to the summary "Füller, Tinte": Tinte is the glossary's name of the default colour. English "Colour Ink" and "Fountain pen, ink" likewise.
- Toast Rückgängig and the bar's Rückgängig name the same action (Ctrl+Z reverses the trash too).
- "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" in one menu: parallel on purpose, they name different objects.

Parity: every German string has its English counterpart; sentence case in both; buttons name the action (Erneut versuchen / Try again, Seite in den Papierkorb / Move page to trash); no "OK", no "Bitte", no exclamation marks, no middle dots; "du" form; typographic apostrophe in "can’t"; shortcuts follow the language (Strg+Z, Ctrl+Z). No "Termin"; the kind is named ("Vorlesung 8", "Lecture 8").

Findings
1. Spec drift (cosmetic): the copy table says pen_summary is "Fountain pen, Ink"; the build shows "Fountain pen, ink". The same line as ux-audit finding 1; one fix (the spec) closes both.
