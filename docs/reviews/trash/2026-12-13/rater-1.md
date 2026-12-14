Rubric 7895750d2a4c
Anchors: none

Counting note: `metrics.json` counts 2 controls at rest (`nav.back`, `more.open`). The row actions "Wiederherstellen" and the row ⋮ can be focused and tapped at rest, so I count them as well: 4 controls with the one captured entry. They are not page content. Each extra entry adds 2 row controls, but the budget limits screen chrome, so this does not change the verdict. The 2-per-row growth is noted under question 6.

Frequency note: this is a rare-tier screen (bar 8, ADR-0036). All its actions are W or R by nature. The screen itself sits behind a menu, so "Wiederherstellen" at rest is the job of the screen and does not count against it.

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 4 controls at rest (Zurück, header ⋮, Wiederherstellen, row ⋮), 2 in the confirm sheet. Well under the budget of 8 and 6; nothing is shown twice.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Header ⋮ (more.open) | Ja | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Its content is not captured, so a newcomer cannot tell what it does. It sits in the same column as the row ⋮ 105 px below, so two identical glyphs are stacked. If it holds one action, it is a one-item menu. |
| Wiederherstellen | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | Next to the title, it squeezes the meta line into a 140 px column, which wraps into 3 ragged lines |
| Row ⋮ | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | A newcomer cannot see that "Endgültig löschen" is behind it. It adds 2 controls per row. |
| Endgültig löschen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `errors`: none. Overflow 0, smallest type 14 px, smallest target 48. Loading, empty, error and confirm states are all captured.
- Row layout: "Programmieren, wird / am 12. Januar 2027 / gelöscht" wraps to 3 lines in about 140 px while 180 px to its right are taken by "Wiederherstellen". The row is 112 px tall and the right side looks empty. This is the tablet layout made narrower, not a phone layout.
- The loading skeleton rows are 73 px tall but the ready row is 112 px, so the list jumps when loading ends (consistency).
- The confirm bottom sheet is good: full-width 48 px buttons in the thumb zone, with the destructive button on top in red and in salmon on dark. It should survive later changes.
- "1 Eintrag" is a count line with a 13 to 14 px label that repeats what the single card shows. It is a small extra type level.
- Digits are set with a slashed or dotted zero ("2027", "30 Tage"). In prose this reads like code and is restless at the size of the meta line.
- The card frame plus radius around a single row works but adds weight. In dark mode the card border is barely visible, which is fine.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 4 controls at rest, 2 in the confirm dialog. Under the budget of 12 and 6.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Header ⋮ (more.open) | Ja | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Content unknown. It sits in the same x column as the row ⋮ (742 px), so two identical glyphs are stacked. |
| Wiederherstellen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Row ⋮ | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | The permanent delete is hidden behind a generic glyph. 2 controls per row. |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `errors`: none. Overflow 0, targets 48, smallest type 14 px. All states captured.
- The row sits on one line with the title and meta left, the action right. Edges are shared with the header (24 px gutter, ⋮ columns aligned). It is calm.
- Slashed zero in "2027" (cosmetic).
- The "1 Eintrag" line and the card frame are the only parts that could go without loss (Minimalismus).
- The centred dialog with 48 px buttons and the order Abbrechen, then Endgültig löschen on the right is correct for this width.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 4 controls at rest, 2 in the confirm dialog. Under the budget of 12 and 6.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none passed. The target check is borderline, see below.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px target, too small for a finger if this landscape size is a touch convertible |
| Header ⋮ (more.open) | Ja | Ja | Nein | Ja | Nein | Nein | Nein | Ja | Content unknown. It is stacked over the row ⋮ in the same column. Target is 40 px. |
| Wiederherstellen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Row ⋮ | Ja | Nein | Nein | Ja | Nein | Ja | Ja | Ja | Generic glyph for the delete. Target is 40 px. |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px tall |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px tall |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `errors`: none. Overflow 0, smallest type 14 px.
- `smallestTarget` is 40 at 1280x800 but 48 at r1 (1920x1080). The smaller landscape size is the one most likely to be a touch convertible or a tablet in landscape with a pen, and it gets the smaller targets. The dialog buttons visibly shrink to 40 px. This is borderline under the target check.
- The 776 px column is centred and shares edges with the header. It is calm.
- Slashed zero in "2027" and "30 Tage" (cosmetic).

### trash, r1
Zu viel auf dem Bildschirm? Nein: 4 controls at rest, 2 in the confirm dialog. Under the budget of 12 and 6.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Header ⋮ (more.open) | Ja | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Content unknown. It sits 570 px from the title, alone at the edge of the column, stacked over the row ⋮. |
| Wiederherstellen | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | About 250 px of empty space separates it from the meta text it acts on |
| Row ⋮ | Ja | Nein | Nein | Ja | Ja | Ja | Ja | Ja | Generic glyph for the delete. 2 controls per row. |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `errors`: none. Overflow 0, targets 48, smallest type 14 px. All states captured.
- At 1920 px the row is a long, thin bar: title and meta on the far left, the action on the far right. The eye has to cross the gap. Four fifths of the screen is empty background. This is acceptable for a rare screen, but the first impression is sparse rather than composed (Gesamtwirkung 8).
- In the dark loading state the skeleton separators and the card border are three faint grey layers. It holds, but only just.
- Slashed zero in "2027" (cosmetic).

## Five most important changes

1. Row layout on 412x915: put title and meta at full width, with "Wiederherstellen" and the row ⋮ on a line below, aligned right, or make the stacked layout really stack. The meta then fits on 1 to 2 lines instead of 3, and the row no longer leaves 180 px empty under the action.
2. Loading skeleton on 412x915: match the skeleton row height to the ready row (112 px, or whatever height change 1 gives) so the list does not jump when loading ends.
3. Targets on 1280x800: raise `nav.back`, `more.open`, the row ⋮ and the dialog buttons from 40 to 48 px, as r1 already has. This size is a touch and pen convertible.
4. Header ⋮ (`more.open`) on all viewports: if it holds only one action, combine it with the row menu or label it with a tooltip. Then move it out of the column of the row ⋮ so two identical glyphs are not stacked. Its content was not captured, which is a finding in itself.
5. Digits in prose on all viewports: turn off the slashed or dotted zero in the meta line, the empty text ("30 Tage") and the dialog. While at it, consider dropping the "1 Eintrag" count line when the list is short.
