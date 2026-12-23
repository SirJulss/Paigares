# Beauty round: Einstellungen (`settings`), 23 December 2026

- Screen: `settings` (spec `docs/screens/settings.md`)
- Date: 23 December 2026
- Change note: the row "Handschrift lesen", the hint under the finger switch, and the shared polish of the Test 3 screens
- Loops: 2
- Tier: rare screen, bar 8 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; rare screen: every counted score reaches the bar of 8, and the open points become issues)

## Scores of loop 2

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
| 1 | 8/7/7/8 | 8/7/7/8 | 8/7/7/8 | 8/7/7/8 |
| 2 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |

## What changed in the loops

- Loop 1 to 2: one column edge for the groups, quieter dividers, the select in the family of the other fields, the finger switch with a one-line hint.
- After loop 2: the reading line says who reads instead of naming the model file.

## The points the last raters still name

1. The segments of the choices end at five different places down the column on the phone.
2. The chosen segment is hard to see: 1.15:1 against its neighbours in the light theme, 1.38:1 in the dark one.
3. The two gesture rows are full sentences and wrap to two lines on the phone.
4. "Erneut versuchen" stands at the top here and at the foot in the library.
5. Nothing says what "Automatisch" does compared with "Dieses Gerät".

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
