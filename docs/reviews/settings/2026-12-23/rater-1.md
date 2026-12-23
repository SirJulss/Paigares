Rubric ea3574be2877
Anchors: none (the owner chooses them later; anchor check skipped)

Screen: `settings` (Einstellungen), tier rare; rows and switches are content. Rater 1. Seen: all 24 pictures of the screen, all its rows in `metrics.json`.

`metrics.json`, all states and sizes: `errors` none, overflow 0, smallest target 48 px (412, 800, r1) and 40 px (1280), smallest font 14 px, 4 type sizes (14, 16, 20, 26), 3 weights, no computed caps.

Findings that hold for all four sizes (named again below where they show most):

- "Dieses Gerät liest mit qwen3-vl-2b-q4." names a model file. No student can use this, and it does not answer the question the row raises: what "Automatisch" does differently from "Dieses Gerät".
- "Stift" and "Textmarker" with type, colour and width: nothing says whether this sets the pen in use now or the default for new lectures. I cannot tell it from the pictures, which is a finding.
- "Dunkel", "Dunkles Thema", "Paigares Dunkel" stand within 100 px of each other (in light "Hell", "Helles Thema", "Paigares Hell"): one word three times.
- Three frame styles on one page: segments and select in a strong grey (#868b94 on light, #6b7280 on dark), cards in a faint one (#e2e2df, #2f3238), switch rows with none.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); the rest is content of a rare screen
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Stays with the title while scrolling (`settings-reading`). |

- Minimalismus: the model name, the threefold "Hell" and the strong frames around every segment; the explanations under "Schreibhand" and "Mit dem Finger schreiben" are needed, the one under "Handschrift lesen" is not in this form.
- Gesamtwirkung, both themes: the segments end at x 247, 280, 170, 222 and 326, while select, cards and switches end at 396. Five ragged ends down one column make the page restless; the strongest lines on the screen belong to the least important boxes.
- Praktikabilität: two findings, "Automatisch" against "Dieses Gerät" is not explained, and the purpose of "Stift" and "Textmarker" stays open.
- Praktikabilität: both gesture rows wrap into two lines because each is a full sentence ("Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt").
- Colour dots at 52 px spacing, width slider with its value in mm, open and closed rows: usable with the thumb. Loading and error exist and hold the same edges; "Erneut versuchen" stands at the top here and at the bottom edge in `library-error`.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); almost the whole page fits one screen
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Beside the title, 48 px. |

- Gesamtwirkung, both themes: two ways of building a row alternate. The gestures have the text on the left and the switch on the right edge; "Schreibhand", "Mit dem Finger schreiben" and "Handschrift lesen" have the label above and the control on the left, with 440 to 600 px of empty line beside it. The eye changes sides three times.
- Minimalismus: the select for "Paigares Hell" is 752 px wide for two words, in the strongest frame on the page; frames and the repeated word as above.
- Praktikabilität: "Schreiben" carries six topics, from pen colour to who reads the handwriting; "Handschrift lesen" depends on the Heimserver and stands in another section. The model name and the open question about "Stift" as above.
- Good and to be kept: colour and width side by side in the open row, so the row grows by only 211 px.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); no other control outside the rows
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px with the mouse, stays while scrolling. |

- Gesamtwirkung, both themes: Darstellung and Sprache, two things set once, fill the upper half; "Schreibhand" is cut by the window edge and "Handschrift lesen" and "Heimserver" are out of sight. With label and control in one line the page would be about a third shorter.
- Gesamtwirkung, both themes: strong segment frames against faint card frames, segment ends at x 483, 516, 406, 458 and 562 against the edge at 1028.
- Minimalismus: model name, "Dunkel" three times, frames.
- Praktikabilität: "Automatisch" against "Dieses Gerät" and the purpose of "Stift" and "Textmarker" stay unexplained. The switches are about 290 px and more away from their sentences.

### settings, r1 (1920x1080)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); the rest is content
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px for pen and finger. |

- Gesamtwirkung, both themes: one narrow column with ragged segments on the left and switches on the far right; "Handschrift lesen" is cut at the lower edge although two thirds of each row are empty.
- Minimalismus: model name, "Hell" three times, frames; the select spans 776 px for "Paigares Hell".
- Praktikabilität: targets hold for pen and finger; the two open questions ("Automatisch" against "Dieses Gerät", purpose of "Stift" and "Textmarker") remain.

## Five most important changes

1. "Handschrift lesen": replace "Dieses Gerät liest mit qwen3-vl-2b-q4." by one sentence that says what "Automatisch" does compared with "Dieses Gerät"; take the model name off the screen. All viewports.
2. "Darstellung", "Sprache", "Schreibhand", "Mit dem Finger schreiben", "Handschrift lesen": put label on the left and segments on the right edge in one line, as the switch rows already do; on the phone make the segments as wide as the column. One right edge, and a shorter page. 800, 1280, r1; 412 with full width.
3. "Stift" and "Textmarker": say in the row what it sets (the default for new lectures or the pen in use); if it only repeats the pen field of the editor, remove it here. All viewports.
4. "Helles Thema" and "Dunkles Thema": combine to "Thema", since the chosen segment and the value already say light or dark. All viewports.
5. Gestures: shorten to a label each, for example "Zwei Finger: rückgängig, drei: wiederholen", so that each fits one line. 412.
