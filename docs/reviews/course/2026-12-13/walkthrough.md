# walkthrough: Kurs, loop 3 (uncalibrated)
Flows the screen touches: open a lecture and add to it, Mitschreiben (new lecture), rename, change paper, move the course to the trash, error recovery. Measured with Playwright (mouse at 1280, touch at 412), script in loop-3/tools/walk.mjs, output walk.txt. The core flows of e2e/tests/flows.spec.ts (pen events and touch only) pass in chromium.

Flow 1, start writing (AC2, AC6). Newcomer sees one filled button "Mitschreiben" (header at 1280, foot at 412), presses it: Vorlesung 9 opens with its first page in the editor, 1 step. Tab order Zurück, Mitschreiben, Mehr, rows at both widths. Pass.
Flow 2, open an earlier lecture (AC1). 8 rows, newest first, "Vorlesung 8, 06.12.2026, 1 Seite", chevron; one tap opens it. Pass. (The demo shows 1 Seite per lecture; the spec example says 3 Seiten, a data difference.)
Flow 3, rename (AC3). ⋮, Umbenennen: field replaces the H1 in place, text selected, hint "Enter speichert, Esc bricht ab." (touch: "Tippe daneben, um zu speichern."), rows do not move (y and x equal before and during). Enter on an empty name keeps the edit open with "Gib dem Kurs einen Namen." under the field. Esc does not cancel: the typed name is saved ("Neuer Name"). Fail. Step 1 of a newcomer who started editing and wants to back out loses the old name.
Flow 4, paper (AC4). ⋮, Papier…: popover (at 412 under the meta line), choosing Liniert changes the meta line at once to "8 Vorlesungen, Liniert, A4", no toast. Ctrl+Z with focus inside the popover does nothing; after closing it with Esc and Ctrl+Z it restores "Kariert 5 mm". Partial fail (focus inside popover).
Flow 5, trash the course (AC5). ⋮, Kurs in den Papierkorb: no dialog, library opens with 6 courses and the toast "„Theoretische Informatik“ liegt im Papierkorb." with Rückgängig at the bottom. Rückgängig: still 6 courses after 1.5 s. Fail. The toast no longer covers the meta line (it is on the library).
Flow 6, load failure. Unknown course id: H1 "Der Kurs lässt sich nicht öffnen", "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen and Zurück. A newcomer has a way out. Pass.
Flow 7, empty course. After the only lecture goes to the trash: "Noch keine Vorlesung", "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite.", Mitschreiben stays in its usual place. Pass.
Loading (latency 1500): skeleton header and three rows, but Mitschreiben and ⋮ look live before the course is known; pressing Mitschreiben there is not blocked visibly.

Open findings: AC3 Esc, AC4 popover Ctrl+Z, AC5 Rückgängig, loading controls look live.
