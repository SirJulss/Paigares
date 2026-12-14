# accessibility-review, Papierkorb, loop 0 (WCAG 2.2 AA, AAA target size on touch)

## axe (axe-core via @axe-core/playwright, tags wcag2a, 2aa, 21a, 21aa, 22aa, best-practice)

States ready, empty, error, loading, header menu, row menu, confirm; 412x915 touch and 1280x800; light and dark (28 runs). Output: `loop-0/axe.txt`.

- Serious or critical: 0 in all 28 runs.
- Moderate: `region` ("all page content should be contained by landmarks") in the two menu states, 8 of 28 runs (menu and row-menu x 2 sizes x 2 themes). Cause: `Menu` renders its popup as a sibling of `<main>`, so the open menu is outside any landmark. Focus moves into the menu and Esc returns it, so operation is not blocked. Best-practice rule, not WCAG failure.

## Manual checks

| Check | Result |
| --- | --- |
| Contrast | Contrast gate in CI covers the theme; row meta, count line, accent button text and danger text/buttons are readable in both themes on the shots. |
| Target size | 48 dp on touch (back, header ⋮, row ⋮, Wiederherstellen, dialog buttons), 40 px with a mouse. `smallestTarget` 48 / 40 in the metrics. |
| Keyboard | Tab reaches back, header ⋮, each Wiederherstellen and row ⋮. Menu: first item focused. Dialog: Abbrechen focused, Esc closes and returns focus to the opening ⋮. Tooltip on keyboard focus stays inside the screen (e2e). |
| Names | Icon buttons have verb-first labels; row actions carry the item name. Dialog has `aria-labelledby` and `aria-describedby`. |
| Structure | One `<main>`, one H1, empty/error use H2. Count line is `aria-live="polite"`; error uses `role="alert"`; toast is `role="status"`. |
| Loading | Skeleton is `aria-hidden`, the section is `aria-busy`. |
| Meaning without colour | Danger items carry the trash icon and the words "endgültig". |
| Motion | The screen adds no animation; reduced-motion not exercised. |

Findings: the `region` item above only.
