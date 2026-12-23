# Screen: Bibliothek (Library)

| Field | Value |
| --- | --- |
| Id | `library` |
| Milestone | Test 1 (20 December 2026); the first-start state exists since the M0 scaffold |
| Scope tier | v1 (plan, "Umfang": Kurs, Termin, Semester); Test 1 builds the course list and the first start |
| Spec status | built; last beauty round 23 December 2026, all scores at the bar of 9 |
| Depends on | none |

## Job

Every lecture the student opens the app on the convertible (expanded, landscape; medium when upright), finds the course in the list and taps it, with pen, finger, keyboard or mouse. On the first start they create the first course by typing its name; Vorlesung 1 opens ready to write.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** List (Pattern 1, List / Index) with exception E3 of `.ux-profile.md`: a count line instead of pagination below 50 rows.
- **Anatomy:** header row with the H1 "Kurse" and ⋮ (Kurs anlegen, Papierkorb, Einstellungen…); the count line ("7 Kurse"); the L1 list frame with hairlines (it lies on the page, so it has no shadow and no highlight) and one 72 dp row per course: name (label, text colour; the chevron is the one resting affordance), meta line "8 Vorlesungen, zuletzt am 12.12.2026" (proportional figures, so the date reads as text), trailing chevron as the resting affordance. Newest change first (the core's default sort; there is no other sort in Test 1).
- **First start:** the same header; under it, on the title's edge and without a frame, the empty state: title "Noch keine Kurse", two sentences, the primary action Kurs anlegen.
- **Kurs anlegen** is a single field plus one action, so it is an inline form (surfaces: one field = inline, never a dialog). It has one layout at every size, at the first start and from ⋮: the field "Name des Kurses", its message or example, and directly under it the buttons Kurs anlegen and Abbrechen (design round of 23 December 2026; before, they stood at the foot of a phone, away from the field and under the on-screen keyboard). The example "Zum Beispiel Theoretische Informatik" shows only while there is no course; with courses the list below is the example. At the first start the form takes the place of the message (the heading "Noch keine Kurse" goes, the label says what to type); from ⋮ it stands above the list. It has no frame. Leaving the field empty for one of the two buttons shows no message before the button has done its work, so the buttons never move under the pointer.
- **Inset:** the rows start 16 px inside the list's frame; the empty and the error message and the form have no frame at any size and line up with the title. Enter creates, Esc cancels and returns the focus to what opened the form (Kurs anlegen at the first start, else ⋮). The field carries `data-action="course.create"`, so the beauty metrics name it. The course opens in Vorlesung 1 (plan flow "Kurs anlegen und schreiben": 2 steps + typing).
- **Left out in Test 1:** search, the filter, the Jetzt-Karte, "Mit Heimserver verbinden", "Notizen aus Paigares 0.3 übernehmen" and "Beispiel öffnen". Their features ship in Test 2 or later; a button without a feature would be dead (task rule, plan P3). This breaks the List rule "search is always present" until search ships in Test 2.
- **Narrow line:** below 600 px the page margin is 16 px; rows keep two lines. The count line and the list start under the title, as on the wider sizes and as the messages of the other states do, newest first: the newest course is the first row and visible without scrolling at any length, the skeleton keeps the list's place, and the top of the screen is never an empty band. A list longer than the screen scrolls as usual, from the top. (Loop 1 of the fresh round, 13 December 2026: the list at the foot left an empty band under the title, put the newest course farthest from the thumb, and made the skeleton's frame move when the rows arrived.) In the empty state the message sits directly under the title "Kurse" without a card frame (it is the only content, so a frame would only add a line), lined up with the title; only Kurs anlegen sits at the foot of the page, full width, in thumb reach; the free space lies between the message and the action, so the top of the screen is never empty. The error state uses the same placement, with Erneut versuchen full width at the foot. While creating, the field and the buttons under it stand at the top, from ⋮ with the list below them, so the existing names stay visible while naming. With the on-screen keyboard open both stay above the keyboard. The ⋮ menu hides shortcut hints where the main pointer is coarse.
- **Page share:** not applicable.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-table` and `ui-ux-form`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Course list | `table.loading` | on-async, after 100 ms | The title and ⋮ at once (the shell does not wait for the session or the preferences); three skeleton rows in the frame, with the rows' height, inset and dividers; the bars in `--skeleton`, a tone that shows in light and dark; nothing before 100 ms; the count line's place is kept; the frame's top edge and the first three rows do not move when the list arrives (on every size; the list grows only downwards) |
| | `table.empty` | no course | The empty state under the title, without a frame |
| | `table.ready` | list loaded | The rows |
| | `table.loadError` | `library.list` failed | Heading "Die Kurse ließen sich nicht laden", the sentence "Deine Notizen sind auf diesem Gerät sicher." and the primary action Erneut versuchen, on the title's edge without a frame, like the empty state (below 600 px Erneut versuchen at the foot) |
| Create form | `field.invalid` | on-blur and on-submit | The core's message key under the field (empty, too long, control characters), announced to screen readers, `aria-invalid`; cleared on the next keystroke |
| | `form.submitting` | on-submit | The button stays, a second press does nothing |
| | `form.submitFailed` | call failed | The name stays in the field; the message under it |
| Trash | `action.undo` | course moved to trash elsewhere | Toast "„Name“ liegt im Papierkorb." with Rückgängig, 10 s |

No dialog; no status at rest (P7).

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools could not be reached from this session, so no real product was opened. The comparison uses platform conventions only (Material list rows, Apple HIG lists): a list of named rows with a chevron, newest first, creation in the header or the overflow. Paigares differs in one point: creation sits in ⋮ once a course exists, because it is a rare action (R) and the budget keeps rare actions off the screen at rest.

## Copy

Skills: `design:ux-copy`, `unslop:unslop`.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `library_title` | Kurse | Courses | H1 |
| `library_count` | 7 Kurse | 7 courses | count line, plural |
| `course_meta` | 8 Vorlesungen, zuletzt am 12.12.2026 | 8 lectures, last changed 12 Dec 2026 | row meta, no middle dot |
| `library_empty_title` | Noch keine Kurse | No courses yet | |
| `library_empty_body` | Lege für jede Vorlesungsreihe einen Kurs an. | Create a course for each lecture series. | |
| `library_empty_local` | Deine Notizen werden auf diesem Gerät gespeichert. | Your notes are saved on this device. | what is safe; stays true once the home server syncs (Test 2), unlike "bleiben auf diesem Gerät" |
| `action_course_create` | Kurs anlegen | Create course | primary |
| `course_name_label` | Name des Kurses | Course name | visible label |
| `course_name_hint` | Zum Beispiel Theoretische Informatik | For example, Linear Algebra | only while there is no course; helper text, not a placeholder (vectorlab labels: placeholders only for format hints, and they vanish while typing) |
| `error_title_empty` | Gib dem Kurs einen Namen. | Give the course a name. | |
| `library_error_title` | Die Kurse ließen sich nicht laden | The courses could not be loaded | heading of the error state |
| `library_load_error` | Deine Notizen sind auf diesem Gerät sicher. | Your notes are safe on this device. | what is safe; with Erneut versuchen (primary) |

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | header | header | header | always |
| `course.create` | Kurs anlegen / Create course | plus | – | R | content (empty), menu | same | same | not read-only |
| `trash.open` | Papierkorb / Trash | trash-2 | – | R | menu | menu | menu | always |
| `app.settings` | Einstellungen… / Settings… | settings | Mod+, | R | menu | menu | menu | always |

| Width class | Controls at rest (counting rule) | Budget |
| --- | --- | --- |
| Compact | 1 (⋮); first start 2 (⋮, Kurs anlegen) | ≤ 8 |
| Medium | same | ≤ 12 |
| Expanded | same | ≤ 12 |
| ⋮ menu | 3 | ≤ 6 |

`course.create` at rest in the empty state stays the one listed exception (`REST_EXCEPTIONS`). Course rows are list content and do not count. No gestures on this screen.

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready | `?mock=demo` | `library-ready` |
| Empty (first start) | `?mock=empty` | `library-empty` |
| Creating | first start, Kurs anlegen | `library-create` |
| Creating from ⋮ | `?mock=demo`, ⋮, Kurs anlegen | `library-create-menu` |
| Creating with an empty name | the same, Enter in the empty field | `library-create-invalid` |
| PDF held over the list | `?mock=demo`, a file over the window (`pdf-import.md`) | `library-drop` |
| Creating with the keyboard open | phone, first start, Kurs anlegen, viewport 412 × 585 (915 minus a 330 px keyboard) | `library-create-keyboard` |
| Menu open | ⋮ | `library-menu` |
| Loading | `?mock=demo&latency=1500` | `library-loading` |
| Error | `?mock=fail` | `library-error` |
| Offline | not applicable in Test 1: everything is local | none |
| Dark theme | every state above in `paigares-dark` | `*-dark` |

## Acceptance criteria

1. Given the demo data, the list shows 7 rows, newest change first, each with name and meta line, and the count line says "7 Kurse".
2. Given a first start, when the student presses Kurs anlegen, types a name and presses Enter, then Vorlesung 1 of the new course opens in the editor (2 steps + typing).
3. Given an empty name, when the field loses focus to something other than the form's buttons or the form is sent, then "Gib dem Kurs einen Namen." appears under the field and the field is marked invalid; the first keystroke clears it.
4. With the keyboard alone, the first Tab reaches ⋮ (Mehr) and the second the first course row (or Kurs anlegen at the first start), and Enter opens it. Esc in the ⋮ menu or in the Kurs anlegen form returns the focus to what opened it.
5. At 360 × 800 with touch nothing scrolls sideways and every control is at least 48 px high; at 1280 × 800 with a mouse at least 40 px.
6. axe finds nothing serious or critical, light and dark.

## Performance

Budget row 5 (UI action p95 ≤ 100 ms): opening a course is one `course.get`. Row 12: the screen schedules no timer and no animation frame at rest.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 3 | 8 (412x915) | 8 (412x915) | 8 (412x915) | 8 (1280x800) | Nein | blocked (frequent tier, bar 9, uncalibrated) | [docs/reviews/library/2026-12-13/](../reviews/library/2026-12-13/summary.md) |
| 13 December 2026 (fresh round) | 3 | 8 (all viewports) | 8 (800x1280), 9 (others) | 8 (800x1280), 9 (others) | 8 (all viewports) | Nein | pass with the owner's written exception ([decision](../reviews/library/2026-12-13-2/decision.md)), frequent tier, uncalibrated | [docs/reviews/library/2026-12-13-2/](../reviews/library/2026-12-13-2/summary.md) |
| 23 December 2026 | 3 | 9 | 9 | 9 | 9 | Nein | pass (uncalibrated) | [docs/reviews/library/2026-12-23/](../reviews/library/2026-12-23/summary.md) |

## Open questions

1. With courses, Kurs anlegen lives only in ⋮ until the Jetzt-Karte (0.6) brings a start sheet. Options: keep it (1 control at rest); or a header button "Kurs anlegen" (2 at rest, an R action at rest needs a new exception). Recommendation: keep it and watch the owner's first test.
2. Search, filter and the semester grouping return with Test 2 and 0.6.
