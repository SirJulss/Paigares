# Screen: Papierkorb (Trash)

| Field | Value |
| --- | --- |
| Id | `trash` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1 |
| Spec status | built; round of 13 December 2026 passed (rare tier); its phone-row, menu-column, tooltip and skeleton findings reworked the same day |
| Depends on | `library` |

## Job

Rarely, the student brings back a course, lecture or page they moved to the trash, or deletes it for good. Any input, mostly R1. A rare screen (tier 8).

## Pattern

- **Pattern:** List (Pattern 1) with E3 (count line, no pagination below 50 rows).
- **Anatomy:** header: ‹ Zurück, H1 "Papierkorb", and right after the title its ⋮ with the tooltip "Mehr zum Papierkorb" (Papierkorb leeren; only with items). It follows the title it belongs to and never stands in the column of the row ⋮, so two identical glyphs do not stack. Count line "3 Einträge". L1 frame, newest first; 72 dp rows: name ("Seite 4, Vorlesung 3", "Vorlesung 9" or the course name), meta ("Programmieren, wird am 12. Januar 2027 gelöscht"; the day written out, never 12/01/2027), trailing Wiederherstellen (text button) and a row ⋮ with Endgültig löschen; the row ⋮ has a real tooltip ("Mehr zu „Vorlesung 9“") on hover and keyboard focus, flush with the button's end edge so it stays on a phone's screen.
- **Endgültig löschen** and **Papierkorb leeren** are irreversible: a confirmation dialog (`alertdialog`) that names the item ("„Vorlesung 9“ endgültig löschen?"), says it cannot be undone, Abbrechen focused, the danger button "Endgültig löschen". From 600 px up the dialog is centred; below, it is a bottom sheet, so both buttons sit within thumb reach, with Abbrechen lowest.
- **Wiederherstellen** is reversible: the row goes, a toast "„Vorlesung 9“ ist wiederhergestellt." with Rückgängig; focus moves to the next row.
- **Row layout:** from a 560 px list up, name and meta stacked tightly on the left, Wiederherstellen and ⋮ centred on the right across both lines. Narrower (phones), name and meta take the full width and Wiederherstellen and ⋮ get their own line under the meta, at the row's end, so the meta does not wrap into a narrow column. Long words break.
- **Empty and error:** a heading in the row name's style and a line of text on the background, no frame, on the left edge of the count line and the list frame; the error adds Erneut versuchen.
- **Loading:** after 100 ms a count line placeholder and three skeleton rows in the ready layout (actions beside the text, or on their own line on the phone) and at the ready rows' height, so the list does not move when it arrives.
- **Figures:** dates in the meta line and the count line use proportional figures, like the text around them.
- **Focus after a dialog:** Abbrechen or Esc returns focus to the ⋮ that opened it; after a purge, to the row in its place, or the heading.

## Behaves

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| List | `table.loading` | after 100 ms | count placeholder and skeleton rows in the ready layout |
| | `table.empty` | nothing in the trash | "Der Papierkorb ist leer" and how long things stay |
| | `table.ready` | items | count and rows |
| | `table.loadError` | `trash.list` failed | "Der Papierkorb lässt sich nicht laden", notes are safe, Erneut versuchen |
| Row | `action.undo` | Wiederherstellen | toast with Rückgängig |
| Dialog | `dialog.confirm` | Endgültig löschen, Papierkorb leeren | named confirmation, Cancel focused |
| | `dialog.error` | purge failed | message inside the dialog, it stays open |

## Compare

No real product opened (UXKIN unreachable). Desktop and phone trash conventions: items with the date they go, Restore per item, Empty trash in the overflow with a confirmation. Paigares follows them; the empty state says what happens after 30 days.

## Copy

| Key | Deutsch | English |
| --- | --- | --- |
| `trash_title` | Papierkorb | Trash |
| `trash_more` | Mehr zum Papierkorb | More for the trash |
| `trash_count` | 3 Einträge | 3 items |
| `trash_item_page` | Seite 4, Vorlesung 3 | Page 4, lecture 3 |
| `trash_item_meta` | Programmieren, wird am 12. Januar 2027 gelöscht | Programming, will be deleted on 12 January 2027 |
| `trash_load_error_title`, `trash_load_error` | Der Papierkorb lässt sich nicht laden; Deine Notizen sind auf diesem Gerät sicher. | The trash can’t be loaded; Your notes are safe on this device. |
| `action_trash_restore` | Wiederherstellen | Restore |
| `action_trash_purge` | Endgültig löschen | Delete permanently |
| `purge_title` | „Vorlesung 9“ endgültig löschen? | Delete “Lecture 9” permanently? |
| `trash_purge_body` | Das lässt sich nicht rückgängig machen. | This can’t be undone. |
| `trash_empty_confirm_title` | 3 Einträge endgültig löschen? | Delete 3 items permanently? |
| `trash_empty_title`, `trash_empty_body` | Der Papierkorb ist leer; Kurse, Vorlesungen und Seiten bleiben hier 30 Tage, danach löscht Paigares sie endgültig. | The trash is empty; … |

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | header | header | header | |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | header | header | header | items exist |
| `trash.restore` | Wiederherstellen / Restore | rotate-ccw | – | R | row | row | row | |
| `trash.purge` | Endgültig löschen / Delete permanently | trash-2 | – | R | context (row ⋮) | same | same | |
| `trash.empty` | Papierkorb leeren / Empty trash | trash-2 | – | R | menu | menu | menu | items exist |

Controls at rest: 2 (rows exempt). The dialog has 2 controls.

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready | demo data (one lecture in the trash) plus a trashed page | `trash-ready` |
| Empty | `?mock=empty` | `trash-empty` |
| Confirm | row ⋮ › Endgültig löschen | `trash-confirm` |
| Menus | header ⋮; row ⋮ | `trash-menu`, `trash-row-menu` |
| Loading, Error | `latency=1500`; `?mock=fail` | `trash-loading`, `trash-error` |
| Dark theme | all above | `*-dark` |

## Acceptance criteria

1. Restoring a lecture removes its row, shows the toast, and the lecture is back in its course.
2. Endgültig löschen opens a dialog that names the item, with Abbrechen focused; Esc closes it without deleting.
3. Papierkorb leeren names the count and empties the list.
4. Keyboard alone: every row's Wiederherstellen and ⋮ are reachable with Tab; the row ⋮ shows its tooltip on focus, inside the screen, and the tooltip goes when the button opens its menu.
5. On a phone (412 x 915) Wiederherstellen and the row ⋮ sit on their own line under the meta; the header ⋮ and the row ⋮ are never in one column; skeleton rows are as tall as ready rows (`e2e/tests/trash.spec.ts`).

## Performance

Row 5: one call per action.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 3 | 8 | 8 (R1, 412x915) to 9 | 8 (R1, 412x915) to 9 | 8 | Nein | pass (uncalibrated; rare tier, bar 8; open findings become issues) | [docs/reviews/trash/2026-12-13/](../reviews/trash/2026-12-13/summary.md) |
| 13 December 2026 (fresh round) | 1 | 9 | 8 | 8 | 8 | Nein | pass (uncalibrated; rare tier, bar 8; open findings become issues) | [docs/reviews/trash/2026-12-13-2/](../reviews/trash/2026-12-13-2/summary.md) |
| 23 December 2026 | 1 | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated; rare tier, bar 8; open points become issues) | [docs/reviews/trash/2026-12-23/](../reviews/trash/2026-12-23/summary.md) |

## Open questions

none
