# copy-check: editor (fresh round, loop 3)
Build: current tree after polish 3, dist in fresh/editor/dist, 13 December 2026. 96 shots in loop-3/shots (12 states x 4 sizes x light/dark), 96 in shots-en, metrics.json: 0 caps, no console errors; against loop-2 no ratchet metric differs (controls, context controls, page share, targets, fonts, type sizes, weights, overflow all equal). Chromium e2e through the shared lock: 150 passed, 10 failed, all 10 in tests/course-polish-3.spec.ts (Kurs screen, written by the concurrent course round); every editor spec and flows.spec.ts:118, :171, :243 pass. axe: 48 of 48 states, 0 serious or critical. behave-audit: no count above the baseline. Rendered text, aria-labels and tooltips of all 12 states at 412 and 1280, German (de-DE) and English (en-GB) from the dist build (loop-3/text.txt, 934 lines); English shots in loop-3/shots-en. Against loop-2 the new strings are the page indicator ("Vorlesung 8, Seite 2 von 2", "Lecture 8, page 2 of 2") and the zoom row, where Verkleinern and Vergrößern are now icon items named by tooltip and aria-label ("Zoom out", "Fit width", "Zoom in").

Stutter check: none that reads as a stutter.
- "Vorlesung 8" appears as hidden h1, page-stack name and indicator; only the indicator is visible, and only while scrolling. Not close together on screen.
- "Seitenübersicht" and "Seitenbreite" in the same menu: different things, parallel nouns.
- "Seite in den Papierkorb" and "Vorlesung in den Papierkorb": parallel on purpose.
- Toast "Seite 2 liegt im Papierkorb." beside the indicator: position versus action; acceptable.

Parity: every German string has its English counterpart; sentence case in both; buttons name the action; no "OK", no exclamation marks, no middle dots; "du" form; no "Termin". E7: the slashed zero in "0,5 mm" is not a finding.

Findings
none
