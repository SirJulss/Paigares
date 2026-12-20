Rubric ea3574be2877
Anchors: none (no anchor folder exists yet; the owner chooses anchors later). Anchor check skipped.

Screen `settings` (rare, bar 8). Change: Einstellungen shows the rows Stift and Textmarker instead of four pens. Looked at all 40 settings shots (ready, pen row open, marker row open, loading, error × 4 viewports × light/dark) and metrics.json.

Note on the inputs: metrics.json counts only the chrome (nav.back, plus "Erneut versuchen" in the error state); the settings form is the content of this screen and is not counted, like list rows. It carries no labels, frequencies, contrast results or step counts, so the Kontrast and Schritte caps cannot be checked from it. The table lists the form's controls too, because the owner's questions apply to them and the change sits among them; only Zurück counts toward the budget.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (Zurück; 2 in the error state), budget 8; the form below is the screen's content, 15 controls in 6 groups, each a rare setting on the screen made for rare settings.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (metrics.json: 0 of 136 shots capped; smallest target 48, smallest text 14, overflow 0, no console errors; ≤ 4 type sizes, 3 weights; I see none myself)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | only chrome control; scrolls away with the page |
| Darstellung: System, Hell, Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles / Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | follows the Darstellung choice |
| Sprache: System, Deutsch, English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | reload hint is needed |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | subtitle "Füller, Tinte" sums up the pen |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | subtitle "Gelb" |
| Stiftart, Farbe, Breite (inside the open row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: 7 inks at 51 px pitch, 5 marker colours at 78 px pitch |
| Gesten: two toggles | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | sentences wrap to two lines, still readable |
| Schreibhand: Rechts, Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben: Automatisch, Immer | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: the editor's ⋮ menu has the same label as a checkbox; one setting, two shapes |

- errors: none (0 console errors); overflow 0; smallest text 14 px; smallest target 48; loading (skeleton) and error state are captured.
- "Stift und Textmarker" (label above the card) repeats the two row titles directly beneath it; the heading "Schreiben" already groups them. Stuttering copy.
- Inside the open rows, the swatches use two rhythms: 7 inks at 51 px pitch, 5 marker colours at 78 px pitch in the same width.
- "Mit dem Finger schreiben" is Automatisch/Immer here and a checkbox in the editor's ⋮ menu. A newcomer cannot tell what an empty checkbox means (Automatisch? never?).
- The header scrolls with the page: in settings-pen-412x915 the title is cut off at the top once the Stift row opens, and Zurück is off screen; only the system back gesture remains.
- Loading skeleton: the two row skeletons have no placeholder for the icon the real rows show; the text bars sit 40 px in with nothing to their left.
- "Tinte" (subtitle and colour value) does not name a colour; it is the theme ink, black in light and white in dark. Acceptable, but a newcomer reads it as "ink", not as a colour.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (2 in the error state), budget 12; content as on the phone.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none (smallest target 48, smallest text 14, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung: System, Hell, Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles / Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache: System, Deutsch, English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stiftart (inside the open Stift row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: stretched to 717 px with unequal segments; every other segmented control on the page is content-width |
| Farbe, Breite (inside the open rows) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: two swatch rhythms (50 px vs 77 px pitch) |
| Gesten: two toggles | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | label left, toggle 730 px away at the right edge; usual pattern |
| Schreibhand: Rechts, Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben: Automatisch, Immer | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: checkbox of the same name in the editor's ⋮ menu |

- errors: none; overflow 0; smallest text 14 px; smallest target 48; loading and error captured.
- Open Stift row: "Stiftart" stretches across the whole card with segments of different widths, while Darstellung, Sprache, Schreibhand and "Mit dem Finger schreiben" are content-width. One page, two segmented-control widths.
- Label "Stift und Textmarker" repeats the row titles.
- Swatch rhythm differs between the open Stift and Textmarker rows.
- "Mit dem Finger schreiben": segmented here, checkbox in the editor.
- Loading skeleton rows lack the icon placeholder.

### settings, r1 (1920x1080, convertible)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (2 in the error state), budget 12; content in a 776 px column, centred.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none (smallest target 48, smallest text 14, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | sits at the column edge, not the window edge; fine for a centred column |
| Darstellung: System, Hell, Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles / Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache: System, Deutsch, English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stiftart (inside the open Stift row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: 742 px wide, segments 220 / 287 / 234 px |
| Farbe, Breite (inside the open rows) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: 53 px vs 80 px swatch pitch |
| Gesten: two toggles | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand: Rechts, Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben: Automatisch, Immer | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: checkbox of the same name in the editor's ⋮ menu |

- errors: none; overflow 0; smallest text 14 px; smallest target 48; loading and error captured.
- Open Stift row: full-width "Stiftart" with unequal segments (220, 287, 234 px) next to content-width segmented controls everywhere else.
- Label "Stift und Textmarker" repeats the row titles.
- Swatch rhythm differs between the open rows.
- "Mit dem Finger schreiben": segmented here, checkbox in the editor.
- Loading skeleton rows lack the icon placeholder.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (2 in the error state), budget 12; content in a 776 px column, centred.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none (smallest target 40 with a mouse, smallest text 14, overflow 0, no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung: System, Hell, Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles / Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache: System, Deutsch, English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stiftart (inside the open Stift row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: full card width, unequal segments |
| Farbe, Breite (inside the open rows) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: 53 px vs 80 px swatch pitch |
| Gesten: two toggles | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand: Rechts, Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | below the fold at 800 px height |
| Mit dem Finger schreiben: Automatisch, Immer | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | 2: checkbox of the same name in the editor's ⋮ menu |

- errors: none; overflow 0; smallest text 14 px; smallest target 40; loading and error captured.
- Open Stift row: full-width "Stiftart" with unequal segments.
- Label "Stift und Textmarker" repeats the row titles.
- Swatch rhythm differs between the open rows.
- "Mit dem Finger schreiben": segmented here, checkbox in the editor.
- Loading skeleton rows lack the icon placeholder.

### Five most important changes

1. Label "Stift und Textmarker": remove it on all viewports; "Schreiben" and the two row titles carry the meaning.
2. "Stiftart" inside the open Stift row: make it content-width like the other segmented controls on the page (or give the three segments equal width) on 800x1280, 1280x800 and r1.
3. Farbe swatches in the open Stift and Textmarker rows: one pitch for both (the 7-ink pitch, left-aligned), on all viewports; the same component in the editor popovers should follow.
4. "Mit dem Finger schreiben": combine the editor's ⋮ checkbox and this segmented control into one shape and one wording (Automatisch, Immer) on all viewports, so both places say the same thing.
5. Loading skeleton: add the icon placeholder to the Stift and Textmarker row skeletons on all viewports. On 412x915, also keep Zurück reachable when the page scrolls (sticky header).

Result: lowest score 8 (Minimalismus and Gesamtwirkung on all viewports, Praktikabilität on 412x915); bar for `settings` is 8, so the round is passed. Zu viel auf dem Bildschirm: Nein on all four viewports. Open findings above become issues.
