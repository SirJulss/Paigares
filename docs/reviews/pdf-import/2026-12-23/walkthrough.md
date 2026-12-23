# Walkthrough: pdf-import (round 2)
Group (assumption): a first-week student with the slide PDF, mostly on a laptop. Built UI with the mock. Shots `shots-B/`.

## Flow A: choose a PDF with "+"
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 "+" in the editor bar (tooltip "PDF hinzufügen…") | yes | yes | yes | yes | while PDF is the only thing to add, "+" runs it directly (registry.ts:196-206, Editor.svelte:1279); `pdf-import-drop-editor-*` shows the tooltip |
| 2 System file dialog | yes | yes | yes | yes | cancel returns focus (pdf-import.svelte.ts:244) |
| 3 Card "Folien_VL3.pdf / Seite 7 von 12 / Abbrechen" | yes | yes | yes | yes | writing stays possible (`pdf-import-progress-*`) |
| 4 Toast "12 Seiten eingefügt, Öffnen, Rückgängig" | yes | yes | yes | yes | `pdf-import-done-*` |
Passed 4 of 4. Step 1 is not a full shot of the popover; judged from code and the tooltip shot.

## Flow B: drop on the library, pick the course
Drag: dimmed page, outline and pill "PDF hier ablegen, dann Kurs wählen" (`pdf-import-drop-library-*`). Drop: card "In welchen Kurs? / Folien_VL3.pdf, 36 Seiten" with seven rows, first one active, Abbrechen (`pdf-import-choose-*`). Pick, then the card of Flow A. On a course the pill says "neue Vorlesung", in the editor "in Vorlesung 8". Passed 4 of 4. **cosmetic**: the pill sits over list text; touch users have no entry on the library (library ⋮ has none).

## Flow C: take the import back
Toast "12 Seiten eingefügt" with Rückgängig (`pdf-import-done-*`; E1: reversible, no dialog). Also Abbrechen on the progress card stops a running import. Passed 2 of 2. A second PDF while one runs now says "Ein anderer Import läuft noch." (**fixed**, `pdf-import-busy-*`, `pdf-import-drop-busy-*`).

## Failures
Not a PDF, encrypted, too large (numbers 600 MB vs 256 MB), unreadable, save failed (says nothing was added, with Erneut versuchen), several files. Each is a card with an X and the way out. **cosmetic**: only "save failed" says nothing was added; "several" gives only the instruction.

## Round 1 acceptance criteria
1 busy message and no invitation in the hint: **met**. 2 several-files card says nothing was imported: **not met**. 3 no-text toast fits a phone: **met**.
Defects 0, cosmetic 3. A test with real users should confirm.

## After this report

Changed after these reports: the choice of the course is a modal dialog over a dimmed list, the drop frame has a second line in the background colour (its contrast in the light theme was 1.25:1), the cards have Abbrechen beside their text, an error that only another file solves offers "PDF wählen…", and the result names the lecture.
