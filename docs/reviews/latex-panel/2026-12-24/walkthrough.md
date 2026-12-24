# Walkthrough: Reinschrift, the states of 24 December 2026

Task: find out why nothing is read, and mend it. User: a student with a desktop who loaded the model, and one with an Android tablet. Written by the agent that also made the changes of this round; the two raters are independent of it.

| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1. Open Reinschrift (Σ or V) | yes | yes: the owner decided on Σ | yes | yes |
| 2. See why there is only ink | yes | yes: first row, warning fill | yes: "Deine Handschrift wird nicht gelesen" | yes |
| 3a. Program missing: Einstellungen öffnen, install it | yes | yes: one button | partial: Einstellungen say what to install, not where to get it; PATH and a variable are words for people who know a terminal | yes: back in the window the row goes by itself |
| 3b. Program fails: Erneut versuchen | yes | yes | yes | yes: the row goes and the blocks are read, or it stays and names Einstellungen for the reason |
| 3c. Android | yes: nothing to do | yes | yes | yes |

Passed: 4 of 5; step 3a is partial.

## Finding

Cosmetic to minor, principle "help and documentation": where to get `llama-server` is not said. The app has no page to link to; a later version brings the program along or links the installation guide.

## Acceptance criteria

1. Einstellungen öffnen leads to the choice Handschrift lesen (spec).
2. No strip of ink is wider than its column at 412 and 1280 px (spec).
3. After Erneut versuchen the focus stays in the panel (spec).
4. On Android the row has no button in all three states (spec).
