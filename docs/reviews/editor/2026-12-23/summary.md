# Beauty round: Editor (`editor`), 23 December 2026

- Screen: `editor` (spec `docs/screens/editor.md`)
- Date: 23 December 2026
- Change note: "+" and Reinschrift in the bar, slides under the ink, the zoom row in ⋮, menus that stay in the window
- Loops: 3
- Tier: frequent screen, bar 9 (ADR-0036)
- Rubric hash: ea3574be2877
- Anchors: none (uncalibrated)
- Viewports: 412x915, 800x1280, 1280x800, R1 landscape; light and dark
- Raters: two raters in fresh contexts per loop; no third rater, no two scores differ by more than 2

Result: pass (uncalibrated; written exception under the owner's decision of 20 December 2026 after three loops, see [decision.md](decision.md): no cap, no "zu viel", only cosmetic findings, which become issues)

## Scores of loop 3

The score that counts is the lower of the two raters. Order: Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität.

| Viewport | Rater 1 | Rater 2 | Counts | Zu viel? |
| --- | --- | --- | --- | --- |
| 412x915 | 9/9/8/9 | 9/8/8/8 | 9/8/8/8 | Nein |
| 800x1280 | 9/9/8/9 | 9/9/8/8 | 9/9/8/8 | Nein |
| 1280x800 | 9/9/8/9 | 9/8/8/8 | 9/8/8/8 | Nein |
| R1 landscape | 9/9/8/9 | 9/9/8/8 | 9/9/8/8 | Nein |

Caps: none.

## Loop history

| Loop | 412x915 | 800x1280 | 1280x800 | R1 landscape |
| --- | --- | --- | --- | --- |
| 1 | 9/8/8/8 | 8/8/8/7 | 8/8/8/8 | 8/8/8/8 |
| 2 | 9/8/8/8 | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 |
| 3 | 9/8/8/8 | 9/9/8/8 | 9/8/8/8 | 9/9/8/8 |

## What changed in the loops

- Loop 1 to 2: one row for the zoom, "+" opens the file dialog directly, long course names on two lines, a crisp outline for the selection.
- Loop 2 to 3: page and arrow keys, an icon for PDFs, the selection bar away from the handles, ink dots that read on slides.

## The points the last raters still name

1. A lecture with slides stays fully light in the dark theme (mean brightness 215 of 255 on R1, 39 without slides). The plan wants light slides; dimming the whole page is an idea for the owner.
2. The selection bar starts at a corner of the frame, close to a handle; on the phone it follows the selection sideways instead of standing in the middle.
3. "Interkulturelle Kommunikation" breaks into two lines in the bar although there is room.
4. Undo has full strength when there is nothing to undo.
5. The icon for moving a selection to another page is not understood without its tooltip.
6. "Seitenbreite" in ⋮ reads as a caption of the percentage.
7. In the eraser sheet on the phone, "Radierart" and "Größe" do not fill the width.
8. Uneven gaps between the tools at 1280x800; the grey outline around ink dots over slides in the dark theme.

The screenshots can be made again with `tools/beauty-shots` from the commit of this folder.
