# Walkthrough (ui-ux-behaves:walkthrough): Editor, loop 0 of the confirming round

Newcomer view, one student in a lecture, on 412x915 with touch and on 1280x800 with a pen. Each step is checked against the shots and the e2e run of this loop (178 of 178 passed through the shared lock, among them `flows.spec.ts` with pen events, with touch alone and with the keyboard alone).

| Flow | Steps | Will the user know what to do? | Result |
| --- | --- | --- | --- |
| Write and save | open the lecture, write (1 step) | The paper is there at once, the pen in the bar is highlighted. `ink.add` at pen-up (e2e `editor.spec`, `review-findings.spec`). | ok |
| Change pen colour | tap the active pen, tap Rot (2 steps) | The popover shows Stiftart, Farbe in one row of 7, Breite; the dot in the bar changes at once (e2e). | ok |
| Undo and redo | Rückgängig, Wiederholen (1 step each) | Wiederholen appears in its reserved slot without moving anything (`editor-redo` shots). Two-finger and three-finger taps covered by e2e. | ok |
| Erase | tap Radierer, drag (1 step); options by tapping it again | Eraser popover: Ganze Striche or Genau, size. | ok |
| Select and act | Lasso, circle ink, tap Farbe, Kopieren, Löschen | On the phone the pressed Lasso at the start of the toolbar ends the selection, as the spec says. The fourth icon, "Auf Seite verschieben…" (file-input), cannot be guessed from the icon; its name shows on hover or a 500 ms long press. A newcomer has to try it. Accepted by the owner, open issue. | ok with a hesitation |
| Zoom | ⋮, Verkleinern or Vergrößern, or pinch (2 steps) | Now the same at every width: ⋮ starts with Seitenübersicht, then the zoom row. The middle word Seitenbreite reads as a label first and a button second. | ok with a hesitation |
| Jump to a page | ⋮, Seitenübersicht, tap a tile (3 steps), or G | Thumbnails with numbers, the blank page has a dashed edge and "Leere Seite". Esc closes. | ok |
| Trash a page and take it back | ⋮, Seite in den Papierkorb, Rückgängig in the toast (3 steps) | The toast names the page and offers Rückgängig for 10 s. On wide sizes the toast covers the top of the page (see ux-audit finding 1). | ok |
| Error | open an unknown lecture | Heading, "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen, Zurück. No made-up lecture number. | ok |
| V key (new in this round) | press V | Nothing opens (e2e `editor-ansicht.spec`), so no empty menu. | ok |

## Findings

1. The toast covers handwriting at the top of the page on 800x1280, 1280x800 and R1 (see ux-audit.md, finding 1). Not cosmetic.

The two hesitations (selection icon, Seitenbreite) are known and decided; they are not new defects.
