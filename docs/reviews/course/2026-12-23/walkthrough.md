# Walkthrough: course (round 2)
Group (assumption): a student in week 5 who knows the app. Built UI with the mock. Shots `shots-B/`.

## Flow A: start or continue the lecture
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 Open the course from the library | yes | yes | yes | yes | |
| 2a Not today yet: "Mitschreiben" (foot on phone, header wider), creates the next lecture | yes | yes | partly | yes | label does not say a new lecture is made; the empty course text does (de.json:142) |
| 2b Today's lecture exists: button reads "Weiterschreiben", opens the page it was left on | yes | yes | yes | yes | `course-today-*`; Course.svelte:172-192 |
| 3 Second lecture the same day: ⋮ then "Neue Vorlesung" | yes | yes | yes | yes | no accidental empty lectures any more |
Passed 3 of 3 for 2b, 2 of 3 for 2a. Round 1's double-press problem is **fixed**.

## Flow B: open an older lecture
Tile for each older lecture with its first page, caption "Vorlesung 7 / 06.12.2026, 5 Seiten"; tap opens the last page with ink (CourseTiles.svelte tileTarget). Newest lecture: wide shows all its pages, phone only the last two (**cosmetic**, page 1 needs the lecture). Passed 2 of 2.

## Flow C: rename the course
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 ⋮ then Umbenennen | yes | yes | yes | yes | |
| 2 Field with text selected, ✓ for touch, Enter or Esc | yes | yes | yes | yes | `course-rename-*` |
| 3 Empty name | yes | yes, red frame and "Gib dem Kurs einen Namen." | yes | partly | message is now announced (Course.svelte:517); after a blur the field stays open but unfocused (**cosmetic**) |
| 4 Esc or ‹ | yes | yes | yes | yes | old name stays |
Passed 3 of 4 fully. The round 1 defect (silent error) is fixed.

## Acceptance criteria of round 1
1 announce without moving focus: **met**. 2 field keeps focus after a failed blur: **not met**. 3 second press same day shows what happened: **met** (button changes).
Defects 0, cosmetic 3. A test with real users should confirm.

## After this report

Changed after these reports: the previews say "Seite 2 von 3" while the row does not show the whole lecture, a preview that still loads is quieter in the dark theme, "Neue Vorlesung" has a plus, and on the phone ⋮ steps aside while the course is renamed.
