# Screen: Suchen (Search)

| Field | Value |
| --- | --- |
| Id | `search` |
| Milestone | Test 2 (27 December 2026) |
| Scope tier | v1 (plan, "Suche"); Test 2 finds titles and PDF text only (plan, 15 December 2026) |
| Spec status | draft |
| Beauty tier | frequent (bar 9): `find.open` is L on the phone (plan.md, registry table: "L am Handy, sonst W"), and it is at rest on compact |
| Depends on | `library` (the entry in its header), `course` and `editor` (entry in their ⋮ menus, the target of a hit); `pdf-import` (the text that is found); the search backend (SQLite FTS5, trigram index) |

## Job

Several times per lecture week the student wants one thing back: the slide where "Pumping-Lemma" was defined, the lecture "Vorlesung 8" of a course, a course by name. They press Strg+K (or tap Suchen), type a few letters, see the hits, and open the first one with Enter. Keyboard first on the convertible and desktop; finger and pen on the tablet; compact is a full-screen sheet. A hit opens at its place and the student writes on.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns`, `vectorlab-ux-skills:surfaces`.

- **Pattern:** an overlay holding a result list (plan, screen table: "Suchen: Overlay"; `.ux-profile.md`: "Overlay holding a result list"). Not a page, so the student returns to where they were with Esc.
- **Anatomy, top to bottom** (expanded and medium: a centred panel, 640 px wide at most, from 12 % of the window height, at most 70 % high; compact: full screen):
  1. The field with the visible label "Suchen" (Lucide `search` icon at its start, allowed in search inputs) and, at its end, the control `search.close` (x, "Schließen"). While the field is empty (idle state only) a helper line under the field says what is searched: "Titel von Kursen und Vorlesungen, Text in PDF-Folien"; it goes as soon as the student types, so the empty and result states carry only their own text.
  2. A count line "12 Treffer" as soon as there is a result (E3: below 50 rows a count line, above it a pager).
  3. The result list in groups by kind, each with a heading (`--type-label`, sentence case, `--text-muted`): **Kurse**, **Vorlesungen**, **In PDF-Folien**. A group with no hit is not shown. Within a group the best match comes first.
  4. Above 50 hits: the pager line "Treffer 51–100 von 134" with `search.prev` and `search.next` at the foot of the list (the list itself is 50 rows).
- **Rows** (72 dp, one tap target each, `--space-16` inset):
  - Kurs: name with the match in weight 600; meta line "8 Vorlesungen, zuletzt am 12.12.2026".
  - Vorlesung: title (or "Vorlesung 8" when it has none) with the match; meta line "Theoretische Informatik, 06.12.2026".
  - PDF text: one line of the slide's text around the match, ellipsised on both sides, the match in weight 600; meta line "Theoretische Informatik, Vorlesung 8, Seite 3".
  - The active row has the semantic token for a selected row as background and a 2 px focus-style marker on the leading edge; the first row is active as soon as there are hits, so Enter opens it (plan: "Enter öffnet den ersten Treffer").
  - Snippets are text nodes with the match ranges from the core; no HTML from PDF text ever reaches the DOM (plan, threat table: strict CSP, `textContent`).
- **Scope:** one scope in Test 2, all courses. The plan's chips (Kurs, Art, Markierung, Zeit) fall away first when time is short (15 December 2026), and there are no marks and no readings yet to filter. `>` commands and `:12` page jumps come with the command palette in M4 and are not in this screen; they would be dead input. Strg+F in the editor opens this same overlay in the apps only; the web UI keeps the browser's find (ux-design-system.md, keyboard table). The plan's "Strg+F im Termin" needs a scope token, which comes with the chips.
- **Entry points:** `find.open` (registered once; the existing `lib.search` is not used, `budget.test.ts` flags two routes). On the library it is at rest in the header on compact only (L on the phone, plan.md:446); on medium and expanded it is in the library's ⋮ menu and on Strg+K, so no W action stands at rest (`budget.ts`: only M and L). No rest exception is asked for. In the ⋮ menu of the course and of the editor (plan: ⋮ holds Suchen) on every width class. Strg+K or `/` everywhere except while writing (`/` is a single-letter shortcut and can be switched off in Einstellungen › Barrierefreiheit).
- **Opening a hit:** the overlay closes and the target opens (see "Open a hit" below). Back (Alt+←, ‹) returns to the screen the overlay was opened on; the overlay does not reopen. Strg+K again opens it empty.
- **Narrow line:** below 600 px (or below 480 px height) the overlay is a full-screen sheet: the field in the first row with `search.close` at the start as ‹ (so the thumb finds it), the rows full width, the pager buttons full width under the list. With the on-screen keyboard open the field stays at the top and the list scrolls above the keyboard; at 412 × 585 at least three rows stay visible. Focus returns to the opener on close.
- **Page share:** not applicable (the overlay holds no page).

### Three concepts for the grouping and the scope (CLAUDE.md, "An open design question")

The plan fixes the overlay and the field, not how hits are arranged. The UX design says "grouped by course, then session"; the task asked for kinds.

| Concept | What the student sees | For | Against |
| --- | --- | --- | --- |
| A, by kind | Three groups: Kurse, Vorlesungen, In PDF-Folien; the place is in the meta line | One pattern for Test 2 and later (readings and cards add more kinds); a course name never competes with 40 slide hits | The same course appears in several places |
| B, by course | Course heading, then its lectures and slide hits | Matches the way notes are organised; the UX design's wording | A title hit and a slide hit mix; with many slides one course floods the list; heading rows add height |
| C, flat by rank | One list, a small kind word on each row | Shortest, best match first | Needs a kind label on every row (a pastel pill is banned, so a text word), and mixes unlike things |

Recommendation: A for Test 2. It is the one that stays correct when Test 3 adds readings. The place stays in the meta line, so B's orientation is not lost. Revisit B after the owner's test if hits from one course feel scattered.

## Behaves

Skills: `ui-ux-behaves:ui-ux` with `ui-ux-table`, `ui-ux-passive`, `ui-ux-dialog`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Overlay | `dialog.open` | `find.open` | the overlay in under 100 ms; focus in the field; the helper line; no list yet |
| Field | `field.typing` | a keystroke | the query runs 150 ms after the last keystroke, from 2 characters (one character is not searched; the trigram index needs three, so the backend decides the rule for 2 characters, see open question 2). While typing the old results stay; nothing moves |
| List | `table.loading` | no answer after 100 ms | the old list dims to 0.6 opacity and `aria-busy` is set; no skeleton rows (the list is short and arrives in under 100 ms by budget row 13), no spinner |
| | `table.empty` | no hit | in the list's place, on its left edge without a frame: "Keine Treffer für „Pumpimg“" (`--type-label`) and "Paigares sucht in Titeln und im Text von PDF-Folien. Handschrift ist noch nicht durchsuchbar." (`--text-muted`). Typos, umlauts and compounds are already tolerated by the search, so no "Meintest du" line |
| | `table.idle` | the field is empty | only the helper line (shown in this state only); no recent searches, no suggestions |
| | `table.ready` | hits | count line, groups, rows; the live region announces "12 Treffer" or "Keine Treffer" once per result set (polite) |
| | `table.paged` | more than 50 hits | the pager line and the two buttons; a page change keeps the query, moves focus to the first row of the new page and scrolls the list to its top |
| | `table.loadError` | the query call failed | in the list's place: heading "Die Suche ist gerade nicht verfügbar", "Deine Notizen sind auf diesem Gerät sicher." and Erneut versuchen; the field keeps its text |
| | `passive.stale` | PDF text is still being indexed (a PDF was imported a moment ago) and the query is not empty | one line under the count line: "Die Suche geht noch durch 2 PDFs. Treffer darin kommen dazu." The line is shown only while the student has typed, never at rest; hits that arrive later are added without moving the rows above the active one (open question 3) |
| Row | `action.open` | Enter, click, tap | closes the overlay and opens the target |
| | `action.openFailed` | target gone (trashed since the index changed) | the overlay stays open, the row goes, a live region says "Dieser Treffer existiert nicht mehr." |
| Target | `hit.mark` | a PDF hit opened | the page opens at the slide, and the match is outlined for 1 second (a static outline that fades through opacity; with reduced motion it simply shows for 1 second, no fade). Not shown while the pen is down. If the backend gives no match rectangle, the page opens at the slide's top without an outline |

Rules to check: nothing in the overlay runs while the pen is down (it cannot open then: the opener is not reachable and Strg+K is ignored while a stroke is in progress); the overlay holds no timer except the 150 ms debounce while typing; an idle open overlay runs no timer and no animation frame (budget row 12).

## Compare

Skill: `ui-design-review:ui-compare`. No real product was opened; the comparison uses platform conventions. The UXKIN tools were not connected in this session, so no real product journey was opened (ui-compare: no screens described that nobody saw). Platform convention: command-palette overlays on desktop (centred panel, one field, list below, Enter opens the first hit, Esc closes); note apps show the matching text in a snippet with the place beneath. Paigares follows both and leaves out filters, saved searches and recent searches in Test 2: they are outside Test 2's scope (plan, 15 December 2026) and would make the list longer than the answer.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

What Paigares does differently, and why: see the paragraph above; it rests on conventions, not on a product I looked at.

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages. Proposed keys only; `packages/i18n` does not change in this pull request.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_search_open` | Suchen | Search | header on compact; menu row elsewhere |
| `search_label` | Suchen | Search | the field's visible label |
| `search_hint` | Titel von Kursen und Vorlesungen, Text in PDF-Folien | Titles of courses and lectures, text in PDF slides | helper; changes in Test 3 when readings join |
| `search_count` | 12 Treffer | 12 hits | plural; one: "1 Treffer" / "1 hit"; glossary: hits are Treffer, never Ergebnisse |
| `search_group_courses` | Kurse | Courses | group heading |
| `search_group_lectures` | Vorlesungen | Lectures | group heading |
| `search_group_pdf` | In PDF-Folien | In PDF slides | group heading |
| `search_hit_course_meta` | 8 Vorlesungen, zuletzt am 12.12.2026 | 8 lectures, last changed 12 Dec 2026 | same as `course_meta` |
| `search_hit_lecture_meta` | {course}, {date} | {course}, {date} | no middle dot |
| `search_hit_pdf_meta` | {course}, Vorlesung {number}, Seite {page} | {course}, lecture {number}, page {page} | the UI names the kind |
| `search_empty_title` | Keine Treffer für „{query}“ | No hits for “{query}” | |
| `search_empty_body` | Paigares sucht in Titeln und im Text von PDF-Folien. Handschrift ist noch nicht durchsuchbar. | Paigares searches titles and the text of PDF slides. Handwriting is not searchable yet. | Test 2 only; the second sentence goes with Test 3 |
| `search_range` | Treffer {from}–{to} von {total} | Hits {from}–{to} of {total} | unspaced en dash |
| `action_search_next` | Nächste Treffer | Next hits | pager, only above 50 |
| `action_search_prev` | Vorherige Treffer | Previous hits | pager, only above 50 |
| `search_error_title` | Die Suche ist gerade nicht verfügbar | Search is not available right now | |
| `search_error_body` | Deine Notizen sind auf diesem Gerät sicher. | Your notes are safe on this device. | reuse of the library's sentence |
| `action_retry` | Erneut versuchen | Try again | existing key |
| `search_indexing` | Die Suche geht noch durch {count} PDFs. Treffer darin kommen dazu. | Search is still going through {count} PDFs. Hits in them will be added. | plural; only after typing |
| `search_gone` | Dieser Treffer existiert nicht mehr. | This hit no longer exists. | live region |
| `action_close` | Schließen | Close | existing key if present |

