Rubric ea3574be2877
Anchors: none (the owner chooses them later); anchor check skipped.

Screen `editor`, tier frequent, bar 9. 72 of 72 pictures viewed, 120 rows of `metrics.json` read.
`consoleErrors` is empty, `overflow` is 0 and `unregistered` is empty in every row; no row carries a cap. Smallest text 12 px (shortcuts in ⋮ and tooltip, 1280x800 only). `metrics.json` has no fields for frequency, contrast or step counts, so those three caps could not be checked here.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen), budget 8; only writing tools, undo, back and ⋮ are left, and all of them sit in the bottom bar.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Page 93 %, targets 48, all M actions in the bottom 7 % of the screen.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: when active, the chevron touches the corner of the eraser |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: drawn at full strength on the empty page too, so it never says whether there is anything to undo |
| edit.redo (only in `redo`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 6: today Nein, but the menu already has 10 rows; the next function would push it past half the screen |

- Minimalismus: nothing at rest could go. The one surplus is on the active tool: tint, frame, coloured glyph and chevron all say "active".
- Gesamtwirkung hell and dunkel: `editor-eraser`: the eraser glyph is centred in its tile while the pen glyph is moved left to make room, so the chevron runs into the eraser's corner (0 to 1 px between them).
- Gesamtwirkung hell and dunkel: `editor-selection`: the bar runs from x 44 to 309. That is neither the middle of the page (its middle is 176, the page's is 206) nor the page's edge (17 to 394), which the pen, marker and eraser popovers and the toast use. It reads as placed by accident.
- Gesamtwirkung dunkel: `editor-slide`: the dark ink dot with its white rim on the dark tile reads as an empty ring; around the marker dot a third, grey outline makes the rim look ragged.
- Praktikabilität: `editor-selection`: I cannot tell what the page with an arrow does (move to another page, insert, export?). There is no tooltip on touch, and `metrics.json` gives no label.
- Praktikabilität: `editor-more`: "Seitenbreite" stands right-aligned as plain text beside "48 %" and looks like a caption of the value, not like a button.
- Praktikabilität: `editor-blank`: `edit.undo` has the same colour as in every other state (see table).
- To keep: the order of ⋮ turned round, with Lasso and Reinschrift next to the thumb and the two bin entries farthest away behind the divider; the selection actions at the bottom.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen, 11 with the Reinschrift open), budget 12; every one is M or L or decided by the owner.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Page 95.6 %, targets 48.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course name) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: a longer course name breaks into two lines and fills the 56 px bar |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: never dimmed, counted as operable on the empty page |
| edit.redo (only in `redo`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: same surplus on the active tool as on the phone; otherwise bare.
- Gesamtwirkung hell and dunkel: `editor-slide`: "Interkulturelle Kommunikation" in two lines (y 8 to 48) is the only two-line element of the bar and the first thing that looks squeezed.
- Gesamtwirkung dunkel: `editor-slide`: hollow pen dot and ragged marker rim, as on the phone.
- Praktikabilität: `editor-selection`: the bar hangs at the lower left handle, 6 px below it and starting 5 px to the right of the frame. A fingertip on that handle also covers the palette button. The new distance helps the eye, not the finger, because the bar still sits at a corner.
- Praktikabilität: page-with-arrow icon in the selection bar not recognisable without a tooltip; "Seitenbreite" looks like a caption; undo never dimmed.
- To keep: the equal 56 px pitch of all tools, and the popovers flush with the left edge of their tool.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen, 11 with the Reinschrift open), budget 12; no W or R action is visible at rest.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Page 93 %, targets 40 (mouse).

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course name) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: two lines although some 650 px of the bar are empty |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: stands closer to its neighbours than the tools before it |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: never dimmed, full strength on the empty page |
| edit.redo (only in `redo`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: same surplus on the active tool; the shortcuts in ⋮ stay small and grey and do their job.
- Gesamtwirkung hell and dunkel: the tools are unevenly spaced. Their centres lie at 264, 320, 376, 428, 476, 524, so the pitch is 56, 56, 52, 48, 48, because the first three are 48 px wide and the rest 40. On 800x1280 and r1 it is an even 56.
- Gesamtwirkung hell and dunkel: `editor-slide`: the course name in two lines, pressed against both edges of the bar.
- Gesamtwirkung dunkel: `editor-slide`, `editor-slide-pen`: "Tinte" looks like an empty ring; selected, it is three rings inside one another.
- Praktikabilität: `editor-more`: "Seitenbreite" as on the other sizes; it also stands in the column where the other rows show their shortcut, which makes it look even less like an action.
- Praktikabilität: `editor-blank`: undo not dimmed.
- To keep: the tooltip with its shortcut, the page indicator that goes away, and the toast with "Rückgängig" instead of a question before.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen, 11 with the Reinschrift open), budget 12; the page has 94.8 % of the screen and the bar is two quiet groups.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Targets 48.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (with course name) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: two lines beside about 1250 px of empty bar |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | 7: never dimmed, counted as operable on the empty page |
| edit.redo (only in `redo`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: same surplus on the active tool; nothing else to take away.
- Gesamtwirkung hell and dunkel: the two-line course name is the one spot in the bar that is not calm.
- Gesamtwirkung dunkel: `editor-slide`: hollow pen dot, ragged rim around the marker dot at this screen's 1x density.
- Praktikabilität: `editor-selection`: the bar sits 8 px above the upper left handle and starts 4 px to the right of the frame. With a finger, handle and palette button are one spot; with the pen it works.
- Praktikabilität: page-with-arrow icon not recognisable for a finger or pen user who gets no tooltip; "Seitenbreite" looks like a caption; undo never dimmed.
- To keep: pen, marker and eraser settings open directly under the tool, so the way from the page and back is short.

Observation without a deduction: in the dark theme a lecture with slides stays entirely light, the squared paper under the slide included. That keeps ink and slide on one ground, but in a dark lecture hall it is a full bright page. This is for the owner to decide.

## Five most important changes

1. **Selection bar**: centre it over (or under) the frame instead of starting at a corner, so that it clears both corner handles; on the phone centre it on the page. Viewports: 800x1280, r1, 1280x800, 412x915. (Findings: 6 to 8 px beside the handle; off every axis on the phone.)
2. **Course name in the bar** (`nav.back`): one line always; let it grow to the right where the bar is empty and shorten it with "…" on 800x1280. Viewports: 800x1280, 1280x800, r1. (Finding: two lines from y 8 to 48 in a 56 px bar.)
3. **Undo and the unclear icon**: dim `edit.undo` when there is nothing to undo, and give the page-with-arrow action in the selection bar a sign or word that can be understood without a tooltip. Viewports: undo on all; icon on 412x915, 800x1280, r1.
4. **"Seitenbreite" in ⋮**: give it a glyph of its own (arrows to both edges) or the look of a small button, so it no longer reads as a caption of the percentage. Viewports: all.
5. **Tool tiles in the bar**: one width for all tools on 1280x800 (even pitch), move the eraser glyph left as the pen glyph already is so the chevron stands free, and drop the grey outline around the rimmed dots in the dark theme. Viewports: 1280x800, 412x915; dots on all in dark.
