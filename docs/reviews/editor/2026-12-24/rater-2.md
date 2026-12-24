Rubric ea3574be2877
Anchors: none

**Basis**
- I opened all 72 pictures and read all 72 rows of `metrics.json`. Light and dark have identical metrics.
- The metrics show `consoleErrors` empty, `overflow` 0, smallest font 14 px, and smallest target 48 (40 at 1280x800, mouse only) in every row.
- `metrics.json` has no fields for frequency, contrast, step counts, radii or axe. I could not check those caps against numbers. The frequency judgements below are mine.
- I read contrast from the pixels. The lowest text value I found is 4.63:1, the selected segment "Automatisch" in light. The slide message is 6.0:1 and the warning text 12.4:1 light, 10.1:1 dark.
- `pageShare` is null for `latex-panel` and `settings`, so no Seitenanteil cap is applied there.
- "Erneut versuchen" appears in neither `counted` nor `contextControls`. By the counting rule it counts, so I give both numbers.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (budget 8); all six are writing tools, back or the menu. The close dialog adds 2 context controls (limit 6).
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 93 %, targets 48, bar in the bottom 40 %)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Trotzdem schließen" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Weiterschreiben" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the dialog explains its own buttons. "Schreibst du weiter, bleibt das Fenster offen." repeats what "Weiterschreiben" already says, and the text runs to four lines. "Fenster" is also a desktop word on a phone.
- Gesamtwirkung hell: the empty slide area carries the writing grid, and its lines run through the message (grid lines at y 90, 100, 109 and 118, text at about 91 to 122). The slide area looks like ordinary writing paper.
- Gesamtwirkung dunkel: same grid finding. In addition, the page stays white while its slide is missing, so 83 % of the dark screen is light. The page behind the close dialog is dark, so the two states do not look like one theme.
- Praktikabilität, `editor-slide-wait-missing`: "Verbinde es mit dem Heimserver, um sie zu laden." names an action but offers no way to it. The row "Mit Heimserver verbinden" exists in the settings, and nothing here points there.
- Praktikabilität, `editor-slide-wait`: "Die Folie wird vom Heimserver geladen." shows no progress. A slow download and a stuck one look the same.
- Praktikabilität, `editor-close-unsaved`: the dialog does not say why saving fails, so the student cannot tell whether waiting helps.
- Must survive a change: the dialog names the loss, "Weiterschreiben" is the filled button nearest the thumb, and the destructive button is only outlined.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (budget 12); all plausible as M or L. The close dialog adds 2 context controls.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 95.6 %, targets 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ reads as "sum" or "formula", not as "Reinschrift" |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Trotzdem schließen" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Weiterschreiben" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the dialog's middle sentence repeats the button "Weiterschreiben".
- Gesamtwirkung, both themes: the grid runs through the empty slide area and touches the message.
- Gesamtwirkung, both themes: the title "Interkulturelle Kommunikation" breaks into two lines and nearly fills the 56 px bar (glyphs from y 10 to 44). "Theoretische Informatik" sits calmly on one line.
- Gesamtwirkung dunkel: 90 % of the dark screen is white paper although no slide is there.
- Praktikabilität: `editor-slide-wait-missing` gives no way to the Heimserver connection, `editor-slide-wait` shows no progress, and the close dialog gives no reason for the failed save.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (budget 12); all plausible as M or L. The close dialog adds 2 context controls.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 93 %, targets 40 with a mouse only)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ does not say "Reinschrift" |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Trotzdem schließen" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Weiterschreiben" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the dialog's middle sentence repeats the button "Weiterschreiben".
- Gesamtwirkung, both themes: a grid line at y 413 cuts through the second line of the message (text from y 412 to 421).
- Gesamtwirkung, both themes: the title wraps to two lines although the bar is empty from about x 490 to x 1140.
- Gesamtwirkung dunkel: 90 % of the dark screen is white paper without a slide.
- Praktikabilität: the same three findings as at 800x1280 (no way to the Heimserver, no progress, no reason for the failed save).

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (budget 12); all plausible as M or L. The close dialog adds 2 context controls.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 94.8 %, targets 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Σ does not say "Reinschrift" |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Trotzdem schließen" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Weiterschreiben" (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: the dialog's middle sentence repeats the button "Weiterschreiben".
- Gesamtwirkung, both themes: the title wraps to two lines although about 1,260 px of the bar beside the tools are empty. This is where the wrap looks most like a mistake.
- Gesamtwirkung, both themes: the empty slide area is drawn as writing paper. A 14 px message about 310 px wide sits alone in a page 1,887 px wide.
- Gesamtwirkung dunkel: 93 % of the dark screen is white. This is the harshest picture of the round.
- Praktikabilität: the same three findings as at 800x1280.

## Five most important changes

1. **Warning in `latex-panel` (`latex-panel-no-runtime`), all four viewports: move the instructions.** Keep one sentence in the panel, that the program for reading is missing, plus a way to "Handschrift lesen" in the settings. PATH and PAIGARES_LLAMA_SERVER then stand only in the settings. This shortens the 110 px band on the phone and ends the dead end.
2. **`editor-slide-wait-missing`, all four viewports: combine the message with the way to the connection.** The settings already have the row "Mit Heimserver verbinden". The message should lead there instead of only asking for it.
3. **"endet mit Code 127" in `latex-panel` and `settings`, all four viewports: move the code out of the main sentence.** Say first in plain words that the program does not start and what to do, and put the code last as a detail.
4. **Empty slide area in `editor-slide-wait`, `editor-slide-wait-server` and `editor-slide-wait-missing`, all four viewports: remove the writing grid there while the slide is missing.** The message is then readable and the area looks like a missing slide. In the dark theme, use a dark surface until the slide arrives, because 83 to 93 % of the screen is white now.
5. **Edges of the warning: move them onto shared lines.** On `latex-panel` 412x915, move "Erneut versuchen" under the text, as in the settings. On `latex-panel` 800x1280 and r1, align the icon with the first text line. On `settings` 800x1280, 1280x800 and r1, extend the box to the column's right edge.
