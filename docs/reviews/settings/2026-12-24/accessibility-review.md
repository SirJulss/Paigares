# Accessibility review: Einstellungen, the states of 24 December 2026

WCAG 2.2 AA. axe over both states in German (light and dark) and English (light), at 412 and 1280 px: no violation, no console error. Written by the agent that also made the changes of this round; the two raters are independent of it.

| Check | Result |
| --- | --- |
| 1.4.1 Colour | the warning is a sign, a fill and words |
| 1.4.3 Contrast | 12.36:1 (light) and 10.09:1 (dark) on the warning fill |
| 1.4.11 Contrast of controls | the border of the button on the warning fill is 3:1 or more in all 19 themes (spec); it was 2.72:1 and 2.65:1 in the house themes |
| 1.4.10 Reflow | the change adds no overflow; the page itself is 12 px too wide at 320 px because of the theme select (older, open) |
| 2.1.1, 2.4.3 | Enter works on the button; when it goes, the focus is on the group Handschrift lesen (spec) |
| 2.5.8 Targets | 48 px on touch, 40 px with a mouse |
| 4.1.2 | the group is described by the line (`aria-describedby`) |
| 4.1.3 | the line is a polite live region and stays in the page when its look changes |

## Open

1. Minor, older: 12 px of sideways scrolling at 320 px.
2. Unproven: speech output with a real screen reader.
