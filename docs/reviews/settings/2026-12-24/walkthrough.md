# Walkthrough: Einstellungen, the states of 24 December 2026

Task: find out in Einstellungen why nothing is read, and mend it. Written by the agent that also made the changes of this round; the two raters are independent of it.

| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1. Open Einstellungen, scroll to Handschrift lesen | yes | partial: the last field of Schreiben, below the first screen | yes: the label says it | yes |
| 2. See the warning | yes | yes: the only filled row there | partial: Einstellungen say what to install, not where to get it | yes |
| 3. Erneut versuchen | yes | yes | yes | yes: the line changes to "Dieses Gerät liest deine Handschrift." or stays |
| 4. Or choose Aus | yes | yes | yes | yes: the warning goes, the line says that nothing is read |

Passed: 2 of 4; steps 1 and 2 are partial. The Reinschrift, where the person meets the problem first, has a button that leads to this field.

## Acceptance criteria

1. Erneut versuchen works with the keyboard, and the focus stays at the choice (spec).
2. A program installed meanwhile clears the warning when the person comes back to the window (spec).
