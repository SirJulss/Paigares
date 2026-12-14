# walkthrough: Einstellungen (settings), loop 3

Core flows of Test 1 (create a course, write, undo, redo, trash and restore; pen events, keyboard alone, touch alone): none opens `#/settings`. Chromium run of the whole suite: 14 of 14 passed (log `../e2e.log`; the 14 WebKit tests fail at launch because WebKit is not installed; the `--project` flag after `--` does not filter). There is still no e2e test for Einstellungen, so its five acceptance criteria have no automated coverage (a gap in the suite, not a user-visible defect).

The screen's own tasks were walked by script and by the shots (1280 x 800 mouse and keyboard, 412 x 915 touch) as a newcomer.

## A: switch to dark
Darstellung is first. Dunkel sets `data-theme="paigares-dark"` at once and after a reload (acceptance 1); a dark variant changes the app (acceptance 2). With no ring on the samples, the segmented control alone says which tone is in use; the walk-through reads clearly. 3 steps.

## B: change a pen
Schreiben starts below the middle of the page at 1280 x 800 (scroll needed, F1). Tap Stift 2: the editor unfolds under the row and scrolls just into view; at 412 the page moves so the header is gone while it is open. Escape folds it and focus returns to the row. 3 steps plus a scroll.

## C: change language
System, Deutsch, English with the reload hint. English stores the choice and reloads into English (acceptance 3).

## D: turn off the two-finger tap
Two switches, each next to its sentence (capped at 65ch); toggling saves at once. The effect in the editor has no test (acceptance 4).

## E: recover from a load error
`?mock=fail`: header with back arrow, one sentence naming what failed and that notes are safe, Erneut versuchen. No card.

## F: first paint on a slow start
`latency=1500`: the page stays empty until the data arrives (F2). A newcomer sees a blank screen with no way back.

## Keyboard (acceptance 5)
Tab reaches every control in reading order; arrows move inside the segmented groups.

Findings: F1, F2.
