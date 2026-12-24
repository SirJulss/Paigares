# Beauty round: Reinschrift (`latex-panel`), 24 December 2026

- Screen: `latex-panel` (spec `docs/screens/latex-panel.md`)
- Date: 24 December 2026
- Change note: what the panel says when the program that reads the handwriting is missing or keeps failing, and on a device that cannot read
- Loops: 2
- Tier: frequent screen, bar 9 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2
- The other reports of this folder are written by the agent that also made the changes; the raters are independent of it
- States: `latex-panel-no-runtime`, `latex-panel-reader-failing`, and from loop 2 `latex-panel-android`; the rest of the panel was rated on 23 December

## Scores of loop 2, the last rating

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität. `rater-1.md` and `rater-2.md` hold the reports of this loop for this screen, unchanged.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 800x1280 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 1280x800 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| R1 landscape | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |

Caps: none, in both loops. `metrics.json` belongs to the pictures after the last change: no overflow, no console error, nothing under 14 px, targets 48 px on touch and 40 px with a mouse, 1 (phone) and 10 controls at rest.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 8/7/7/5 | 8/8/8/7 | 8/8/8/6 | 8/8/8/8 |
| 2 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Loop 1 to 2: strips of ink were cut off at the right on the phone and at 1280 px, because the panel's content was up to 151 px wider than the panel; the raters gave Praktikabilität 5 and 6 for it. They are scaled down to the column now, with a test at both sizes. The message became a warning with the fill and sign of the pairing sheet, with shorter text. On Android one sentence stands there without a button.

## Changed after the last rating, not rated again

Rater 1 measured the border, both raters named the rest. The border, the edges and the new notice have tests ([polish-2.md](polish-2.md)).

- The border of the button on the warning fill had 2.72:1 (light) and 2.65:1 (dark). It has the warning colour now, 3:1 or more in all 19 themes. This was more than a cosmetic point.
- Under the text the button starts where the text starts, and the sign stands on the first line of the text with and without a button beside it.
- The panel says in one sentence that a program is missing and offers Einstellungen öffnen. PATH, the names one types and the exit code stand only in Einstellungen.
- At 1280 px the button stands under the text, so it no longer squeezes it into three ragged lines. The notice is higher there for it (118 px instead of 87 px when the program fails).

## The points the last raters still name

1. The Android notice stays for good and does not say whether readings from another device appear here.
2. Strips of ink end at different right edges.
3. On the phone the X stands in the top right corner, away from the thumb.
4. In portrait only Σ in the bar closes the panel.
5. At 1280 px the ink in the panel looks slightly soft (one rater).

They stand in issue 110.

## Decided by the owner or the plan, so not a finding

- Σ stands for the Reinschrift.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.

Result: pass (uncalibrated; written exception under the owner's decision of 20 December 2026 after two loops, see [decision.md](decision.md): no cap, no "zu viel", only cosmetic findings left, which become issues)
