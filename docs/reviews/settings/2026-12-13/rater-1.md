Rubric 7895750d2a4c
Anchors: none

Counting note, applies to every viewport: `metrics.json` counts only `nav.back` at rest (plus "Erneut versuchen" in the error state). On this screen the settings fields are its content, the way list rows are on the Bibliothek, so I count them as content and not as chrome. If they were counted strictly, the first phone viewport would already hold 11 focusable elements (back, 3 Darstellung segments, 2 theme selects, 3 Sprache segments, Stift 1 and 2). That is over the budget of 8, and all of them are W or R by nature. The skill should state how settings screens are counted, so that a second rater cannot reach Ja on the same images.

Cap for all viewports: Robustheit, so Praktikabilität is capped at 6. The loading state was not captured. With latency=1500 it shows a completely blank page (no header, no back arrow, no skeleton), because the app shell waits for prefs.get before it mounts any screen. `errors`: none in any of the 24 shots. Overflow 0, smallest font 14, smallest target 48 (40 with a mouse at 1280x800).

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back) by the metric; the rest is one field per setting, with no second route and no chrome besides the back arrow.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading state blank), so Praktikabilität is capped at 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only exit. It sits at the top left, out of thumb reach, which is acceptable for an R screen. |
| Darstellung System/Hell/Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | In light the selected segment is only a pale tint (Hell). It is readable but weak. |
| Helles Thema preview + select "Paigares Hell" | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Preview and select could be one field (preview inside the select row). Together they take 110 px per theme. |
| Dunkles Thema preview + select "Paigares Dunkel" | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Same as above. Stacked on the phone, the theme block fills half of the first screen. |
| Sprache System/Deutsch/English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The hint "Paigares lädt neu…" is needed because of the reload. |
| Stift 1 to 4 (rows) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Content rows with a chevron, clear. |
| Stiftart (Füller, Kugelschreiber, Bleistift, Marker) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | The Kugelschreiber and Bleistift icons are almost the same pencil. Only the label tells them apart. |
| Farbe swatches (5) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Only the selected colour is named. A sixth colour would wrap on 412. |
| Breite slider | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Value "5 mm" shown. |

- Dark: in Stift 2 and the swatch row, the marker "Gelb" renders as a dark olive dot. The label says Gelb and the eye sees brown. On the Stift 2 row the dot nearly disappears against the surface. All five marker swatches in dark are muddy (`settings-pen-412x915-paigares-dark`).
- Dark: the "Helles Thema" preview is the brightest rectangle on the screen, just below the header. It pulls the eye before the title does.
- Four type sizes on the ready shots (14, 16, 20, 26). Within the limit of 5, but the 20 px section headings and the 16 px field labels are close.
- The theme block (two previews and two selects) fills about half of the first phone screen for a setting changed once.
- Error state: the text and "Erneut versuchen" sit alone at the top with no icon or card. That is calm and correct, and it should survive the next pass.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); settings fields are content, no duplicate routes.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading state blank), so Praktikabilität is capped at 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Theme previews + selects (2) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Side by side here, which works. A preview could still sit inside its select. |
| Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (2) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | Toggles end at about x 698, while the pen list chevrons end at about x 746. They share no right edge. |
| Schreibhand Rechts/Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben Automatisch/Immer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stiftart (4), Farbe (5), Breite (pen editor) | Ja | Nein | Nein | Ja | Ja | Nein | Nein | Ja | The editor uses only the left 45 % of a 750 px panel, so the right half is empty. Kugelschreiber and Bleistift icons are alike. |

- The Gesten toggles are capped at the hint measure, so their right edge floats 48 px inside the edge of the Stifte card. This is the one visible alignment break on the screen.
- The pen editor at this width leaves the right half of the expanded card empty. The card is full width, but its content is not.
- Dark: the same olive "Gelb" and muddy marker swatches as on the phone.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); settings fields are content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading state blank), so Praktikabilität is capped at 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px with a mouse, within the limit. |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Theme previews + selects (2) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Could merge preview into select. |
| Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stiftart, Farbe, Breite (pen editor) | Ja | Nein | Nein | Ja | Ja | Nein | Nein | Ja | The editor content stops at about x 590 inside a card that reaches x 1027. Bleistift and Kugelschreiber icons are alike. |

- Only 2.5 sections fit in 800 px of height. The theme block costs about 200 px.
- Pen shot: the header scrolls out of view when the editor opens (controls at rest 0). That is acceptable for an inline editor, but the way back is then only by scrolling or Escape.
- Dark: olive "Gelb" and the bright light-theme preview, as above.

### settings, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (nav.back); settings fields are content.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 7/10, Praktikabilität 6/10
Caps: Robustheit (loading state blank), so Praktikabilität is capped at 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Theme previews + selects (2) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (2) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | Toggles end at about x 1246, while the chevrons end at about x 1318. They share no right edge. |
| Stiftart, Farbe, Breite (pen editor) | Ja | Nein | Nein | Ja | Ja | Nein | Nein | Ja | The content uses the left 45 % of the card. Icons are alike. |

- Pen shot (`settings-pen-r1-paigares-light`): the scroll-into-view lands 22 px down, so the title "Einstellungen" is cut at the top edge. Either scroll fully past the header or not at all.
- The 776 px centred column works on 1920 px. Nothing to change there.
- Dark: the same swatch and preview findings.

### Five most important changes
1. Loading state, all viewports: mount the Einstellungen header (back arrow and title) before prefs.get resolves, and show the sections as skeletons or a short delayed placeholder, never a blank page. This lifts the Robustheit cap.
2. Marker swatches in the dark theme, all viewports: use a dark-theme ink for Gelb, Grün, Blau, Rosa and Orange that keeps its hue and stays visible on the surface (the "Gelb" dot on Stift 2 must read as yellow).
3. Gesten toggles, 800x1280 and r1 (and wherever the column is wider than the hint measure): align the toggle's right edge with the Stifte card and chevrons. Keep only the label text capped at the measure.
4. Pen editor (Stiftart, Farbe, Breite), 800x1280, 1280x800 and r1: cap the expanded card itself to the editor's width, or lay Stiftart and Farbe/Breite out in two columns, so that half the card is not empty. Give Bleistift and Kugelschreiber distinguishable icons on all viewports.
5. Theme previews, all viewports, most of all 412x915: draw the three-line preview inside each theme select, or shrink it to a small swatch beside the select name, so the Darstellung block takes about half its height. In dark mode this also tones down the bright "Helles Thema" rectangle.
