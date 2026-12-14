Rubric ea3574be2877
Anchors: none

Basis: I read all 11 states in both themes for 412x915 and checked samples of the other viewports (ready, long, menu, paper, rename, rename-invalid, empty, error, loading, thumbs-pending, lecture-blank), plus metrics.json (88 entries). `errors`/consoleErrors: none in any shot. Overflow 0 everywhere, smallest font 14 px, smallest target 48 (coarse) and 40 (1280x800, fine pointer). Type sizes are at most 4 per screen and weights at most 3. pageShare is null (a list screen, so the cap does not apply). metrics.json gives no frequencies, so I took them from the action registry and the spec. Back ‹ is L, Mitschreiben (lecture.start) is L, and ⋮ (more.open) is a menu.

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (‹, ⋮, Mitschreiben); every one is L or a menu, and none has a second route.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Scrolls away with the header on compact. The system back gesture covers it. |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds the rare actions Umbenennen, Papier… and Kurs in den Papierkorb, which is correct. |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Fixed in the thumb zone at the bottom. It is the one primary action. |
| Menu: Umbenennen / Papier… / Kurs in den Papierkorb | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 3 of 6 in the context budget. Trash is set apart by a divider. |
| Paper popover: 4 Muster + 2 Format segments | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | Exactly 6, the context limit, so one more option would overrun it. Opens above the foot bar, as the spec says. |
| Rename field + ✓ | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | The ✓ is not counted in `counted`. When empty or invalid the field shrinks to about 200 px, much narrower than the title it replaces. |

- In the newest row, Vorlesung 8 has "3 Seiten" but shows only "Seite 2" and "Seite 3". Nothing shows that page 1 exists or how to reach it. The spec intends "last pages", but on the phone it reads as a missing page. This affects use when reading back over the latest lecture.
- In `course-rename-invalid` the empty field collapses to about half the header width, and the error "Gib dem Kurs einen Namen." sits under a field shorter than the title it replaces. Cosmetic.
- At rest the eye goes to the sheets first. The header takes about 90 px, Mitschreiben is the only coloured element, and the stack edges have a job (they mark multi-page lectures). Dark mode holds: the ink stays legible on the dark grid and the teal button has dark text.
- The empty state puts the toast (Rückgängig, ✕) directly above Mitschreiben. It is transient, does not overlap, and stays out of the count.
- Error and loading states are present and calm. Retry is at the top, which is acceptable because it is not an M action.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (‹, Mitschreiben, ⋮ in a sticky header).
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right with icon and label. Reachable with the pen. |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Paper popover segments (6) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | At the context limit of 6. |
| Rename field + ✓ | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Same collapsing width when empty, as on the phone. |

- The newest row shows all three pages, and the sheet edges line up with the tile columns. The grid holds.
- In `course-lecture-blank` (scrolled), the meta line "06.12.2026, 3 Seiten" is cut in half under the sticky header. Cosmetic.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The menu opens right under it, aligned to the column edge. |
| Paper popover segments (6) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | At the limit. |
| Rename field + ✓ | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Empty field is about 200 px wide. |

- Smallest target is 40 px, which passes for a mouse only. On a convertible used by touch at this size, 48 would be needed. metrics.json records only the fine-pointer run.
- The empty slot in the fourth column of the newest row follows the spec and leaves the column grid intact.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Paper popover segments (6) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | At the limit. |
| Rename field + ✓ | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Same width collapse. |

- Five columns sit in a centred column. Dark mode is calm, and the blank Vorlesung 3 reads as an empty sheet, not as an error.
- In `course-empty` the hint sits top left and the toast bottom centre, with a large empty field between them. That is acceptable for an empty course.

## Five most important changes
1. Newest row, 412x915: make page 1 of Vorlesung 8 visible or show that it exists. Either show the first and last page, or label the strip "Seite 2–3 von 3" with a peek of the previous sheet.
2. Rename field, all viewports: keep the field at the full title width when it is empty or invalid, so the error state does not shrink the header.
3. Rename ✓ confirm, all viewports: count it in `counted`, or drop it in favour of Enter and blur. It is focusable, but the metrics leave it out.
4. Sticky header, 800x1280, 1280x800 and r1: hide content cleanly under the header, either with a hairline at the scroll edge or by scrolling to a line boundary, so the half-cut meta line of the newest row no longer shows.
5. Paper popover, all viewports: it uses all 6 context slots. Before any new paper option is added, collapse Muster into a single choice list, and drop the hint line "Gilt für alle Seiten des Kurses. Die Tinte bleibt, wo sie ist." after the first use.
