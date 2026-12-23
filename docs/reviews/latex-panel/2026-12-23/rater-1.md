Rubric ea3574be2877
Anchors: none (the owner has not chosen them yet; anchor check skipped)

Screen `latex-panel`, tier frequent, bar 9. All 76 pictures in `shots/` viewed, 164 rows of `metrics.json` read.
From the metrics, for every viewport: `consoleErrors` empty in all rows, `overflow` 0, `smallestFont` 14 px or more, no computed caps, 3 weights at most, 3 or 4 type sizes per state. `smallestTarget` is 48 px, on 1280x800 40 px. `pageShare` is null in every row, so no page-share cap can be applied; the panel is opened by the student and shows the content of the page itself.
Undecided by the material: `metrics.json` carries no frequencies and no step counts, and it reports `contextControls` 0 although an open entry shows up to four buttons ("Stimmt so" or "Auch 2 gleiche im Kurs korrigieren", "LaTeX bearbeiten", "Lesen als…"). Counted by eye the entry stays below the limit of 6.
Owner decisions left out of the findings: the Σ icon, the words "Stimmt so" and "Lesen als…", the paper-coloured panel, the slashed zero, the dark marker bands.

### latex-panel, 412x915

Zu viel auf dem Bildschirm? Nein: 2 controls at rest (1 when nothing is open to check); the sheet shows the Reinschrift, one way to the check list and one way out.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| typeset.check "7 Lesarten prüfen" (in the list: back arrow) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says how much is left and disappears when nothing is open. |
| typeset.close (×) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only way out of the full-screen sheet; 48 px. |

- Minimalismus 9: nothing at rest can go. The one cosmetic point is frame inside frame in the open entry: accent border of the card, then the border of the list or the accent border of the LaTeX field (`block`, `edit`).
- Praktikabilität, `check-decided`: one tap settles three places ("Seiten 1, 2 ✓ 3 Lesarten korrigiert.") and the list moves on by itself. The line left behind shows neither the accepted reading nor a way back, and the editor's bar with undo lies inert under the sheet. A wrong tap has no visible repair on the phone.
- Praktikabilität, `check`: the list opens with every entry closed. Five formulas with dotted marks, no visible action, nothing that says a row can be tapped. After the first decision the next entry opens by itself, so the first one should too.
- Praktikabilität, `edit`: the line "Seiten 1, 2 3×" disappears once the LaTeX field is open; three ink samples then stand there without a page. In `block` "3×" directly after the page numbers has to be deciphered.
- Praktikabilität, `model-command`: the text asks the student to add `--data` with the folder, the box and "Befehl kopieren" give `paigares models fetch` without it. What gets copied is incomplete.
- Gesamtwirkung, `block`: the current reading δ(q₀, 3) = q₀ is centred, the other readings are set left. The glyph to be compared stands at three different places, and only the current reading carries the dotted mark; ε and ϵ in the two rows differ by one small stroke.
- Gesamtwirkung, open entry: "Stimmt so" and "LaTeX bearbeiten" have the same outlined look, "Lesen als…" beside it is green text. The weight does not follow what is pressed most often.
- Gesamtwirkung, open entry: uneven gaps. 8 px between the list of readings and "LaTeX bearbeiten", but "Lesart korrigiert." in `same-fix` floats with about 35 px above and 25 px below.
- Light and dark hold the same calm; the resting states `ready`, `check` and `uncertain` alone would be a 9. The three findings of the open entry bring both to 8.

### latex-panel, 800x1280

Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 when nothing is open to check) of 12; the editor's bar plus two controls of the panel.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 7/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The course name comes a second time in the panel; the panel's one is the spare. |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Pen stays usable beside the panel. |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only visible way back after a decision in the check list. |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icon decided by the owner; opens and closes the panel. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check "7 Lesarten prüfen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | In half the height the reader needs it. |

