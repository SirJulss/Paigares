# walkthrough: Kurs, fresh round, loop 1 (uncalibrated)

Method: a Playwright script (loop-1/walk.mjs, output loop-1/walk.txt) on the demo data at 412 x 915 with touch and 1280 x 800 with a mouse, plus the core flows of e2e/tests/flows.spec.ts (with pen events and with touch alone, both pass) and the Kurs tests of course.spec.ts and course-polish.spec.ts. All 123 chromium e2e tests pass.

Flows the screen touches and the steps measured:
1. Start writing. Newcomer sees one filled button "Mitschreiben" (header at 1280, foot bar at 412). One press creates Vorlesung 9 and opens its first page in the editor: 1 step. Pass at both sizes.
2. Open an earlier lecture. A tile (Vorlesung 7) opens its last page with ink in 1 step; a page of the newest row (Seite 2 von Vorlesung 8) opens that page in 1 step. Pass at both sizes.
3. Come back. Browser back from the editor puts focus on "Seite 2 von Vorlesung 8", the item that opened it. Scroll position test passes. Pass.
4. Rename. Menu, Umbenennen, type, Enter: the H1 says the new name, nothing else moved (AC3 test). On touch no keyboard hint is shown, Fertig saves, system back cancels (tests). Pass.
5. Change paper. Menu, Papier..., Liniert: the meta line says "8 Vorlesungen, Liniert, A4" at once; Ctrl+Z restores "Kariert 5 mm". At 412 the popover opens above the foot bar and leaves the meta line and the newest row in view. Pass.
6. Trash the course. Menu, Kurs in den Papierkorb: no dialog, the library opens with the toast "Name liegt im Papierkorb." and Rückgängig; Rückgängig brings the course back (7 courses in the library after undo in the walk). Pass.
7. Load failure. Unknown course: H1 says what failed, notes are safe, Erneut versuchen is the one way out; Zurück stays. Pass.
8. Empty course. "Noch keine Vorlesung" with the next action; Mitschreiben keeps its place. Pass.
9. Loading. Skeleton with the right number of sheets; Mitschreiben and ⋮ hidden and not focusable (screens.spec test). Pass.

Newcomer reading: the screen answers "where is my last lecture" at once (newest row with page labels) and "how do I start" (one accent button). No step needed more than the plan's step counts.

Open findings: none that blocks a flow.
