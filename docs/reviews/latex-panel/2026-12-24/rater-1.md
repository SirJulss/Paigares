Rubric ea3574be2877
Anchors: none

**Basis**
- I opened all 72 pictures. `metrics.json` shows no console errors, no overflow, no text under 12 px (smallest 14 px), and targets of 48 px on touch and 40 px with the mouse.
- It has no labels, frequencies, contrast or step counts. Controls are named by action id, and the cap "Schritte" could not be checked.
- Contrast and distances marked "measured" were read from the pixels of the pictures. For this I saved one enlarged crop in the scratchpad, against the instruction to write no file, and deleted it unused.
- `metrics.json` does not count "Erneut versuchen" in the `reader-failing` states. By the counting rule it counts in `latex-panel`, so I add 1 there. That changes no budget result.
- For `settings` I follow the metric: the settings themselves are page content, and only `nav.back` counts.
- Not in the folder: what Einstellungen says on an Android device, and what follows a tap on "Erneut versuchen" (running, failed again). I applied no cap for this, because I cannot tell whether these states exist.

### latex-panel, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest, 2 with "Erneut versuchen" (budget 8); the notices are long, but the controls are few.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| typeset.close | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | top right corner; the editor keeps its bar at the bottom |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | starts under the icon, not under its text |

- The missing-program notice takes four lines and 109 px. "Installiere es im PATH" and `PAIGARES_LLAMA_SERVER` stand in the middle of the sentence, in the same face as the prose. There is no way to copy them and no way to Einstellungen.
- "endet mit Code 127" tells the student nothing they can act on.
- With "Erneut versuchen" the notice grows to 144 px, 16 % of the screen. The button starts at x 24 while its text starts at x 56. In `settings` the same button lines up with the text.
- Measured: the border of "Erneut versuchen" has 2.72:1 in light and 2.65:1 in dark on the notice colour, below 3:1. The label itself is well readable, so this is borderline, not failed.
- Android: "Deine Handschrift wird auf diesem Gerät nicht gelesen. Die Tinte bleibt, wie sie ist." can never be resolved, yet it takes 67 px. Nobody reads it after the first day. It does not say whether readings from another device appear here.
- Must survive a change: the Android state is neutral, without a warning colour or a useless button.

### latex-panel, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); one more permanent control would use up the budget.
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
| view.typeset | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | closes the lower panel from the top bar, about 770 px away |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- In the missing-program state the title bar and notice take 144 of the panel's 512 px (28 %) before any Reinschrift appears.
- The panel has no close button of its own. On the phone the same view has an X.
- "Pfad dazu." is left alone on a third line.
- Measured: with "Erneut versuchen" the text moves down 3 px and the warning icon does not, so the icon no longer sits on the first line.
- The border of the button is below 3:1 in both themes, as on the phone.
- Android: the strip is one line and 46 px, but it is permanent. The panel then shows a smaller copy of the ink above it.

### latex-panel, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); no action has two routes.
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
| view.typeset | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | squeezes its text into three ragged lines |

- This is the size where a student would really install the program, and the notice gives neither a copyable name nor a way to the instructions or to Einstellungen.
- With "Erneut versuchen" the text breaks after "Das" and after "mit", 14 px from the button. The button label (16 px, medium) is louder than the message (14 px).
- The border of the button is below 3:1 in both themes.
- Android: "wie sie ist." is left alone on a second line, and the strip grows from 46 to 67 px for it.
- In all three states page and panel show the same handwriting side by side. The notice is the only new information in the panel, so it should be short and clear.

### latex-panel, r1 (1920x1080)
Zu viel auf dem Bildschirm? Nein: 10 controls at rest, 11 with "Erneut versuchen" (budget 12); no action has two routes.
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
| view.typeset | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Erneut versuchen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The missing-program notice takes three lines, the last one only "Pfad dazu.". The names to type are not set apart and cannot be copied.
- Measured: the warning icon sits 3 px too high beside the first line when "Erneut versuchen" is shown.
- The border of the button is below 3:1 in both themes.
- Android: one line, 46 px, permanent.

## Five most important changes

1. **Slide messages in the editor: reword.** Say what connects to what: the other device with the Heimserver, and this device under Einstellungen, "Heimserver". Let the loading sentence show that something is moving. All four viewports.
2. **Place of the missing slide: remove the grid there.** A plain area shows that a slide belongs here, keeps the message off the lines, and stops the student from writing where the slide will appear. All four viewports, most needed on 1280x800 and r1, where the edge of the slide is almost or fully off screen.
3. **Notice in the Reinschrift panel: shorten, and move the instructions.** Keep one sentence on what is wrong and a way to Einstellungen. Put the instructions under "Handschrift lesen", with `llama-server` and `PAIGARES_LLAMA_SERVER` set apart and copyable. All four viewports; it saves most on 412x915 (109 px) and 800x1280 (28 % of the panel before any content).
4. **Closing question "Deine letzte Änderung ist nicht gespeichert": cut to two sentences.** Keep that Paigares goes on trying and closes by itself, and what is lost with "Trotzdem schließen". Drop the sentence that repeats "Weiterschreiben", name the cause if it is known, and avoid "Fenster" on 412x915. All four viewports.
5. **"Erneut versuchen": strengthen the border and align it.** Bring the border to at least 3:1 on the notice colour in both themes, in panel and settings, on all viewports. On 412x915 start the panel's button at the text (x 56), as `settings` does. On 800x1280 and r1 put the warning icon back on the first line of text.
