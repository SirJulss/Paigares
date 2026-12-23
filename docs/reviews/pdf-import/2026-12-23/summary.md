# Beauty round: PDF hinzufügen (`pdf-import`), 23 December 2026

- Screen: `pdf-import` (spec `docs/screens/pdf-import.md`)
- Date: 23 December 2026
- Change note: new screen of Test 3: drop hints, choice of the course, progress, result and errors
- Loops: 3 (rater 2 rated the third loop again after a fix, section "Recheck" in the file; those scores count)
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
| 412x915 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| 800x1280 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| 1280x800 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |
| R1 landscape | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/7/7/7 | 8/7/7/7 | 8/7/7/7 | 8/7/7/7 |
| 2 | 7/7/8/7 | 8/7/7/7 | 8/7/7/7 | 8/7/7/7 |
| 3 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 | 9/8/8/8 |

## What changed in the loops

- Loop 1 to 2: a drop hint that names the target, one card for progress and errors, the note about PDFs without text in the result.
- Loop 2 to 3: the choice of the course over a dimmed list, a drop frame that reads in the light theme, "PDF wählen…" on errors, lower cards, the lecture's name in the result.
- In loop 3, after the first rating of rater 2 (8/7/7/8 on 1280x800): the tooltip "PDF hinzufügen…" goes away with the press; it hung over the page until the import was done.

## The points the last raters still name

1. The result appears at the bottom centre, the progress stood at the bottom right.
2. "Öffnen" in the result could say what it does while the lecture is on screen ("Zu den neuen Seiten").
3. "Lege eine PDF nach der anderen ab." does not say first that nothing was imported.
4. The note about a PDF without text wraps to a third line with one word.
5. "In welchen Kurs?" has no "Kurs anlegen", and in the light theme the names behind it stay readable.
6. The card can say "Seite 0 von 12" for a moment.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
