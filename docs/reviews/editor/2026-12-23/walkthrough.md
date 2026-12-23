# Walkthrough: editor core flows (second loop)
User: first-year student with a tablet or phone, pen in hand, in a lecture (editor.md "Job"). Basis: shots in `l2/shots-A` and the code; no live run.

## 1 Write
Open the lecture, the pen is active and tinted (editor-ready-412x915-paigares-light). Right thing yes, notice yes, connect yes, progress yes. Pass 4/4.

## 2 Change the colour
1 Tap Stift. If it is the active tool a popover opens (caret on the button); if the Textmarker is active the first tap only switches and the caret appears (Editor.svelte:1601). Notice: partial.
2 Stiftart, Farbe (seven round swatches, name "Tinte" on the right), Breite (editor-pen-1280x800-paigares-light). Pick: the ring moves and the name changes. Pass.
3 Width: slider with the value "0,5 mm"; it is stored at the release; there is no stroke sample (PenEditor.svelte:140-160). Progress weak.
4 Close: tap outside or Esc, focus returns to the Stift. Pass.
Result 3/4 clean.

## 3 Add a PDF
1 "+" in the bar (compact: "PDF hinzufügen…" in ⋮, editor-more-412x915-paigares-light). With one entry "+" opens the file chooser at once (Editor.svelte:847-856). Right thing and notice: yes; the label of "+" reads "Hinzufügen" while the tooltip says the PDF.
2 After the choice a progress card and a toast belong to pdf-import. Pass 3/3 here.

## 4 Undo
1 Undo is the last icon of the bar. Notice yes. After an undo a Wiederholen button takes a reserved slot (editor-redo-412x915-paigares-light), no jump. Pass.
2 On a blank page undo is lit and does nothing visible (editor-blank-1280x800-paigares-dark). Fail at "notice" for the empty case.
3 Trashing a page: toast "Seite 2 liegt im Papierkorb." with Rückgängig and a close (editor-toast-412x915-paigares-light). Pass.

## Summary
About 15 of 17 steps clean. The first loop's zoom flow (hidden, one step per opening) passes now: percentage row, menu stays open.

## Findings
- **cosmetic** Pen popover opens only from the active tool (Editor.svelte:1601).
- **cosmetic** Width has no preview.
- **cosmetic** Undo is never dimmed (Editor.svelte:226).
- **defect** (shared with ux-audit 1) no keyboard way to scroll pages; not part of these four flows but a pen-less user cannot reach page 5.

## Acceptance criteria
1. A sample stroke shows the width in both popovers.
2. Undo is dimmed when nothing is to undo.
3. Page Down and Page Up (or arrow keys) move the canvas.
Confirm with real students in a lecture, not with this review.

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
