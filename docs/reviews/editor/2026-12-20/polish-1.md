# Polish loop 1: editor bar and Einstellungen, 20 December 2026

Round 1 of the bar of 19 December 2026 (PR #79): the editor is a frequent screen with bar 9; rater A gave 9/8/8/8 on 412×915, 9/8/8/9 on 800×1280 and 9 everywhere on 1280×800 and R1, rater B 8/8/8/8 on every viewport. Einstellungen (bar 8) passed with 8 to 9. This loop fixes the findings below and nothing else. The six reports of each screen are in this folder and in `docs/reviews/settings/2026-12-20-2/`.

## Editor

| # | Finding | What changed |
| --- | --- | --- |
| 1 | Colour and width open only by tapping the active tool, with no hint (ui-review 1, ux-audit 1, walkthrough 1, accessibility 3) | The active Stift and the active Textmarker show a small caret at the button's end, pointing where the popover opens: down from the top bar, up from a phone's bottom bar (`IconButton` `caret`, Lucide `chevron-down` and `chevron-up`). Both buttons are 48 px wide also with a mouse and keep that width while the other tool is active, so taking a tool moves nothing. The eraser keeps its popover without a caret, as the finding names only the two writing tools. |
| 1 | The active tool's marking was about 1.2:1 against the light bar (accessibility 2, ui-review 6, ux-audit 3) | The pressed look is the accent's tint inside a 1 px hairline in the accent. The accent passes 4.5:1 on the bar in every theme (contrast gate), so the marking passes 3:1 everywhere; the hairline is inset, so it never reads as the focus ring. The same look marks ⋮ while it holds the Lasso and the selection toolbar's Lasso. |
| 1 | The width slider's empty track measured 2.1:1 (accessibility 1, ui-review 2, ux-audit 2; Einstellungen the same) | The slider is drawn by the app: the track in `border-strong` (the gate keeps it at 3:1 on `bg`, `surface` and `surface-raised` in every theme), filled in the accent up to the thumb, the native range input on top for pointer, keys and screen readers. The value beside Breite now follows the drag; it is stored at the release as before. |
| 2 | At 800×1280 the selection toolbar overlapped the bar by 8 px | `placeNear` takes edges; the selection toolbar keeps 8 px below the top bar on medium and expanded and goes below the selection when there is no room above. |
| 3 | Phone popovers did not share the page's margins and sat on the bottom bar's edge | On compact every popover and ⋮ stays inside the page's 16 px side margins and 8 px above the bottom bar, like the selection toolbar (which now keeps the 16 px margins too); the Stift and Textmarker popovers span the page's width between the margins. |
| 3 | The chosen swatch's ring stood 6 px outside the edge of the labels, the segments and the slider; on 1280×800 the inks left a gap at the end of the column | The swatch row reaches past the column just so far that the chosen ring's outer edge is the column's edge, and the swatches span the column. The popover is 336 px wide (was 320) so seven 48 px targets fit with the ring inside; below 390 px windows (and Einstellungen inside its card on a 360 px phone) the inks wrap into four and three rather than shrink below 48 px. This gives up the spec's "seven inks in one row down to 360 px" for the popover: with 16 px margins a 360 px phone has 326 px inside the popover, less than seven 48 px targets. |
| 4 | ⋮ drew a divider under every row, kept the two trash entries apart, and on the phone put the Lasso far from the button | One list with one separator, before Seite in den Papierkorb and Vorlesung in den Papierkorb at the far end. On a phone ⋮ opens upward, so the list runs from the bottom up: the Lasso next to the ⋮ button, then Einfügen, the view block, Mit dem Finger schreiben, Einstellungen…, and at the top the separator and the trash entries, the lecture topmost. Focus starts at the entry next to the button. |
| 4 | Seitenbreite and its zoom-out and zoom-in parts read as one item with a leading icon | Verkleinern and Vergrößern each sit in a small frame of their own (32 px on touch, 28 with a mouse, `border-strong`), 8 px before Seitenbreite's text column, so the row reads as two buttons beside a label; the label keeps its place in the text column and its Strg+0. |
| 5 | The file-input icon of Auf Seite verschieben… read as opening a file | Lucide `between-horizontal-start`: two stacked pages and an arrow into them. `file-input` left the icon set until `pdf.import` brings it back in "+". |
| 6 | No colour name with Farbe; "Tinte" in the summary could not be learned (accessibility settings 2, copy-check settings 3, ux-audit settings 2) | Farbe shows the chosen colour's name at the label's end in muted text, as Breite shows "0,5 mm", in the editor's popovers and in Einstellungen (the shared `PenEditor`). It is hidden from assistive technology, which hears the checked radio's name. The earlier objection (13 December 2026: "Farbe Tinte" read as two headings) is met by the value's place and style. |
| 7 | Gaps between the tools were 0, 8 and 0 px | The bar on medium and expanded spaces all its controls 8 px apart; a phone's bar keeps spreading its slots evenly. |

## Einstellungen

| # | Finding | What changed |
| --- | --- | --- |
| 8 | The loading skeleton had four pen rows, full-width blocks for the segmented controls and two theme fields, so the page jumped | The skeleton takes the ready layout: Darstellung with its segmented control at its real width (the real option names, unseen) over one theme field, Sprache with its control and hint, Schreiben with the group label over a card with two rows. Every part has the height of what it stands for; at 1280×800 the sections start within 1 px of the ready page. |
| 9 | Stiftart had icons in Einstellungen and none in the editor | The segments show names only in both places, at every width; the vertical Stiftart list between 560 and 659 px is gone. In Einstellungen Farbe and Breite share a row under Stiftart where each has room for a full row of colours (680 px and up), the Textmarker's from 560 px. |
| 10 | The error state offered a plain button where the editor offers a filled one | The editor's pattern: the heading "Die Einstellungen ließen sich nicht laden", the line "Deine Notizen sind auf diesem Gerät sicher." and the filled Erneut versuchen (new key `settings_error_title`; `settings_load_error` keeps only the second sentence). |

## Mit dem Finger schreiben

Left as it is. The ⋮ entry and the setting already use the same words, "Mit dem Finger schreiben" and "Write with finger"; they differ in the control only: a checkbox in ⋮ (on is the setting's "Immer", off its "Automatisch") and the two choices in Einstellungen, where the hint explains "Automatisch".

## Not changed

The other cosmetic findings of the reports (a popover title, a stroke preview for Breite, the double ring's weight, the copy-check's word choices, the switch spacing under Gesten on 412 px) are outside this loop.

## Checks

`pnpm run build`, `test`, `check`, `lint` and `i18n:check`, the behave audit (no count above the baseline) and the Playwright specs of the editor and Einstellungen in Chromium pass. New tests: `e2e/tests/editor-bar-polish.spec.ts` (caret, 3:1 marking, slider track, selection toolbar at 800×1280, phone popover margins, ⋮ order and separator on the phone, swatch ring and span, colour name, zoom frames), three tests in `e2e/tests/settings.spec.ts` (skeleton layout, names-only Stiftart, error state) and edge cases of `placeNear` in `packages/ui/src/lib/position.test.ts`; `editor-bar.spec.ts` now checks even gaps and `toast-bottom.spec.ts` the one separator.
