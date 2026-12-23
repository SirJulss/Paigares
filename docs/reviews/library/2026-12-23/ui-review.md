# UI review: library (round 2)
Purpose: open the right course fast, or make the first one. Seen: `shots-B/library-*`: ready, empty, create, create-menu, create-invalid, menu, drop, error, loading in 412, 800, 1280, 1920, light and dark (every state once, ready and empty in all sizes). No outside references (not reachable).
Result now: 0 defects, 3 cosmetic open.

## What works
One framed list with hairlines, chevrons, name over meta, shared left edge with the header. Empty, error and create stand on the page without a frame. Dark keeps the structure and the focus ring on the field.

## Round 1, checked
- Sparse 580 px column on wide screens: **still open** (`library-ready-1280x800-paigares-dark.png`, `library-ready-r1-*`).
- Rows carry no mark besides name and date: **still open**, fine at 7.
- Create form void on phone: **fixed** (buttons under field).
- Hint equals a list row: **fixed** (first start only).
- Drop pill covers row text: **still open** (`library-drop-412x915-paigares-light.png`).

## Open cosmetic
1. Wide screens: the page is mostly empty (see above).
2. Drop pill sits mid-screen over "Lineare Algebra" (`library-drop-*`), short-lived.
3. Error: message at top, retry at the foot on the phone, far apart (`library-error-412x915-paigares-light.png`).
Note, not a finding: the ⋮ menu on the phone covers the first row while open (`library-menu-412x915-paigares-light.png`).

## States and platform
Loading skeleton holds the list's place, error has one action, empty has text and one button. No native dialogs, menu uses Esc.
Not checked by eye: long course names in the library (no shot).

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
