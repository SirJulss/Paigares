# Beauty round: Reinschrift (`latex-panel`), 23 December 2026

- Screen: `latex-panel` (spec `docs/screens/latex-panel.md`)
- Date: 23 December 2026
- Change note: new screen of Test 3: the Reinschrift beside or under the page, with the check list and corrections
- Loops: 3 (both raters rated the third loop again after a fix, section "Recheck" in their files; those scores count)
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
| 412x915 | 9/8/8/8 | 9/9/9/8 | 9/8/8/8 | Nein |
| 800x1280 | 8/8/8/8 | 9/9/9/8 | 8/8/8/8 | Nein |
| 1280x800 | 8/8/8/8 | 9/9/9/8 | 8/8/8/8 | Nein |
| R1 landscape | 8/8/8/8 | 9/9/9/8 | 8/8/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/8/8/6 | 7/7/7/6 | 7/8/8/7 | 7/8/8/7 |
| 2 | 8/7/8/8 | 8/8/8/7 | 8/8/8/7 | 8/8/8/7 |
| 3 | 9/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Loop 1 to 2: the panel under the page in portrait, "Stimmt so", one entry for equal readings, the error of the LaTeX field in words.
- Loop 2 to 3: the ink of every place of a repeated reading, the list goes on by itself after a decision, visible rows for other readings, one tick in "Lesen als…", one column edge.
- In loop 3, after the first ratings (rater 1: 9/8/8/8, 8/8/8/7, 8/8/8/8, 8/8/8/8; rater 2: 9/9/9/8, 8/8/8/8, 9/8/9/9, 9/9/9/9): the page's own place is no longer shown twice, the other samples are lower so that "Stimmt so" and the other readings are in view when an entry opens, the places stay named while the LaTeX is edited, and the frame on the page keeps its distance from the ink.
- After the second ratings of loop 3: one size for the samples of an entry, larger where the panel is tall.

## The points the last raters still name

1. On the phone the line "3 Lesarten korrigiert." shows neither the reading that was taken nor "Rückgängig"; the way back is to open the entry again.
2. The check list opens with every entry closed; the first one could be open.
3. The current reading is centred, the other readings start at the left, and nothing marks the sign in which they differ (ε and ϵ).
4. "Stimmt so" and "LaTeX bearbeiten" look alike; the gaps in an open entry are uneven.
5. Nothing says that the third place of "3×" is the one framed on the page.
6. The course name stands in the bar and again in the panel.
7. In portrait the last row of an open entry is cut by 3 px.
8. "Befehl kopieren" copies the command without the `--data` its text asks for.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
