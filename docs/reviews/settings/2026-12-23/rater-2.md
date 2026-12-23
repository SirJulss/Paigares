Rubric ea3574be2877
Anchors: none (the owner has not chosen them yet; the anchor check was skipped)

Screen: `settings` (Einstellungen). Tier: rare. Rated: `settings-ready` and `settings-pen` as the main states; reading (scrolled), marker, loading and error as the others. Rows, switches and segments are content and are not counted.

### settings, 412x915 (compact)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 8); only Zurück
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics: no console errors, overflow 0, smallest text 14 px, smallest target 48 px, 4 type sizes at most, 3 weights)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück `nav.back` | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only control at rest; stays in the sticky header. |
| Erneut versuchen (error only) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | At the top (y=193), while the library puts the same button at the bottom in thumb reach. |

- **Minimalismus:** "Stift" and "Textmarker" with type, colour and width take the largest block of the page. Nothing says whether they change the pen in use or a default for new lectures, so I cannot tell why they are here and not only at the pen itself.
- **Minimalismus:** four ways to hold a setting on one page: outlined segments, an outlined select, framed cards ("Stift", "Mit Heimserver verbinden") and bare switch rows ("Gesten"). The frames do not follow the meaning; the gestures belong to "Schreiben" as much as the pen does.
- **Gesamtwirkung:** the right edges are ragged: 231, 380, 264, 380 and 154 px wide controls under each other. The eye finds no second edge, and the frames compete with the headings.
- **Gesamtwirkung:** inside "Schreiben" six groups follow each other at almost the distance that separates the sections (25 to 41 px against 37 to 40 px), so only the size of the headings tells a section from a group and the page reads as one long column.
- **Praktikabilität:** the chosen segment is hard to see: its fill differs from the neighbours by 1.15:1 in the light and 1.38:1 in the dark theme, and only the text colour helps. Five settings on this page depend on it, six with "Stiftart".
- **Praktikabilität:** "Handschrift lesen" explains the wrong thing: "Dieses Gerät liest mit qwen3-vl-2b-q4." names a model file, but nothing says what "Automatisch" does or who reads otherwise.
- **Praktikabilität (cosmetic):** the two gesture labels are sentences one has to read twice ("Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt", "Stift umdrehen oder Seitentaste drücken radiert"); on the phone both wrap to two lines.
- **Praktikabilität (cosmetic, error state only):** "Erneut versuchen" stands at the top (y=193) out of thumb reach; the library puts the same button at the bottom.
- Must survive a change: every control is at least 48 px high, the header stays while scrolling, and the skeleton has the exact positions of the real groups.

