# UX audit: Einstellungen, the states of 24 December 2026

Scope: `settings-no-runtime`, `settings-reader-failing`, the line under Handschrift lesen (Settings.svelte, errors.ts). The rest of the screen was rated on 23 December. Written by the agent that also made the changes of this round; the two raters are independent of it.
Profile: `.ux-profile.md`. Evidence: 16 shots per loop and again after the last change, a browser run at 320, 375, 412 and 1280 px, code.

## Hard gate

| # | Check | Result |
| --- | --- | --- |
| 1 | Banned list | pass |
| 2, 3, 4, 6 | Modal, rename, destructive, validation | n/a |
| 5 | Copy | pass: the full reason and what to do; the Reinschrift only points here |
| 7 | Motion | pass: nothing new moves |
| 8 | Page pattern | pass: settings |
| 9 | Overflow and targets | pass at 375 px and wider; the button is 48 px high on touch. At 320 px the page is 12 px too wide, from the theme select, with and without these states (open, older) |
| 10 | Visual finish, from the shots | pass after loop 2 |

## Domain skills

| Skill | Result | Evidence |
| --- | --- | --- |
| errors | pass | reason, what to do, and Erneut versuchen, which was only in the Reinschrift before |
| colour-palette | pass | warning fill and sign from the pairing sheet; the button's border has the warning colour, 3:1 or more in all 19 themes; hints stay grey |
| spacing, viewports | pass | the warning is as wide as the cards, its text keeps the 65ch measure |
| typography | pass | the size of the hints, in the text colour; the two names one types in the code font |
| keyboard | pass | Enter on Erneut versuchen; when the button goes, the focus is on the choice (spec) |
| verbs, labels | pass | |
| forms, defaults, icon-buttons, loaders, empty-states, motion, transitions, reduced-motion, surfaces, page-patterns | n/a | nothing of theirs changed |

## Fixed in this round

1. A broken reading program looked like a hint; it is a warning now.
2. Erneut versuchen stands here too.
3. The border of the button had 2.72:1 (light) and 2.65:1 (dark) on the warning fill.
4. On Android the line says that the ink is not read on this device, instead of asking for a model.

## Unproven

The Android app itself; the state is reached in the browser with an Android user agent.
