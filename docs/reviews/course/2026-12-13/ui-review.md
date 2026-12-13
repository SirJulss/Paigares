# ui-review: Kurs, loop 3 (uncalibrated; UXKIN unreachable, reviewed without it)
Looked at 48 shots (412, 800, 1280, R1; light and dark), English shots and the loading state. Exceptions E1 to E3 applied.

What the screen does: header with ‹, name, one primary button and ⋮; a meta line on the H1's left edge; one framed list of 72 px rows with date and pages; the paper popover and the menu are small and anchored; the toast is at the bottom; the empty state is one short frame; the error state has a heading, one sentence and two buttons. Hierarchy is clear at every width, spacing sits on the grid, the frame radius is consistent, dark theme keeps depth through borders, no shadows in dark.

Findings
1. Rename box on medium and expanded: the field's hit area is 32 px inside a 40 to 48 px outlined box; only the inner 32 px takes input (measured). Looks like a full-height field and acts shorter.
2. Esc in the rename field saves instead of cancelling (AC3).
3. Rückgängig after trashing the course does not restore it (AC5); Ctrl+Z in the Paper popover does nothing (AC4).
4. Loading state: Mitschreiben and ⋮ look live over a skeleton of the header and rows; the page shows an action for a course it does not know yet.
5. English dates are day first (06/12/2026), against the spec's month first.
6. Cosmetic: slashed zero in row dates makes the second line look like a code label.
7. Cosmetic: at 1280 the meta line and the list sit in a 776 px column centred in a 1280 px page; the title starts 40 px right of the list edge (after ‹). Consistent with the Detail pattern and the library, not a defect against the spec; noted only because rater 1 raised it in loop 2. Not counted.
