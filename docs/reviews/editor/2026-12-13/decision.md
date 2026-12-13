# Decision: Editor, round of 13 December 2026

The round ended blocked after three loops (`summary.md`). Loop 3 counted 9/8/8/8 (Minimalismus, Gesamtwirkung hell, Gesamtwirkung dunkel, Praktikabilität) at every viewport, against the bar of 9.

**The owner decided on 13 December 2026: rework, then a fresh round** (skill schoenheit, step 9).

1. Fix the four defects the rounds found, each with a test that fails first:
   - changing a pen's colour or type fails in the demo build and shows an error toast;
   - Rückgängig in the toast after moving a course to the trash does not bring the course back;
   - Esc in the course rename saves the name instead of cancelling;
   - Ctrl+Z inside the paper popover does nothing.
2. Fix the findings the polish loops could not reach because they lay outside the loops' paths: the page sits flush left at expanded widths, the dark highlighter is a muddy olive, the Lasso and Ansicht icons are unclear, dates use the slashed zero, the empty library on the phone leaves a large gap, and loading states are missing from the shots.
3. Then one fresh round with new raters in `docs/reviews/<id>/2026-12-13-2/`. A screen that stays below 9 only because of cosmetic findings goes into Test 1 with a written exception, and its open findings become issues. Anything else goes back to the owner.
