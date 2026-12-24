# Accessibility review: Reinschrift, the states of 24 December 2026

WCAG 2.2 AA. axe over the states in German (light and dark) and, except Android, English (light), at 412 and 1280 px: no violation, no console error. Written by the agent that also made the changes of this round; the two raters are independent of it.

| Check | Result |
| --- | --- |
| 1.4.1 Colour | the warning is a sign, a fill and words |
| 1.4.3 Contrast | text on the warning fill 12.36:1 (light) and 10.09:1 (dark); Android row 14.23:1 and 13.97:1 |
| 1.4.11 Contrast of controls | the border of the button on the warning fill is 3:1 or more in all 19 themes (spec); it was 2.72:1 and 2.65:1 in the house themes |
| 1.4.10 Reflow | no sideways scrolling at 320, 375, 412 and 1280 px; before this round the panel scrolled sideways at 412 and 1280 px |
| 2.4.3 Focus | when Erneut versuchen goes, the focus moves to the panel (spec) |
| 2.5.8 Targets | 48 px on touch, 40 px with a mouse |
| 4.1.3 Status | the row is `role="status"` and says its text again when the state changes |

## Open

1. Unproven: speech output with a real screen reader.
2. The sign has no text of its own; the sentence says what is wrong.
