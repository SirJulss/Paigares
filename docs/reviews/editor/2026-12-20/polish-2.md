# Polish loop 2: editor bar and Einstellungen, 20 December 2026

Round 2 of the bar of 19 December 2026 (PR #79), both raters alike: Minimalismus 9, Gesamtwirkung 8/8 and Praktikabilität 8 on 412×915, 800×1280 and 1280×800; on R1 (1920×1080) Gesamtwirkung 7/7. The editor's bar is 9. Einstellungen (bar 8) passed with 8. The raters' reports are `rater-1.md` and `rater-2.md` in this folder and in `docs/reviews/settings/2026-12-20-2/`. This loop fixes the findings below and nothing else.

## The paper grid of a blank lecture: a product defect

The 7s on R1 came from the blank lecture: the grid showed tiles drawn at two scales, with seams and line weights that jumped (R1 light and dark, 800×1280 light).

**Cause.** Two things in the app, and a screenshot tool that caught them.

1. The editor set the layout before it fitted the page to the window (`Editor.svelte`: `applyLayout()`, then `live.fitWidth()`). The layout asks the tile layer for the tiles on screen at the engine's first zoom, 1, so the renderer first painted six tiles of a zoom nobody was meant to see. The fit then asked for twelve tiles at the fitted zoom (2.38 on R1).
2. The tile layer (`packages/ink/src/render/tiles.ts`) kept the tiles of the old scale until the screen was covered at the new one, as it should, but showed every new tile the moment its bitmap arrived. Until the last one came, sharp new tiles stood beside the old ones stretched 2.4 times: thin lines next to thick ones, edges that did not meet. Measured in Chromium with the worker renderer on a fast machine: two scales on screen for about 250 ms after the editor opened (probe of the stage's canvases over time; the six 1218 px tiles of zoom 1 next to the 512 px tiles of the fit). On a slower laptop, or with the main-thread renderer that paints in 8 ms idle slices, it lasts longer. It happens on every lecture's first screen and after every zoom, so it is not a tool artefact, although the tool made it visible: the state `editor-blank` was shot 150 ms after the first tile canvas appeared, inside that window.

**Fix in the ink engine** (`tiles.ts`), keeping the pen-path rules:

- The screen shows the tiles of one scale at a time (`#shown`). Tiles of a new zoom are made with `visibility: hidden` and shown together, in the `#request` that finds every tile on screen painted at least once; the old tiles are removed in the same step. If no tile of the shown scale is left (pruned by the byte budget, or the first tiles of a view), the new ones show at once.
- `covered()` answers false while the current scale is still hidden, so the live layer keeps a parked stroke until the tiles that contain it are visible, and the layer calls `onApplied` after the switch so the engine checks again.
- Scales compare by the six decimals of the tile keys (`#same`), which also fixes #28: after a zoom there and back that lands a rounding error away, the tiles found by their key were pruned as tiles of another scale and the page showed bare sheets.
- No new timer and no animation frame: the switch happens in `#request`, which runs from a received tile, a settle or the pen's lift. While the pen is down `#request` returns at once, so no element is added, hidden, shown or removed; canvases still take their bitmaps, as before.
- The stage says `data-tiles="ready"` once every tile on screen shows its wanted revision at the current zoom, and `painting` before; it is written only when it changes and never while the pen is down.

**Fix in the editor:** `live.fitWidth()` now comes before `applyLayout()`, so the first tiles asked for are the fitted ones and no screen of tiles is painted for nothing (the probe shows one scale, twelve tiles, `ready` after about 160 ms).

**Tool:** `tools/beauty-shots` waits for every `[data-tiles]` element to say `ready` before the state's settle time and the screenshot (README updated). A state whose tiles never get ready is reported as not captured.

**Tests:** four new cases in `packages/ink/src/render/tiles.test.ts` (new tiles hidden until the screen is painted, then shown and the old ones removed in one step with `data-tiles` following; the first tiles of a view never hidden; nothing added or removed while frozen and the switch at the lift; the zoom there and back of #28). Three of them fail on the base. In Playwright, `editor-bar-polish-2.spec.ts` records the distinct widths of the visible tile canvases in every animation frame from the click on Mitschreiben until `ready` on R1: never more than one.

## Editor

| # | Finding | What changed |
| --- | --- | --- |
| 2 | The active Radierer had a popover but no caret, and on a phone its popover was a 247 px card at the right where Stift and Textmarker open full-width sheets | The active Radierer shows the same caret, and its button is 48 px wide also with a mouse (`roomy`), so taking it moves nothing. On compact its popover is the same full-width sheet between the page's margins (`fill`). |
| 3 | The 12 px colour dot covered the lower half of the Textmarker's glyph and the Stift's nib | The dot is 8 px and sits beside the glyph's lower trailing corner, off the glyph, inside the button and below the caret. |
| 4 | ⋮ › Seitenbreite: 32 px zoom frames (28 with a mouse), a label that read as the row's name, and Strg+0 36 px in from the shortcut column | The zoom row is three framed buttons 8 px apart, each a full target (48 px on touch, 40 with a mouse): −, Seitenbreite (taking the rest of the row) and +. Each shows its shortcut as a tooltip on hover and focus, the icons also their names, so the shortcut column of the other rows ends on one edge. |
| 5 | Dark: popovers, sheets, ⋮ and the selection toolbar had an edge of 1.25:1 on the paper, fainter than the grid (1.31:1) | On a dark theme their edge is `border-strong` (at least 3:1 on the paper; the contrast gate keeps it at 3:1 on every surface), picked by the theme's colour scheme with `light-dark(var(--border), var(--border-strong))`; light themes keep the hairline. While there: `box-shadow: var(--shadow-2), var(--edge-highlight)` was invalid in every theme, because one of the two is `none`, so neither the light shadow nor the dark top highlight ever showed. The shadow and the highlight (on `::after`) are now two declarations for these surfaces. ConfirmDialog, PageOverview and the page indicator have the same invalid list and are left for a separate change. |
| 6 | Auf Seite verschieben…: the stacked boxes of `between-horizontal-start` were not understood | `file-symlink`, a page with an arrow into it. Its name shows on hover, on keyboard focus and on a 500 ms long press on touch (the spec's "Names on touch"); a test checks the long press on the selection toolbar of a phone: the tooltip shows the full name inside the screen and the lift opens nothing. |
| 7 | 7 inks at 51 px pitch, 5 highlighter colours at 78 px in the same width | The swatches are a grid of six shared columns and one of a target's width: the inks still span the column with the chosen ring on the labels' edge, and the highlighter colours take the first five columns, so both have the inks' pitch from the same left edge. Below seven full targets both use the pitch of one target (inks four and three, highlighter colours one row). The same component serves the popovers and Einstellungen. The selection's Farbe popover already had one pitch. |

## Einstellungen

| # | Finding | What changed |
| --- | --- | --- |
| 8 | The sub-heading "Stift und Textmarker" repeated the two row titles | Removed, with its skeleton line and the message `settings_pens`. |
| 8 | An open row named its colour twice (summary and Farbe) | While a row is open it shows its name without the summary; the editor names kind, colour and width. |
| 8 | Opening a row scrolled the title and Zurück off a phone's screen (and the title by 18 px at 1280×800) | The header stays at the top while the page scrolls (sticky, with a hairline once scrolled, as on Kurs), the opened row scrolls just into view below it (`scroll-padding-top`), and the scroll target is the whole row, so the row never goes under the header. |
| 8 | Stiftart spanned the card while the other segmented controls hugged their names | In Einstellungen Stiftart is as wide as its names, with the same 16 px inside each segment as the other segmented controls. The popover keeps the column width. |

## For the owner

- **R1 tool position** (rater 1, Q4 for Stift and Textmarker): on the 1920 px bar the tools sit at the far left (x 240 to 500) and ⋮ at the far right, so the pen travels up to about 1400 px from the right half of the page to change ink. The spec places the tools after the back control on every width, and this loop leaves it so. Centring the tool group on wide windows, or a second place for the writing tools, is the owner's decision.
- ⋮ on R1 shows no shortcuts because the window has a coarse pointer, although R1 has a keyboard (rater 1, cosmetic); not changed.
- Rückgängig is drawn the same with and without history (rater 1); not part of this loop.

## Checks

`pnpm run build`, `test`, `check`, `lint` and `i18n:check`, the behave audit (no count above the baseline), `packages/ink` tests, and the Playwright specs `editor*`, `settings` and `screens` in Chromium pass. New and changed tests: `packages/ink/src/render/tiles.test.ts` (four cases), `e2e/tests/editor-bar-polish-2.spec.ts` (grid on R1, Radierer sheet and caret, dot off the glyph, zoom targets on touch and with a mouse, one shortcut edge, dark edges, the light shadow, the move icon and its long press, one swatch pitch), four cases in `e2e/tests/settings.spec.ts` (header stays, colour named once, Stiftart width, swatch pitch); `editor-bar-polish.spec.ts`, `settings.spec.ts` and `screens.spec.ts` follow the changes. Check shots of `editor-blank-r1` light and dark show one even grid.
