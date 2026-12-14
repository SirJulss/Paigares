# walkthrough, Papierkorb, loop 0

Newcomer view. Entry is Bibliothek ⋮ › Papierkorb (flows.spec uses the same route). Phone is 412x915 with touch, desktop 1280x800.

## Flow A: bring a lecture back

1. Bibliothek ⋮ opens the menu; the entry "Papierkorb" is visible. (1 tap)
2. Papierkorb opens: title, "1 Eintrag", one row "Vorlesung 8, Programmieren, wird am 12. Januar 2027 gelöscht". The user sees when it goes and what it is. (0 taps)
3. "Wiederherstellen" is the only text button in the row, in the accent colour. (1 tap)
4. Result: the row goes, the toast reads „Vorlesung 8“ ist wiederhergestellt. with Rückgängig, the list shows "Der Papierkorb ist leer" with the 30-day rule. Focus lands on the heading when the list empties.
Steps: 3 taps from Bibliothek. No hidden step, no dialog. The flows.spec runs for pen events, touch and keyboard alone all passed in the loop 0 e2e run (85 of 85).

## Flow B: delete one item for good

1. Row ⋮ (tooltip "Mehr zu „Vorlesung 8“"). (1 tap)
2. "Endgültig löschen", in danger colour with an icon. (1 tap)
3. Dialog „Vorlesung 8“ endgültig löschen? / Das lässt sich nicht rückgängig machen. Abbrechen has focus. On the phone both buttons sit at the foot, Abbrechen lowest. (1 tap to confirm)
Cancel and Esc both return focus to the row ⋮ (probed). Total from the list: 3 taps. A newcomer cannot trigger it by accident: two taps plus a named confirmation.

## Flow C: empty the trash

1. Header ⋮ right behind the title (tooltip "Mehr zum Papierkorb"), 2. "Papierkorb leeren", 3. dialog with the count ("1 Eintrag endgültig löschen?"). 3 taps. The header ⋮ is not in the column of the row ⋮ (e2e green at both sizes).

## Flow D: trash a lecture and restore it (cross-screen)

Covered by flows.spec (pen, touch, keyboard). All three passed.

## Points where a newcomer could hesitate

- The ⋮ sits next to the title, not at the screen's right edge, as the spec decided. It is found by its position beside the title; no one failed here in the e2e flows.
- Only a lecture is shown in the demo; how a trashed page or course reads in a row was not walked because no shot shows it (see ux-audit item 2).

No step count above the plan's.