Checks: du-form (no sentence addresses the student directly except through the glossary terms); buttons start with a verb; "Treffer" for hits; "Vorlesung 8", never "Termin"; no middle dots; no exclamation marks.

## Registry actions

Every control comes from the action registry (ADR-0022). Frequency on this screen: M several times a minute, L every lecture, W weekly, R rarely.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `find.open` | Suchen / Search | search | Mod+K, `/` | L on compact, W otherwise (plan.md:446) | header (library), menu (course, editor) | menu | menu | not while a stroke is in progress |
| `search.close` | Schließen / Close | x (compact: chevron-left) | Esc | L | context | context | context | overlay open |
| `search.next` | Nächste Treffer / Next hits | chevron-right | – | R | content | content | content | more than 50 hits, a later page exists |
| `search.prev` | Vorherige Treffer / Previous hits | chevron-left | – | R | content | content | content | more than 50 hits, an earlier page exists |

On the library the header gains one resting control on compact only: Suchen next to ⋮, so the library has 2 controls at rest on compact (budget 8) and still 1 on medium and expanded. That is a change to a frequent screen (see "Changes to other specs"). `find.open` is registered once, with the placement function choosing header (library, compact) or menu, so no screen shows two routes to it. The result rows are list content and do not count. Navigation keys inside the overlay (see below) are not registry actions; they belong to the list's role.

