Rubric 7895750d2a4c
Anchors: none

Screen: trash (Papierkorb), loop 3. Tier: rare screen with W and R actions only, so the bar is 8 (ADR-0036). I looked at all 40 screenshots: 5 states (ready, empty, loading, error, confirm) × 4 viewports × light and dark. I also read metrics.json. Every image has `consoleErrors` empty, `overflow` 0 and no text under 12 px (the smallest is 14 px). metrics.json has no contrast results, no step counts and no page share (`pageShare: null`), so I cannot check those three. No caps were passed to me, and I see none that apply.

How I counted: `metrics.json` counts the header controls only (`nav.back`, `more.open`, and `Erneut versuchen` in the error state). Under the rubric, "Wiederherstellen" and the ⋮ in each row belong to the list row, so they are not counted. I still list them in the tables because they are what the user operates on this screen.

### trash, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open); the header carries only navigation and one menu, and the rows carry their own two actions.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮, header) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: none of the screenshots shows what this menu holds; it is the same glyph as the row ⋮ directly below it (both at x 363) |
| Wiederherstellen (row) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | 4/7: takes about 130 of 380 px of the row and pushes the meta line into a 3-line column of about 140 px ("Programmieren, wird / am 12. Januar 2027 / gelöscht") |
| ⋮ (row) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: no screenshot shows its contents; if it only holds "Endgültig löschen", it adds a step |
| Endgültig löschen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full-width button in the bottom sheet, in thumb reach |
| Abbrechen (sheet) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Row layout on the phone: the change says phone rows use the stacked layout, but the screenshot still puts the actions beside the text. The meta line wraps to 3 lines while the title takes 1, so the row looks lopsided, and the 360 px fallback will be tighter still. This is the main thing that keeps Gesamtwirkung on the phone at 8.
- The zero in "2027" (and in "30 Tage" in the empty state) is slashed or dotted. That is a code-font feature showing up in body text, and it is visible in both themes.
- Confirm sheet: the destructive action is on top and Abbrechen below, both full width and in the bottom 40 %. The sheet works.
- On the phone, the two identical ⋮ glyphs (header and row) sit one above the other at the same x position.
- Error state: "Deine Notizen sind auf diesem Gerät sicher." with "Erneut versuchen" covers the job. The empty state names the 30-day rule. The loading skeleton matches the row geometry.

### trash, 800x1280
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open); there is nothing in the header to remove.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮, header) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: menu contents not captured; same glyph as the row ⋮ |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (row) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: contents unknown |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Edges line up: the header ⋮ and the row ⋮ share x 743; the count line, the card and the empty or error text share the 24 px left edge.
- The meta line fits on one line; this is the row layout the phone should get.
- Slashed zero in "2027" and "30 Tage": a cosmetic finding.
- Praktikabilität is 8 because the screenshots do not show the header and row menus, a list with many rows (the profile paginates above 50), or the "Papierkorb leeren" flow, and metrics.json has no step counts or contrast results.

### trash, 1280x800
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open).
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 5: 40 px target; fine with a mouse, too small if this viewport is a convertible or landscape tablet used by finger |
| more.open (⋮, header) | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Ja | 3: contents not captured; 5: 40 px |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 5: 40 px |
| ⋮ (row) | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Ja | 3: contents unknown; 5: 40 px |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 5: 40 px high |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 5: 40 px high |

- `smallestTarget` is 40 here and 48 on r1. If 1280x800 stands for a convertible or a landscape tablet with a pen or finger, that is below 48 dp. The target check is borderline.
- The 776 px column, the ⋮ alignment (x 998) and the shared left edge (x 252) hold. The dark card border is just visible and does its job.
- Same slashed zero, and the same missing captures as on 800x1280.

### trash, r1
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (nav.back, more.open).
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮, header) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: contents not captured |
| Wiederherstellen (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (row) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | 3: contents unknown |
| Abbrechen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Endgültig löschen (dialog) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The same 776 px column, centred on 1920 px; the eye goes straight to the single row. Type sizes 14/16/26 (20 in the dialog) and weights 400/500/600 are within the limits.
- Same slashed zero, and the same missing captures (menus, many rows, leeren flow, step counts, contrast).

### Five most important changes
1. Wiederherstellen and the row ⋮, on 412x915 (and the 360 px fallback): move the two actions under the meta line, as a real stacked row, so the meta line "Programmieren, wird am 12. Januar 2027 gelöscht" no longer wraps into 3 lines in a 140 px column.
2. Slashed zero in body text, on all viewports: turn off the zero feature for prose and meta lines ("2027", "30 Tage"); keep it only where code or IDs are shown.
3. Header more.open and row ⋮, on all viewports: capture both menus as states. If the row ⋮ holds only "Endgültig löschen", replace the menu with that one direct action or merge it into the header menu, so the two identical ⋮ glyphs stop stacking at the same x.
4. All controls on 1280x800 (nav.back, more.open, Wiederherstellen, row ⋮, Abbrechen, Endgültig löschen): make them 48 px when the pointer is coarse, as r1 already does.
5. Capture the missing states and metrics, on all viewports: a list with many entries (courses, lectures and pages mixed, more than 50 entries to show pagination), the "Papierkorb leeren" flow, and contrast results and step counts in metrics.json.
