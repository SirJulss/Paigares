# copy-check: Einstellungen, loop 1 (13 December 2026)

Rendered German (loop-1/shots, loop-1/extra/full-*) and English (loop-1/shots-en, loop-1/extra/full-412-en-GB-light.png). Looked for the same word repeated in elements close together.

## German
- Section headings Darstellung, Sprache, Schreiben; group labels Stifte, Gesten; field labels Helles Thema, Dunkles Thema; pen rows "Stift 1, Füller, Tinte" and so on. "Stift" repeats only in the pen name (Stift 1 to 4) and the group "Stifte"; the summary under each name says the type, not "Stift". Acceptable.
- Hand label "Schreibhand" (Rechts, Links), finger "Mit dem Finger schreiben" (Automatisch, Immer): "schreiben" appears in the heading "Schreiben" and the label, two sections apart; no stutter in one element.
- Buttons and options name the choice, no "OK".
- The rendered second gesture label is "Radierende und Seitentaste radieren" (radier twice in one line). The source `gesture_barrel` in `packages/i18n/messages/de.json` was already changed to "Stift umdrehen oder Seitentaste drücken radiert" (polish 1, item 9), but the generated Paraglide output `packages/i18n/paraglide/messages/gesture_barrel.js` still holds the old German string (compiled 18:27, de.json saved 19:47), and beauty-shots builds only `@paigares/ui`, so the shots show the old text. It is the only one of the compiled German strings that differs from the source. A rebuild of `@paigares/i18n` (`pnpm --filter @paigares/i18n run build`) refreshes it; I did not run it, because the generated folder is outside my paths and other rounds read it at the same time.

## English
- "Pens / Pen 1 / Fountain pen, ink" and "Pen type" repeat "pen" in close elements; "Pen 1" is the registry label shared with the editor and "Fountain pen" is the glossary tool name. Accepted in polish 1, unchanged.
- "Eraser end and barrel button erase" (erase appears as noun-adjacent verb, "Eraser ... erase"); reads as one phrase, a mild repeat of the stem, not a stutter by the skill's definition (same word).
- "Writing" heading with "Writing hand" label two lines apart on the phone shot: same word in close elements. Mild; the German pair (Schreiben, Schreibhand) is the same.
- Hints are full sentences, sentence case throughout.

## Findings
1. German gesture label shown with the stutter "Radierende ... radieren" in the shots (not cosmetic for the raters, because they rate the shots; the source is already correct and a rebuild of the i18n package removes it).
2. "Writing" over "Writing hand" and "Pens" over "Pen 1" repeat a word within a few lines in English (cosmetic, shared glossary and registry names).
