# ui-review: Kurs, fresh round, loop 1 (uncalibrated; without UXKIN, unreachable)

Looked at: ready (412, 800, 1280, R1; light and dark), long, blank, thumbs-pending, loading, error, empty, menu, rename, paper, German and English.

What was checked against the spec and the plan:
- Hierarchy: the course name, then one accent button, then the newest lecture as one unit (caption above, page label under each sheet), then older lectures as tiles with one title and one meta line. The ink is the only colour apart from Mitschreiben.
- Layout: one left edge for name, meta line, caption and sheets; equal columns 2, 3, 4 (5 from 1440 px); one sheet size for newest row and tiles; stack edges only on lectures with more pages. Foot bar on compact does not cover the last tile (page bottom padding).
- Consistency: sheets, radii and typography come from tokens; two radii at most; no shadows; dark theme uses paper-edge borders. The three non-ready states (loading surface, pending paper, blank with pattern) are visibly different.
- States: all states of the spec are captured at all four sizes in both themes; no console errors; no overflow.
- Mobile: Mitschreiben in thumb reach, menu and paper popover open under or above the controls and stay on screen.

Observed and not counted: at 1280 x 800 the page column is about 770 px wide in a 1280 px window and the sheets are about 150 px wide, with wide margins left and right. The spec fixes four columns there on purpose (a wider column would push the first tile row below the fold). It matches the spec and the plan, so it is not listed as a finding.

Findings:
1. Cosmetic: while renaming at 412, the focused name field's frame ends only a few pixels above the meta line, so the frame nearly touches "8 Vorlesungen, Kariert 5 mm, A4" (shot course-rename-412x915). Nothing moves and nothing is unreadable.
