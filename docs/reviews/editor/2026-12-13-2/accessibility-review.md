# accessibility-review: editor (fresh round, loop 3)
WCAG 2.2 AA with the profile's AAA touch target. Build: current tree after polish 3, dist in fresh/editor/dist, 13 December 2026. 96 shots in loop-3/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors; against loop-2 no ratchet metric differs (controls, context controls, page share, targets, fonts, type sizes, weights, overflow all equal). Chromium e2e through the shared lock: 150 passed, 10 failed, all 10 in tests/course-polish-3.spec.ts (Kurs screen, written by the concurrent course round); every editor spec and flows.spec.ts:118, :171, :243 pass. axe: 48 of 48 states, 0 serious or critical. behave-audit: no count above the baseline. Smallest target 48 on touch sizes, 40 with a mouse only (E5); smallest text 12 in menu shortcut hints, 16 or more elsewhere; no overflow.
- Names (2.5.3): every icon button has an aria-label that starts with its visible text; "Theoretische Informatik, zurück" on medium and expanded. Zoom row items keep aria-label and tooltip; Verkleinern and Vergrößern are menuitems in a role="group" with Left and Right moving inside the row.
- Keyboard: 1 to 4, E, L; Esc closes popovers, menus and the sheet and returns focus; G opens the overview.
- Touch: names on long press (500 ms); gestures keep visible substitutes (Ansicht zoom, Rückgängig, Wiederholen).
- Colour and meaning: pressed states carry a background; ⋮ with the Lasso has the description "Lasso ist an"; the finger toggle shows a box; selection is marked by outline and frame, not colour alone (the dashed frame and corner handles). Dark highlighter band is dark by design (E8).
- Motion: reduced motion honoured; no timer or frame at rest.
- Status: toast announced, waits for the pen; the error state names what is safe.

Findings
none
