# Screen: Bibliothek (Library)

| Field | Value |
| --- | --- |
| Id | `library` |
| Milestone | M1 (course list); the first-start state exists since the M0 scaffold |
| Scope tier | v1 (plan, "Umfang": Kurs, Termin, Semester, Jetzt-Karte) |
| Spec status | built for the first start; the list with courses is not built; the beauty round has not run |
| Depends on | none |

This spec was written after the first-start state was built in the M0 scaffold; until then its card lived in `packages/ui/README.md`. It covers what exists. The list with courses, the Jetzt-Karte and the course rows get their own sections before M1 builds them.

## Job

On the first start the student learns what a course is, sees that notes stay on the device, and creates the first course, connects a home server or opens the example, with pen, finger, keyboard or mouse, on every width class. Later this screen is the course list they open every lecture.

## Pattern

Skill: `vectorlab-ux-skills:page-patterns`.

- **Pattern:** List (Pattern 1, List / Index) with exception E3 of `.ux-profile.md`: no pagination below 50 rows.
- **Anatomy, first start:** the page heading "Kurse"; the L1 list frame with a hairline where the course rows will be; inside it the empty state: title "Noch keine Kurse", two sentences (what to do, what is safe), the primary action Kurs anlegen and the secondary action Mit Heimserver verbinden (apps only), then the text actions Notizen aus Paigares 0.3 übernehmen (only when `~/Paigares` exists) and Beispiel öffnen.
- **Left out until their feature exists:** search, the filter and the ⋮ menu. With nothing to search they would be dead controls (P3). This breaks the List rule "search is recognizable at a glance" of `page-patterns` for the empty state only.
- **Narrow line:** below 600 px of width the frame fills the screen and the actions sit at its foot, in thumb reach; from 600 px the buttons sit side by side at their own width.
- **Page share:** not applicable; the screen shows no page.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-table`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Course list | `table.empty` | first start, no course | The empty state above, inside the list frame |
| Course list | `table.loading`, `table.ready`, `table.error` | with the core (M1) | Not built yet |

## Compare

Not done. No product was opened for this spec; `ui-design-review:ui-compare` runs before M1 builds the list with courses.

## Copy

Keys in `packages/i18n/messages/{de,en}.json`.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `library_title` | Kurse | Courses | page heading |
| `library_empty_title` | Noch keine Kurse | No courses yet | |
| `library_empty_body` | Lege für jede Vorlesungsreihe einen Kurs an. | Create a course for each lecture series. | what to do |
| `library_empty_local` | Die Notizen bleiben auf diesem Gerät. | Your notes stay on this device. | what is safe (P7) |
| `action_course_create` | Kurs anlegen | Create course | primary |
| `action_server_connect` | Mit Heimserver verbinden | Connect home server | apps only |
| `action_import_v03` | Notizen aus Paigares 0.3 übernehmen | Import notes from Paigares 0.3 | only when `~/Paigares` exists |
| `action_example_open` | Beispiel öffnen | Open example | |

## Registry actions

All four come from the action registry (`packages/ui/src/actions/registry.ts`) and carry their id as `data-action`. They sit in the content of the empty state and count against the budget like any control at rest (plan, Zählregel): 3 controls, 4 with the 0.3 import, against 8 on compact. Their frequency is R, which the rule "only M and L at rest" would forbid; the first start is the one exception, listed in `REST_EXCEPTIONS` (`packages/ui/src/actions/budget.ts`) and waiting for its line in the plan. Their handlers arrive with the core in M1.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `course.create` | Kurs anlegen / Create course | plus | none | R | content | content | content | library screen, not read-only; content while the library is empty, afterwards a menu row (the last row of the start sheet) |
| `server.connect` | Mit Heimserver verbinden / Connect home server | server | none | R | content | content | content | first start, not in the web UI |
| `import.v03` | Notizen aus Paigares 0.3 übernehmen / Import notes from Paigares 0.3 | none | none | R | content | content | content | first start, `~/Paigares` exists, not read-only |
| `example.open` | Beispiel öffnen / Open example | none | none | R | content | content | content | first start |

| Width class | Controls at rest (counting rule) | Budget |
| --- | --- | --- |
| Compact | no bar and no header control yet; the four actions are content | ≤ 8 |
| Medium | as compact | ≤ 12 |
| Expanded | as compact | ≤ 12 |

`checkRegistry()` covers the three first-start states in `packages/ui/src/actions/states.ts`. No gesture works on this screen.

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Empty (first start), light and dark | a fresh profile; the theme follows the system | `library-empty`, not taken yet: `tools/beauty-shots` v2 does not exist |
| Ready, Loading, Error, Offline | with the core in M1 | none yet |

## Acceptance criteria

Covered by `e2e/tests/library.spec.ts` in Chromium (WebKit runs in CI):

1. Given a German or English system, the screen shows in that language and `<html lang>` matches.
2. Given a light or dark system, the house theme in that tone is set, and it follows a switch live.
3. With the keyboard alone, the first Tab reaches Kurs anlegen.
4. At 360 × 800 with touch, nothing scrolls sideways and every control is at least 48 px high.
5. axe finds nothing serious or critical, in light and dark.
6. On a phone held upright the actions sit in the bottom 40 % of the screen, in reach of the thumb.

## Performance

Budget rows 5 (UI action), 6 (cold start) and 14 (size) apply once the actions run. The UI build of the scaffold is 67 KB of JavaScript (24.9 KB gzip).

## Beauty round

The official round has not run: it needs `tools/beauty-shots` v2, two `schoenheitsbewerter` raters in fresh contexts and the two anchors the owner chooses in M1. The builder's own rounds (one rater, so not the gate) ended at Minimalismus 9, Gesamtwirkung 9 light and 9 dark, and Praktikabilität 9, with one cosmetic finding (see below). Screenshots of those rounds were not committed.

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | 1 | | | | | | not run | none yet |

## Open questions

1. "Kurse", "Noch keine Kurse", "… einen Kurs an." and "Kurs anlegen" repeat "Kurs" four times (`ui-ux-behaves:copy-check`). The words are the interface document's own copy. Options: keep them; or shorten the body to "Lege für jede Vorlesungsreihe einen an." (reads worse); or name the series in the title ("Noch keine Vorlesungsreihen"). Recommendation: keep them until the usability test in M3 shows a problem.
2. The interface document's Bibliothek row puts search, the filter and ⋮ into the header even on the first start. The scaffold leaves them out until they do something. The owner confirms this in the M1 round.
