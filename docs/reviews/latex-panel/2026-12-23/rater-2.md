Rubric ea3574be2877
Anchors: none (not chosen yet; the anchor check is skipped)

Screen: latex-panel (Reinschrift with „Lesarten prüfen“). Tier: frequent, bar 9. Rater 2.
Basis: all 76 pictures in `shots/`, all 164 rows of `metrics.json`. `errors`: `consoleErrors` is empty in every row, `overflow` is 0, the smallest type is 14 px, the smallest target is 48 px on touch and 40 px at 1280x800, `caps` is empty, `unregistered` is empty. `pageShare` is null in every row, so the page-share cap was not computed; I did not apply it, because this panel takes page space by design.

### latex-panel, 412x915
Zu viel auf dem Bildschirm? Nein: 2 controls at rest (1 without open readings), budget 8; the sheet is the text and nothing else.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| typeset.check („7 Lesarten prüfen“; in the list the arrow back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Says what and how many, and is gone when nothing is open |
| typeset.close (×) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out of the sheet, 48 px |
| open entry: „Stimmt so“ | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | Sits at y 477, then at y 403 for the next entry: above the bottom 40 % (from y 549) and never in the same place |
| open entry: „LaTeX bearbeiten“, „Lesen als…“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 3 context controls with „Stimmt so“, limit 6; the readings are content choices |

- Minimalismus: the entry for several places offers δ(q₀,ε) and δ(q₀,ϵ) as two separate „Andere Lesarten“. They are two shapes of the same letter; the second row gives the student nothing to decide. (All viewports.)
- Gesamtwirkung: calm, one column, one accent, the serif text leads in both themes. Cosmetic: the accent frame of the first open entry sits 12 px under „Vorlesung 8“, while a closed entry keeps 27 px, so the frame sticks to the heading.
- Praktikabilität 1, `check-decided`: one tap corrects 3 readings at once, the entry shrinks to „Seiten 1, 2 ✓ 3 Lesarten korrigiert.“ and the list has already opened the next one. No way back can be seen. On the larger sizes the undo of the top bar stays visible; on the phone the sheet covers it. Since the list now goes on by itself, a wrong tap is gone before it is noticed.
- Praktikabilität 2, `block` and `check-decided`: the button used for every entry changes its height from entry to entry and stays above the thumb zone. Borderline, no cap.
- Praktikabilität 3, `model-command`: a phone is told to run `paigares models fetch` „im Terminal“, without saying on which computer. The copied command also lacks the `--data` part that the sentence asks for.

### latex-panel, 800x1280
Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 without open readings, 6 in full screen), budget 12; only the editor's own tools and two of the panel.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back („Digitaltechnik“) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only visible way back after a correction |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icon is the owner's decision; also closes the panel |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Praktikabilität 1, `block`: after opening the first entry the panel shows three strips of ink, the line „Seiten 1, 2 3×“ and the upper edge of the reading at y 1268. „Stimmt so“, the other readings and „LaTeX bearbeiten“ are all below the edge. The student opens a question and sees no answer; every entry for several places costs an extra scroll. `edit` does scroll its buttons into view (y 1146), so opening should do the same.
- Praktikabilität 2, `edit`: the line „Seiten 1, 2 3×“ disappears while editing, and here the first strip is scrolled away too, so nothing says that „Übernehmen“ changes three places.
- Minimalismus: the ink of the first place is on screen twice, framed on the page (y 560 to 672) and again as the first strip in the entry (y 912 to 1000). Entries with one place already leave the strip out when the page shows the ink (`paragraph`). The duplicate is what pushes the decision out of view. Also the ε/ϵ pair, see 412x915.
- Gesamtwirkung, both themes: the open entry looks like a second page of handwriting cut off at the bottom, not like a question. The frame on the page touches the bullet dots at its left edge (line at x 82 to 83, dots from x 84), while the right side has 5 px of air.

### latex-panel, 1280x800
Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 without open readings, 6 in full screen), budget 12; same set as in portrait.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Owner's decision |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: only the ε/ϵ pair. The first ink strip is redundant here as well, but it still fits.
- Gesamtwirkung hell: two cosmetic points. In `paragraph` the open entry turns grey under the mouse, although it is already open; on the light paper it then looks like a disabled field, and the tinted sentence inside it loses its contrast to the ground. The frame on the page also touches the bullet dots (line at x 79 to 80, dots from x 82).
- Gesamtwirkung dunkel: only the frame at the dots; the mouse tone stays quiet there.
- Praktikabilität: ink, reading, both other readings and all buttons of the entry with three places are in view at once. The entry ends at y 785 of 800, so it has no reserve. One small point: `edit` drops „Seiten 1, 2 3×“; the three strips still hint at it.
- I cannot tell from the pictures what the tinted part of the sentence in `paragraph` („einen DEA, dessen Zustände Teilmengen von Q sind.“) stands for. It is faint in the dark theme.

