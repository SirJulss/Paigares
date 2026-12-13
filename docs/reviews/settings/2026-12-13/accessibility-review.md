# accessibility-review: Einstellungen (settings), loop 3

Standard: WCAG 2.2 AA, AAA target size on touch and pen (profile).

## Automated
axe-core (`@axe-core/playwright`, tags wcag2a, wcag2aa, wcag21aa, wcag22aa) on the loop-3 build, `?mock=demo#/settings`: 412 x 915 touch and 1280 x 800 mouse, light and dark, each ready and with Stift 2 open. Result: 0 violations in all eight runs (script `../work/axe.mjs`). The repository's e2e axe tests cover only the library. The shots tool reports 0 console errors on 24 German and 24 English shots.

## Manual
| Criterion | Result |
| --- | --- |
| 1.4.3 text contrast | Pass by the theme gate and axe. |
| 1.4.11 non-text contrast | Pass. Pen dots carry a `--border-strong` ring; borders, selects, switches and the focus ring at or above 3:1. The dark Marker dot is a dark olive swatch (the highlighter value held at 4.5:1 for ink on the band); it is still bounded by the ring. |
| 1.4.1 colour | Pass. Pen colour also in words ("Marker, Gelb"); the select names the theme; the tone in use is stated by the selected segment. |
| 2.1.1 keyboard | Pass. All controls by Tab in reading order; arrows inside radio groups. |
| 2.4.3 focus order | Pass. Escape folds the open pen row and focus returns to the row (probe, keyboard and mouse opened). |
| 2.4.7 focus visible | Pass. Ring on all stops, including the restyled theme select. |
| 2.5.8 target size | Pass. 48 px on touch, 40 px with mouse. |
| 1.3.1 structure | Pass. One h1, h2 per section, h3 for Stifte and Gesten; pen rows are disclosures (`aria-expanded`, `aria-controls`); theme names are labels of their selects; samples are `aria-hidden`. |
| 4.1.3 status | Save error and page error are `role=alert`. The loading state announces nothing because nothing renders (F2). |
| 1.4.10 reflow | Pass. Single column at 412, overflow 0. |
| 2.3.3 motion | Nothing animated at rest. |

Findings: F2 (no loading state to announce).
