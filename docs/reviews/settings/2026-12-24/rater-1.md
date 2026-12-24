Rubric ea3574be2877
Anchors: none

**Basis**
- I opened all 72 pictures. `metrics.json` shows no console errors, no overflow, no text under 12 px (smallest 14 px), and targets of 48 px on touch and 40 px with the mouse.
- It has no labels, frequencies, contrast or step counts. Controls are named by action id, and the cap "Schritte" could not be checked.
- Contrast and distances marked "measured" were read from the pixels of the pictures. For this I saved one enlarged crop in the scratchpad, against the instruction to write no file, and deleted it unused.
- `metrics.json` does not count "Erneut versuchen" in the `reader-failing` states. By the counting rule it counts in `latex-panel`, so I add 1 there. That changes no budget result.
- For `settings` I follow the metric: the settings themselves are page content, and only `nav.back` counts.
- Not in the folder: what Einstellungen says on an Android device, and what follows a tap on "Erneut versuchen" (running, failed again). I applied no cap for this, because I cannot tell whether these states exist.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 8); everything else is the content of the page.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |
| "Erneut versuchen" (content, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- "Schreibhand" and "Mit dem Finger schreiben" have a line that explains the choice. "Handschrift lesen" has only the notice, so a newcomer cannot tell "Automatisch" from "Dieses Gerät".
- The notice repeats the panel's text word for word. Here, where there is room for instructions, `PAIGARES_LLAMA_SERVER` and "PATH" are still plain prose without a way to copy them.
- The border of "Erneut versuchen" is below 3:1 on the notice colour in both themes (measured, borderline).
- Must survive a change: the notice stands directly under the setting it concerns, and the button lines up with its text.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); everything else is the content of the page.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |
| "Erneut versuchen" (content, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The notice ends at x 614, while the cards, the theme field and the switches end at x 776. A coloured box makes this extra right edge visible.
- The border of "Erneut versuchen" is below 3:1 in both themes.
- The choice is not explained, and the names to type are not set apart.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); everything else is the content of the page.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |
| "Erneut versuchen" (content, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The notice ends at x 842, the cards and switches at x 1028.
- The border of "Erneut versuchen" is below 3:1 in both themes.
- "Installiere es im PATH" is the whole instruction, on the size where somebody would follow it.

### settings, r1 (1920x1080)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); everything else is the content of the page.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| "Handschrift lesen" (content, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | "Automatisch" and "Dieses Gerät" are not explained |
| "Erneut versuchen" (content, not counted) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The notice ends at x 1162, the cards and switches at x 1348.
- The border of "Erneut versuchen" is below 3:1 in both themes.
- The choice is not explained, and the names to type are not set apart.
- The strip of the language setting under the header in `settings-no-runtime` comes from the scroll position of the picture. I did not count it.

## Five most important changes

1. **Slide messages in the editor: reword.** Say what connects to what: the other device with the Heimserver, and this device under Einstellungen, "Heimserver". Let the loading sentence show that something is moving. All four viewports.
2. **Place of the missing slide: remove the grid there.** A plain area shows that a slide belongs here, keeps the message off the lines, and stops the student from writing where the slide will appear. All four viewports, most needed on 1280x800 and r1, where the edge of the slide is almost or fully off screen.
3. **Notice in the Reinschrift panel: shorten, and move the instructions.** Keep one sentence on what is wrong and a way to Einstellungen. Put the instructions under "Handschrift lesen", with `llama-server` and `PAIGARES_LLAMA_SERVER` set apart and copyable. All four viewports; it saves most on 412x915 (109 px) and 800x1280 (28 % of the panel before any content).
4. **Closing question "Deine letzte Änderung ist nicht gespeichert": cut to two sentences.** Keep that Paigares goes on trying and closes by itself, and what is lost with "Trotzdem schließen". Drop the sentence that repeats "Weiterschreiben", name the cause if it is known, and avoid "Fenster" on 412x915. All four viewports.
5. **"Erneut versuchen": strengthen the border and align it.** Bring the border to at least 3:1 on the notice colour in both themes, in panel and settings, on all viewports. On 412x915 start the panel's button at the text (x 56), as `settings` does. On 800x1280 and r1 put the warning icon back on the first line of text.
