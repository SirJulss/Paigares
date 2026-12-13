# Cognitive walkthrough: editor (fresh round, loop 1)
Build: current tree (the polish round 1 changes included), dist built to the scratchpad, 13 December 2026. 96 shots in loop-1/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors, no metric different from loop 0 (cmp.mjs: no DIFF line). Evidence: chromium e2e through the shared lock on this tree, 123 of 123 passed (loop-1/e2e.log; includes tests/flows.spec.ts "with pen events" and "with touch alone", editor.spec.ts, editor-contact.spec.ts, editor-polish.spec.ts, editor-view.spec.ts, screens.spec.ts Editor, review-findings.spec.ts), and probe.mjs at 1280x800 (mouse) and 412x915 (touch). A failing e2e flow on this screen would be the Schritte cap; none failed.

Flow A, write, undo, redo, with pen events: pass, 4 of 4 steps (stroke, Rückgängig, Wiederholen appears in its reserved slot without moving a control, Wiederholen). e2e "create a course, write, undo, redo, trash and restore the lecture".
Flow B, change a pen colour: pass, 2 of 2 steps (tap Stift 1, pick Rot). e2e "picking Rot in the pen popover turns the pen red, in the demo too".
Flow C, touch only: pass. A finger writes before any pen was seen, two-finger tap undoes, three-finger tap redoes, page to trash and back. e2e "create, write with a finger, two- and three-finger taps, trash, restore".
Flow D, trash a page and take it back: pass, 3 of 3. Toast "Seite 1 liegt im Papierkorb." with Rückgängig, 10 s, waits for the pen.
Flow E, keyboard only: pass (probe: 1 to 4, E, L, Ctrl+Z, Ctrl+Shift+Z, G, Esc returns focus).
Flow F, lasso on the phone: pass. Lasso from ⋮ gives ⋮ the pressed look, the selection toolbar starts with the pressed Lasso, pressing it ends the selection. e2e "the Lasso from ⋮ shows on ⋮ and the selection bar can end it".
Flow G, page overview: pass. G or Ansicht > Seitenübersicht opens the sheet (3 pages and "Leere Seite"), tiles 182x283 on the phone at 48 px targets, Esc closes. On expanded the Ansicht icon is now the eye, which a newcomer reads as "view options"; the finding of loop 0 does not recur.
Flow H, unknown lecture: pass. Heading "Die Vorlesung lässt sich nicht öffnen", "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen, Zurück; no "Vorlesung 0".
Flow I, recover a contact that never lifts (window loses focus, another pointer presses the bar, leaving the lecture): pass, three e2e tests.

Findings
none
