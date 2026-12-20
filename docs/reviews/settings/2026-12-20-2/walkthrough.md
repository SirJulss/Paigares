# Walkthrough: settings

User group (assumed): a student who changes the stored pen or highlighter a few times per semester, on R1 or a phone. Version: build of 20 December 2026. Task: "Make my stored pen a ballpoint in red, 0.7 mm, and my highlighter pink."
How the user reaches Einstellungen is not in the material; step 1 starts there.

| Step | Right thing | Notice | Connect | Progress |
| --- | --- | --- | --- | --- |
| 1 Find "Schreiben" | yes | yes: section heading; on 1280x800 it is the third block, partly in view | yes | yes |
| 2 Open the Stift row | yes | yes: a row with icon, name, chevron | partly: the user may not link "Stift" here with the pen in the editor bar (the group heading is "Stift und Textmarker", no mention of the editor) | yes: it unfolds |
| 3 Choose Kugelschreiber | yes | yes: the segmented control with icons | yes | yes: summary changes to "Kugelschreiber, Tinte" |
| 4 Choose red | yes | yes | yes | yes: dot in the row changes; no "saved" sign |
| 5 Drag Breite to 0.7 mm | yes | yes: value shown | yes | yes |
| 6 Open the Textmarker row | yes | yes | yes | yes: the Stift row folds, which moves the page up |
| 7 Choose pink | yes | yes | yes | yes |
Passed 6 of 7 (all four questions); step 2 fails on connect. On 412 px step 1 needs one scroll (`settings-ready-412x915-paigares-light.png`), step 2 pushes the Textmarker row below the fold (`settings-pen-412x915-paigares-dark.png`).

## Findings
1. COSMETIC (mapping): the rows do not say they are the pens used in the editor. A hint such as "So schreibst du in der Vorlesung" under the group heading would link the two. Evidence: `settings-ready-r1-paigares-light.png`.
2. COSMETIC (feedback): no sign of saving; the user trusts the summary. Fix: none needed if the summary updates visibly; check it updates for width, which the summary does not show.
3. COSMETIC (mapping): the summary "Füller, Tinte" does not name the colour as a colour word and does not show the width, so the user cannot check step 5 from the closed row.
4. COSMETIC (feedback): the open row folds when the other opens (one at a time), so the page jumps by up to 300 px on 412 px.

## Acceptance criteria
1. A user links the Stift row to the editor's pen without help.
2. The closed row's summary shows type, colour and width.
3. Opening another row does not move the row the user just used out of view.
A test with real users should confirm.

Counts: defects 0, cosmetic 4.
