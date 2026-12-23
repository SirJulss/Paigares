# Beauty round: Kurs (`course`), 23 December 2026

- Screen: `course` (spec `docs/screens/course.md`)
- Date: 23 December 2026
- Change note: "Weiterschreiben" for the lecture of today, the drop hint, slides in the previews and the rename field
- Loops: 3
- Tier: frequent screen, bar 9 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; written exception under the owner's decision of 20 December 2026 after three loops, see [decision.md](decision.md): no cap, no "zu viel", only cosmetic findings, which become issues)

## Scores of loop 3

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| 800x1280 | 9/9/9/8 | 9/8/8/9 | 9/8/8/8 | Nein |
| 1280x800 | 9/9/9/9 | 9/9/9/9 | 9/9/9/9 | Nein |
| R1 landscape | 9/9/9/8 | 9/8/8/9 | 9/8/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/8/8/7 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |
| 2 | 8/8/8/8 | 8/9/8/9 | 8/8/8/8 | 8/9/8/9 |
| 3 | 9/8/8/8 | 9/8/8/8 | 9/9/9/9 | 9/8/8/8 |

## What changed in the loops

- Loop 1 to 2: "Weiterschreiben" instead of a second lecture on the same day, larger pages, an empty state with one action.
- Loop 2 to 3: "Seite 2 von 3" under the previews of a row that starts later, quieter loading sheets, a plus for "Neue Vorlesung", the rename field over the full width on the phone.

## The points the last raters still name

1. The line below the rename field stands 2 px under its frame; 6 to 8 px are enough.
2. The rename field follows the length of the name, so ✓ moves while one types.
3. On touch nothing says how to leave the rename field without saving.
4. On the phone the card "Papier" has 24 px on its left and 4 px on its right.
5. The empty state and the error state use other type sizes than the same states of Kurse, and "Erneut versuchen" stands at another place on the phone.
6. On the phone the header scrolls away.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
