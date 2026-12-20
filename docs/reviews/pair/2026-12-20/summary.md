# Beauty round: Koppeln (pair)

- Screen: `pair` (spec `docs/screens/pair.md`, section "As built in Test 2"): the form Mit Heimserver verbinden, the surface Weiteres Gerät koppeln, the confirmation „…“ trennen and the section Heimserver of Einstellungen
- Date: 20 December 2026
- Change: first build of the Koppeln flow for Test 2, browser build against the MockBackend's home server scenarios (`?mock=demo&server=…`)
- Tier: rare screen, bar 8 (ADR-0036 names Koppeln; every registry action of the spec has frequency R, and `nav.back` does not decide the tier)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1; light and dark; 18 states; 144 shots per round, not in the repository (round 3: `/tmp/claude-0/s/148651424614/scratchpad/shots/pair-r3b`); `metrics.json` of round 3 is beside this file
- Loops: three rounds with two raters each in fresh contexts, two polish loops (`polish-1.md`, `polish-2.md`); the six review reports belong to round 1 and were fixed in polish 1

Result: pass (uncalibrated; rare screen not blocked after three loops, ADR-0036 and the skill's step 9; the lower score is Praktikabilität 7 from one rater, the open findings are issues #80, #81, #82 and #83, see decision.md)

## Scores

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität. "Zu viel auf dem Bildschirm?" was Nein in every round and on every viewport.

| Round | 412x915 | 800x1280 | 1280x800 | R1 |
| --- | --- | --- | --- | --- |
| 1 (both raters) | 8 / 7 / 7 / 7 | 8 / 7 / 7 / 7 | 8 / 7 / 7 / 7 | 8 / 7 / 7 / 7 |
| 2 (both raters) | 8 / 8 / 8 / 7 | 8 / 7 / 7 / 7 | 8 / 7 / 7 / 7 | 8 / 7 / 7 / 7 |
| 3, rater 1 | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 |
| 3, rater 2 | 8 / 8 / 8 / 8 | 8 / 8 / 8 / 8 | 8 / 8 / 8 / 8 | 8 / 8 / 8 / 8 |
| 3, counted | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 | 8 / 8 / 8 / 7 |

Rounds 1 and 2 failed on layout shifts (Gesamtwirkung) and on practicality defects: the copy confirmation hidden behind the sheet, the loopback address offered to other devices, the https dead end, three inline Trennen buttons. Polish 1 and 2 fixed them. In round 3 no cap applies (`metrics.json`, 0 of 144 shots; a 24 px row target found before round 3 was fixed in 1913721).

## Caps in round 3

None applies: overflow 0, smallest text 14 px, smallest target 48 (40 with the mouse at 1280x800), no console errors, at most 4 type sizes and 3 weights, no layout shift. `pageShare` does not apply (no page on this screen). The control count of `metrics.json` misses the form fields and section rows; both raters counted by hand (issue #83).

## Open findings (issues)

- #80 the pairing sheet's instruction contradicts its loopback warning; the unreachable error for a loopback address blames the server
- #81 order Code/Adresse in the sheet against the form, the form intro sentence, uneven gaps and the empty band in the dialog
- #82 device rows promise a detail page, OS-only device names, two presses to connect, two exits on the done page
- #83 beauty-shots does not count form fields, buttons and section rows
