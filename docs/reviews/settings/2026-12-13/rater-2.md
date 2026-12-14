Rubric 7895750d2a4c
Anchors: none

Shots read: settings-ready, settings-pen and settings-error at 412x915, 800x1280, 1280x800 and r1, light and dark (24 PNGs), plus metrics.json, all in /tmp/claude-0/s/148651424614/scratchpad/rounds/settings/loop-3/shots/.

How I counted controls: metrics.json counts only `nav.back` (plus "Erneut versuchen" in the error state). Read literally, the counting rule would also count every segment, select and toggle. That gives 9 at rest on 412x915 (Zurück, 3 Darstellung segments, 2 theme selects, 3 Sprache segments), one over the compact budget of 8. Every control on this screen is R. The screen is the "behind a button" place, and ADR-0036 expects rare screens to pass at 8. So I treat the form fields as the screen's content, the way list rows are content, and count the chrome. The skill should know that a literal count gives Ja on 412x915.

Cap applied everywhere: Robustheit. The loading state is not captured, and with latency=1500 it is a blank page with no header, no back arrow and no skeleton. Praktikabilität <= 6. Errors in metrics.json: none on any shot (consoleErrors []). Overflow is 0, the smallest font is 14, and the smallest target is 48 (40 with a mouse at 1280x800).

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); 2 in the error state (nav.back, Erneut versuchen). The form fields are the screen's content. No M or L action competes for space.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading state is a blank page), Praktikabilität <= 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung: System, Hell, Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles Thema (preview + select) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: the 54 px preview strip and the select are two blocks for one choice. The swatch can sit inside the field. |
| Dunkles Thema (preview + select) | Ja | Ja | Ja | Ja | Ja | Ja | Ja | Ja | 2: same as above. 6: each added theme kind adds another preview block, and the four blocks already fill the first screen. In light mode the black preview is the strongest thing on screen. |
| Sprache: System, Deutsch, English | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: the permanent hint "Paigares lädt neu, sobald du die Sprache wechselst." is read once. Show it only when the language changes. |
| Stift 1 to 4 rows | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (2) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Below the fold here, so the 800 layout was checked instead. |
| Schreibhand: Rechts, Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben: Automatisch, Immer | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: "Automatisch" does not say when the finger writes. There is no hint, while Schreibhand has one. |
| Pen editor: Stiftart (4 options) | Ja | Ja | Ja | Ja | Ja | Nein | Nein | Ja | 2 and 7: the unselected options have no field edge and read as plain labels. The 2x2 grid could be one segmented row. |
| Pen editor: Farbe swatches | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7 (dark): the swatches are dimmed to olive, dark green and brown. "Gelb" does not look yellow. |
| Pen editor: Breite slider | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Missing state: loading is not captured. With latency=1500 the whole shell is blank, so the user cannot even go back.
- Dark: the Stift 2 dot (Marker, Gelb) is an olive dot on #1c1d21 and almost disappears in the row icon. The Farbe swatches are just as muddy.
- Light: the black "Dunkles Thema" preview (y 400 to 454) is the heaviest element in view and pulls the eye away from the active choice. In dark mode the white "Helles Thema" preview does the same.
- The theme previews and selects take 290 px of the first 915 px. Four stacked blocks for two choices.
- In the pen shot the header has scrolled out of view, so no back route is visible in that state.
- Good, keep it: the error state has no card, one sentence, one button, and says the notes are safe.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); 2 in the error state. The form fields are content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading blank), Praktikabilität <= 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles Thema / Dunkles Thema (side by side) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: preview and select can merge. |
| Sprache segments + hint | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: the hint can show only when the language changes. |
| Stift 1 to 4 rows | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (2) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | 4 and 7: the toggles end at x 698 while the Stifte card and the selects end at x 776. There is no shared right edge. |
| Schreibhand segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben segments | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: "Automatisch" is unexplained. |
| Pen editor: Stiftart, Farbe, Breite | Ja | Ja | Ja | Nein | Ja | Nein | Nein | Ja | 4: the editor content is capped at 320 px inside a 750 px card. 7: the Stiftart options have no edges, and the dark swatches are muddy. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The Gesten toggles do not share the right edge of the card above them, the clearest alignment break on this viewport.
- The vertical rhythm is uneven. "Gesten" sits 36 px under the Stifte card, but the section heads "Sprache" and "Schreiben" have about 44 px above them, so Gesten reads as part of the card group, not as its own block.
- Dark: the same olive "Gelb" dot and dimmed swatches.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); 2 in the error state. The form fields are content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading blank), Praktikabilität <= 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles Thema / Dunkles Thema | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: preview and select can merge. |
| Sprache segments + hint | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: show the hint only when the language changes. |
| Stift 1 to 4 rows | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Pen editor: Stiftart, Farbe, Breite | Ja | Ja | Ja | Nein | Nein | Nein | Nein | Ja | 4: capped at 320 px in a 776 px card, so the right half of the editor is empty. 5: unlabelled 20 px swatches are fine with a mouse at 40 px targets, but the Stiftart text labels without edges look like a list, not a choice. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The pen editor leaves about 440 px of empty card to the right of Stiftart, Farbe and Breite. The editor looks unfinished on wide screens.
- In the pen shot the header has scrolled out. Only the content is visible, with no title and no back route.
- Dark: the olive "Gelb" swatch and dimmed palette, as on the other viewports.
- The 780 px content column is centred with even margins and one shared left edge at x 252, consistent with the error state.

### settings, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); 2 in the error state. The form fields are content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading blank), Praktikabilität <= 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles Thema / Dunkles Thema | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: preview and select can merge. |
| Sprache segments + hint | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: show the hint only when the language changes. |
| Stift 1 to 4 rows | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (2) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | 4 and 7: the toggles end at x 1246 while the card ends at x 1347. |
| Pen editor: Stiftart, Farbe, Breite | Ja | Ja | Ja | Nein | Ja | Nein | Nein | Ja | 4: capped at 320 px in a 776 px card. 7: muddy dark swatches, and Stiftart options without edges. |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- In the pen shot the title "Einstellungen" is cut at the top edge (y 0 to 22). Scrolling the editor into view leaves the header half visible. That is clipped text.
- The Gesten toggles are about 100 px inside the card's right edge.
- Dark: the white "Helles Thema" preview (952 x 54 px of near white) is the brightest area on screen and glares in dark mode.

### Five most important changes
1. Loading state, all viewports: render the header (Zurück, "Einstellungen") and a skeleton of the sections before prefs.get resolves. Do not block the app shell. This removes the Robustheit cap.
2. Dark-theme ink swatches, all viewports: lighten the dark variants of the Farbe swatches and the Stift row dots (above all "Gelb", now olive) so each colour reads as its name on the dark surface.
3. Gesten toggles, 800x1280 and r1 (and 1280x800 below the fold): align the toggles to the right edge of the Stifte card and the selects.
4. Helles Thema / Dunkles Thema, all viewports (most on 412x915): combine each preview strip with its select, so the swatch sits inside the field and the separate 54 px preview goes. This cuts four blocks to two and removes the glaring contrast block.
5. Pen editor, 800x1280, 1280x800 and r1: draw Stiftart as one segmented control with visible edges, and let the Farbe row and the Breite slider use the editor's full width instead of 320 px.
