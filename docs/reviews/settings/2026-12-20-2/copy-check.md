# Copy check: settings (German and English)

Rendered text in screen order from `settings-ready-r1`, `settings-pen-r1`, `settings-ready-412x915` (light), shown as DE / EN.

## Text in order
Einstellungen / Settings; Darstellung / Appearance; System, Hell, Dunkel; Helles Thema; Sprache; System, Deutsch, English; "Paigares lädt neu, sobald du die Sprache wechselst."; Schreiben / Writing; Stift und Textmarker / Pen and highlighter; Stift (Füller, Tinte) / Pen (Fountain pen, Ink); Stiftart; Füller, Kugelschreiber, Bleistift; "Der Füller reagiert auf Druck."; Farbe; Breite 0,5 mm; Textmarker (Gelb); Gesten; "Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt"; "Stift umdrehen oder Seitentaste drücken radiert"; Schreibhand; Rechts, Links; "Die Auswahlleiste erscheint auf der Seite der freien Hand."; Mit dem Finger schreiben; Automatisch, Immer.

## Findings
1. COSMETIC: "Stift" stutters. It appears in "Stift und Textmarker", the row "Stift", "Stiftart" and "Stift umdrehen oder ..." within about 14 lines, three of them within 5 lines. EN: "Pen and highlighter", "Pen", "Pen type", "Flip the pen". Before: group "Stift und Textmarker" > row "Stift" > "Stiftart". After: group "Schreibwerkzeuge" (EN "Tools") > rows "Stift", "Textmarker" > "Art" (EN "Type"). Source `settings_pens`, `pen_type`.
2. COSMETIC: "Schreiben" stutters with "Schreibhand" and "Mit dem Finger schreiben" (three times within 10 lines; EN "Writing", "Writing hand", "Write with finger"). Fix: keep the section name, shorten the groups: "Hand" and "Finger". Keys `settings_writing`, `settings_hand`, `settings_finger`.
3. COSMETIC: "Füller, Tinte" repeats the tool: the pen type "Füller" is also in the aria summary; "Tinte" is not a colour. After: "Füller, Schwarz" (EN "Fountain pen, black").
4. COSMETIC: "System" is the first choice in two controls (Darstellung, Sprache) with different meaning; fine, noted only.

## After the rewrite
With the group "Schreibwerkzeuge", rows "Stift" / "Textmarker", "Art", and the shorter hand and finger names, "Stift" appears twice and "Schreib-" once within 14 lines: no stutter.
Note: the "Stift umdrehen" gesture speaks of the physical pen and the rows of the tool; the two meanings share one word.

Counts: defects 0, cosmetic 4.