| Width class | Controls in the overlay at rest (counting rule) | Budget |
| --- | --- | --- |
| Compact | `search.close` = 1; the pager adds up to 2 above 50 hits | ≤ 6 (context surface) |
| Medium | same | ≤ 6 |
| Expanded | same | ≤ 6 |

Keyboard and gestures:

| Key | Action |
| --- | --- |
| Mod+K, `/` | open the overlay (focus in the field) |
| Down, Up | move the active row; wraps from the last to the first. Home and End stay with the caret in the text field |
| PageDown, PageUp | move by one screenful |
| Enter | open the active row |
| Esc | close and return focus to the opener |
| Tab | field, then pager buttons (when shown), then `search.close`; the overlay traps focus |

Focus stays in the field while arrow keys move the active row (a combobox with a listbox: `aria-activedescendant`), so typing never stops. Gestures: tapping outside the panel closes it; its visible substitute is `search.close`. No swipe.

### Open a hit

| Hit | Opens |
| --- | --- |
| Kurs | the course screen (`#/course/<course>`) |
| Vorlesung | the first page of that lecture in the editor (`#/editor/<course>/<section>/<page>`) |
| PDF text | the page that holds the slide, in the editor, with the match outlined for 1 second; needs the editor route to carry a transient hit marker (request to the shell group, like the position `y` in `course.md`) |

