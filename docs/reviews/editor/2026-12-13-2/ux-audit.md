# ux-audit: editor (fresh round, loop 3)
Build: current tree after polish 3, dist in fresh/editor/dist, 13 December 2026. 96 shots in loop-3/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors; against loop-2 no ratchet metric differs (controls, context controls, page share, targets, fonts, type sizes, weights, overflow all equal). Chromium e2e through the shared lock: 150 passed, 10 failed, all 10 in tests/course-polish-3.spec.ts (Kurs screen, written by the concurrent course round); every editor spec and flows.spec.ts:118, :171, :243 pass. axe: 48 of 48 states, 0 serious or critical. behave-audit: no count above the baseline. Skills checked: typography, spacing, colour-palette, icon-buttons, keyboard, forms, motion, reduced-motion, empty-states, loaders, viewports, surfaces, page-patterns (canvas exception E2). E7 and E8 applied.

Pass
- Controls at rest 6 (412), 10 (800, 1280, R1), 11 with Wiederholen; budgets 8 / 12 / 12. Page share 0.93 / 0.956 / 0.93 / 0.948 against 80 / 88 / 90 %. Selection toolbar 5 on compact (pressed Lasso first), 4 elsewhere.
- Targets 48 on touch sizes, 40 at the 1280x800 mouse capture; nothing under 12 px; no overflow.
- icon-buttons: Ansicht now shows file-search (page under a magnifier); zoom is one row [-] Seitenbreite [+] in Ansicht (medium, expanded) and in the compact ⋮ menu, each item a full target, names as tooltips.
- On the compact selection shot, ⋮ is plain and the selection toolbar carries the one pressed Lasso (spec).
- Selection: the box is no longer tinted; selected strokes carry a 2 px teal outline, the dashed frame and four corners stay.
- The page indicator names the lecture ("Vorlesung 8, Seite 2 von 2"; English "Lecture 8, page 2 of 2").

Findings
none
