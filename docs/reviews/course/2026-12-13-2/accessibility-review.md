# Accessibility review, Kurs, loop 3 (WCAG 2.1 AA)

axe-core 4.14.1 (tags wcag2a, wcag2aa, wcag21a, wcag21aa, best-practice), all 11 states of the screen at 412x915 and 1280x800, light and dark: 44 runs, no serious or critical finding in any.
Other axe results: `region` (moderate) on the open menu, in all four menu runs; `empty-heading` (minor) in course-loading and course-rename-invalid (the H1 is an empty skeleton bar while loading, and the name field replaces it while renaming an empty name).
Console errors: none in 88 shots. Overflow: 0. Smallest font 14 px in the shots (12 px measured for non-visible-text leftovers in the page probe, the minimum text rule is 12).

## Checked by hand and test
- Perceivable: contrast gate green for all themes (axe colour-contrast clean in light and dark, including the muted meta lines and the page labels). Ink is not the only carrier of meaning: sheets have accessible names ("Seite 2 von Vorlesung 8", "Vorlesung 7, 29.11.2026, 5 Seiten").
- Operable: one tab stop for the whole grid (roving tabindex measured: exactly one `tabindex=0` link at every width), arrow keys, Home, End, Enter and Space (e2e AC6 and AC9). Focus returns to the opening item. Touch targets 48 px on touch (back, Mitschreiben, menu), 40 px with a mouse. No timers on an idle screen (e2e row 12). Pen, touch and mouse all open items (probe).
- Understandable: language set per locale; error state states what failed and what is safe; rename field keeps its edit open with a message on an invalid name (text, not colour only).
- Robust: grid is a labelled list; menu is a real menu; the toast is a polite live region.

## Findings
1. Empty heading while loading and while the name is empty (axe `empty-heading`, minor): a screen reader meets an H1 without text for the loading time. Effect is short and the busy state is set on the grid. Cosmetic.
No other defect found.
