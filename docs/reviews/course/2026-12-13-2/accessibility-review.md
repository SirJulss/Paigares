# accessibility-review: Kurs, fresh round, loop 1 (uncalibrated)

Target: WCAG 2.2 AA, AAA target size on touch and pen (profile).

Measured:
- axe-core (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) on 11 states (ready, thumbs-pending, lecture-blank, long, empty, menu, rename, rename-invalid, paper, loading, error) at 412 x 915 with touch and 1280 x 800, light and dark: 44 of 44 clean, no violation of any impact (loop-1/axe.txt).
- Contrast: gate `cargo xtask themes --check` is the build gate; no raw colours on the screen (behave-audit rawHexColour 0). Muted meta text uses the text-muted token.
- Targets: smallest 48 px at 412 and 800 touch, 40 px with a mouse at 1280 (E5, AC14). Metrics smallestTarget in all 88 shots is 40 or higher; blank-state shots at 1280 now include the header controls (40 px).
- Font: smallest 14 px, nothing below 12 px.
- Keyboard: one roving tab stop for the grid, arrows, Home, End, Enter and Space open, Tab leaves; Zurück, Mitschreiben, ⋮ come first in the same order at every width (AC6 test). Focus ring sits 4 px outside the sheet and uses the focus token.
- Focus not obscured (2.4.11): sticky header on medium and expanded with scroll-padding-top; test "a focused tile is never hidden under the header" passes at 800, 1280, 1920.
- Page title (2.4.2): "<course name> – Paigares", restored on leaving (test passes).
- Names and roles: the grid is the list "Vorlesungen" (hidden H2), tiles are named "Vorlesung 7, 29.11.2026, 5 Seiten", newest-row sheets "Seite 2 von Vorlesung 8" (AC13 test); visible page labels are aria-hidden so the link is not read twice.
- Reflow (1.4.10): no overflow at 360 (AC2 test), 412, 800, 1280, R1.
- Reduced motion: the screen has no animation.
- Meaning not by colour alone: pending, blank and loading sheets differ by paper, pattern and edge (pixel test, AC10).
- Status: the trash toast is announced (status role); errors use role=alert.

Not tested here: a real screen reader, the thumbnails' ink as an accessible description (sheets are decorative, the link text carries the meaning).

Findings: none.
