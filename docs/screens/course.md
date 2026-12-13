# Screen: Kurs (Course)

| Field | Value |
| --- | --- |
| Id | `course` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1; Test 1 builds the Vorlesungen list only (no tabs Blätter and Lernen) |
| Spec status | built; the official beauty round has not run |
| Depends on | `library` |

## Job

At the start of every lecture the student opens the course and presses Mitschreiben, or opens an earlier lecture to read and add to it; a few times per semester they rename the course or change its paper. Pen, finger, keyboard or mouse; mostly expanded and medium.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** Detail (Pattern 2, Detail / Record).
- **Anatomy:** header row: ‹ Zurück (to Kurse), the course name as H1, the primary button Mitschreiben, ⋮ (Umbenennen, Papier…, Kurs in den Papierkorb). The header's top padding equals the side gutter (`--space-page`: 16 compact, 24 medium, 32 expanded). Meta line under the name, on the H1's left edge: "8 Vorlesungen, Kariert 5 mm, A4". Then the section "Vorlesungen" as an L1 list frame, newest first; each 72 dp row: "Vorlesung 8" (link colour), meta "15.12.2026, 3 Seiten", chevron. The H1, the meta line, the row text and the text of the frame's messages share one left edge (the H1's offset after ‹), so the rows start further in than in the Bibliothek.
- **No tabs in Test 1.** The plan's tabs Mitschriften, Blätter, Lernen need exercise sheets (0.6) and cards (0.5); one tab alone would be dead chrome.
- **Umbenennen** is a single-field edit: inline in the H1's box, zero layout shift, Enter or tapping outside saves, Esc cancels and restores the old name without a call (surfaces). After Enter or Esc the focus returns to ⋮. The field's frame is the title's resting box (same top, the height of Mitschreiben), with the name centred and equal padding above and below; the field's own hit area is a full target (48 px with touch or pen, 40 px with a mouse only), reached by padding that a negative margin takes back, so nothing moves. The field wraps like the H1, so a long name is never clipped; the H1 stays in the page (transparent, as the field's sizer), so the page keeps its heading. One hint per input kind, chosen by the input that opened the edit: with keyboard or mouse "Enter speichert, Esc bricht ab.", with touch or pen "Tippe daneben, um zu speichern."
- **Papier…** has two fields (Muster, Format) and applies at once: an anchored popover (non-modal, < 10 s), radio groups, each change is one `course.set_paper` and one undo step. Under ⋮ on medium and expanded; below 600 px under the meta line, so the line that confirms each change stays visible. Both groups fill the popover's width; the four Muster segments keep one row down to 360 px.
- **Kurs in den Papierkorb** is reversible (E1): no dialog; the library opens with a toast "„Name“ liegt im Papierkorb." and Rückgängig. Outside the editor the toast sits at the bottom at every width, so it never covers the header's meta line.
- **Mitschreiben** creates the next lecture (`section.create`) and opens its first page. Opening an existing lecture is a tap on its row.
- **Mitschreiben keeps one place in every state:** in the header on medium and expanded, at the foot on compact, also when the list is empty; the empty frame only explains what it does.
- **Narrow line:** below 600 px Mitschreiben moves to the foot of the screen, full width, in thumb reach; the header keeps ‹, name and ⋮. In the DOM it stays between the name and ⋮, so the Tab order is the same at every width (AC6). Rows keep two lines.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-table`, `ui-ux-form`, `ui-ux-active`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page | `page.loading` | after 100 ms | ‹, a header skeleton and three skeleton rows; Mitschreiben and ⋮ keep their place but are hidden (not focusable) until the course is loaded, so nothing live sits over the skeleton |
| | `page.error` | `course.get` failed (also: course in the trash or gone) | The ready header: ‹ and the H1 "Der Kurs lässt sich nicht öffnen" on the same edge; in the frame "Deine Notizen sind auf diesem Gerät sicher." with Erneut versuchen only (‹ is the way back); no Mitschreiben or ⋮ |
| Lecture list | `table.empty` | course without lectures (all in the trash) | "Noch keine Vorlesung" and "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite." in the frame; the meta line names only the paper ("Kariert 5 mm, A4"); Mitschreiben stays in the header (foot on compact) |
| | `table.ready` | loaded | rows |
| Rename | `field.invalid` | Enter with an invalid name | message under the field, edit stays open |
| Paper popover | `status.success` | each change | the meta line changes; no toast |
| Trash | `action.undo` | Kurs in den Papierkorb | toast with Rückgängig on the library |

## Compare

`ui-design-review:ui-compare`: no real product was opened (UXKIN unreachable). Platform conventions: a detail header with title, primary action and overflow; a list of child records. Paigares keeps the one primary action in the header and puts every rare action into ⋮.

## Copy

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_take_notes` | Mitschreiben | Take notes | primary (plan, screen table) |
| `course_count_lectures` | 8 Vorlesungen | 8 lectures | header meta, with the paper names; left out when the course is empty |
| `course_lectures_title` | Vorlesungen | Lectures | H2 |
| `section_lecture` | Vorlesung 8 | Lecture 8 | row title; never "Termin" |
| `lecture_meta` | 15.12.2026, 3 Seiten | 12/15/2026, 3 pages | |
| `course_empty_title` | Noch keine Vorlesung | No lectures yet | |
| `course_error_title` | Der Kurs lässt sich nicht öffnen | The course can’t be opened | H1 of `page.error` |
| `course_load_error` | Deine Notizen sind auf diesem Gerät sicher. | Your notes are safe on this device. | body of `page.error` |
| `action_retry` | Erneut versuchen | Try again | `page.error`, the one button in the frame |
| `course_empty_body` | Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite. | Take notes creates lecture 1 and opens its first page. | the number is the next lecture's |
| `action_course_rename` | Umbenennen | Rename | |
| `course_rename_hint` | Enter speichert, Esc bricht ab. | Enter saves, Esc cancels. | under the field while editing, keyboard and mouse |
| `course_rename_hint_touch` | Tippe daneben, um zu speichern. | Tap outside to save. | under the field while editing, touch and pen |
| `action_course_paper` | Papier… | Paper… | asks for more input |
| `paper_hint` | Gilt für alle Seiten des Kurses. Die Tinte bleibt, wo sie ist. | Applies to every page of the course. The ink stays where it is. | |
| `action_course_trash` | Kurs in den Papierkorb | Move course to trash | |
| `toast_course_trashed` | „Name“ liegt im Papierkorb. | “Name” moved to trash. | |

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | header | header | header | |
| `lecture.start` | Mitschreiben / Take notes | notebook-pen | N | L | content (foot) | header | header | not read-only; same place when the list is empty |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | header | header | header | |
| `course.rename` | Umbenennen / Rename | text-cursor-input | – | R | menu | menu | menu | |
| `course.paper` | Papier… / Paper… | grid-3x3 | – | R | menu | menu | menu | |
| `course.trash` | Kurs in den Papierkorb / Move course to trash | trash-2 | – | R | menu | menu | menu | |

| Width class | Controls at rest | Budget |
| --- | --- | --- |
| Compact | 3 | ≤ 8 |
| Medium | 3 | ≤ 12 |
| Expanded | 3 | ≤ 12 |
| ⋮ menu; paper popover | 3; 2 groups of content choices | ≤ 6 |

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready | demo data, first course | `course-ready` |
| Empty | a course whose only lecture went to the trash | `course-empty` |
| Menu | ⋮ | `course-menu` |
| Renaming | ⋮ › Umbenennen | `course-rename` |
| Paper | ⋮ › Papier… | `course-paper` |
| Loading | `latency=1500` | `course-loading` |
| Error | an unknown course id | `course-error` |
| Dark theme | all of the above | `*-dark` |

## Acceptance criteria

1. Given the demo course "Theoretische Informatik", the list shows Vorlesung 8 to 1, newest first, with date and page count.
2. When the student presses Mitschreiben, Vorlesung 9 is created and its first page opens in the editor (1 step).
3. When the student renames the course, no other element moves (top and left of the next row unchanged), Enter saves, Esc restores the old name.
4. When the student picks Liniert in Papier…, the meta line says Liniert at once, and Ctrl+Z restores Kariert 5 mm.
5. When the student moves the course to the trash, the library opens with the toast and Rückgängig brings the course back.
6. Keyboard alone: Tab order is Zurück, Mitschreiben, ⋮, then the rows.

## Performance

Row 5: every action is one call. Row 7 (open a 100-page course, first page writable ≤ 300 ms) starts here and is measured in the editor.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 4 (0 to 3) | 8 | 8 | 8 | 5 | Nein | blocked, uncalibrated, frequent tier, bar 9 | [docs/reviews/course/2026-12-13/](../reviews/course/2026-12-13/summary.md) |

## Open questions

1. A lecture goes to the trash from the editor's ⋮ only. A row menu here would add a control per row. Recommendation: keep it in the editor until the owner asks.
