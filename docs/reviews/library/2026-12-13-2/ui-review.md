# UI review: Bibliothek, loop 1 of the fresh round (13 December 2026)

Without UXKIN (its tools were unreachable); the review rests on the shots and platform conventions.

## Review
- Hierarchy: title 26 px, row name 16 px medium, meta 14 px muted; the name leads in light and dark.
- Layout: one left edge for title, count line, frame and form; 776 px centred column at 1280, 24 px gutter at 800, 16 px on the phone. The create form fills the frame's inner width, and its layout is the same at the first start and from the menu.
- Phone: the course list now ends at the page foot, with its first row at about 43 % of the height and a free band under the title of about 330 px. The empty, error and create states keep their message at the top and their action at the foot. This follows the spec's thumb-reach decision.
- Consistency: same frame, hairlines and radii as the sister screens; one accent for primary buttons and links.
- States: ready, empty, creating (first start, from the menu, keyboard open), menu, loading and error are present in light and dark, German and English.
- Generic-AI look: none.

## Findings
1. Loading on the phone moves the list: the skeleton frame (3 rows, bottom aligned) is about 300 px shorter than the loaded list, so the frame's top edge and the count line jump upward on arrival. Same as ux-audit.md, finding 1. Not cosmetic.
