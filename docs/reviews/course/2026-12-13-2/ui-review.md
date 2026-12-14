# UI review, Kurs, loop 3 (ui-design-review:ui-review, without UXKIN; it was unreachable)

Looked at: ready (light and dark, four sizes), menu, paper popover, rename, rename invalid, thumbs pending, blank lecture, long course (14 lectures), empty, loading, error, German and English.

## What was checked
- Hierarchy: the H1 is the largest text; the newest lecture's caption (H3 size) sits a step above the tile titles; the rule under the newest row separates "now" from "earlier". Mitschreiben is the single accent.
- Layout and spacing: the same sheet size in the newest row and the tiles; titles of a row line up (stack edges never touch the title); gutters 16, 24, 32 as the tokens say.
- Consistency: same header shape in ready, error, loading; error and loading keep the chevron at the same x.
- Copy: German with "du", no middle dots; English sentence case; both read cleanly (copy-check.md).
- States: ready, pending thumbnails, blank sheets (grid paper, not "empty" text), loading skeleton, error, empty, rename, invalid name, menu, paper. All captured, none cut.
- Touch and mobile: 48 px targets on touch, foot button in thumb reach, popover above the foot bar, nothing overflowing at 360 px.
- Platform conventions: back chevron, overflow menu, paper-thumbnail grid as in note apps.

## Findings
1. The "Seite" labels repeat the page count of the caption above them (cosmetic, copy-check.md finding 1).
2. The empty H1 during loading and an invalid empty rename (cosmetic, accessibility-review.md).
Nothing else a user would notice. Not findings: the toast carries a close X (shared component, undo stays reachable); the 1280 px layout leaves wide margins left and right by the page cap (intended: `--page-max`); on the phone page 1 of a 3-page newest lecture has no sheet in the row (spec: last pages).
