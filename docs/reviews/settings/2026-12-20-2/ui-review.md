# UI review: settings

Purpose: set theme, language and writing tools; the one thing: change the stored pen and highlighter. User: a student a few times per semester. Seen: shots at R1, 1280, 800, 412, light and dark.

## Must fix
1. DEFECT: the width slider's unfilled track is about 2.1:1 in light. `settings-pen-r1-paigares-light.png`. Fix: use the strong border colour for the track.

## Should fix
2. COSMETIC: in the open editor the colour dots sit at the left and leave a wide empty space before Breite; with the Textmarker it is more than half of the column. `settings-marker-r1-paigares-dark.png`. Fix: spread the dots over the column, or make Breite narrower.
3. COSMETIC: the summary "Füller, Tinte" tells less than the Textmarker's "Gelb"; no width. `settings-pen-r1-paigares-light.png`.
4. COSMETIC: group heading "Stift und Textmarker" in label style sits between a section heading and rows that name the same things; the hierarchy has four levels for little content. `settings-ready-r1`.
5. COSMETIC: on 412 px the two switch rows under Gesten are 8 px apart and both wrap; the block is dense next to the roomy rows above. `settings-ready-412x915-paigares-light.png`.

## Nice to have
6. COSMETIC: no stroke preview next to Breite or Farbe; the row's icon and dot are the only sample.
7. COSMETIC: the closed rows look like list items with a faint card edge; the chevron is the only sign that they unfold, which suits the spec but is easy to miss in light. `settings-ready-412x915-paigares-light.png`.

## What works
One column, 8 dp rhythm, the four type sizes as specified, dark theme consistent, error state is plain with one button (`settings-error-1280x800-paigares-light.png`), no overflow, targets 48 px. The Stiftart control with icons reads well in `settings-pen-800x1280-paigares-light.png`.

Counts: defects 1, cosmetic 6.