### latex-panel, r1
Zu viel auf dem Bildschirm? Nein: 11 controls at rest (10 without open readings, 6 in full screen), budget 12; the page keeps its full width beside the panel.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.main | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.marker | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| insert.sheet (+) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.typeset (Σ) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Owner's decision |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.check | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| typeset.fullscreen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Minimalismus: only the ε/ϵ pair.
- Gesamtwirkung, both themes: the page leads, the panel is quiet, and the same accent frame ties the ink on the page to its entry; keep that. Cosmetic: the frame leaves 1 px to the bullet dots on the left, and to the ink on the left in `paragraph`, but 5 px on the right.
- Praktikabilität: the whole entry with three places and the next three entries fit without scrolling; targets are 48 px. One small point: `edit` drops „Seiten 1, 2 3×“.
- Idea, not scored: the current reading is centred and the other readings are aligned left, so comparing „3“ with „ε“ needs a jump of about 240 px.

## Five most important changes

1. **Open entry on 800x1280 (`block`)**: scroll the entry on opening so that the reading, „Stimmt so“ and the other readings are visible, as `edit` already does. Leave out the strip of the place the page is showing (also on 1280x800 and r1), as entries with one place already do.
2. **Line „3 Lesarten korrigiert.“ on 412x915**: put a „Rückgängig“ into the line, because the sheet covers the undo of the bar and the list goes on by itself.
3. **„Stimmt so“ on 412x915**: let the list scroll so that the decision of each next entry lands at the same height in the lower part of the screen, so the thumb can stay where it is.
4. **`edit` on all viewports**: keep the line „Seiten 1, 2 3×“ above the field, so it is clear that „Übernehmen“ changes three places.
5. **Frame around the ink on the page (800x1280, 1280x800, r1)**: give it the same padding of about 8 px on all sides, so it no longer touches the bullet dots; and drop the grey mouse tone on the entry that is already open (1280x800).

## Recheck

Rubric ea3574be2877. Anchors: none. Seen again: all 16 pictures in `P2` (`latex-panel-block` and `latex-panel-edit`, four sizes, light and dark) and their metrics rows: no console errors, no overflow, smallest type 14 px, targets 48 px on touch and 40 px at 1280x800, `caps` empty, controls at rest unchanged (2 / 11 / 11 / 11). `pageShare` is still null. The other states count as I saw them the first time.

| Viewport | Zu viel auf dem Bildschirm? | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität |
| --- | --- | --- | --- | --- | --- |
| 412x915 | Nein (2, budget 8) | 9 | 9 | 9 | 8 |
| 800x1280 | Nein (11, budget 12) | 9 (was 8) | 9 (was 8) | 9 (was 8) | 8 |
| 1280x800 | Nein (11, budget 12) | 9 | 9 (was 8) | 9 | 8 (was 9) |
| r1 | Nein (11, budget 12) | 9 | 9 | 9 | 8 (was 9) |

Caps: none on any viewport.

### What the fix solved

- Finding 1, mostly: on 800x1280 the reading, „Stimmt so“ and both other readings are in view when the entry opens. The ink the page already frames is no longer shown a second time.
- Finding 4, solved: „Seiten 1, 2 3×“ stays above the field in `edit` on all four sizes, and on 800x1280 the whole entry is in view while editing.
- Finding 5, solved for the frame: 6 to 8 px of air on every side, and the bullet dots are free.

### What I changed in the scores and why

- **800x1280, Minimalismus 8 to 9:** the duplicate sample is gone. The ε/ϵ pair is the one finding left.
- **800x1280, Gesamtwirkung 8 to 9 (hell and dunkel):** the entry reads as a question again and the frame is clean. One cosmetic point is left: the screen edge cuts off the bottom of „LaTeX bearbeiten“ and the end of the entry.
- **1280x800, Gesamtwirkung hell 8 to 9:** the frame no longer touches the dots. The grey mouse tone on the entry that is already open (`paragraph`) is the one cosmetic point left.
- **1280x800 and r1, Praktikabilität 9 to 8:** the fix brought a new finding, the size of the samples (next section). It is not cosmetic, so 9 does not hold.

### New through the fix: the samples are too small to check a sign

The 64 px limit applies to the whole block, so the more lines a block has, the smaller its writing gets. In the sample with four lines the small letters are now about 5 px high; on r1 they were about 8 px before, on the phone about 6 px. The small letters of the 14 px labels next to them are about 7 px high. A block with more lines would shrink further.

The sample is there to tell a „3“ from an „ε“, and one tap changes all three places. On the larger sizes two of the three places can now be seen only at this size. 1280x800 and r1 did not need the saving: the full entry fitted before, and now it ends at y 623 of 800 and y 583 of 1080 with free room below.

A smaller point: beside the page, „3×“ now stands under two samples, and nothing says that the third place is the one framed on the page.

### What still keeps a score below 9

1. **Praktikabilität, all four viewports:** the size of the samples. Keep the writing at one readable size (small letters about 8 px) and cut the sample to the line with the doubtful sign, instead of shrinking the whole block to 64 px. That stays low and is readable.
2. **Praktikabilität, 800x1280:** opening an entry still does not scroll it. With two other readings the last row is cut at the edge; one more reading of 49 px would push it out completely. Scroll the entry into view on opening, as `edit` does.
3. **Praktikabilität, 412x915, not worked on:** no visible way back after „3 Lesarten korrigiert.“ while the sheet covers the undo of the bar; „Stimmt so“ above the thumb zone and at changing heights (now y 445, then y 403); `model-command` sends a phone to „im Terminal“ without naming the computer. Point 1 alone does not lift this viewport to 9.
