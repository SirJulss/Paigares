# Accessibility review: Bibliothek, loop 3 of the fresh round (13 December 2026)

WCAG 2.1 AA (axe tags wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa).

- axe at 412x915 (touch) and 1280x800, light and dark, in ready, empty, create, create from the menu, menu, loading and error: 28 runs, no violation of any impact (loop-3/axe.txt).
- Targets: smallest 48 px at 412, 800 and R1; 40 px at 1280 with a mouse (spec criterion 5). Smallest font 14 px (12 px only for the mouse shortcut hint in the open menu).
- Contrast: the theme contrast gate is unchanged; no cap in any of the 58 shots.
- Keyboard: Tab reaches the menu, then the first row (or Kurs anlegen at the first start); Enter opens; Esc in the menu or the form returns focus to what opened it (e2e flow "with the keyboard alone", passed).
- Labels and errors: the field has a visible label, the hint is associated, an empty name sets aria-invalid with the message under the field.
- Motion: nothing runs at rest.

## Findings
None.
