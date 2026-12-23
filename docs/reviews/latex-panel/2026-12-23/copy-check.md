# Copy check: latex-panel (rendered German and English, second loop)
German from shots (latex-panel-check, -block, -edit-error, -same-fix, -model*, -no-reader at 412x915 light); English from `en.json`.
Order, check state: Reinschrift / Lesarten prüfen, 7 offen / Seiten 1, 2  3x / formula / Stimmt so / Andere Lesarten / LaTeX bearbeiten / Lesen als… / Lesart korrigiert. Model row: Zum Lesen braucht dieses Gerät ein Modell. / Modell laden (1,6 GB).

## Stutter test
"Lesart" in one view (latex-panel-check-decided-412x915-paigares-light): "Lesarten prüfen", "Andere Lesarten", "3 Lesarten korrigiert.", plus "Auch die 2 gleichen Lesarten im Kurs korrigieren" when the offer shows: 4 times in 6 lines. **cosmetic**, a real stutter. "Blöcke/Block" now twice, "Reinschrift" twice (heading, bar button).

## First loop, rechecked
- "Übernehmen" for both accept and save: **fixed**; accept is "Stimmt so" (de.json:12), save keeps "Übernehmen". "Stimmt so" is a verdict phrase and in German also means "keep the change" when tipping; a verb would be clearer (open, cosmetic).
- "Lesart" jargon, "Lesen als…": **open** (de.json:99, 82).
- "Auch die 2 gleichen Lesarten im Kurs korrigieren": **open** (de.json:523-524), still long, "im Kurs" on a lecture screen.
- Model row with "Gerät"/"Terminal"/placeholder: **mostly fixed**; the main row is now a button; the manual text still says "Lade es im Terminal mit diesem Befehl und gib dahinter mit --data den Ordner von Paigares an" (de.json:689) and names no folder: **defect** (see ux-audit 1).
- "Kein Gerät liest deine Handschrift gerade. Die Blöcke warten." (de.json:691): **open**, and now wrong when the student set "Aus": Settings says "Deine Handschrift wird nicht gelesen." (de.json:500). Both come from the same state `off` (mock.ts:1350). **cosmetic**
- Ellipsis spacing "Wird gelesen …" vs "Lesen als…": **open** (de.json:505).
- Error "In Zeile 1 fehlt eine schließende Klammer.": **open**, no safe state, no way out (latex-panel-edit-error-412x915-paigares-light).

## Findings
1. **defect** Folder missing for `--data` (de.json:689).
2. **cosmetic** "Lesart" repeated four times per view; use "Lesart" only for the alternatives and "prüfen"/"korrigieren" elsewhere, or "Formel" for math blocks.
3. **cosmetic** "Auch die 2 gleichen Lesarten im Kurs korrigieren" becomes "2 gleiche Stellen im Kurs ebenfalls korrigieren".
4. **cosmetic** "Kein Gerät liest …" for the choice "Aus": "Das Lesen ist aus. Die Blöcke warten." with the button "Einstellungen öffnen".
5. **cosmetic** Parse error: add "Die alte Lesart bleibt, bis du speicherst."
6. **cosmetic** "Stimmt so": "Bestätigen".
7. **cosmetic** Ellipsis spacing.
English: "Check 7 readings", "Also fix the 2 identical readings in this course": consistent with the German pattern; "reading" as noun is as vague as "Lesart".
No exclamation marks, "Bitte", "OK" or "wir": pass.

Before and after: "Auch die 2 gleichen Lesarten im Kurs korrigieren" becomes "2 gleiche Stellen im Kurs ebenfalls korrigieren".
Open: 1 defect, 6 cosmetic.

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
