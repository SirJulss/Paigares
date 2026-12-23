# Walkthrough: latex-panel core flows (second loop)
User: student after a formula, laptop or R1 tablet (latex-panel.md "Job"). Basis: shots and code, no live run.

## A Open the Reinschrift
Σ in the bar (expanded) or in ⋮ (phone). Panel slides in beside the page (latex-panel-ready-1280x800 sizes) or as a sheet (412) or bottom pane (800x1280). On the phone the focus moves into the sheet. Pass 4/4.

## B Check an uncertain reading
1 "7 Lesarten prüfen" in the header (latex-panel-ready-412x915-paigares-light). Notice yes.
2 List: readings with "Seiten 1, 2  3x" above equal ones, header "Lesarten prüfen  7 offen" with a back button (latex-panel-check-412x915-paigares-light). Connect yes now: place and count.
3 Tap a row: the block opens with the handwriting crop, "Stimmt so", the labelled group "Andere Lesarten" and "LaTeX bearbeiten" / "Lesen als…" (latex-panel-block-412x915-paigares-light).
4 "Stimmt so" or an alternative: the entry goes, "Lesart korrigiert." shows with a check mark, count drops to "4 offen" (latex-panel-check-decided-412x915-paigares-light); at zero "Nichts mehr zu prüfen."
Pass 4/4. Remaining doubt: "Stimmt so" reads as a verdict, not an action, and "Lesart" is jargon.

## C Correct a reading by editing the LaTeX
1 "LaTeX bearbeiten": field with focus, live preview (latex-panel-edit-1280x800-paigares-light). Pass.
2 Break a formula: the message appears while typing, red outline, role alert (latex-panel-edit-error-412x915-paigares-light). Notice yes. The message does not say that the old reading is kept; an empty band sits between message and buttons.
3 Fix it: error clears, preview shows, Übernehmen or Enter saves. The offer "Auch die 2 gleichen Lesarten im Kurs korrigieren" follows (latex-panel-same-fix-412x915-paigares-light); it is a tinted bar, not clearly a button. Progress: text "Lesart korrigiert." Pass with notes; the undo is only Ctrl+Z on a phone.
Result 3/4 clean.

## D Load the model when none is there
1 The status row says "Zum Lesen braucht dieses Gerät ein Modell." with "Modell laden (1,6 GB)" (latex-panel-model-412x915-paigares-light). Right thing yes, notice yes, connect yes, no terminal. Pass.
2 Download fails: "Das Modell ließ sich nicht fertig laden … lade es weiter" with "Erneut versuchen" (latex-panel-model-fail-412x915-paigares-light). Pass.
3 Core cannot download: text asks for a terminal command plus `--data` and the folder, with "Befehl kopieren" (latex-panel-model-command-412x915-paigares-light). The folder is unknown. Fail at "connect". **defect**
4 Nobody reads: "Kein Gerät liest deine Handschrift gerade. Die Blöcke warten." with "Einstellungen öffnen", which lands on "Handschrift lesen" (latex-panel-no-reader-412x915-paigares-light). Pass. The same text appears when the student chose "Aus" in Settings: wrong cause (see copy-check).

## Summary
About 17 of 19 steps clean (first loop 12 of 22). Failed: the data folder, and the unnamed cause when reading is switched off.

## Acceptance criteria
1. Settings or the model row shows the data folder, or the command contains the real path.
2. A parse error says that the old reading stays until the fix is saved.
3. The copy for state "off" says whether the student or the device switched reading off.
Confirm with students on a tablet, not with this review.

## After this report

Changed after these reports: an entry for several places shows the ink of each of them, a decided entry closes and the next one opens, the chosen reading leaves "Andere Lesarten", the offer to fix the same reading elsewhere is a button under "Lesart korrigiert.", the red line of the field is gone, and "Lesen als…" has one tick.
