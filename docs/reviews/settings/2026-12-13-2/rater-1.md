Rubric ea3574be2877
Anchors: none

Applies to all viewports: no console errors, no overflow and no text under 12 px in any of the 32 shots (metrics.json). Type sizes are 14/16/20/26 (4 of 5 allowed) with 3 weights. The skill passed no caps. Counting: metrics.json counts only `nav.back` at rest, plus "Erneut versuchen" in the error state. I treat the settings fields as this screen's page content, so they are not counted. I still ran the owner's questions on them below because they are what the screen consists of. Einstellungen is a rare screen (W/R), so its bar is 8.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`), 2 in the error state; there is nothing beside the settings themselves, and no toolbar or second route.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none passed. Consistency (Gesamtwirkung ≤ 8) applies as I read it: the loading skeleton does not match the loaded layout, so the content jumps when it arrives.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Top left, out of thumb reach. It scrolls away with the content (settings-pen shot: 0 controls); Android back makes up for it |
| Darstellung System/Hell/Dunkel (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Narrow segment beside a full-width select: the right edges do not line up |
| Helles/Dunkles Thema (select with swatch) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Label follows the mode; the three-dot swatch is small but the name carries it |
| Sprache System/Deutsch/English | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The hint "Paigares lädt neu, …" stays visible permanently, although it only matters at the moment of switching |
| Stift 1 to 4 (accordion rows) | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Card fill, border and 3 dividers. Expanded, the 2x2 Stiftart grid adds a second frame inside the card. A 5th pen or more options would make it long |
| Stiftart / Farbe / Breite (expanded) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 2x2 grid is a real phone adaptation; swatches report 48 px targets |
| Gesten toggles (2) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The long label wraps to 2 lines next to the toggle; still readable |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The message says the notes are safe; good |

- The loading skeleton (three full-width bars, then a tall block) does not match the loaded layout (narrow segment, select, narrow segment, hint, 4 pen rows), so the content shifts on load.
- `nav.back` scrolls out with the page. In settings-pen the header is gone (metrics: controlsAtRest 0).
- The Stifte card stacks a surface fill, an outer border and dividers. The expanded pen puts another bordered segmented grid inside it: a frame inside a frame.
- The Darstellung and Sprache segments end at about 247 and 280 px while the select runs to 396 px, so the right edges are ragged.
- Three hint lines stay visible permanently (Sprache, Schreibhand, Finger). The Sprache hint is only needed at the moment of switching.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); the rest is the settings form.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none passed. Consistency (Gesamtwirkung ≤ 8): in the skeleton the first full-width bar and two half-width bars do not match the segment plus full-width select.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Stays visible in both shots here |
| Darstellung (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Ragged right edge against the 752 px select |
| Thema select | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full width for a short name; much empty field |
| Sprache (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Permanent reload hint |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Frame inside a frame when expanded (bordered 4-segment Stiftart inside the bordered card) |
| Farbe / Breite (expanded, 2 columns) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Two columns use the width well; "5 mm" right-aligned to the slider |
| Gesten toggles (2) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Toggles share the right edge with the select; good |
| Schreibhand Rechts/Links | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Hint explains a non-obvious effect; it earns its place |
| Mit dem Finger schreiben Automatisch/Immer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Hint explains the automatic behaviour; it earns its place |

- The skeleton mismatches the layout (half-width pair of bars that does not exist in the real screen).
- The Stifte card has fill, border and dividers, plus a nested bordered segment: one decorative layer too many.
- The segments and select do not share a right edge.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); the 776 px centred column holds only the settings.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none passed. Consistency (Gesamtwirkung ≤ 8): the skeleton does not match the layout.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Scrolls away. In settings-pen the header is gone (controlsAtRest 0) and the desktop has no system back gesture |
| Darstellung (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px high (smallestTarget 40): enough for a mouse, borderline for a convertible with pen |
| Thema select | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px high, same remark |
| Sprache (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Permanent reload hint |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | On an 800 px height an expanded pen fills the screen; the frame inside a frame repeats |
| Stiftart / Farbe / Breite | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icons with labels in Stiftart are justified (pen types are hard to tell apart by icon alone) |
| Gesten, Schreibhand, Finger | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Below the fold in these shots; same as 800x1280 |

- Controls are 40 px here but 48 px on r1. A convertible at 1280x800 used with pen or finger gets the smaller targets: this check is borderline.
- The header with `nav.back` scrolls out of view (settings-pen).
- The skeleton mismatches the layout. The Stifte card is framed twice.

### settings, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`).
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none passed. Consistency (Gesamtwirkung ≤ 8): the skeleton does not match the layout.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Visible in all r1 shots; 48 px |
| Darstellung (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Ragged right edge against the 776 px select |
| Thema select | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Fine |
| Sprache (3 segments) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Permanent reload hint |
| Stift 1 to 4 | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Same frame inside a frame |
| Stiftart / Farbe / Breite | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Two columns, calm |
| Gesten toggles, Schreibhand | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Toggles on the column's right edge |

- The skeleton has the same mismatch (full bar plus two half bars).
- The Stifte card has fill, border, dividers and a nested bordered segment.
- Dark looks calm and the column is centred. Keep the single column; do not let it grow wider than 776 px.

**Five most important changes**
1. Loading skeleton: make it the shape of the loaded layout (narrow segment, full-width select, narrow segment, hint line, 4 pen rows). On 800x1280, 1280x800 and r1, remove the pair of half-width bars. This applies to all viewports and removes the shift when the content loads.
2. Header with `nav.back`: keep it sticky so it stays reachable after scrolling into the pen editor, on all viewports. It matters most on 1280x800 and 412x915, where the shots lose it.
3. Stifte card: drop one decorative layer (either the card fill plus outer border, or keep the card and remove the border of the inner Stiftart segment) on all viewports.
4. Controls on 1280x800: raise segments, select and accordion targets from 40 to 48 px as on r1, so a convertible used with pen or finger gets the same targets.
5. Sprache hint "Paigares lädt neu, sobald du die Sprache wechselst.": take it off the permanent page and show it only when the language changes. Also on 412x915 make the Darstellung and Sprache segments full width so they share the select's right edge (all viewports for the hint, phone for the width).
