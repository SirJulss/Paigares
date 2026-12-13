Rubric 7895750d2a4c
Anchors: none

Files: /tmp/claude-0/s/148651424614/scratchpad/rounds/library/loop-3/shots/ (48 PNGs, all opened or checked against metrics.json: states ready, empty, create, menu, loading, error × 4 viewports × light/dark)

Metrics for all 48 shots: `consoleErrors` are empty everywhere, `overflow` is 0, the smallest font is 14 px (12 px only for the "Strg+," shortcut in the 1280x800 menu, which is right at the limit), the smallest target is 48 (40 on 1280x800, measured with a fine pointer), there are 3 weights, at most 4 type sizes, and `caps` is []. `pageShare` is null; that is acceptable for a list screen with no page.

### library, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (more.open). The rows are content. 2 in empty/error, 4 in create. All are well under the budget of 8, and nothing W/R sits at rest: Papierkorb and Einstellungen are in ⋮.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | It is the only route to Kurs anlegen, Papierkorb and Einstellungen. Top right is outside thumb reach, but none of its actions is M. |
| Kurs anlegen (course.create, empty) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full-width button in the bottom 40 % |
| Name des Kurses field (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | metrics.json lists it with an empty label "" (see finding) |
| Kurs anlegen (create, submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button, tall enough to reach 48 |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Empty, error and create: the card sits at the very bottom, and roughly 60 to 75 % of the screen above it stays an empty void below the title "Kurse". Thumb reach is right, but the screen looks unfinished. The message could sit near the title, with only the button pinned at the bottom.
- Create: the card "Noch keine Kurse" and its two-line explanation stay above the form. The form already says what to do, so the card becomes a hint nobody reads after the first day. The hint "Zum Beispiel Theoretische Informatik" (14 px) adds a third line of help.
- Dates render with a slashed zero ("Ø6.12.2Ø26"). In a German meta line it reads like the letter Ø and is the only spot where the type looks technical.
- "7 Kurse" above the list repeats what the list shows. It is a small label with no job.
- metrics.json `counted` has an entry "" for the create field. Either the field is not registered with a label in the action registry or the harness cannot read its name. Check the accessible name.

### library, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (more.open), 2 in empty/error, 4 in create. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (empty) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the card, left-aligned with the text |
| Name des Kurses field (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Empty label in metrics |
| Kurs anlegen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The list runs the full 752 px width. On the right, the chevrons sit about 450 px away from the text they belong to. This is cosmetic and holds.
- Slashed-zero dates and the "7 Kurse" label, as on 412x915.
- Create still carries the card "Noch keine Kurse" text above the field.

### library, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (more.open), 2 in empty/error, 4 in create. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px with a fine pointer meets the limit |
| Kurs anlegen (empty) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses field (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Empty label in metrics |
| Kurs anlegen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The menu shows "Strg+," at exactly 12 px and brings a fourth type size (12/14/16/26) into the menu state. That is within the limits but at the edge. This holds only while the 40 px targets switch to 48 when a convertible reports a coarse pointer, and that switch is not captured here.
- Slashed-zero dates and the "7 Kurse" label, as above.

### library, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (more.open), 2 in empty/error, 4 in create. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| Kurs anlegen (empty) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses field (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Empty label in metrics |
| Kurs anlegen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Abbrechen (create) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The 776 px column, centred on 1920 px with the header aligned to the list edge, works. These shared edges must survive later changes.
- Slashed-zero dates and the "7 Kurse" label, as above.

Behaviour that must survive later changes:
- Papierkorb and Einstellungen stay behind ⋮.
- Rows are at least 73 px tall.
- The error text "Deine Notizen sind auf diesem Gerät sicher." stays.
- The phone keeps the primary button in the bottom 40 %.

Not judged:
- A long course name at 412x915 (no truncation shot).
- More than 50 courses (pagination rule in .ux-profile.md).

## Five most important changes
1. Phone empty, error and create states (412x915): move the message card up under the title "Kurse" and keep only the button (Kurs anlegen, Erneut versuchen, or the form actions) pinned at the bottom. This removes the 60 to 75 % void.
2. Create state, all viewports: remove the card "Noch keine Kurse" and its explanation once the form is open. Drop the hint "Zum Beispiel Theoretische Informatik", or use it as the field's placeholder.
3. Date in the row meta line, all viewports: turn off the slashed-zero variant (or the monospace digits) so "06.12.2026" reads as normal text.
4. Name des Kurses field, all viewports: give it a registered label or accessible name, so metrics.json no longer lists the control as "".
5. Label "7 Kurse" above the list, all viewports: remove it. The list shows the count.
