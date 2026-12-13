# ui-review: Papierkorb, loop 3 (UXKIN unreachable, reviewed without it)
Hierarchy: H1 26 px, row name 16 px, meta and count 14 px; three sizes, three weights, one accent (Wiederherstellen). Quiet list in one frame, two controls in the header zone. Spacing on the 4 px grid, rows 72 dp on tablet and desktop. Dark theme keeps the same structure, no shadows. The phone confirm is a bottom sheet with the danger button above Abbrechen. States: loading, empty, error, confirm exist.
Findings
1. Phone row, 412 px: the meta wraps into three short lines ("Programmieren, wird / am 12. Januar 2027 / gelöscht") beside a wide Wiederherstellen, leaving a gap and a 90 px row. Readable (cosmetic).
2. Loading at 412 px does not predict the ready row: skeleton rows are about 73 px with no action placeholder, the ready row is 90 px (spec: same height and action column).
3. Only one row ever shows: list rhythm, the divider between rows, the plural count and a long name are not seen (demo data, outside this screen's files).
4. Dead space: on 800x1280 and 1280x800 the one row and the empty state fill the top fifth; this is the spec's left-aligned layout, not a defect.
