# Walkthrough: library (round 2)
Group (assumption): a first-year student on a convertible, no prior use. Build `test3-join`, mock data. Shots in `shots-B/` (short: `shots-B/`).

## Flow A: create a course
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 First start: "Noch keine Kurse", Kurs anlegen at the foot | yes | yes | yes | yes | `library-empty-412x915-paigares-light.png` |
| 2 Press it; field focused, label "Name des Kurses", hint with an example | yes | yes | yes | yes | CourseCreateForm.svelte:33 |
| 3 Type, Enter or press Kurs anlegen | yes | yes | yes | yes | buttons directly under the field |
| 4 Land in the editor on Vorlesung 1 | yes | no | no | partly | nothing says the course exists; back arrow is the way |
Later courses: ⋮ then Kurs anlegen, form above the list (`library-create-menu-*`). Empty name shows "Gib dem Kurs einen Namen." under the field (`library-create-invalid-*`), Abbrechen no longer triggers it (CourseCreateForm.svelte:100-103). Passed 3 of 4. **cosmetic**: no confirmation, accepted by the spec.

## Flow B: open a course
| Step | Right | Notice | Connect | Progress | Note |
| --- | --- | --- | --- | --- | --- |
| 1 See the list, 72 px rows with name and "N Vorlesungen, zuletzt am …" | yes | yes | yes | yes | `library-ready-*` |
| 2 Tap a row (whole row is a link, chevron) | yes | yes | yes | yes | Library.svelte:188-192 |
Passed 2 of 2. The course that changed last stands first, so today's course is on top.

## Loading and failure
Skeleton keeps list height (`library-loading-*`), error says what is safe and offers one retry (`library-error-*`). No dead end.

## Round 1 acceptance criteria
1. Abbrechen without error flash: **met**. 2. A touch user finds PDF import: **not met** (Library.svelte:91-94; the ⋮ has no entry, nothing names the course ⋮). **cosmetic**, spec "Narrow line".
Defects 0, cosmetic 2. A test with real users should confirm.

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
