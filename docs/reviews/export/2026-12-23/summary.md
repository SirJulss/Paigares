# Beauty round: Exportieren (`export`), 23 December 2026

- Screen: `export` (spec `docs/screens/export.md`)
- Date: 23 December 2026
- Change note: new screen of Test 3: export sheet, progress card and result
- Loops: 3
- Tier: rare screen, bar 8 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; rare screen: every counted score reaches the bar of 8, and the open points become issues)

## Scores of loop 3

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 800x1280 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 1280x800 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| R1 landscape | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/7/7/7 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |
| 2 | 8/8/8/7 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |
| 3 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Loop 1 to 2: one edge for title, choices and pages; the note about unread readings with the way to check them; quieter thumbnails.
- Loop 2 to 3: three thumbnails per row on the phone; the hint for an empty choice in the footer, without a jump; a lower progress card.

## The points the last raters still name

1. Four left edges in the sheet (16, 18, 20 and 24 px).
2. After "PDF gespeichert" there is no "Öffnen", and the message stands at the bottom centre while the progress stood at the bottom right.
3. A lecture with one page still has a tick; without it there is only an error.
4. The empty state has "Schließen" and ✕, which do the same.
5. "Es läuft schon ein Export." is quiet text beside a button that still looks ready.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
