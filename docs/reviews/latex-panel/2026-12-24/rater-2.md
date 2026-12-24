Rubric ea3574be2877
Anchors: none

**Basis**
- I opened all 72 pictures and read all 72 rows of `metrics.json`. Light and dark have identical metrics.
- The metrics show `consoleErrors` empty, `overflow` 0, smallest font 14 px, and smallest target 48 (40 at 1280x800, mouse only) in every row.
- `metrics.json` has no fields for frequency, contrast, step counts, radii or axe. I could not check those caps against numbers. The frequency judgements below are mine.
- I read contrast from the pixels. The lowest text value I found is 4.63:1, the selected segment "Automatisch" in light. The slide message is 6.0:1 and the warning text 12.4:1 light, 10.1:1 dark.
- `pageShare` is null for `latex-panel` and `settings`, so no Seitenanteil cap is applied there.
- "Erneut versuchen" appears in neither `counted` nor `contextControls`. By the counting rule it counts, so I give both numbers.

### latex-panel, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" in `latex-panel-reader-failing` (budget 8).
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| typeset.close | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Top right corner, out of thumb reach; not an M action, so no cap |
| "Erneut versuchen" | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Starts under the icon (x 24), not under the text (x 56) |

- Minimalismus: the warning takes 110 px (`latex-panel-no-runtime`) or 145 px (`latex-panel-reader-failing`) above the content and cannot be put away. PATH and PAIGARES_LLAMA_SERVER are set-up instructions, and the same text stands in the settings.
- Minimalismus: in `latex-panel-android` the view only repeats the ink. The strip that explains this has no visible way to be put away.
- Gesamtwirkung, both themes: "Erneut versuchen" aligns with the icon here, but with the text in the settings. It is the same message in two layouts.
- Gesamtwirkung, both themes: the tinted band is the first thing the eye meets, before the lecture title.
- Praktikabilität: the message offers no way on. There is no command or link for the installation, and no pointer to "Handschrift lesen", where reading can be turned off.
- Praktikabilität: "endet mit Code 127" is a raw exit code. "Prüfe es" does not say what to check.
- Praktikabilität: "Deine Handschrift wird auf diesem Gerät nicht gelesen." does not say whether another device or the Heimserver reads it. I cannot tell from the screen.
- Must survive a change: Android gets a plain, neutral strip without a warning colour and without instructions nobody can follow there.

### latex-panel, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); one place is left.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ is the only visible way to close the panel, and nothing says so |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the warning takes 87 of the panel's 512 px for set-up instructions, and "Pfad dazu." falls onto a third line. In `latex-panel-android` two fifths of the screen repeat the ink above.
- Gesamtwirkung, both themes: in `latex-panel-reader-failing` the warning icon sits about 3 px higher against its text line than in `latex-panel-no-runtime`, because the two-line text is centred on the button and the icon is not.
- Gesamtwirkung, both themes: the ink pieces keep their page grid and end at different right edges (x 443 and x 560), which looks ragged under the straight band.
- Praktikabilität: no way on from the message, "Code 127" unexplained, and the Android strip does not say where reading works.

### latex-panel, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); one place is left.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ is the only visible way to close the panel |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: three lines of set-up text stand permanently above the content. In `latex-panel-android` the panel shows the same page twice, side by side.
- Gesamtwirkung, both themes: in `latex-panel-reader-failing` the text is squeezed beside the button, breaks unevenly over three lines and ends 14 px before the button.
- Gesamtwirkung, both themes: the ink in the panel looks slightly soft at this size. The table lines spread over two or three grey pixel rows, while the other sizes have a darker core.
- Praktikabilität: no way on from the message, "Code 127" unexplained, and the Android strip does not say where reading works. On a desktop the PATH advice can at least be followed, but the variable name is set in the running text and is hard to pick out.

### latex-panel, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); one place is left.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ is the only visible way to close the panel |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the set-up text needs a third line for "Pfad dazu." and stays for good. In `latex-panel-android` the panel only repeats the page.
- Gesamtwirkung, both themes: in `latex-panel-reader-failing` the icon sits about 3 px higher against its text line than in `latex-panel-no-runtime`, and the text ends 14 px before the button.
- Gesamtwirkung, both themes: the ink pieces end at several different right edges (x 1580, 1696 and 1749).
- Praktikabilität: no way on from the message, "Code 127" unexplained, and the Android strip does not say where reading works.

## Five most important changes

1. **Warning in `latex-panel` (`latex-panel-no-runtime`), all four viewports: move the instructions.** Keep one sentence in the panel, that the program for reading is missing, plus a way to "Handschrift lesen" in the settings. PATH and PAIGARES_LLAMA_SERVER then stand only in the settings. This shortens the 110 px band on the phone and ends the dead end.
2. **`editor-slide-wait-missing`, all four viewports: combine the message with the way to the connection.** The settings already have the row "Mit Heimserver verbinden". The message should lead there instead of only asking for it.
3. **"endet mit Code 127" in `latex-panel` and `settings`, all four viewports: move the code out of the main sentence.** Say first in plain words that the program does not start and what to do, and put the code last as a detail.
4. **Empty slide area in `editor-slide-wait`, `editor-slide-wait-server` and `editor-slide-wait-missing`, all four viewports: remove the writing grid there while the slide is missing.** The message is then readable and the area looks like a missing slide. In the dark theme, use a dark surface until the slide arrives, because 83 to 93 % of the screen is white now.
5. **Edges of the warning: move them onto shared lines.** On `latex-panel` 412x915, move "Erneut versuchen" under the text, as in the settings. On `latex-panel` 800x1280 and r1, align the icon with the first text line. On `settings` 800x1280, 1280x800 and r1, extend the box to the column's right edge.
