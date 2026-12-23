# UI review: course (round 2)
Purpose: see a course's lectures and go on writing. One action: Mitschreiben or Weiterschreiben. Seen: `shots-B/course-*`: ready, today, menus, paper, rename, invalid, long (14 lectures), empty, error, loading, pending thumbnails, 412 and 1280, light and dark. No outside references.
Result now: 0 defects, 4 cosmetic open.

## What works
One accent button; thumbnails carry the colour; header, count line and grid share an edge. The paper popover sits above the foot bar on the phone and under ⋮ wide (`course-paper-*`). Long list of 14 keeps the layout (`course-long-*`). Dark thumbnails keep ink readable.

## Round 1, checked
- Two caption positions: **open** (`course-ready-412x915-paigares-light.png`).
- Phone shows pages 2 and 3 of the newest lecture: **open**.
- Rename frame heavy around two lines: **fixed** in the valid state, the frame is the title's resting box (`course-rename-412x915-paigares-light.png`).
- Meta line mixes count and paper: **fixed**.

## Open cosmetic
1. Captions above vs below.
2. Phone: "Seite 2 / Seite 3" for Vorlesung 8, a reader may miss page 1.
3. Emptied rename field is a narrow box with a 15 px jump (`course-rename-invalid-*`).
4. Empty course: heading is label weight, same size as the body, so the empty state is quiet; one line and a lot of space at 1280 (`course-empty-1280x800-paigares-light.png`).
## States
Loading shows blank sheets, error has message and retry, empty has the next step, today variant swaps the button. Toast "Vorlesung 1 liegt im Papierkorb" above the foot bar does not cover Mitschreiben (`course-empty-412x915-*`).

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