## States

Every state is captured by `tools/beauty-shots` v2; a state without a screenshot fails the round (cap: Praktikabilität ≤ 6).

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Idle (field empty) | Strg+K on the library, `?mock=demo` | `search-idle` |
| Ready with hits in three groups | query "Automat" in the demo data | `search-ready` |
| Active row moved | Down twice | `search-active` |
| Empty | query "Pumpimg" in `?mock=empty-search` | `search-empty` |
| Paged | `?mock=search-many` (134 hits), second page | `search-paged` |
| Loading | `?mock=demo&latency=1500` | `search-loading` |
| Error | `?mock=fail` | `search-error` |
| Indexing line | `?mock=search-indexing` | `search-indexing` |
| Compact with keyboard | 412 × 585 | `search-compact-keyboard` |
| Offline | not applicable in Test 2: the device searches its own index; the phone's "3 von 7 Kursen" waits for the partial replicas (cut in Test 2) | none |
| Dark theme | every state above in `paigares-dark` | `*-dark` |

## Acceptance criteria

1. Given the demo data, when the student presses Strg+K and types "Automat", then within 250 ms of the last keystroke (150 ms debounce plus 100 ms) the list shows hits in the groups Kurse, Vorlesungen and In PDF-Folien, the first row is active, and Enter opens it.
2. Given "Pumping" in a slide, when the student types "Pumpimg" or "pumping-lemma", then the slide is found (typo, case and umlaut tolerance of the backend; the screen shows what it gets).
3. Given a PDF hit, when the student opens it, then the editor shows that page at the slide, outlines the match for 1 second (static with reduced motion), and the pen writes at once; no hit is lost when the page is not loaded yet.
4. Given 134 hits, the list shows 50 rows and "Treffer 1–50 von 134"; Nächste Treffer moves to 51–100 and puts focus on its first row; below 50 hits no pager is shown, only the count line.
5. Given no hit, the empty message names the query; the field and its text stay.
6. With keyboard alone: Strg+K, typing, Down, Enter opens a hit in at most 3 steps plus typing; Esc closes and returns focus to the opener. With finger alone: Suchen (compact; ⋮, Suchen on medium and expanded), typing, tap on a row. With the pen alone: tap Suchen (compact; ⋮, Suchen elsewhere), type on the on-screen keyboard, tap a row; no gesture is needed.
7. A screen reader announces: the dialog's name "Suchen"; "12 Treffer" or "Keine Treffer" once per result set (not per keystroke); the active row's text and place; the group headings as headings.
8. If the query call fails, the typed text is kept and Erneut versuchen is offered; no notes are touched.
9. While the pen is down Strg+K does nothing; the overlay opens only after the stroke ends.
10. At 360, 412, 800, 1280 and 1920 px nothing scrolls sideways; targets are 48 dp on touch and pen, 40 px with a mouse only; with a 330 px on-screen keyboard at least three rows stay visible; axe finds nothing serious or critical, light and dark.
11. An idle open overlay schedules no timer and no animation frame (budget row 12).

