# UX audit: course (round 2, 23 December 2026)
Built UI of the pull request, with the mock. Code: `packages/ui/src/screens/Course.svelte`, `components/CourseTiles.svelte`, `actions/registry.ts`. Shots: `shots-B/course-*`: ready, today, today-menu, menu, paper, rename, rename-invalid, long, empty, error, loading, lecture-blank, thumbs-pending; ready in all four sizes, the rest 412 and 1280.
Result now: 0 defects, 6 cosmetic open.

## Hard gate
Banned list pass. Rename inline, paper in a popover, trash as toast (E1). Pattern named (Course.svelte:2). Metrics: overflow 0, font 14 (menus 12 for the shortcut hint only), targets 48 and 40, no console errors on any course shot.

## Round 1, checked
1. **Defect, rename error not announced: fixed.** The meta line is `aria-live="polite"` and carries the error (Course.svelte:517-519).
2. Blur with error leaves the field open without focus: **still open** (Course.svelte:244 returns, 432 `onblur`).
3. Compact shows the newest lecture's last two pages only: **still open** (CourseTiles.svelte:99-104; `course-ready-412x915-paigares-light.png`).
4. Field shrinks when emptied: **still open**, now also shifts the first caption up by about 15 px (`course-rename-invalid-412x915-paigares-light.png` vs `course-rename-…`).
5. Mitschreiben twice on one day makes an empty lecture: **fixed**. Today's lecture shows "Weiterschreiben" and opens where writing stopped (registry.ts:685-696, Course.svelte:172-192; `course-today-*`); "Neue Vorlesung" sits in ⋮ (registry.ts:697-706).
6. "Papier…" beside "Papierkorb": **still open** (de.json:19, 22; `course-menu-412x915-paigares-light.png`).
7. Two caption positions: **still open** (`course-ready-*`).
8. Meta line mixed counts and paper: **fixed**, it shows the count only (Course.svelte:517-527).

## Open cosmetic
1. Blur with an invalid name leaves an unfocused open field (Course.svelte:244, 432).
2. Emptied rename field is a narrow box and the page jumps up (`course-rename-invalid-*`).
3. Phone: newest lecture shows "Seite 2, Seite 3"; page 1 has no link on this screen.
4. Newest lecture's caption above its row, older captions below the tiles.
5. "Papier…" next to "Kurs in den Papierkorb".
6. Empty course copy repeats Mitschreiben and Vorlesung (de.json:90, 142-143).

## Unproven
Contrast; thumbnails of a lecture with 100+ pages; the live rename focus path (no browser this round).

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
