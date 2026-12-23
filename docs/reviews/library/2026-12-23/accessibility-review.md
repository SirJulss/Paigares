# Accessibility review: library (round 2)
WCAG 2.2 AA (profile). No browser and no Playwright this round: judged from code and from `shots-B/library-*` with their metrics. Items that need a live check are marked LIVE.
Result now: 0 critical, 0 major, 2 minor (cosmetic).

## From metrics
All library shots: overflow 0, font 14 or more, smallest target 48 (412, 800) and 40 (1280, 1920), no console errors. The only 12 px text in the set is the shortcut hint in menus (`library-menu-1280x800-*`, `Strg+,`), which the profile's scale allows (12 is the smallest step).

## Code
| Element | Result | Source |
| --- | --- | --- |
| ⋮ button | label from registry, `aria-haspopup`, `aria-expanded` | Library.svelte:101-110 |
| Rows | one link each, name and meta read as one name | Library.svelte:188-200 |
| Count line | `aria-live="polite"` | Library.svelte:183 |
| Loading | `aria-busy`, label "Deine Kurse" | Library.svelte:134 |
| Error | `role="alert"` | Library.svelte:118 |
| Field | visible label, `aria-invalid`, help line live and described-by | CourseCreateForm.svelte:74-98 |
| Esc | cancels, focus returns to ⋮ or Kurs anlegen | Library.svelte:54-58 |
| Focus after a row moves | restored to the row | Library.svelte:38-45 |

## Round 1 findings, checked
1. Empty-field error announced on Abbrechen: **fixed** (CourseCreateForm.svelte:100-103 stops the blur on press).
2. List named "Deine Kurse" vs heading "Kurse": **still open**, cosmetic (de.json:374-376).

## Open
1. **cosmetic** 4.1.3 A blur by Tab to Abbrechen still sets the error politely while moving on (CourseCreateForm.svelte:35-37, 96). LIVE to check how it reads.
2. **cosmetic** 2.5.7 The drop has the course ⋮ as alternative, but not on the library; touch users have no route here (Library.svelte:91-94).
## LIVE needed
Zoom 200 percent, screen reader order of the menu, focus ring in dark (visible in `library-create-1280x800-paigares-dark.png`), real on-screen keyboard. Contrast not recomputed.

## After this report

Changed after these reports: the line under the name field is always there, so an empty name no longer moves the buttons and the list.
