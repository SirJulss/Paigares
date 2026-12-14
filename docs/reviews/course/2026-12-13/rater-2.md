Rubric 7895750d2a4c
Anchors: none

Inputs: 48 screenshots in /tmp/claude-0/s/148651424614/scratchpad/rounds/course/loop-3/shots, the hand-taken loading shots in /tmp/claude-0/s/148651424614/scratchpad/rounds/course/loop-3/shots-extra (412 and 1280, light only), metrics.json, axe.txt, behave.txt, walk.txt.

Applies to all viewports: `errors`/consoleErrors are empty everywhere. Overflow is 0, the smallest font is 14 px, the behave audit is clean, and axe reports only moderate findings (region on the menu, page-has-heading-one in rename). The Robustheit cap (Praktikabilität ≤ 6) applies at every viewport. Loading was never captured by beauty-shots, and the hand shots exist only in light at 412 and 1280, so there is no dark version and nothing at 800 or R1. walk.txt also shows two broken flows. AC5: after "Kurs in den Papierkorb" and Rückgängig the library still has 6 rows, so the toast offers an undo that does not undo. AC3: Esc saves "Neuer Name" when it should cancel.

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open); 4 during rename, 2 in error, 5 with the trash toast (Rückgängig and its close X are not in metrics.json). All are well under 8, and every W/R action (Umbenennen, Papier, Papierkorb) is behind ⋮.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 6/10
Caps: Robustheit (loading not captured by the tool, missing in dark): Praktikabilität ≤ 6. Ziele: none here (the rename target is 48).

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (chevron) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start "Mitschreiben" | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: with 8 lectures listed, nothing says whether it opens a new Vorlesung 9 or continues Vorlesung 8; only the empty state explains it |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds the three W/R actions; that is the right place |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: saving only by "Tippe daneben" has no visible commit, and Esc saves too (AC3) |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Zurück (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Q4: back is a top-left chevron in every other state; here it is a text button inside the card |
| Toast Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Transient and correct in place, but broken for the course (AC5) |
| Toast close X | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Q1/Q2/Q8: the toast times out by itself; the X is a second control in a transient surface |

- Thumb reach is good: Mitschreiben, the only M/L action, sits in the bottom 40 % at full width and 48 px. This must survive.
- The 26 px title wraps to two lines ("Theoretische / Informatik") and takes about 100 px of a 915 px screen. The title and meta start at x 60 while the list starts at x 16, so the left edges do not line up.
- Row dates use slashed-zero figures ("Ø6.12.2026", "Ø1.11.2026"), which read as a diameter sign. Cosmetic, but it shows on every row.
- Every row title is accent teal. The colour does not separate anything because every row has it.
- The list sits in a framed card. The frame has no job on a single-list screen.
- Error state: the header changes form (no chevron, title at x 16 instead of 60), the text gives no cause, and the card frame adds a box around two buttons.
- Empty state: the explanatory card is useful once ("Mitschreiben legt Vorlesung 1 an..."). It is fine for an empty state.
- Paper popover: 6 segments plus 2 labels and a footnote. The segments are content choices, so they are within the limit. AC4: Ctrl+Z inside the popover does nothing.
- Loading skeleton (hand shot): its layout matches the ready state. It exists only in light.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 during rename, 2 in error, 5 with the toast), under the budget of 12; only M/L actions are visible.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 6/10
Caps: Ziele (rename textarea 32 px < 48): Praktikabilität ≤ 7. Robustheit (loading not captured at 800 at all): Praktikabilität ≤ 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start "Mitschreiben" | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: new lecture or continue last one is not readable |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Ja | Q3: "Tippe daneben" plus Esc saving; Q5: 32 px textarea is below 48 for finger and pen |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Zurück (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Different place from the header chevron |
| Toast Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | AC5 broken |
| Toast close X | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant with the timeout |

- Rename: metrics give the smallest target as 32 px. The visible frame looks taller than the textarea it wraps, so the hit area is smaller than it looks.
- Mitschreiben moves to the top right. That works for a pen in landscape-free portrait use, but it is a long reach with a hand holding the tablet. It is acceptable on medium, where no thumb rule applies.
- Below the list, 600 px of empty background. Acceptable for 8 rows.
- The slashed-zero dates, the teal row titles and the card frame are the same as on the phone.
- The paper popover in dark is anchored under ⋮ and covers rows 6 to 8, including their chevrons. Acceptable for a popover.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 during rename, 2 in error, 5 with the toast), under 12; only M/L actions are visible.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 6/10
Caps: Ziele (rename textarea 32 px < 40 with a mouse): Praktikabilität ≤ 7. Robustheit (loading not captured by the tool, missing in dark): Praktikabilität ≤ 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start "Mitschreiben" | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: new or continue is unclear |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Ja | Q3: the hint "Enter speichert, Esc bricht ab." is false, because Esc saves (AC3); Q5: 32 px |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Zurück (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Not where back is in every other state |
| Toast Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | AC5 broken |
| Toast close X | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant with the timeout |

- The rename hint differs by viewport ("Tippe daneben, um zu speichern." on 412/800, "Enter speichert, Esc bricht ab." here). The desktop text promises behaviour the screen does not have. That is a trust finding, not a cosmetic one.
- In ready light, row 8 shows a hover tint at rest. Either the capture left the pointer on it or hover persists. The shot does not show the screen at rest.
- In dark, the ⋮ menu covers the chevron of row 8. Normal for a menu.
- The column is centred at 776 px with equal margins, and header and list share the column's edges. Spacing is even, at 73 px per row.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 during rename, 2 in error, 5 with the toast), under 12; only M/L actions are visible.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 6/10
Caps: Ziele (rename textarea 32 px < 48): Praktikabilität ≤ 7. Robustheit (loading not captured at R1 at all): Praktikabilität ≤ 6.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start "Mitschreiben" | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Q3: new or continue is unclear |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename field) | Ja | Nein | Nein | Ja | Nein | Nein | Ja | Ja | False Esc hint; 32 px target |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Zurück (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Inconsistent with the header chevron |
| Toast Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | AC5 broken |
| Toast close X | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant with the timeout |

- The 776 px column on 1920 leaves 60 % of the width and the lower 40 % of the height empty. The list stays readable, which is right for a list, but nothing uses the width. This is not a defect.
- Error state on R1: the 26 px heading sits alone at the top edge of the column with no back chevron. The card holds one sentence and two buttons inside 750 px of frame.
- The slashed-zero dates and the teal row titles are the same as on the other viewports.

## Five most important changes

1. Toast Rückgängig after "Kurs in den Papierkorb": make it restore the course (AC5), on all viewports. Today the toast offers an undo that does not work, which is worse than offering none.
2. Rename field "Name des Kurses": raise the hit area to 48 px on 800x1280 and R1 and to at least 40 px on 1280x800. Make Esc cancel (AC3). Show the same correct hint on every viewport, or drop the hint once Enter, blur and Esc behave as expected.
3. course-loading: add it to beauty-shots for all four viewports and both themes, so the state is captured by the tool and the Robustheit cap goes away.
4. Error state: use the ready state's header (nav.back chevron top left, title at the same x), remove the card frame, and drop the "Zurück" button since the chevron covers it. Applies to all viewports.
5. Row meta dates: switch from slashed-zero figures to plain tabular figures. Remove the toast close X and let the timeout dismiss the toast. Applies to all viewports.
