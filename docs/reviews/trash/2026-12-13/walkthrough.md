# walkthrough: Papierkorb, loop 3 (uncalibrated)
Flows the screen touches (Playwright, chromium, all pass; e2e 14 of 14; flow script on 412 and 1280, de and en):
A. Restore (newcomer: "I trashed a lecture by mistake"). Library menu to Papierkorb (flows.spec, keyboard, pen and touch variants pass) > see "Vorlesung 8" with the day it goes > Wiederherstellen (1 tap) > row goes, toast "„Vorlesung 8“ ist wiederhergestellt." with Rückgängig, list shows "Der Papierkorb ist leer" and the 30-day rule. Steps: 1 after arrival. Clear.
B. Delete one for good. Row ⋮ (named "Mehr zu „Vorlesung 8“") > Endgültig löschen > dialog names the item, says it cannot be undone, Abbrechen focused > danger button. Steps: 3. Esc and Abbrechen return focus to the row ⋮.
C. Empty the trash. Header ⋮ "Mehr zum Papierkorb" > Papierkorb leeren > dialog "1 Eintrag endgültig löschen?" > confirm. Steps: 3. The dialog names the count, not the items.
D. Leave. Zurück, Alt+←.
Findings
1. Flow C: the dialog says how many items, never which; with three items from different courses the owner cannot see what goes. Spec text fixes this wording ("3 Einträge endgültig löschen?"), so it follows the spec.
2. Flow A: after Wiederherstellen the toast is the only sign where the lecture went; it does not say which course (no link to it). Spec does not require it.
3. Not covered by any shot: the toast and both menus open (see ux-audit 3).
Neither 1 nor 2 is a defect against the spec; listed for the record, not counted as findings.
