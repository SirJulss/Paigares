# copy-check: Kurs, fresh round, loop 1 (uncalibrated)

Read from the rendered shots: German (loop-1/shots) and English (loop-1/shots-en, --locale en), states ready, long, rename, paper, menu, empty, error, loading, blank.

Stutter check (same word repeated in elements close together):
- Ready, German: "Vorlesung 8" caption, then "06.12.2026, 3 Seiten", then "Seite 1", "Seite 2", "Seite 3" under the sheets. "Seite" repeats as a label per sheet and in "3 Seiten" of the caption. Each use carries a different job (count, page number); the page label is needed because every sheet has to say which page it is. Not a stutter.
- Tiles: "Vorlesung 7 / 29.11.2026, 5 Seiten": title and meta each used once. Pass.
- English: "Lecture 8 / 6 Dec 2026, 3 pages", "Page 2", "Page 3", tiles "Lecture 7 / 29 Nov 2026, 5 pages". Same structure, no stutter. The paper name reads "Grid 5 mm" in the English meta line. Pass.
- Empty state, German: "Noch keine Vorlesung" with "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite." plus the button "Mitschreiben" next to it: the verb appears twice, on purpose (the body names the next action). Pass.
- Empty state right after trashing the only lecture: the toast "Vorlesung 1 liegt im Papierkorb." (English: "Lecture 1 moved to trash.") is on screen together with "Mitschreiben legt Vorlesung 1 an ..." (English: "Take notes creates lecture 1 ..."). "Vorlesung 1" appears in two elements a few centimetres apart for the toast's 10 s. The toast text and the body are both correct; the repetition is cosmetic and only exists while the toast is up.
- Error: H1 "Der Kurs lässt sich nicht öffnen" and body "Deine Notizen sind auf diesem Gerät sicher." No repeated word. English "The course can't be opened" / "Your notes are safe on this device." Pass.
- Menu: Umbenennen, Papier..., Kurs in den Papierkorb. Unique verbs/nouns. Pass.
- Paper popover: headings "Muster" and "Format", hint "Gilt für alle Seiten des Kurses. Die Tinte bleibt, wo sie ist." "Seiten" appears once. Pass.
- No middle dots, no "Termin", no "OK", no exclamation marks, no emoji. The slashed zero in dates is intended (E7).

Findings: one cosmetic (empty state body and trash toast both say "Vorlesung 1").
