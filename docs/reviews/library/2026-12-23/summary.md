# Beauty round: Kurse (`library`), 23 December 2026

- Screen: `library` (spec `docs/screens/library.md`)
- Date: 23 December 2026
- Change note: rows, create form, drop hint and menus of Test 3
- Loops: 3
- Tier: frequent screen, bar 9 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; every counted score reaches the bar of 9)

## Scores of loop 3

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | Nein |
| 800x1280 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | Nein |
| 1280x800 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | Nein |
| R1 landscape | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 9/9/9/8 | 8/9/9/8 | 8/9/9/8 | 8/8/8/8 |
| 2 | 9/9/9/8 | 9/9/9/8 | 9/9/9/8 | 9/8/8/8 |
| 3 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 |

## What changed in the loops

- Loop 1 to 2: two-line rows with the count and the last date, the form for a new course above the list, one edge for rows and menus.
- Loop 2 to 3: the create form keeps its height when the name is missing.

## The points the last raters still name

1. "zuletzt am" does not say which event the date belongs to; in the example data it is later than the newest lecture.
2. The create form keeps an empty line where its hint or error stands.
3. An invalid name has a red frame inside the green focus ring.
4. The field "Name des Kurses" is up to 776 px wide on larger windows.
5. ⋮ stands 3 px beside the axis of the chevrons.
6. "Noch keine Kurse" repeats the title above it.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
