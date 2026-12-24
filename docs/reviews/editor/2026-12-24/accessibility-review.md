# Accessibility review: editor, the states of 24 December 2026

WCAG 2.2 AA. axe over all four states in German (light and dark) and English (light), at 412 and 1280 px: no violation, no console error. Written by the agent that also made the changes of this round; the two raters are independent of it.

| Check | Result |
| --- | --- |
| 1.4.3 Contrast | note 6.03:1 on the slide's light paper in both themes, with no rules behind it; dialog title 15.53:1, text 5.93:1, Trotzdem schließen 6.54:1, Weiterschreiben 5.83:1 (light) |
| 1.4.11 Outline of the waiting slide | about 1.7:1 on purpose: it is the hairline of the page's edge, and the note says the same in words |
| 1.4.10 Reflow | no sideways scrolling at 320 px; the question fits into 320x640 |
| 2.1.1 Keyboard | Tab reaches both buttons, Escape keeps the window |
| 2.4.3 Focus | starts on Weiterschreiben |
| 2.5.8 Targets | 48 px on touch, 40 px with a mouse |
| 4.1.2 Name and role | `alertdialog` with its title as the name |
| 4.1.3 Status | one `role="status"` says the note once, also with two slides in view; the notes on the page are `aria-hidden` |

## Open

1. Minor: the status names the first waiting slide in view; with two different reasons on screen the second is not said.
2. Unproven: speech output with a real screen reader.
