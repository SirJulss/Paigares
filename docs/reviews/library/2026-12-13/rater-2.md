Rubric 7895750d2a4c
Anchors: none

Files: /tmp/claude-0/s/148651424614/scratchpad/rounds/library/loop-3/shots (48 PNGs seen across states ready, empty, create, menu, loading, error) and /tmp/claude-0/s/148651424614/scratchpad/rounds/library/loop-3/shots/metrics.json.
`errors`/consoleErrors: none in any of the 48 captures. Overflow 0 everywhere. pageShare is null for every capture (a list screen, so the Seitenanteil cap does not apply). No step counts or contrast results in metrics.json, so I could not check them.

### library, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest in the ready state (more.open); 2 in empty (+ course.create), 2 in error (+ Erneut versuchen), 4 in create (text field, course.create, Abbrechen, more.open). All are within the budget of 8, and the rare actions (Kurs anlegen, Papierkorb, Einstellungen) sit in the ⋮ menu.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control in the ready state, 48 px. It sits top right, outside thumb reach, but it holds no M action, so that is fine |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full-width button in the bottom 40 %, the only next step |
| Name des Kurses (text field, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Shown only while creating. metrics.json lists it with an empty label (""), so the counter cannot name it |
| Kurs anlegen (submit, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Primary button, in thumb reach |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button under the primary, 48 px target |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only action in the error state, at the bottom |

- Create state: the "Noch keine Kurse" card stays above the form as its own surface, so two framed blocks repeat the context. On 800x1280 the same text is the intro inside the form card.
- Empty and error states are pinned to the bottom. The button belongs there for the thumb, but the explanatory card goes with it, so the top 70 % under "Kurse" is empty. In the first three seconds this reads like the content failed to load.
- "7 Kurse" (14 px meta line above the list) repeats what seven visible rows already show. It has a job only once the list paginates above 50 rows.
- The dates in the meta lines use a slashed zero ("Ø6.12.2Ø26"), so a German date line looks like code. It is a font feature with no job.
- Rows are 73 px tall, chevrons are consistent, and nothing is under 14 px. The menu is 3 items with one separator, and the rare actions are correctly hidden in it. This has to survive later changes.

### library, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (more.open); empty 2, error 2, create 4; budget 12
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Right edge lines up with the list card's right edge |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the empty card, 48 px |
| Name des Kurses (text field, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the same card; empty label in metrics.json |
| Kurs anlegen (submit, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Primary button with Abbrechen beside it |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only action |

- "7 Kurse" meta line, as on the phone (the one Minimalismus finding).
- Slashed zeros in the date meta (the one cosmetic Gesamtwirkung finding).
- This is a real tablet layout, not a stretched phone: the form sits inside the empty card, the edges line up (24 px gutter, title and list share the left edge), and the loading skeleton starts at the list's y = 101, so nothing shifts when the list arrives.

### library, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (more.open); empty 2, error 2, create 4; budget 12
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px target, enough for the mouse; aligned with the column's right edge |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the card |
| Name des Kurses (text field, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Empty label in metrics.json |
| Kurs anlegen (submit, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Primary button |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only action |

- Menu state: the shortcut hint "Strg+," beside "Einstellungen…" is 12 px (metrics smallestFont 12). That is exactly at the limit, so the robustness check is borderline. It is also the only viewport with four type sizes (12/14/16/26).
- "7 Kurse" meta line and slashed zeros, as above.
- The column is 776 px wide and centred, so the chevrons sit about 500 px from short titles. That is acceptable for a two-line list, and I do not count it as a finding.

### library, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (more.open); empty 2, error 2, create 4; budget 12
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px (measured as coarse input, the convertible) |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the card |
| Name des Kurses (text field, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Empty label in metrics.json |
| Kurs anlegen (submit, create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Primary button |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only action |

- Same 776 px column centred on 1920 px. About 40 % of the width and the lower half are empty, which is right for a seven-row list.
- The ⋮ menu has no "Strg+," hint here but shows one at 1280x800. If R1 has a keyboard attached, that is an inconsistency. I cannot tell from the shots whether this is intended (it follows the input mode).
- "7 Kurse" meta line and slashed zeros, as above.

**Five most important changes**
1. "7 Kurse" meta line: remove it on all viewports, or show it only once the list paginates (above 50 rows).
2. Create state on 412x915: merge the "Noch keine Kurse" card with the form into one surface, as on 800x1280: the explanation becomes the form's intro and the separate card disappears.
3. Empty and error states on 412x915: move the explanatory card up under the "Kurse" title and keep only the full-width button (Kurs anlegen, Erneut versuchen) at the bottom, so the top 70 % is no longer empty.
4. Date meta lines ("zuletzt am 06.12.2026"): turn off the slashed-zero glyphs on all viewports and keep tabular figures if they are wanted.
5. Shortcut hint "Strg+," in the ⋮ menu on 1280x800: enlarge it from 12 px to the 14 px meta size, and decide whether r1 with a keyboard shows it too.
