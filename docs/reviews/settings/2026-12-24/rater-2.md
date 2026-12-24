Rubric ea3574be2877
Anchors: none

**Basis**
- I opened all 72 pictures and read all 72 rows of `metrics.json`. Light and dark have identical metrics.
- The metrics show `consoleErrors` empty, `overflow` 0, smallest font 14 px, and smallest target 48 (40 at 1280x800, mouse only) in every row.
- `metrics.json` has no fields for frequency, contrast, step counts, radii or axe. I could not check those caps against numbers. The frequency judgements below are mine.
- I read contrast from the pixels. The lowest text value I found is 4.63:1, the selected segment "Automatisch" in light. The slide message is 6.0:1 and the warning text 12.4:1 light, 10.1:1 dark.
- `pageShare` is null for `latex-panel` and `settings`, so no Seitenanteil cap is applied there.
- "Erneut versuchen" appears in neither `counted` nor `contextControls`. By the counting rule it counts, so I give both numbers.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" (budget 8); the settings rows are the content of this screen.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none. The rubric leaves one point open: it counts segmented controls per segment but excludes list rows, and the metrics treat every setting as content. If switches, segments and rows counted, this picture would stand at 11, or 12 with "Erneut versuchen", against a budget of 8.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Nothing explains how "Automatisch" differs from "Dieses Gerät" |

- Minimalismus: the grey lines under "Schreibhand" and "Mit dem Finger schreiben" are hints that are read once. "Nicht verbunden." and the row "Mit Heimserver verbinden" say nearly the same thing.
- Gesamtwirkung, both themes: "Nicht verbunden. Deine Notizen sind auf diesem Gerät." is larger than the other grey explanations, which are 14 px. This is cosmetic.
- Praktikabilität: "Code 127" is a raw exit code, and "Prüfe es" does not say how.
- Praktikabilität: the installation advice has no command and no link, and the variable name does not stand out from the sentence.
- Praktikabilität: "Handschrift lesen" is the only one of the three choices without an explanation, exactly where the student has to decide something.
- Must survive a change: the warning stands directly under the setting it belongs to, and its button aligns with its text.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" (budget 12); the settings rows are the content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |

- Minimalismus: permanent hint lines, and the doubled statement about the Heimserver.
- Gesamtwirkung, both themes: the warning box ends at x 614, while the fields, cards and switches end at x 776. It shares its right edge with nothing.
- Gesamtwirkung, both themes: the Heimserver line is larger than the other grey explanations.
- Praktikabilität: "Code 127", the installation advice without a command or link, and the unexplained "Automatisch".

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" (budget 12); the settings rows are the content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (targets 40 with a mouse only)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |

- Minimalismus: permanent hint lines, and the doubled statement about the Heimserver.
- Gesamtwirkung, both themes: the warning box ends at x 842, the column at x 1028. The Heimserver line is larger than the other grey explanations.
- Praktikabilität: "Code 127", the installation advice without a command or link, and the unexplained "Automatisch".

### settings, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" (budget 12); the settings rows are the content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |

- Minimalismus: permanent hint lines, and the doubled statement about the Heimserver.
- Gesamtwirkung, both themes: the warning box ends at x 1162, the column at x 1348. The Heimserver line is larger than the other grey explanations.
- Praktikabilität: "Code 127", the installation advice without a command or link, and the unexplained "Automatisch".

## Five most important changes

1. **Warning in `latex-panel` (`latex-panel-no-runtime`), all four viewports: move the instructions.** Keep one sentence in the panel, that the program for reading is missing, plus a way to "Handschrift lesen" in the settings. PATH and PAIGARES_LLAMA_SERVER then stand only in the settings. This shortens the 110 px band on the phone and ends the dead end.
2. **`editor-slide-wait-missing`, all four viewports: combine the message with the way to the connection.** The settings already have the row "Mit Heimserver verbinden". The message should lead there instead of only asking for it.
3. **"endet mit Code 127" in `latex-panel` and `settings`, all four viewports: move the code out of the main sentence.** Say first in plain words that the program does not start and what to do, and put the code last as a detail.
4. **Empty slide area in `editor-slide-wait`, `editor-slide-wait-server` and `editor-slide-wait-missing`, all four viewports: remove the writing grid there while the slide is missing.** The message is then readable and the area looks like a missing slide. In the dark theme, use a dark surface until the slide arrives, because 83 to 93 % of the screen is white now.
5. **Edges of the warning: move them onto shared lines.** On `latex-panel` 412x915, move "Erneut versuchen" under the text, as in the settings. On `latex-panel` 800x1280 and r1, align the icon with the first text line. On `settings` 800x1280, 1280x800 and r1, extend the box to the column's right edge.
