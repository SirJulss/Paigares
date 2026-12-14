# accessibility-review, Bibliothek, loop 3 (WCAG 2.2 AA, AAA target size on touch; uncalibrated)

- axe-core (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) at 412x915 touch and 1280x800 mouse, light and dark, on demo, empty and fail: no violations in any of the 12 runs. The e2e axe checks (light, dark) pass.
- Targets: smallest target 48 px with touch and 40 px with a mouse in every shot (metrics.json); the 360x800 e2e checks pass.
- Contrast: the contrast gate is a build gate; the muted 12 px hint and the 14 px meta line are token colours inside it.
- Keyboard and focus: first Tab reaches Mehr, rows are links, Esc returns focus to the opener (e2e keyboard flow passes). The focus ring is visible on the field in the create shots.
- Names and states: H1 present, list has an accessible name, the count line is a polite live region, the error is role=alert, the field has a visible label and aria-invalid on error, the menu button has aria-haspopup and aria-expanded.
- Meaning never depends on colour alone: errors have text.
- Reflow: no horizontal overflow at 360 and 412; with the keyboard open (412x585) nothing needs scrolling.

Findings: none.