## Performance

Budget row 13 (search over 2,000 pages: p95 ≤ 100 ms desktop, ≤ 300 ms phone; nightly): the core's answer. Row 5 (a UI action p95 ≤ 100 ms): opening the overlay and opening a hit. Row 12 (no wake-ups from 1 s after the last input): the overlay at rest. Typing to painted list is measured by Playwright (`performance.measure` from the last keystroke to the list's next paint, p95 ≤ 250 ms with the debounce) and is added to row 5's test, not a row of its own.

## Beauty round

Filled in after the round; evidence in `docs/reviews/search/<date>/`. Tier: frequent, bar 9 in Minimalismus, Gesamtwirkung (light and dark) and Praktikabilität, and "Ist zu viel auf dem Bildschirm?" is Nein. After three failed loops the screen is blocked until the owner decides.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | 1 | frequent (9) | | | | | | | |

## Changes to other specs

Needed in the build pull request, not made here so that this one touches only new files:

- `library.md`: the header gains `find.open` on compact only (2 controls at rest on compact, still 1 on medium and expanded), and the ⋮ menu gains it on medium and expanded; the sentence "Left out in Test 1: search" is lifted for search only; the overlay is its own state, so no new library screenshot. A frequent screen, so the round re-runs at bar 9.
- `course.md` and `editor.md`: one row `find.open` in the ⋮ menu; no change at rest.

## Skills run

Before a screen (CLAUDE.md §4): page-patterns and surfaces (overlay holding a list, as the profile fixes), ui-ux with ui-ux-table, ui-ux-passive and ui-ux-dialog, ui-compare (no UXKIN tools, so conventions only), ux-copy and unslop on the DE and EN texts. Changes: "remember the last query" cut; loading dims the list instead of showing a spinner or skeleton.

## Open questions

1. **Entry on the library.** The plan's registry sets `find.open` to "L am Handy, sonst W", and the budget allows only M and L at rest, so the header control is on compact only and wider widths use Strg+K and the ⋮ menu. Open for the owner only if the first test shows medium and expanded users missing a visible entry; then a rest exception or a different frequency would need the owner's yes.
2. **Minimum query length.** The FTS5 trigram index finds nothing under three characters. Options: search from 3; from 2 with a prefix scan; from 1 for titles only. Recommendation: from 2 with a prefix scan for titles, from 3 for PDF text; the backend agent confirms what it can deliver in time (budget row 13).
3. **Does the backend report an indexing state?** `search_indexing` needs a count of PDFs still waiting. If the core has no such signal, the line goes and a hit that arrives late is simply added when the student types again. Recommendation: ask the backend; do not build a timer to guess.
4. **Match rectangle for the outline.** Needs the PDF text positions per slide from pdf.js. If they are not stored, the hit opens at the slide's top without the outline. Recommendation: the outline is nice to have; the right page and slide matter first.
5. **Strg+F in the editor.** The plan says it searches the open lecture. Without chips there is no scope, so it opens the same overlay. Options: that (this spec); do nothing until the chips return; an in-lecture scope token. Recommendation: this spec; revisit with the chips.
