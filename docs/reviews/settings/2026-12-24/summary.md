# Beauty round: Einstellungen (`settings`), 24 December 2026

- Screen: `settings` (spec `docs/screens/settings.md`)
- Date: 24 December 2026
- Change note: what stands under "Handschrift lesen" when the program that reads is missing or keeps failing
- Loops: 2
- Tier: rare screen, bar 8 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2
- The other reports of this folder are written by the agent that also made the changes; the raters are independent of it
- States: `settings-no-runtime`, `settings-reader-failing`; the rest of the screen was rated on 23 December and did not change

## Scores of loop 2, the last rating

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität. `rater-1.md` and `rater-2.md` hold the reports of this loop for this screen, unchanged.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/8/8/8 | 8/9/9/8 | 8/8/8/8 | Nein |
| 800x1280 | 9/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| 1280x800 | 9/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |
| R1 landscape | 9/8/8/8 | 8/8/8/8 | 8/8/8/8 | Nein |

Caps: none, in both loops. `metrics.json` belongs to the pictures after the last change: no overflow, no console error, nothing under 14 px, targets 48 px on touch and 40 px with a mouse, 1 controls at rest.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 9/9/9/7 | 9/8/8/7 | 9/8/8/8 | 9/8/8/8 |
| 2 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Loop 1 to 2: the line became a warning with the fill and sign of the pairing sheet, Erneut versuchen stands under it, the text names the handwriting and is shorter. On Android it says that the ink is not read on this device.

## Changed after the last rating, not rated again

Rater 1 measured the border and asked for the names to be set apart, both raters named the right edge ([polish-2.md](polish-2.md)).

- The border of the button on the warning fill had 2.72:1 (light) and 2.65:1 (dark). It has the warning colour now, 3:1 or more in all 19 themes, with a test that fails without it.
- The warning ends at the right edge of the cards.
- `llama-server` and `PAIGARES_LLAMA_SERVER` stand in the code font. This is the only place that names them now.

## The points the last raters still name

1. Nothing explains "Automatisch" and "Dieses Gerät" (known since 23 December).
2. The two names cannot be copied with a button, and nothing says where to get the program.
3. "Code 127" and "Prüfe es" say little to somebody who does not know the program.
4. "Nicht verbunden." and "Mit Heimserver verbinden" say nearly the same; the line is larger than the other hints.

Found by the review, older than this round: at 320 px the theme select makes the page 12 px too wide.

They stand in issue 115.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.

Result: pass (uncalibrated; rare screen: every counted score reaches the bar of 8, and the open points become issues)
