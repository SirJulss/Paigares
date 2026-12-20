# Walkthrough: editor

User group (assumed, from `docs/screens/editor.md`): a student in a lecture, using the pen on R1, who knows paper and highlighters but has not used Paigares. Version: build of 20 December 2026, branch `test3-editor-bar`.
Task A: "Make my pen blue and thicker." Task B: "Switch to the highlighter, mark a line, go back to the pen and write."

## Task A: change pen colour and width
| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1 Tap the Stift (already active) | yes: the only pen control | yes: it is the pressed icon | NO: nothing says that a second tap opens settings; the icon shows only a dot, not "colour" | yes: popover opens |
| 2 Tap the blue swatch | yes | yes: seven dots in a row | yes: dots are colours | yes: the ring moves, the dot in the bar changes |
| 3 Drag the Breite slider | yes | yes: labelled "Breite" | yes | partly: the value (mm) changes; no stroke preview |
| 4 Put the pen on the page | yes | n/a | yes | yes: popover closes |
Passed 3 of 4. Failed: connect, step 1 (signifier). Source: `editor-ready-r1-paigares-light.png`, `Editor.svelte:561`.

## Task B: highlighter and back
| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1 Tap Textmarker | yes | yes | yes: icon with a yellow dot | yes: it turns pressed |
| 2 Mark a line | yes | yes | yes | yes: yellow band |
| 3 Tap Stift | yes | yes | yes | yes: pen back with its last colour |
| 4 Write | yes | yes | yes | yes |
Passed 4 of 4. If the highlighter colour is wrong, the user is back in task A, step 1 (tap an active tool again).

## Findings
1. DEFECT (signifier, heuristic 6 recognition over recall): the second tap on the active tool is a hidden gesture. Fix: a small chevron or a ring on the active tool, or open the popover on a long press and say so in the tooltip. Place: `editor-ready-*`.
2. COSMETIC (feedback): after a colour change on R1 the only lasting sign is the small dot in the bar; the popover's swatch ring goes away on pen-down. Fix: a slightly larger dot. Evidence: `editor-pen-r1-paigares-light.png`.
3. COSMETIC (mapping): no stroke preview for the width.
4. COSMETIC (feedback): the popover closes on pen-down, so no way to try a colour before leaving it; accepted by the spec.

## Acceptance criteria
1. A new user finds the colour control within 10 s without help.
2. The active tool shows a visible sign that it has settings.
3. Width shows a sample stroke in the current colour.
4. Switching Stift to Textmarker and back needs one tap each and keeps each tool's colour and width.
Confirm with a test with real users (5 students) before the criteria are called met.

## Counts
Defects 1, cosmetic 3. Judgement of step timings is from the material, not measured.
