# UI review: export (round 2)
Purpose: save a lecture as PDF, images or LaTeX. One thing: pick a format, press the button. Seen: `shots-B/export-*`: ready, unchecked, none, png-mixed in 412, 800, 1280 light; progress, running, done, errors, empty, loading dark. No outside references.
Result now: 0 defects, 4 cosmetic open.

## What works
One column in task order: format, pages, note, button. The footer stays visible; the button names the result. Thumbnails with a tick and number. The slide-over at 800 and 1280 leaves the editor visible behind a scrim (`export-ready-800x1280-*`). Loading skeleton matches the final layout (`export-loading-*`).

## Round 1, checked
- Loose format list: **still open**, selected row tinted, others unframed (`export-ready-412x915-paigares-light.png`).
- One-page duplicate: **fixed**.
- Note and link eat two phone rows: **still open** (`export-unchecked-412x915-paigares-light.png`).
- Cards hide the lower page edge on the phone: unchanged by design (the card is a status, writing continues); not counted.
- Toast repeats the chosen name: **still open**.

## Open cosmetic
1. Unframed format rows.
2. Phone unchecked state: grid cut after one row.
3. Toast without a way to the file.
4. Typeset failure card: full-width centred button vs right-aligned button on the write error (`export-error-typeset-412x915-paigares-dark.png`).
## States
Loading, empty with Schließen, none selected, write and typeset errors, running: all present and each has a way out. The running state keeps the sheet usable and explains the refusal in red above the button (`export-running-*`).

## After this report

Changed after these reports: the thumbnails keep three columns on the phone, "Wähle mindestens eine Seite." stands in the footer above the button and no longer moves the pages by 33 px, and the progress card has Abbrechen beside its text.