### settings, 800x1280 (medium)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); only Zurück
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics: no console errors, overflow 0, smallest text 14 px, smallest target 48 px, 4 type sizes at most, 3 weights)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück `nav.back` | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only control at rest; stays in the sticky header. |
| Erneut versuchen (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Names the way out. |

- **Minimalismus:** "Stift" and "Textmarker" with type, colour and width take the largest block of the page. Nothing says whether they change the pen in use or a default for new lectures, so I cannot tell why they are here and not only at the pen itself.
- **Minimalismus:** four ways to hold a setting on one page: outlined segments, an outlined select, framed cards ("Stift", "Mit Heimserver verbinden") and bare switch rows ("Gesten"). The frames do not follow the meaning; the gestures belong to "Schreiben" as much as the pen does.
- **Gesamtwirkung:** the right edges are ragged: 231, 752, 264, 752 and 154 px wide controls under each other; the select stretches over 752 px for "Paigares Hell". The eye finds no second edge, and the frames compete with the headings.
- **Gesamtwirkung:** inside "Schreiben" six groups follow each other at almost the distance that separates the sections (25 to 41 px against 37 to 40 px), so only the size of the headings tells a section from a group and the page reads as one long column.
- **Praktikabilität:** the chosen segment is hard to see: its fill differs from the neighbours by 1.15:1 in the light and 1.38:1 in the dark theme, and only the text colour helps. Five settings on this page depend on it, six with "Stiftart".
- **Praktikabilität:** "Handschrift lesen" explains the wrong thing: "Dieses Gerät liest mit qwen3-vl-2b-q4." names a model file, but nothing says what "Automatisch" does or who reads otherwise.
- **Praktikabilität (cosmetic):** the two gesture labels are sentences one has to read twice ("Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt", "Stift umdrehen oder Seitentaste drücken radiert").
- Good and to be kept: colour and width of the pen stand side by side here instead of one below the other.

### settings, 1280x800 (expanded, mouse)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); only Zurück
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics: no console errors, overflow 0, smallest text 14 px, smallest target 40 px, 4 type sizes at most, 3 weights)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück `nav.back` | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only control at rest; stays in the sticky header. |
| Erneut versuchen (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Names the way out. |

- **Minimalismus:** "Stift" and "Textmarker" with type, colour and width take the largest block of the page. Nothing says whether they change the pen in use or a default for new lectures, so I cannot tell why they are here and not only at the pen itself.
- **Minimalismus:** four ways to hold a setting on one page: outlined segments, an outlined select, framed cards ("Stift", "Mit Heimserver verbinden") and bare switch rows ("Gesten"). The frames do not follow the meaning; the gestures belong to "Schreiben" as much as the pen does.
- **Gesamtwirkung:** the right edges are ragged: 231, 776, 264, 776 and 154 px wide controls under each other; the select stretches over 776 px for "Paigares Hell". The eye finds no second edge, and the frames compete with the headings.
- **Gesamtwirkung:** inside "Schreiben" six groups follow each other at almost the distance that separates the sections (25 to 41 px against 37 to 40 px), so only the size of the headings tells a section from a group and the page reads as one long column.
- **Gesamtwirkung (cosmetic):** the title starts at x=292 and the content at x=252. In the course at the same size, title and content share x=292.
- **Praktikabilität:** the chosen segment is hard to see: its fill differs from the neighbours by 1.15:1 in the light and 1.38:1 in the dark theme, and only the text colour helps. Five settings on this page depend on it, six with "Stiftart".
- **Praktikabilität:** "Handschrift lesen" explains the wrong thing: "Dieses Gerät liest mit qwen3-vl-2b-q4." names a model file, but nothing says what "Automatisch" does or who reads otherwise.
- **Praktikabilität (cosmetic):** the two gesture labels are sentences one has to read twice ("Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt", "Stift umdrehen oder Seitentaste drücken radiert").

### settings, r1 (1920x1080, pen and touch)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (budget 12); only Zurück
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics: no console errors, overflow 0, smallest text 14 px, smallest target 48 px, 4 type sizes at most, 3 weights)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück `nav.back` | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only control at rest; stays in the sticky header. |
| Erneut versuchen (error only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Names the way out. |

- **Minimalismus:** "Stift" and "Textmarker" with type, colour and width take the largest block of the page. Nothing says whether they change the pen in use or a default for new lectures, so I cannot tell why they are here and not only at the pen itself.
- **Minimalismus:** four ways to hold a setting on one page: outlined segments, an outlined select, framed cards ("Stift", "Mit Heimserver verbinden") and bare switch rows ("Gesten"). The frames do not follow the meaning; the gestures belong to "Schreiben" as much as the pen does.
- **Gesamtwirkung:** the right edges are ragged: 231, 776, 264, 776 and 154 px wide controls under each other; switches stand up to 390 px from their text. The eye finds no second edge, and the frames compete with the headings.
- **Gesamtwirkung:** inside "Schreiben" six groups follow each other at almost the distance that separates the sections (25 to 41 px against 37 to 40 px), so only the size of the headings tells a section from a group and the page reads as one long column.
- **Gesamtwirkung (cosmetic):** the title starts at x=616 and the content at x=572. In the course, title and content share x=406.
- **Praktikabilität:** the chosen segment is hard to see: its fill differs from the neighbours by 1.15:1 in the light and 1.38:1 in the dark theme, and only the text colour helps. Five settings on this page depend on it, six with "Stiftart".
- **Praktikabilität:** "Handschrift lesen" explains the wrong thing: "Dieses Gerät liest mit qwen3-vl-2b-q4." names a model file, but nothing says what "Automatisch" does or who reads otherwise.
- **Praktikabilität (cosmetic):** the two gesture labels are sentences one has to read twice ("Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt", "Stift umdrehen oder Seitentaste drücken radiert").

## Five most important changes

1. Segments: make the chosen one clearly visible (a stronger fill or a check mark), because five settings (six with "Stiftart") are read by it. All viewports; the popover "Papier" of the course uses the same control.
2. "Handschrift lesen": replace "Dieses Gerät liest mit qwen3-vl-2b-q4." with one sentence on what "Automatisch" does; the model name does not belong here. All viewports.
3. "Stift" and "Textmarker": take them out and leave them to the pen field in the editor, or say in one line that they set the default. All viewports.
4. One container for all settings: the same rows for pen, gestures, writing hand and Heimserver, with the label on the left and the control on the right edge from 800 px on. This removes the ragged widths and most frames. All viewports.
5. Gestures: short labels such as "Zwei Finger: rückgängig, drei: wiederholen" and "Stiftende oder Seitentaste radiert", which fit on fewer lines on the phone. All viewports, most useful on 412.