- Praktikabilität 7, `block`: the open entry does not fit the lower part of 455 px. The three ink samples take about 310 px, the reading is cut at the bottom edge, and "Stimmt so", "Andere Lesarten", "LaTeX bearbeiten" and "Lesen als…" are all out of sight. Every entry with several places costs a scroll before the first answer, in the list that is meant to run by itself.
- The first of the three samples is the passage that stands framed on the page directly above. For single places the panel leaves the sample out on the wide layouts (`check-decided`, 1280x800); for several places it does not. That is about 100 px of repetition.
- `edit`: the field is scrolled into view, the first sample is gone and the second is cut through the fraction by the header. The ink to compare with and the field never fit together.
- `edit` drops "Seiten 1, 2 3×", as on the phone; `check` opens with every entry closed.
- Minimalismus 8: "Theoretische Informatik" in the bar and again as the first line of the panel; the first ink sample twice on the screen.
- Gesamtwirkung 8 in both themes: the split is calm and title, text and card share the left edge at 85 px. Against it: the ink samples end at three different widths inside a wide card, current reading centred against other readings on the left, same weight for "Stimmt so" and "LaTeX bearbeiten".

### latex-panel, 1280x800

Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 when nothing is open to check, 6 in full screen) of 12.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The course name comes a second time in the panel; the panel's one is the spare. |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Stays in full screen as well, rightly. |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icon decided by the owner. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check "7 Lesarten prüfen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `block`: the open entry with three places ends at 785 of 800 px. It fits, but without reserve: a fourth place or a third reading pushes "LaTeX bearbeiten" out. The first sample repeats the passage framed on the page at the left.
- Minimalismus 8: this repeated sample and the course name twice, 110 px apart. In `fullscreen` the name stands in the bar, then "Reinschrift", then the name again.
- `fullscreen`: two bars of 56 px on top of each other and two filled accent buttons (Σ and collapse) under each other at the right edge; the collapse arrows already show the state without the fill.
- Gesamtwirkung: the current reading is centred at x 1024, the other readings start at x 806; the digit in question and its alternatives are about 150 px apart. The other readings carry no mark where they differ.
- Gesamtwirkung: "Stimmt so" and "LaTeX bearbeiten" look the same, "Lesen als…" is a third style in the same card; 8 px between the list and the buttons, 20 to 30 px around "Lesart korrigiert.".
- Praktikabilität: `edit` drops the page line; `check` opens with every entry closed; `model-command` copies a command without the `--data` the text asks for.
- Has to survive: for a single place the panel shows no ink sample and frames the passage on the page instead (`check-decided`, `read-as`).

### latex-panel, r1 (1920x1080, pen and touch)

Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 when nothing is open to check) of 12.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back "Theoretische Informatik" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The course name comes a second time in the panel; the panel's one is the spare. |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icon decided by the owner. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check "7 Lesarten prüfen" | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The best of the four: page and panel share the width 60 to 40, the open entry fits with all its answers and shows the next two entries below, all targets 48 px.
- Minimalismus 8: the first ink sample of `block` and `edit` is the passage framed on the page at the same moment; the course name stands twice.
- Gesamtwirkung 8 in both themes: the distance between the current reading (centred at x 1536) and the other readings (from x 1235) is the largest here; the three samples end at x 1690, 1735 and 1667 inside a card that goes to 1865; button weights as above.
- Praktikabilität 8: `edit` drops the page line above the samples; `check` opens with every entry closed, one tap more in each round; ε and ϵ are not marked as the difference.

## Five most important changes

1. **Ink samples of an entry with several places** (800x1280 first, also 1280x800 and r1): leave out the sample whose passage is framed on the page, and limit the height of the others (on 800x1280 in two columns), so that the reading, "Stimmt so" and the other readings are in sight without scrolling, in `block` and in `edit`.
2. **Line "3 Lesarten korrigiert."** (412x915; useful everywhere): show the accepted reading and a "Rückgängig" in it. On the phone the list moves on by itself and undo lies under the sheet.
3. **Check list "Lesarten prüfen"** (all viewports): open the first entry when the list opens, as already happens after a decision. Saves a tap and shows a newcomer what to do.
4. **Current reading and "Andere Lesarten"** (all viewports): the same left edge for all, and the dotted mark also on the glyph in which each other reading differs.
5. **Buttons of the open entry** (all viewports): give "Stimmt so" the emphasis, set "LaTeX bearbeiten" and "Lesen als…" in one common quiet style, use one gap throughout, and keep the page line in `edit`, best as one page label per sample instead of "Seiten 1, 2 3×".

