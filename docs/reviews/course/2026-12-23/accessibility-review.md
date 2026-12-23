# Accessibility review: course (round 2)
WCAG 2.2 AA (profile). No browser this round: code and `shots-B/course-*` with metrics. LIVE marks what needs a run. Result now: 0 critical, 0 major, 2 minor (cosmetic).

## Round 1 findings, checked
1. **Major, rename error silent: fixed.** The meta paragraph is `aria-live="polite"` and `aria-describedby` of the textarea (Course.svelte:517-519, 425-427). Shot: `course-rename-invalid-412x915-paigares-light.png`.
2. Focus lost after blur with error: **still open** (Course.svelte:244, 432).
3. Page 1 of the newest lecture has no link on compact: **still open** (CourseTiles.svelte:99-104).

## Code
| Element | Result | Source |
| --- | --- | --- |
| ‹ Zurück | cancels the rename first, press keeps the field's focus | Course.svelte:392 |
| Title | h1; while renaming, a hidden h1 holds the draft | Course.svelte:409 |
| Rename field | `aria-label`, `aria-invalid` | Course.svelte:425-427 |
| ✓ | label "Umbenennen übernehmen" | Course.svelte:448-456 |
| Main button | `aria-busy`, `aria-keyshortcuts="N"` | Course.svelte:466-470 |
| Grid | hidden h2 "Vorlesungen" names it; roving tab stop | CourseTiles.svelte |
| Failure | `role="alert"` | Course.svelte:507 |
Order: ‹, title, Mitschreiben (DOM before ⋮ on phones), ⋮, grid.

## Open
1. **cosmetic** 2.4.3 Field open without focus after a refused blur.
2. **cosmetic** 2.1.1 Page 1 of the newest lecture reachable only through the editor on compact.
## Metrics
overflow 0, targets 48 / 40, font 14 (12 only on the shortcut hint in menus). Dark thumbnails show readable ink (`course-long-412x915-paigares-dark.png`). Pending thumbnails are blank sheets (`course-thumbs-pending-*`), not a problem for names.
## LIVE needed
Announcement order of the live line when Enter is pressed on an empty field; focus after Esc; 200 percent zoom of the two-line title; reduced motion (no transitions in the file). Contrast not recomputed.

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
