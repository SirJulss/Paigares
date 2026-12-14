# Cognitive walkthrough: editor (fresh round, loop 3)
Build: current tree after polish 3, dist in fresh/editor/dist, 13 December 2026. 96 shots in loop-3/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors; against loop-2 no ratchet metric differs (controls, context controls, page share, targets, fonts, type sizes, weights, overflow all equal). Chromium e2e through the shared lock: 150 passed, 10 failed, all 10 in tests/course-polish-3.spec.ts (Kurs screen, written by the concurrent course round); every editor spec and flows.spec.ts:118, :171, :243 pass. axe: 48 of 48 states, 0 serious or critical. behave-audit: no count above the baseline.

Flow A, write, undo, redo, with pen events (flows.spec.ts:118): pass, 4 of 4 steps; Wiederholen appears in its reserved slot without moving a control.
Flow B, change a pen colour: pass, 2 of 2 steps (tap Stift 1, pick Rot).
Flow C, touch only (flows.spec.ts:243): pass. A finger writes before any pen was seen, two-finger tap undoes, three-finger tap redoes, page to trash and back; a 500 ms long press shows a name and does not run the action.
Flow D, trash a page and take it back: pass, 3 of 3; toast with Rückgängig, 10 s, waits for the pen.
Flow E, keyboard only (flows.spec.ts:171): pass; 1 to 4, E, L, Ctrl+Z, Ctrl+Shift+Z, G, Esc returns focus.
Flow F, lasso on the phone: pass. Lasso sits in ⋮ and shows the pressed look on ⋮ until a selection exists; then the selection toolbar starts with the pressed Lasso and ⋮ is plain (new e2e passes). Zoom is one row in ⋮ (new e2e passes).
Flow G, page overview: pass, 3 pages plus Leere Seite, Esc closes.
Flow H, unknown lecture: pass; heading, "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen, Zurück; no "Vorlesung 0".
Flow I, contact that never lifts: pass (three e2e tests).
Not captured as shots: status.error and status.warning toasts (spec states table lists neither); the e2e probe reaches status.error and passes.

Findings
none
