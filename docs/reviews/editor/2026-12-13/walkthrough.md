# Cognitive walkthrough: editor (loop 3)
Build: loop-3 dist (?mock=demo), Chromium, 1280x800 pen/mouse and 412x915 touch, 13 December 2026. Evidence: e2e (14 of 14 pass in Chromium, three editor flows), probe.mjs.
## Flow A: write, undo, redo (pen events): 4 of 4 pass.
## Flow B: change a pen colour (spec criterion 3, 2 steps): 1 of 2, FAIL
Tap Stift 1: the popover opens. Pick Rot: toast "Das hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher.", the bar dot and the summary "Füller, Tinte" stay. Choosing Bleistift fails the same way. Unchanged since loop 0: the demo's prefs.set does not take the pens patch. Failed question: progress. Severity high.
## Flow C: touch only (finger writes, two-finger tap undo, three-finger tap redo): 4 of 4 pass.
## Flow D: trash a page and take it back: 3 of 3 pass.
## Flow E: keyboard (1-4, E, L, Ctrl+Z, Ctrl+Shift+Z, G; Esc returns focus for Stift 1, Radierer, Ansicht, Mehr): pass.
## Flow F: error (unknown lecture): one control (Zurück), message names what happened and that notes are safe: pass.
## Findings
1. High: pen colour and pen type changes fail in the demo; criterion 3 is not met.
