# ui-review: Einstellungen, loop 1 (13 December 2026)

Without UXKIN (unreachable). Looked at the shots in loop-1/shots (412x915, 800x1280, 1280x800, R1; light and dark; ready, pen, loading, error) and the full-page shots in loop-1/extra. Exceptions E7 and E8 of `.ux-profile.md` applied (dots and swatches bright in dark; slashed zero is not a finding).

## Good
- One clear column; sections read in order; group labels and spacing are even; the pen editor opens in place, in two columns where there is room, and both columns end together (800x1280, 1280x800, R1).
- The theme swatch sits inside the field as its icon; Paigares Hell stays a small chip in dark.
- Loading is shaped like the page; the error state is one sentence and one button.
- Dark mode keeps contrast; the switches' right edge lines up with the Stifte card and the theme fields.

## Findings
1. The loading skeleton always draws two theme-field blocks (the System layout). The ready page under Hell or Dunkel has one, so everything below moves up by about 56 px when the data arrives (shots settings-loading-1280x800 against settings-ready-1280x800). Transient and nothing is clickable at that time. Cosmetic.
2. "Gesten" is a group label at the same size as the switch texts under it (16 px, a heavier weight only), and the Stifte card above has a box; on the phone the group reads less as a heading than "Stifte". By design (type-label, spec), but the grouping is weak. Cosmetic.
3. At 412 the first gesture label wraps to two lines in German and English with the switch centred against both lines; the second label is one line, so the two rows are different heights. Cosmetic.
4. The first phone screen ends mid-"Gesten" in the Hell and Dunkel modes; the two theme fields in System push it lower. That is the nature of a long form, not a defect.

No finding on hierarchy, contrast or consistency that changes how the screen is used.
