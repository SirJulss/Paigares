Rubric ea3574be2877
Anchors: none

Evidence I read: all 96 screenshots (12 states × 4 viewports × 2 themes; each state seen at least at one viewport in both themes, and every state at the phone and one wide size), `metrics.json`, and the screen spec `docs/screens/editor.md` for the frequency of each action, because `metrics.json` has the action ids but no frequencies. `metrics.json` has no `errors` (consoleErrors empty everywhere), overflow 0 everywhere, no text under 12 px (smallest 12 px: menu shortcuts and the tooltip at 1280x800), at most 3 weights and 3 sizes per surface. Every state the spec lists was captured. `metrics.json` has no contrast or step-count fields, so I could not check those two caps myself. The skill computed none for them.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 after an undo, with Wiederholen) against a budget of 8; only M and L actions in the bar (‹, Stift 1, Stift 2, Radierer, Rückgängig, ⋮), and Lasso, Seitenübersicht and zoom are behind ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none (page share 0.93 ≥ 0.80, smallest target 48, no overflow, no errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after an undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Selection toolbar (editor-selection): the 5 icons (pressed Lasso, Farbe, Kopieren, Auf Seite verschieben…, Löschen) sit at y ≈ 180–225 of 915, under a selection in the upper half, as the spec asks. That is the top quarter, outside the bottom 40 %. They are L actions, so the reach rule does not fail, but on a phone this is the one surface you operate with a stretched thumb.
- "Auf Seite verschieben…" uses a file-with-arrow icon and the pressed Lasso shows no text. On touch there is no hover tooltip, so a newcomer cannot tell what either does.
- When the Lasso is on, the only sign is the pressed look of ⋮ (editor-selection). It works, but it is easy to miss.
- Pen popover: "Breite 0,5 mm" renders the zero slashed, so it reads as "Ø,5 mm". This is cosmetic.
- Bottom bar: everything at 48 px, all M actions at the thumb, page share 93 %. The empty space between Rückgängig and ⋮ is the reserved Wiederholen slot, and nothing moves when it fills (editor-redo). Keep this.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12; all are M or L. Ansicht holds only W (Seitenübersicht) and zoom, and zoom also works by pinch.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.956 ≥ 0.88, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | No destination name, although about 300 px of the bar are empty |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: the lasso-with-cursor glyph is not self-explanatory, and on touch there is no tooltip |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Q1/Q8: holds a W entry and a zoom that pinch already covers. Q2: could fold into ⋮. Q3: an eye reads as show/hide or reading mode |
| ⋮ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht and ⋮ are two overflow menus side by side at the trailing edge. Ansicht (editor-view) holds Seitenübersicht (W) plus Verkleinern, Seitenbreite and Vergrößern, which pinch and ctrl+wheel already do. Folding these into the top of ⋮ removes a control at rest. This is the one point that keeps Minimalismus at 8.
- Selection toolbar (editor-selection): Farbe, Kopieren, Auf Seite verschieben… and Löschen are icon-only. On a touch tablet the file-input icon for "Auf Seite verschieben…" cannot be guessed and has no label. That affects use, so Praktikabilität gets 8.
- The ‹ has no course name on medium. On expanded the name sits beside it, and here the bar has the room.
- Dark: the Marker band (editor-ready dark) shows as a muddy olive on the dark page. It reads as dirt rather than highlight. This is cosmetic.
- Eraser popover (editor-eraser): two segmented controls in one frame each, aligned to the Radierer button, all 48 px. Pen popover: four Stiftart segments two by two, seven inks in a row. Both are tidy. Keep them.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12; all are M or L.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none (page share 0.93 ≥ 0.90; smallest target 40, which passes for a mouse)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Fixed width, so Stift 1 starts at the same x in every course |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | With a mouse the tooltip explains it (as for Rückgängig "Strg+Z" in editor-redo) |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Same as on 800x1280: could fold into ⋮; the eye is ambiguous |
| ⋮ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht next to ⋮: same finding as on 800x1280, so Minimalismus is 8.
- The shot tool captures this size as mouse (`touch: false`), while `ux-design-system.md` lists 1280×800 as touch. The app gives 48 px under coarse pointers (r1), so this is a gap in the capture, not a product bug. A touch tablet in landscape is still not covered by this round.
- Menu shortcuts "Strg+0" and the Breite value show the slashed zero. This is cosmetic.
- Toast (editor-toast) sits under the bar at the top centre, away from the page indicator "Seite 1 von 2", with Rückgängig underlined and ×. It is fine.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen) against a budget of 12; all are M or L.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.948, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: not guessable with finger input on the convertible |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Nein | Ja | Nein | Ja | Ja | Nein | Ja | Nein | Fold into ⋮; the eye is ambiguous |
| ⋮ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht next to ⋮: Minimalismus is 8, as on the other wide sizes.
- Selection toolbar: icon-only "Auf Seite verschieben…" on a touch and pen device, the same use finding as on 800x1280, so Praktikabilität is 8.
- Seitenübersicht (editor-pages) as a 480 px slide-over: three thumbnails per row, current page framed, "Leere Seite" dashed. Most of the sheet is empty, but that is right for 3 pages. It is fine.
- Error state (editor-error): heading, reassurance and Erneut versuchen, with only ‹ in the bar and no course name. For an unknown lecture that matches the spec's rule not to name what did not load. It is fine.
- Dark: the same olive Marker band as on 800x1280. This is cosmetic.

## Five most important changes

1. Ansicht (eye) on 800x1280, 1280x800 and r1: fold it into ⋮ (Seitenübersicht, then the zoom group, as the first block of ⋮). This takes one control off the bar, ends the two menus side by side, and removes the ambiguous eye before Test 3 needs that slot for Handschrift/Beides/Reinschrift.
2. "Auf Seite verschieben…" in the selection toolbar on all touch sizes (412x915, 800x1280, r1): replace the file-input icon with one that shows moving to a page, and show the action's label on long-press. On compact, give the pressed Lasso a label on long-press too.
3. Lasso in the bar on 800x1280 and r1: use a plainer lasso glyph without the cursor arrow, or show its name on long-press, so a newcomer on touch can tell what it is.
4. Zurück on 800x1280: show the course name beside ‹ in the free part of the bar, with the same fixed width as on expanded, so the way back names where it goes.
5. Dark theme on all viewports: brighten the Marker (highlighter) colour on the dark page so the band reads as a highlight rather than olive dirt. In the same pass, turn off the slashed-zero glyph in "0,5 mm" and the "Strg+0" shortcuts.
