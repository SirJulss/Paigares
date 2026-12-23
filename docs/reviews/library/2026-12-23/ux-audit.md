# UX audit: library (round 2, 23 December 2026)
Built UI of the pull request, with the mock. Code: `packages/ui/src/screens/Library.svelte`, `components/CourseCreateForm.svelte`. Shots: `shots-B/library-*`; I looked at ready, empty, create, create-menu, create-invalid, menu, drop, error, loading in 412, 800, 1280 and 1920 (r1), light and dark. Metrics: `.json` next to each shot.
Result now: 0 defects, 7 cosmetic open. Count lines ("7 Kurse") are the owner's decision and not listed.

## Hard gate
Banned list pass (no gradient, blur, caps, emoji; metrics `caps` empty). Inline create pass (Library.svelte:144-149, 178-182). Pattern List + E3 named (Library.svelte:2). Overflow 0 and font 14 on all library shots; targets 48 on 412/800, 40 on 1280, none below. No console errors.

## Round 1 findings, checked
1. Abbrechen flashed the empty-field error: **fixed**. Buttons keep the field's focus on press (CourseCreateForm.svelte:100-103).
2. Hint "Zum Beispiel Theoretische Informatik" equals the first course: **fixed**. It shows only at first start, when the list is empty (CourseCreateForm.svelte:97; `shots-B/library-create-1280x800-paigares-dark.png` has no list, `library-create-menu-*` has no hint).
3. Create form on phone leaves a void between field and foot buttons: **fixed**. Buttons stand under the field (`library-create-412x915-paigares-dark.png`).
4. "Einstellungen…" with ellipsis opens a page: **still open** (de.json:86, registry.ts:328).
5. First-start text does not mention PDFs / no import entry on touch: **still open** (Library.svelte:91-94 has only create, trash, settings; `pdf.import` is course only, registry.ts:343-352).
6. Row meta repeats on seven rows: **still open**, list data.
7. No search at 7 courses: documented exception, not a finding.

## Open cosmetic
1. **cosmetic** "Kurs" four times in five lines at first start (de.json:18, 370-376; `library-empty-412x915-paigares-light.png`).
2. **cosmetic** "Einstellungen…" ellipsis on a page link (de.json:86).
3. **cosmetic** Touch users have no PDF import on the library and nothing says to use the course's ⋮ (Library.svelte:91-94).
4. **cosmetic** "N Vorlesungen, zuletzt am DD.MM.YYYY" on every row (de.json course_meta).
5. **cosmetic** After "Kurs anlegen" the user lands in the editor with no trace that the course exists (CourseCreateForm.svelte:57-62).
6. **cosmetic** Error state: on the phone Erneut versuchen sits at the foot, far from the message, while the course screen puts it under the message (`library-error-412x915-paigares-light.png` vs `course-error-412x915-paigares-dark.png`).
7. **cosmetic** At 1280 and 1920 the list is a 580 px column and the page is mostly empty (`library-ready-r1-paigares-light.png`).

## Unproven
Contrast not recomputed (the theme gate owns it). The keyboard shot `library-create-keyboard-*` shows no on-screen keyboard, so the thumb-zone claim is unproven.

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
