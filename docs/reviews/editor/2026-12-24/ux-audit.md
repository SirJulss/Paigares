# UX audit: editor, the states of 24 December 2026

Scope: `editor-slide-wait`, `editor-slide-wait-server`, `editor-slide-wait-missing`, `editor-close-unsaved`, and the code behind them (Editor.svelte, ConfirmDialog.svelte, Button.svelte, Notices.svelte, ToastHost.svelte, App.svelte). The rest of the editor was rated on 23 December. Written by the agent that also made the changes of this round; the two raters are independent of it.
Profile: `.ux-profile.md`. Evidence: 32 shots per loop and again after the last change, a browser run at 320, 375, 412 and 1280 px, code.

## Hard gate

| # | Check | Result |
| --- | --- | --- |
| 1 | Banned list | pass: no blur, gradient, pill or illustration; the note lost its card in this round |
| 2 | Modal where a slide-over was required | pass: closing the window with unsaved ink is one of the few questions that need a dialog; it comes only after 3 s of tries |
| 3 | Rename in place | n/a |
| 4 | Destructive actions confirmed, named, with a verb | pass: "Trotzdem schließen", and the text says what is lost |
| 5 | Copy verb-first, no blame | pass, see `copy-check.md` |
| 6 | Validation | n/a |
| 7 | Motion | pass: nothing new moves |
| 8 | Page pattern | pass: canvas exception E2 |
| 9 | Overflow and targets | pass: no overflow at 320, 375, 412, 1280 px; buttons 48 px on touch, 40 px with a mouse |
| 10 | Visual finish, from the shots | pass: the slide's place is plain paper inside a hairline and no longer looks like a page to write on |

## Domain skills

| Skill | Result | Evidence |
| --- | --- | --- |
| surfaces | pass | the safe way is the filled button and has the first focus; Escape is the same as Weiterschreiben |
| keyboard | pass | Weiterschreiben, then Trotzdem schließen, Escape closes; run by keyboard at 1280 px |
| colour-palette | pass | one filled button; red only as text on the button that loses ink |
| typography | pass | two sizes in the note's shots, three in the dialog's |
| spacing, viewports | pass | the note keeps 12 px to the edges of the slide's part on screen |
| errors | pass | cause, what goes on, what is lost |
| verbs | pass | no "OK" |
| loaders | pass, one note | "wird geladen" has no progress; the plan decided against a bar on 24 December |
| anti-slop | pass | `anti-slop.md` |
| empty-states | pass | the page says why it is blank and what to do |
| forms, labels, defaults, icon-buttons, page-patterns, transitions, reduced-motion | n/a | nothing of theirs in these states |

## Fixed in this round

1. On phones the page was painted over the note, so it could not be seen at all (found while the first shots were taken).
2. With two slides in view only one said why it is blank.
3. Ink written under the note was hidden by its ground.
4. The dialog and the red toast said the same thing at the same time.
5. The button that loses ink was the strongest one.
6. The question had three conditions; it has two sentences now.
7. The rules of the paper ran through the note and the slide's place.

## Unproven

A screen reader on a device, and the pen on a real screen over the note (the specs send pen events through the browser).
