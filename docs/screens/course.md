# Screen: Kurs (Course)

| Field | Value |
| --- | --- |
| Id | `course` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1; Test 1 builds the lectures only (no tabs Blätter and Lernen) |
| Spec status | ready: rewritten for the page previews (variant B, owner, 13 December 2026); markup follows this spec; a fresh beauty round is needed |
| Beauty tier | frequent (bar 9): Mitschreiben is L |
| Depends on | `library`; the editor (a page opens there); `packages/ink` (the thumbnail painter, `packages/ink/src/thumbs/types.ts`) |

## Job

At the start of every lecture the student opens the course and presses Mitschreiben; between lectures they find an earlier lecture by how its pages look and open it to read or add to it; a few times per semester they rename the course or change its paper. Pen, finger, keyboard or mouse; mostly expanded and medium.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** Detail (Pattern 2, Detail / Record). The record is the course; its child records, the lectures, are shown as page previews because the domain is visual first (handwritten pages). This is the owner's choice of variant B (plan, "Entscheidungen beim Bau", "Kurs mit Seitenvorschau"). The ban on a card grid stays for the Bibliothek: there are no cards here, only sheets of paper on the page background.
- **No tabs in Test 1.** The plan's tabs Mitschriften, Blätter, Lernen need exercise sheets (0.6) and cards (0.5); one tab alone would be dead chrome.
- **Surfaces** (unchanged): Umbenennen is inline in the H1's box, Papier… an anchored popover, Kurs in den Papierkorb reversible without a dialog (E1). Opening a lecture or a page is a page change to the editor.

### Anatomy, top to bottom

