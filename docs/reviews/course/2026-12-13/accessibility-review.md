# accessibility-review: Kurs, loop 3 (uncalibrated)
Target: WCAG 2.2 AA, AAA target size on touch and pen (.ux-profile.md). Method: axe-core 4.14 (wcag2a, 2aa, 21aa, 22aa, best-practice) on ready, menu, rename, paper, empty, error at 412x915 and 1280x800, light and dark (axe.txt); e2e axe check exists for the library only; keyboard probes; metrics.json.

Result of axe: no serious or critical findings in 24 states. Moderate: `page-has-heading-one` in rename (both widths, both themes); `region` for the open menu (`.floating`).

Compliant: contrast gate (themes check unchanged); focus visible; Tab order Zurück, Mitschreiben, Mehr, rows (AC6); 48 px targets at 412 and 800 except the rename field; 40 px with a mouse; meaning never by colour alone (the trash entry has icon and text); headings: H1 present in ready, empty, error; reduced motion respected in the shots; error state has a heading and focusable recovery buttons; rename field has a label ("Name des Kurses"), `aria-describedby` to the hint and `aria-invalid` on error.

Findings
1. Target size: rename textarea 32 px high at 800, 1280, R1 (needs 48 touch, 40 mouse); WCAG 2.5.8 and the profile's AAA target.
2. While renaming, the page has no reachable heading: the H1 stays only as hidden sizing text, so axe reports `page-has-heading-one` and a screen reader finds no title for the page until the edit ends.
3. Escape does not cancel the rename: it saves the draft (blur on unmount). A keyboard user who presses Esc to back out changes the course's name without a confirmation; Ctrl+Z is the only way back, and the spec promises Esc restores (WCAG 3.3.4 reversibility holds only through undo).
4. Ctrl+Z inside the Paper popover does nothing, so a keyboard user who stays in the radio group cannot undo a paper change (AC4).
5. Cosmetic: the open ⋮ menu is outside a landmark (axe `region`, moderate).
