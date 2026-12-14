# accessibility-review: Papierkorb, loop 3 (WCAG 2.2 AA, AAA target size on touch)
Evidence: axe (wcag2a, wcag2aa, wcag21aa, wcag22aa, best-practice) on ready, empty, error and confirm, 412x915 and 1280x800, light and dark: 0 violations in all 16 (axe.txt). e2e axe (library) passes in both schemes. Contrast gate is the build's. Smallest target 48 px, smallest font 14 px, no overflow at 360, 412, 800, 1280.
Keyboard and focus: Tab order Zurück, header menu, row Wiederherstellen, row menu. Row menu has a real tooltip on focus ("Mehr zu „Vorlesung 8“"). Dialog is an alertdialog with Abbrechen focused; Esc and Abbrechen return focus to the opener; after the last purge focus goes to the heading. Accessible names verb-first with the item ("„Vorlesung 8“ wiederherstellen"). Toast announced politely with an action.
Findings
1. Not verified: focus return after the toast's Rückgängig, and screen reader order of the toast, are not covered by any check here.
2. Not verified: the open header and row menus were not run through axe on their own (axe ran on the confirm dialog, not the menus).