1. **Header:** ‹ Zurück (to Kurse), the course name as H1, the primary button Mitschreiben, ⋮ (Umbenennen, Papier…, Kurs in den Papierkorb). It is the shell's header, as high as in Bibliothek and Einstellungen, so the title does not move between them. The line under the name starts on the H1's left edge, directly under the name's box, and says only "8 Vorlesungen" (design round of 23 December 2026; the paper stands in Papier…). The page is centred and capped at `--page-max` (from a 1440 px wide window: 1.5 × `--page-max`, the wide layout); it never sits flush left. On medium and expanded the header is sticky (`--z-sticky`, on `--bg`, fresh round, loop 1). While the page is scrolled, a 1 px `--border` hairline gives the header its edge, so a caption cut by it reads as passing under it; at the top the line is transparent, and only its colour changes, so nothing moves (fresh round, loop 2): the sheets scroll under it, so Mitschreiben and ⋮ stay in reach after scrolling (fresh round, loop 0, rater 2), and `scroll-padding-top` keeps a focused sheet clear of it. The document title is "<course name> – Paigares" while the screen is shown (WCAG 2.4.2), and the shell's title comes back when it goes.
2. **Lectures**, newest first, in one grid under the header. The H2 "Vorlesungen" is visually hidden (the meta line already counts them); the grid is a list labelled by it.
   - **The grid** has a fixed column count per width class: **5 columns wide (expanded from 1440 px), 4 expanded, 3 medium, 2 compact.** Columns are equal (`minmax(0, 1fr)`), the column gap is `--space-16`, the row gap `--space-32` (`--space-24` compact). On medium and expanded the grid starts on the H1's left edge, so the name, the meta line, the captions and the sheets share one edge and only ‹ stands out to the left (fresh round, loop 0: both raters asked for one edge; an earlier draft started the grid on ‹'s edge). On compact the grid, its caption, the empty state and the pager start on the screen margin (‹'s icon edge), so the two columns get the width the H1's indent took; the name and the meta line stay after ‹ (fresh round, loop 1).
   - **One sheet size.** Every sheet on the screen, in the newest row and in the tiles, has the same width: the column width minus `--space-8`, the room the stack edges need. Its height follows A4 (210:297). So the newest row is never smaller than the tiles, and its sheets line up with the columns below to the pixel.
   - **The newest lecture** fills the first grid row as one unit: its caption above, spanning the row (the title "Vorlesung 8" in `--type-h3` as the row's section header, a step above the tile titles, and the meta line "06.12.2026, 3 Seiten", `--space-12` above the sheets), then its last pages side by side, one per column, at most as many as there are columns (5, 4, 3, 2), ending on its last page, each with its page label "Seite 3" (`--type-secondary`, `--text-muted`) `--space-16` under the sheet, where the tiles below have their titles. With fewer pages, the rest of the row stays empty. `--space-16` more than the row gap separates the row from the tiles; the rule that closed it since loop 2 of the fresh round is gone (design round of 23 December 2026). With more pages than columns the row shows only the last pages, single sheets without stack edges at every width: a stack is the sign of an older lecture's tile, and the caption's meta line counts the pages ("3 Seiten"); earlier pages are one scroll up in the editor (fresh round, loop 2: both raters read loop 1's stacked "Seiten 1–2" sheet on the phone as unclear). (Fresh round, loop 0: a caption only under the first column left the second page of the 2-column row without a label; the owner's variant B keeps the row of pages, so the caption moved above and every page got its number.)
   - **Every older lecture** is a tile in one column: its page 1 as a sheet, and when the lecture has more pages, at most two stack edges behind it (2 pages: one edge; 3 or more: two edges). Each edge is a sheet outline offset by `--space-4` right and down from the one in front, in `--paper` with `--paper-edge`; nothing else marks the stack. Under the sheet: the title and the meta line.
   - **Sheets** are paper: `--paper` with one 1 px frame in `--paper-edge`, `--radius-paper`, **no shadow** in any theme. The frame lies over the sheet and the thumbnail, so there is one line in every state, also once the picture has arrived. The thumbnail (`thumb.ready`) fills the sheet; the page's ink is painted as the editor paints it (same renderer, theme and paper tone, `packages/ink/src/thumbs/types.ts`).
   - **Title and meta:** the title in `--type-label` (16/24, 500) and `--text`; the meta line under it in `--type-secondary` (14/21) and `--text-muted`. The title is not in the link colour: the whole tile is the link. The space between sheet and title is `--space-16` under every sheet, with or without a stack: room for the stack edges, so the edges never touch the title and the titles of a row line up (built so on 13 December 2026; an earlier draft had `--space-12` without a stack).
   - **Colour:** only Mitschreiben uses the accent. Focus rings use `--focus`. The ink in the thumbnails is the only other colour on the screen.
3. **Mitschreiben at the foot** on compact (unchanged, below).

### Narrow line

- Below 600 px (or below 480 px height) the grid has 2 columns, the newest row shows the last 2 pages, the header is not sticky, and Mitschreiben moves to the foot of the screen, full width, in thumb reach, on `--surface` with a top `--border`. The page gets bottom padding of `--bar-bottom` plus `--space-24`, so the last tiles scroll clear of it. The header keeps ‹, name (H2 size: `--type-h2`, also in the rename field) and ⋮, whose place ✓ takes while renaming, so the name keeps its width. Where the newest row does not hold the whole lecture its labels say "Seite 2 von 3". In the DOM Mitschreiben stays between the name and ⋮, so the Tab order is the same at every width (AC6).
- At 360 px a sheet is about 148 px wide (the grid starts on the screen margin); titles and meta lines wrap rather than clip.

### Interaction

- **Mitschreiben says what it does** (design round of 23 December 2026). When the newest lecture is from today (this device's calendar day), the button is **Weiterschreiben** and opens that lecture at its last place; the rule is the one of the tiles below. Otherwise it is **Mitschreiben** and starts the next lecture, as before. While it says Weiterschreiben, ⋮ holds **Neue Vorlesung** for a second lecture on the same day. A second press on Mitschreiben therefore no longer leaves an empty lecture. The screen looks at the date when the course loads and when the window comes back into view; no timer runs.
- **The main action works before the course is there.** Mitschreiben and ⋮ stand in their places from the first frame. A press on Mitschreiben while the course loads is kept: once the course has arrived, it does what the button then says. ⋮ opens once the course is there.
- **A page in the newest row opens that page** in the editor (`#/editor/<course>/<section>/<page>`), 1 step.
- **A tile opens its lecture at its last position.** The contract has no position per lecture (`position.last` answers the most recent position of all), so the screen decides in this order: (1) when `position.last` names a page of this lecture, that page; (2) else the last page of the lecture that has ink (`PageSummary.strokes > 0`, highest `number`); (3) else `first_page`. (`packages/ui/src/lib/last-place.ts`) The page opens at its top; opening at the stored `y` needs the editor route to carry `y` (request to the shell group, `router.svelte.ts`).
- **Hit areas:** the whole tile (stack, sheet, title, meta) is one link; in the newest row each sheet with its page label is a link, and the caption above is text. Only a pointerup without movement opens (the platform's tap slop), so a scroll that starts on a sheet never opens a page. Hover (mouse only): the sheet's border goes to `--border-strong`; press: the thumbnail at 0.85 opacity. No motion beyond that.
- **One tab stop for the whole grid** (roving `tabindex`). Tab lands on the item that last had focus, first time on the newest lecture's last page. In the grid:
  - ArrowLeft and ArrowRight move to the previous and next item in reading order (newest row pages, then the tiles);
  - ArrowUp and ArrowDown move to the item in the row above or below whose left edge is nearest; from the newest row down, the page in the same column;
  - Home and End go to the first and last item; Enter and Space open; Tab leaves the grid.
  - The focus ring sits `--space-4` outside the sheet (or the stack) and its title, so it never covers the ink.
- **Focus on the way back:** returning from the editor (‹, Alt+←, or the browser back) restores the scroll position and puts focus on the item that opened the editor, or, when that lecture is gone, on the newest lecture's last page. With a pointer, focus is set without a visible ring (`:focus-visible` rules).
- **Thumbnails never sit on the action's path.** A tap navigates at once; the screen then cancels every waiting paint job, so the editor's first page is not slowed (row 7).

### How the screen gets its data (Test 1 contract, no new query)

1. Subscribe to `{topic: "course", course}`, then `course.get`: header, meta line, and one item per lecture from `sections` (number, `created_at`, `pages`, `first_page`). The screen paints now: titles, meta lines and pending sheets of the right size and count (row 5 ends here).
2. For each lecture whose item is within 200 px of the viewport (IntersectionObserver, newest first): `page.list` for its pages with `rev`, `strokes` and `ink_bottom`. The newest lecture needs it for its last pages; an older tile needs it for page 1's `rev` (the cache key) and for the last position rule.
3. For each visible sheet: the painter's cache by (page id, `rev`, width bucket, paper tone, paper pattern); on a miss `ink.page` for that page alone, then the painter's worker paints. Pages with `strokes = 0` skip `ink.page` and paint paper only.
4. Subscribe to `{topic: "page", page}` for the visible pages only, from the IntersectionObserver callback, and unsubscribe when they leave.

No polling, no timers. A later core thumbnail (architecture, "Thumbnails") would replace steps 2 and 3 behind the same painter interface; it comes when a measurement asks for it (plan line of 13 December 2026).

### Ink written elsewhere

The thumbnails show the state of the last finished writing session, never live strokes.

- **Written on this device in the editor:** the Kurs screen is not mounted while the editor is open. On the way back it loads again; pages whose `rev` changed miss the cache and repaint, all other thumbnails come from the cache at once.
- **Written in another window, or later through sync,** while the Kurs screen is shown: `ink_changed` for a visible page marks its thumbnail stale and keeps the old bitmap; nothing is painted or written to the DOM per event. The stale pages repaint once, when that writing session ends. In Test 1 the screen learns this at the next of: its own next load, the window becoming visible or focused again (`visibilitychange`, `focus`; events, no timer), or a session-end hint in the contract once it exists (request below). `course_changed` (a page or lecture added or trashed elsewhere) reloads `course.get` and the visible `page.list`s; the item count and meta lines change at once, the ink still waits for the session's end.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-table`, `ui-ux-passive`, `ui-ux-form`, `ui-ux-active`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page | `page.loading` | `course.get` not answered after 100 ms | ‹, Mitschreiben and ⋮, all usable (see Interaction); skeleton bars for the H1 and the count; the grid with the newest row of empty sheets and two rows of tiles, every sheet static in `--skeleton` (not paper, no pattern, no stack edges, no frame of its own) and skeleton bars in the line boxes of title and meta, so every part has the position and the height of what it stands for and nothing moves when the course arrives. No shimmer, no animation. `aria-busy` on the grid. |
| | `page.error` | `course.get` failed (also: course in the trash or gone) | The ready header: ‹ and the H1 "Der Kurs lässt sich nicht öffnen" (what failed); under it, in place of the meta line and on the H1's edge without a frame, "Deine Notizen sind auf diesem Gerät sicher." and Erneut versuchen only; no grid, no Mitschreiben, no ⋮. |
| Lectures | `table.empty` | course without lectures (all in the trash) | In place of the newest row, on the grid's left edge: "Noch keine Vorlesung" (`--type-label`) and "Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite." (`--text-muted`). The line under the name is empty. Mitschreiben stays in the header (foot on compact). |
| | `table.ready` | loaded | the newest row and the tiles, with sheets pending or painted |
| | `table.scale` | more than 50 lectures (E3) | the newest 50 lectures (the newest row and 49 tiles); under the grid a range line "Vorlesungen 1–50 von 63" and the buttons Ältere zeigen and Neuere zeigen (disabled with readable labels on the first and last page). With 50 or fewer, no range line: the header's meta line is the count. |
| Page preview | `thumb.pending` | data loaded, bitmap not yet there | the sheet as plain paper: `--paper` with `--paper-edge`, no pattern, stack edges as ready. Distinct from loading (`--skeleton`, no paper) and from a lecture without ink (paper with its pattern). |
| | `thumb.ready` | the painter delivered | the page as the editor paints it: paper pattern, ink, highlighter under the ink (multiply on light paper, the dark opaque band on dark paper, E8) |
| | `thumb.blank` | the page has no ink (`strokes = 0`) | the paper with the course's pattern (Kariert 5 mm as a grid), nothing else: an empty sheet, clearly not loading. No text such as "leer". |
| | `thumb.failed` | `ink.page` or the painter failed | stays `thumb.pending`, without error text; the page still opens; the next load tries again |
| | `status.stale` | `ink_changed` for a visible page from another session | the old thumbnail stays until that session ends (above); no hint, nothing moves |
| Rename | `field.invalid` | Enter with an invalid name | message under the field ("Gib dem Kurs einen Namen."), announced to screen readers through the line's live region; the edit stays open |
| | hint | Umbenennen | "Enter speichert, Esc bricht ab." in the meta line only where a keyboard is likely: a key chose Umbenennen, or the device has no coarse pointer. With touch or pen the meta line stays as it is. At every width the field shows ✓ (Umbenennen übernehmen, `course.rename.save`) at its end, inside the frame, as the visible commit; Enter, the on-screen keyboard's Fertig (`enterkeyhint="done"`) and a tap outside save too. ‹, Alt+←, the system back and Esc cancel (nothing is sent; ‹ and Alt+← stay on the course). Pressing ✓ or ‹ keeps the field's focus, so its blur does not save first. The frame is as wide as the name plus ✓ (at least `--space-64` × 3), not the whole header; Mitschreiben and ⋮ keep their place (fresh round, loop 2). |
| Paper popover | `status.success` | each change | every visible thumbnail repaints with the new pattern (the paper pattern is part of the cache key); no toast. On compact the popover opens above the foot bar, so the newest row stays in view; wider screens open it under ⋮. |
| Trash | `action.undo` | Kurs in den Papierkorb | the library with the toast and Rückgängig |

Rules: nothing interrupts while the pen is down and for 2 s after (P5; the Kurs screen is never mounted while the pen writes on this device); status shows only when the user has to act (P7); the toast sits at the bottom at every width.

## Compare

`ui-design-review:ui-compare`: no real product was opened (UXKIN unreachable). Conventions used: note apps show notebooks and pages as paper thumbnails in a grid (Goodnotes' document grid, Samsung Notes, Xournal++'s page sidebar), with the newest work first. Paigares differs in two ways: the newest lecture shows its pages and not only its cover, because the job at the start of a lecture is to continue it; and there is no colour, badge or card chrome around the paper, so the ink is the only colourful thing.

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages; VectorLab `verbs`, `labels`, `errors`.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_take_notes` | Mitschreiben | Take notes | primary, when the newest lecture is not from today |
| `action_continue_notes` | Weiterschreiben | Continue notes | primary, when the newest lecture is from today |
| `action_lecture_new` | Neue Vorlesung | New lecture | ⋮, only beside Weiterschreiben |
| `course_count_lectures` | 8 Vorlesungen | 8 lectures | the line under the name; left out when the course is empty |
| `course_lectures_title` | Vorlesungen | Lectures | visually hidden H2 that labels the grid |
| `section_lecture` | Vorlesung 8 | Lecture 8 | title under a tile and under the newest row; never "Termin" |
| `lecture_meta` | 29.11.2026, 5 Seiten | 29 Nov 2026, 5 pages | `formatDate` writes "6 Dec 2026" in English (day without a leading zero); German keeps "06.12.2026"; the slashed zero is intended (E7) |
| `lecture_page_open` (new) | Seite 2 von Vorlesung 8 | Page 2 of lecture 8 | accessible name of a sheet in the newest row |
| `page_number` | Seite 2 | Page 2 | visible page label under a sheet of the newest row (existing key) |
| `course_lectures_range` (new) | Vorlesungen 1–50 von 63 | Lectures 1–50 of 63 | only above 50 lectures |
| `action_lectures_older` (new) | Ältere zeigen | Show older | only above 50 lectures |
| `action_lectures_newer` (new) | Neuere zeigen | Show newer | only above 50 lectures |
| `course_empty_title` | Noch keine Vorlesung | No lectures yet | |
| `course_empty_body` | Mitschreiben legt Vorlesung 1 an und öffnet die erste Seite. | Take notes creates lecture 1 and opens its first page. | the number is the next lecture's |
| `course_error_title` | Der Kurs lässt sich nicht öffnen | The course can’t be opened | H1 of `page.error` |
| `course_load_error` | Deine Notizen sind auf diesem Gerät sicher. | Your notes are safe on this device. | body of `page.error` |
| `action_retry` | Erneut versuchen | Try again | the one button of `page.error` |
| `action_course_rename` | Umbenennen | Rename | |
| `action_course_rename_save` (new) | Umbenennen übernehmen | Save the name | ✓ in the rename field: accessible name and tooltip |
| `course_rename_hint` | Enter speichert, Esc bricht ab. | Enter saves, Esc cancels. | only where a keyboard is likely; touch and pen get no hint (the key `course_rename_hint_touch` was removed in the fresh round, loop 1) |
| `action_course_paper` | Papier… | Paper… | asks for more input |
| `paper_hint` | Gilt für alle Seiten des Kurses. Die Tinte bleibt, wo sie ist. | Applies to every page of the course. The ink stays where it is. | |
| `action_course_trash` | Kurs in den Papierkorb | Move course to trash | in the normal text colour, not red: the trash is reversible (E1) |
| `toast_course_trashed` | „Name“ liegt im Papierkorb. | “Name” moved to trash. | |

The accessible name of a tile is its visible text: "Vorlesung 7, 29.11.2026, 5 Seiten" (no new key). Nothing says "ohne Tinte", "leer", "wird geschrieben" or "Heute": the sheets show it. No middle dots.

## Registry actions

Three controls at rest. The sheets and tiles are page content, not controls.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | header | header | header | |
| `lecture.start` | Mitschreiben / Take notes | notebook-pen | N | L | content (foot) | header | header | the newest lecture is not from today, and not read-only; same place when the course is empty and while it loads |
| `lecture.continue` | Weiterschreiben / Continue notes | notebook-pen | N | L | content (foot) | header | header | the newest lecture is from today, not read-only; in the place of `lecture.start` |
| `lecture.new` | Neue Vorlesung / New lecture | plus | – | R | menu | menu | menu | the newest lecture is from today, not read-only |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | header | header | header | not error; opens once the course is there |
| `course.rename` | Umbenennen / Rename | text-cursor-input | – | R | menu | menu | menu | |
| `course.rename.save` (new) | Umbenennen übernehmen / Save the name | check | – | R | context | context | context | only while renaming, inside the field |
| `course.paper` | Papier… / Paper… | grid-3x3 | – | R | menu | menu | menu | |
| `course.trash` | Kurs in den Papierkorb / Move course to trash | trash-2 | – | R | menu | menu | menu | |
| `lectures.older`, `lectures.newer` (new) | Ältere zeigen / Show older; Neuere zeigen / Show newer | chevron-right, chevron-left | – | R | content | content | content | more than 50 lectures only |

| Width class | Controls at rest | Budget |
| --- | --- | --- |
| Compact | 3 | ≤ 8 |
| Medium | 3 | ≤ 12 |
| Expanded | 3 | ≤ 12 |
| ⋮ menu; paper popover | 4 (with `pdf.import`), 5 beside Weiterschreiben; 2 groups of content choices | ≤ 6 |

The two pager buttons render through the registry: until `lectures.older` and `lectures.newer` are registered (shell group), the screen shows the range line and the newest 50 lectures only.

Gestures: none beyond tap and scroll. Keyboard: the grid keys above join the shortcut list (`shortcut.ts`, shell group).

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready | demo data, first course "Theoretische Informatik" (appendix) | `course-ready` |
| Thumbnails pending | the mock painter held back (`?thumbs=hold`) | `course-thumbs-pending` |
| Lecture without ink | demo data: Vorlesung 3 of the first course has no ink | `course-ready` (third tile row) and `course-lecture-blank` scrolled to it |
| Newest lecture partly written | demo data: the last page of Vorlesung 8 is half full | `course-ready` |
| Long course | demo data, second course "Programmieren" (14 lectures) | `course-long` |
| Empty | a course whose only lecture went to the trash | `course-empty` |
| Menu | ⋮ | `course-menu` |
| Newest lecture from today | Mitschreiben, then ‹ | `course-today`, with ⋮ open `course-today-menu` |
| Renaming | ⋮ › Umbenennen | `course-rename` |
| Paper | ⋮ › Papier… | `course-paper` |
| Loading | `latency=1500` | `course-loading` |
| Error | an unknown course id | `course-error` |
| Dark theme | all of the above | `*-dark` |

## Acceptance criteria

1. Given the demo course "Theoretische Informatik", the first grid row shows the last pages of Vorlesung 8 (3 pages: all three, at 1280 px in the first three of four columns), and below it Vorlesung 7 to 1 as tiles, newest first, each with title and "date, n Seiten".
2. Every sheet on the screen has the same width at a given viewport (newest row and tiles), and the left edges of the newest row's sheets equal the left edges of the tile columns (± 0.5 px), at 360, 412, 800, 1280 and 1920 px. The first column's left edge equals the H1's (± 1 px) on medium and expanded, and ‹'s icon edge, the screen margin, on compact.
3. When the student renames the course, no other element moves (top and left of the first sheet unchanged, also when the field is emptied or shows `field.invalid`: the box keeps the name's resting height), Enter and ✓ save, and Esc and ‹ restore the old name without a call (‹ stays on the course).
4. When the student picks Liniert in Papier…, the sheets show lines at once, and Ctrl+Z, also with focus inside the popover, restores Kariert 5 mm.
5. When the student moves the course to the trash, the library opens with the toast, and Rückgängig brings the course back (the library shows it again).
6. Keyboard alone: the Tab order is Zurück, Mitschreiben, ⋮, then one stop for the grid; arrow keys move inside it; Enter opens.
7. When the student presses Mitschreiben, Vorlesung 9 is created and its first page opens in the editor (1 step). Back on the course on the same day the button says Weiterschreiben and opens Vorlesung 9 at its last place without creating anything, and ⋮ › Neue Vorlesung creates Vorlesung 10. On the next day the button says Mitschreiben again.
8. Tapping page 2 in the newest row opens page 2 of Vorlesung 8 in 1 step; tapping the tile of Vorlesung 7 opens its last page with ink in 1 step.
9. Back from the editor, focus is on the item that opened it, the scroll position is the one before, and only the thumbnails of pages written in that session repaint (the painter's paint count equals the number of changed pages).
10. A page without ink shows the course's paper pattern; a pending thumbnail shows plain paper; a loading sheet shows `--skeleton` without paper. The three differ in a pixel test.
11. An `ink_changed` event for a visible page from another session neither paints nor writes to the DOM; the thumbnail repaints once at the next load, focus or visibility change.
12. With 51 lectures, the grid shows 50 items and the range line "Vorlesungen 1–50 von 51" with Ältere zeigen; with 50, no range line.
13. A screen reader reads the grid as the list "Vorlesungen", a tile as "Vorlesung 7, 29.11.2026, 5 Seiten, Link" and a sheet of the newest row as "Seite 2 von Vorlesung 8, Link".
14. Targets are at least 48 px with touch or pen and 40 px with a mouse only (E5; a convertible such as R1 reports a coarse pointer and gets 48); every sheet is larger than that at 360 px.
15. On medium and expanded, after scrolling to the end, ‹, Mitschreiben and ⋮ are fully in the viewport.

## Performance

| What | Target | How it is measured |
| --- | --- | --- |
| Open the course (row 5) | p95 ≤ 100 ms from the tap to the paint with header, titles and pending sheets | `performance.measure('course.open')` (built from the screen's start to that paint; the tap itself lies in the library), e2e on the demo data and the long course |
| A cached thumbnail | painted within 100 ms of the course open, every visible one | `course.thumbs.cached`, back from the editor with no change |
| A thumbnail not cached | first paint within 300 ms on a desktop, per visible tile (≤ 700 ms Android, measured from Test 2) | `course.thumbs.first-screen`, cold painter, the long course |
| Idle (row 12) | 0 timers, intervals, animation frames and idle callbacks over 3 s once the thumbnails are painted | the wake-up counter of the test build |
| Memory (row 8) | the thumbnail cache ≤ 32 MiB and ≤ 64 bitmaps; evicted bitmaps are closed | the painter's `stats()` in a unit test |
| Size (row 14) | the Kurs route loads the ink module the editor loads; counted once | size-limit |
| Open a 100-page course (row 7) | starts here and is measured in the editor; waiting paint jobs are cancelled on navigation | as row 7 |

The painter paints one job at a time in its worker, newest lecture first, and sleeps when its queue is empty. Main-thread cost per thumbnail is one `drawImage` of the cached bitmap into the sheet's canvas; the bitmap stays in the cache (a `bitmaprenderer` transfer would detach it).

## Beauty round

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 4 (0 to 3) | frequent (9) | 8 | 8 | 8 | 5 | Nein | blocked, uncalibrated; owner decided rework and a fresh round (list design, before this spec) | [docs/reviews/course/2026-12-13/](../reviews/course/2026-12-13/summary.md) |
| 13 December 2026 | 4 (0 to 3), fresh round | frequent (9) | 9 | 8 (412x915), 9 elsewhere | 8 (412x915), 9 elsewhere | 8 (412x915), 9 elsewhere | Nein | pass with the owner's written exception ([decision](../reviews/course/2026-12-13-2/decision.md)), uncalibrated (only 412x915 below 9) | [docs/reviews/course/2026-12-13-2/](../reviews/course/2026-12-13-2/summary.md) |
| 23 December 2026 | 3 | frequent (9) | 9 | 8 to 9 | 8 to 9 | 8 to 9 | Nein | pass with a written exception ([decision](../reviews/course/2026-12-23/decision.md)), uncalibrated; open points become issues | [docs/reviews/course/2026-12-23/](../reviews/course/2026-12-23/summary.md) |

The fresh round for this spec goes to `docs/reviews/course/2026-12-13-2/`.

## Open questions

1. **Last position per lecture.** The contract keeps one position per course and answers only the most recent; the tile rule above falls back to the last page with ink. If the owner wants the exact spot per lecture, the core needs a per-section position (a contract change after Test 1). Recommendation: keep the fallback for Test 1 and ask after the lecture test.
2. **A lecture goes to the trash** from the editor's ⋮ only. A tile menu would add a control per tile. Recommendation: keep it in the editor until the owner asks.
3. **Whether the uncached thumbnail target becomes its own budget row** in `docs/budgets.md`. Recommendation: a note under row 5 until the R1 measurement.

## Appendix: demo data (`packages/api/src/demo.ts`)

All ink is synthetic, generated deterministically (a seeded PRNG, mulberry32, seed from course, lecture and page number) as stroke-format v1 strokes through `encodeSyntheticStroke` (tool, colour byte, width in 0.01 units, points in page units; the page is 1000 units wide and 1414.3 high on A4). It is never real handwriting. Port the generator from the prototype (`course-grid/b-tiles/index.html`, `drawPage`), drawing strokes instead of canvas paths. Each curve becomes one stroke of 8 to 40 points sampled along the prototype's quadratic or cubic curves (1 mm = 4.76 units). The same seed gives the same bytes on every run, so screenshots are stable. `now` comes from `MockOptions.now`; screenshots pin it to 13 December 2026, 09:00 local time.

### Elements (page units; left margin 76, right margin 933, line pitch 48)

| Element | Strokes | Tool, colour byte, width |
| --- | --- | --- |
| Word | one stroke per word: 2 to 6 humps of x-height 12, slanted 0.22, every 6th hump an ascender (2.1 × x-height), every 9th a descender loop | fountain, 0 (Tinte), 240 |
| Heading (page 1 only) | two words at x-height 17 in blue, one underline stroke under them, a short grey word at the right as the date | fountain, 1 (Blau), 300; underline 240; date 7 (Grau), 200 |
| Text line | words with gaps of 1.4 to 2.4 x-heights up to the right margin (the last line of a paragraph ends 0 to 190 units earlier) | as Word |
| Definition | a red word at the line start, then two lines | fountain, 2 (Rot), 240 |
| Formula | "f(x) =" and a fraction: two words above and below a fraction bar of about 95 units, brackets as two arcs, "=" as two short strokes, centred | fountain, 0, 240 |
| Automaton | a start arrow, three states (circles of radius 26, the last with a second circle of radius 19: the accepting state), two arcs with arrowheads between them, a self-loop over the middle state, a back edge underneath, labels as one-hump words in blue | fountain, 0, 240; labels 1, 200 |
| Table | 4 columns of 143 units and 4 rows of 33 units: 3 horizontal and 3 vertical rules, a blue header row of short words, 1 to 3 humps per cell | fountain, 0, 200; header 1 |
| Bullet list | 3 lines, each with a dot stroke (2 points) and a text line | fountain, 0, 340 for the dot |
| Highlighter band | one straight stroke over a text line, 25 units high, from the line start to its end | highlighter, 16 (Gelb), 2500 |

A page is filled top to bottom from y = 95 (page 1: the heading first, then y = 180) with blocks chosen by the PRNG: a paragraph of 2 to 4 lines (with a highlighter band over one of them in 30 % of paragraphs), a definition, a bullet list, at most two formulas, at most one automaton and at most one table per page, with 38 units between blocks. A full page stops at y = 1330. The highlighter band is stored before the text it marks, so the ink is painted over it.

### Theoretische Informatik (first course)

8 lectures, weekly, Vorlesung 1 on 18 October 2026 and Vorlesung 8 on 6 December 2026 (the prototype's dates), each at 08:15. Paper Kariert 5 mm, A4.

| Lecture | Date | Pages | Content |
| --- | --- | --- | --- |
| Vorlesung 8 | 06.12.2026 | 3 | page 1 full with heading, automaton and table; page 2 full with a formula and a band; page 3 written to 45 % (y ≤ 640): a table, a definition, one formula. The newest row shows all three. |
| Vorlesung 7 | 29.11.2026 | 5 | all full; page 1 with a formula, a table and an automaton |
| Vorlesung 6 | 22.11.2026 | 4 | all full; page 1 with an automaton first |
| Vorlesung 5 | 15.11.2026 | 6 | all full |
| Vorlesung 4 | 08.11.2026 | 2 | page 1 full, page 2 to 60 % |
| Vorlesung 3 | 01.11.2026 | 1 | **no ink**: the lecture that shows a blank Kariert sheet |
| Vorlesung 2 | 25.10.2026 | 1 | page 1 to 70 % |
| Vorlesung 1 | 18.10.2026 | 2 | page 1 full, page 2 to 30 % |

That is 24 pages, 23 with ink, about 5,000 strokes (about 600 KB of stroke bytes); with the other courses the demo holds about 6,400 strokes and 780 KB in memory and seeds in about 150 ms in Node.

### The other courses (lighter)

Each has at most 2 pages per lecture with one third to two thirds of a page of ink; page 1 of each lecture only, unless noted. Dates differ from the first course so the library's order is stable.

| Course | Lectures | Weekday and first date | Ink |
| --- | --- | --- | --- |
| Programmieren | 14 (the long course): Vorlesung 1 to 7 and 9 to 15 | Mondays from 31 August 2026 to 7 December 2026 | page 1 of every lecture to 40 %, a table on every third; Vorlesung 15 with 2 pages |
| Lineare Algebra | 6 | Tuesdays from 3 November 2026 | page 1 to 50 % with one formula each |
| Digitaltechnik | 5 | Wednesdays from 11 November 2026 | page 1 to 40 %, an automaton in Vorlesung 5 |
| Webengineering | 3 | Thursdays from 26 November 2026 | page 1 to 30 % |
| Projektmanagement | 2 | Mondays, 30 November and 7 December 2026 | page 1 to 30 % |
| Interkulturelle Kommunikation | 1 | Wednesday, 9 December 2026 | no ink |

The English demo uses the course names of `DEMO_COURSES.en` with the same data.

### Trash

- One lecture of Programmieren in the trash: Vorlesung 8 (19 October 2026), trashed one hour before `now`. Its number stays taken, so the live lectures are 1 to 7 and 9 to 15. The Papierkorb shows "Vorlesung 8" as its spec and tests (`e2e/tests/trash.spec.ts`) expect.
- Nothing else. An earlier draft also put a page of Theoretische Informatik in the trash; it was dropped, because the library and Papierkorb specs and their tests count one item in the demo's trash, and the Kurs screen does not need it (a trashed page is simply absent from `page.list`, which the mock's own tests cover).

### How the demo is seeded

`demoBackend` (in `packages/api/src/demo.ts`) seeds courses, lectures and the ink of first pages directly (`seedCourse`, `seedLecture`, `seedInk`). Every further page comes into being the way the contract makes pages, with its first ink: `ink.add` with `new_page`, in a seeding session that is closed afterwards. The backend answers calls from outside only once the seed is in, and its latency (`latency=1500`) applies to those calls only. No `seedPage` in `mock.ts` is needed. Dates: the dates above hold when `now` is in the week from 13 December 2026, 09:00; at other times every date moves by whole weeks. Theoretische Informatik is first in the library because the last four strokes of Vorlesung 8's page 3 were written on 12 December 2026 at 18:00 (a second `ink.add` on that page), its latest change.

The thumbnails-pending state holds the painter (`?thumbs=hold`, `ThumbnailPainterOptions.hold`), not the backend.
