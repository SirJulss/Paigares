# UX audit: Reinschrift, the states of 24 December 2026

Scope: `latex-panel-no-runtime`, `latex-panel-reader-failing`, `latex-panel-android`, and the ink strips under them (TypesetPanel.svelte, errors.ts). The rest of the panel was rated on 23 December. Written by the agent that also made the changes of this round; the two raters are independent of it.
Profile: `.ux-profile.md`. Evidence: shots (16 in loop 1, 24 in loop 2 and again after the last change), a browser run at 320, 375, 412 and 1280 px, code.

## Hard gate

| # | Check | Result |
| --- | --- | --- |
| 1 | Banned list | pass |
| 2 | Modal | n/a: a row in the panel |
| 3, 6 | Rename, validation | n/a |
| 4 | Destructive actions | n/a |
| 5 | Copy | pass, see `copy-check.md` |
| 7 | Motion | pass: nothing new moves |
| 8 | Page pattern | pass: split pane under E2 |
| 9 | Overflow and targets | **failed in loop 1**: strips of ink ran 151 px (412) and 52 px (1280) out of the panel. Pass now: 0 px at 320, 375, 412 and 1280; the button is 48 px high on touch, 40 px with a mouse |
| 10 | Visual finish, from the shots | pass after loop 2 |

## Domain skills

| Skill | Result | Evidence |
| --- | --- | --- |
| errors | pass | what is wrong in one or two short sentences and one button; the reason and what to install stand in Einstellungen |
| colour-palette | pass | the warning fill and sign that the pairing sheet already has; the button's border has the warning colour, 3:1 or more in all 19 themes |
| spacing, viewports | pass | sign on the first line, button under the text (412 and 1280 px) or beside it (800 px and R1) |
| typography | pass | the message has the size of the panel's other rows |
| verbs | pass | Erneut versuchen |
| keyboard | pass | the button is reached with Tab; after it is gone the focus stays in the panel (spec) |
| empty-states | pass | on Android one true sentence without a button |
| anti-slop | pass | `anti-slop.md` |
| labels, forms, defaults, icon-buttons, loaders, motion, transitions, reduced-motion, page-patterns | n/a | nothing of theirs changed |

## Fixed in this round

1. The strips of ink are scaled down to the column (spec at 412 and 1280 px that failed before).
2. The message is a warning with the fill, no longer a grey line.
3. The text names the handwriting and is short; program names, PATH and "Code 127" stand only in Einstellungen, one button away.
4. The border of the button had 2.72:1 (light) and 2.65:1 (dark) on the warning fill.
5. On Android nobody is asked for a PATH or offered a download that cannot run.

## Unproven

The Android app itself: the state is reached in the browser with an Android user agent. That the core reports `no_model` there is read from the code (`find_curl` in crates/recognize, `reader_status` in crates/core).
