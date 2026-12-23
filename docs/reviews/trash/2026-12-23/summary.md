# Beauty round: Papierkorb (`trash`), 23 December 2026

- Screen: `trash` (spec `docs/screens/trash.md`)
- Date: 23 December 2026
- Change note: shared menus, cards and the empty state changed with the Test 3 screens
- Loops: 1 (rated together with the second loop of the other screens)
- Tier: rare screen, bar 8 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; rare screen: every counted score reaches the bar of 8, and the open points become issues)

## Scores of loop 1

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 800x1280 | 9/8/8/8 | 8/8/8/9 | 8/8/8/8 | Nein |
| 1280x800 | 9/8/8/8 | 8/8/8/9 | 8/8/8/8 | Nein |
| R1 landscape | 9/8/8/8 | 8/8/8/9 | 8/8/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Nothing in this screen itself; it was rated because the shared menu, dialog and list frame changed.

## The points the last raters still name

1. ⋮ of the page stands beside the title, not at the right edge as in the library and the course.
2. Two ⋮ menus with one entry each; with one deleted lecture they do the same.
3. "Wiederherstellen" needs a third line per entry on the phone (110 px instead of 73 px).
4. The date is written out, elsewhere it is 22.01.2027.
5. The states after Wiederherstellen and before Papierkorb leeren have no picture.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
