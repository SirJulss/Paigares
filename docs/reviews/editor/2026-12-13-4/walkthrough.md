# Walkthrough (ui-ux-behaves:walkthrough): Editor, loop 0 of the fresh round after a rework (short confirming round 13 December 2026, no polish loop).

Newcomer view on 412x915 with touch and 1280x800 with a pen, against the shots and this loop's e2e run through the shared lock (185 of 185 passed on Chromium, among them flows.spec.ts with pen events, with touch alone and with the keyboard alone).

| Flow | Steps | Will the user know what to do? | Result |
| --- | --- | --- | --- |
| Write and save | open, write (1) | Paper is there at once, the active pen is highlighted; ink.add at pen-up (e2e). | ok |
| Change pen colour | tap active pen, tap a colour (2) | Popover: Stiftart, Farbe in one row of 7, Breite; the dot changes at once. | ok |
| Undo and redo | Rückgängig, Wiederholen (1 each) | Wiederholen appears in its reserved slot without moving anything (editor-redo). Two- and three-finger taps covered by e2e. | ok |
| Erase | tap Radierer, drag; tap again for options | Eraser popover: Ganze Striche or Genau, size. | ok |
| Select and act | Lasso, circle ink, Farbe / Kopieren / Löschen | On the phone the pressed Lasso first ends the selection, as specified. "Auf Seite verschieben…" has an icon that cannot be guessed. | ok with a hesitation |
| Zoom | ⋮, Verkleinern or Vergrößern, or pinch (2) | Same at every width. Seitenbreite reads as a label before a button. | ok with a hesitation |
| Jump to a page | ⋮, Seitenübersicht, tap a tile (3), or G | Numbered thumbnails, blank page with dashed edge and "Leere Seite"; Esc closes. | ok |
| Trash a page, take it back | ⋮, Seite in den Papierkorb, Rückgängig (3) | Toast names the page and offers Rückgängig for 10 s, at the bottom centre on every width, above the bottom bar on the phone; the top of the page stays clear. | ok |
| Trash the lecture | ⋮, last entry (2) | Sits behind its own separator after Einstellungen…, away from the page entry. | ok |
| Error | unknown lecture | Heading, "Deine Notizen sind auf diesem Gerät sicher.", Erneut versuchen, Zurück. No invented lecture number. | ok |
| V key | press V | Nothing opens. | ok |

## Findings

1. Selection icon "Auf Seite verschieben…" (see ux-audit.md 2). Not cosmetic, known and accepted.
2. Seitenbreite row ambiguity (see ux-audit.md 3). Not cosmetic, known and accepted.
