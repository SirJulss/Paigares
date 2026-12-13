# ui-review: Einstellungen (settings), loop 3

UXKIN unreachable; reviewed without it. Shots: `../shots`, `../shots-en`. Exceptions of `.ux-profile.md` applied.

Most important first.

1. **Loading state is still an empty page (F2).** Slow backend: no title, no back arrow, no skeleton. The screen's skeleton cannot show because the shell mounts no screen before `prefs.get` returns.
2. **The page is 1426 px tall at 1280 x 800; the spec says three sections fit (F1).** The first viewport ends inside the Stifte list. The no-nav decision holds; the spec sentence is wrong.
3. **English pen summaries capitalise the colour mid-phrase (F9, cosmetic).**
4. **Dark Marker dot reads as brown olive (F10, cosmetic).** In dark, the Stift 2 dot and the Gelb choice in the pen editor are dark olive on a dark surface; the word "Gelb" carries the meaning.

What holds: single column, one H1, H2 sections, four type sizes; no shadows, gradients or glass; each theme card reads top to bottom as name, sample, select, with no ring; the select is the app's field with the rows' chevron; pen rows open in place; Gesten switches sit next to their sentences; the load error is short, card-free and recoverable; 48 px targets on touch; no overflow.