Smaller, after these five: remove the course name from the panel where the bar already shows it (800x1280, 1280x800, r1); put `--data` with a placeholder into the command that "Befehl kopieren" copies.

## Recheck

Basis: the 16 new pictures of `latex-panel-block` and `latex-panel-edit` in `P2/` (four sizes, light and dark) with their `metrics.json`; all other states as rated above. New metrics: no console errors, `overflow` 0, `smallestFont` 14 px, targets 48 px (40 px on 1280x800), no caps, the same 11 and 2 controls at rest. "Zu viel" stays Nein everywhere.

| Viewport | Zu viel? | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität |
| --- | --- | --- | --- | --- | --- |
| 412x915 | Nein (2) | 9 | 8 | 8 | 8 |
| 800x1280 | Nein (11) | 8 | 8 | 8 | **8** (was 7) |
| 1280x800 | Nein (11) | 8 | 8 | 8 | 8 |
| r1 | Nein (11) | 8 | 8 | 8 | 8 |

### What changed in the scores

- **800x1280, Praktikabilität 7 to 8.** The reason for the 7 is gone: reading, "Stimmt so" and both other readings are in sight as soon as the entry opens, and in `edit` ink, field, preview and "Übernehmen" fit together. What is left is borderline: "LaTeX bearbeiten" loses its last 3 px at the window edge (1235 to 1283 of 1280) and the lower edge of the card lies outside. A third reading or a second row of samples pushes the last row out again.
- **No other score moves.** Improved within the 8: on 1280x800 the entry now ends at 623 instead of 785 px and shows the next entry; on r1 the whole list is in sight; the page line stays in `edit` on all sizes; the frame on the page no longer touches the ink. These findings of the first rating are settled.

### What the fix brought in

- **The ink became small.** On 1280x800 the grid of the samples shrank from 74 and 82 % of the page's size to 46 and 59 %, on r1 they stand at 30 and 39 %. The student decides on a single glyph from them. A formula of one line gains from 64 px, a block of three lines does not: its line distance is 16 px. The limit should follow the lines, not a fixed height. On r1 there are 150 px free below the list and the shrinking buys nothing. On the phone, where no larger page stands beside it, the samples lost about 10 to 20 % for 32 px of height, although the width was there.
- **Two scales side by side.** On 800x1280 and r1 the same handwriting stands in one row at two sizes, because each sample is fitted to 64 px on its own. One common scale for all samples of an entry would look calmer and compare better.
- **"3×" above two samples.** Beside the page the line says three places, the card shows two; that the third is the framed one has to be worked out. One page label per sample would settle this and the riddle "Seiten 1, 2 3×".

### What still keeps a score below 9

- **Minimalismus 8 (800x1280, 1280x800, r1):** the repeated sample is gone. Left are the course name, in the bar and again as first line of the panel, and frame inside frame: in `edit` three accent frames at once (ink on the page, card, field). Without the course name these three are at 9, like the phone.
- **Gesamtwirkung 8 (all, light and dark):** the current reading is centred, the other readings are set left, and only the current one marks the glyph in question; "Stimmt so" and "LaTeX bearbeiten" look the same and "Lesen als…" is a third style; the gaps in the open entry are uneven (`same-fix`). New: the two scales of the samples.
- **Praktikabilität 8, all viewports:** `check` opens with every entry closed and shows no action; ε and ϵ are not marked as the difference; samples of several lines are small; `model-command` copies a command without the `--data` its text asks for.
- **Praktikabilität 8, 412x915 in addition:** after a decision that settles three places at once the phone shows neither the accepted reading nor a way back.

Order by effect per effort: same left edge and mark for all readings; open the first entry with the list; "Rückgängig" in the line "3 Lesarten korrigiert."; one scale and a limit by lines for the samples; emphasis on "Stimmt so" and one quiet style for the other two; course name out of the panel beside the bar.
