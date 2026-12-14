# ux-audit: Papierkorb, loop 3 (uncalibrated)
Pattern: List with E3 (count line, no pagination below 50 rows). Matches .ux-profile.md and docs/screens/trash.md.
Passes: semantic tokens only; 2 controls at rest (budget 8 compact, 12 medium and expanded); targets 48 px touch, 40 px mouse; no overflow, no console errors; 40 shots, 0 caps; every metric equal to loop 2; header menu and row menu share one right edge; confirm is a bottom sheet below 600 px with Abbrechen lowest; axe clean in 16 states; behave-audit clean; focus returns to the opener after Esc and Abbrechen and to the heading after the last purge.
Findings
1. spec/states: Ready is specified as a lecture plus a trashed page ("Seite 4, Vorlesung 3", count "3 Einträge"); ?mock=demo holds only "Vorlesung 8" ("1 Eintrag"). Mixed kinds, the page name format and the plural count are never rendered. Open since loop 0, mock data is outside this screen's files.
2. loaders: the skeleton rows have no action column and are about 73 px tall; at 412 px the ready row is 90 px (meta on three lines). The spec says the skeleton has the ready rows' height and action column "so the list does not move"; at 412 it does.
3. states not captured: header menu open, row menu open, the restore toast with Rückgängig, a list near 50 rows, a long course name. Their layout is unverified by shots.
4. typography (cosmetic): the slashed zero of the UI font reads as a different face inside "2027" and "30 Tage".
