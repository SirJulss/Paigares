# UI review: trash
Purpose: bring a page, lecture or course back, or delete it for good; rare and quiet. Main task: Wiederherstellen in one tap. About 14 of 56 shots viewed (all 7 states at 412x915 light, ready, confirm, row-menu at 1280x800 dark, ready at 800x1280 dark).

## Works well
A calm list: title, count line, one framed list with 72 dp rows. Name, then the course and purge day in muted text; Wiederherstellen as a teal text button, the destructive action hidden in the row ⋮ and red. The dialog names the item and puts the danger button first on a phone, Abbrechen lowest. Empty and error states are a heading and a sentence on the ground, with no illustration. The skeleton has the ready layout (trash-loading-412x915-paigares-light).

## Must fix
None.

## Should fix (all cosmetic)
1. The header ⋮ sits beside the title with a gap to the right edge (trash-ready-412x915-paigares-light); the menu then opens over the count line (trash-menu-412x915-paigares-light). Deliberate per spec; tolerable.
2. At 412 the actions take their own line, so each row is 3 lines (about 110 px) and carries an empty left half under the meta (trash-ready-412x915-paigares-light). With 20 items the list is long; spec rule for a narrow list.
3. At 800x1280 and 1280x800 the list is one narrow column near the top and the rest of the screen is empty (trash-ready-800x1280-paigares-dark); normal for a rare list screen.
4. The row ⋮ menu is one red row; it works as isolation of the danger, but the popup looks heavy for one entry (trash-row-menu-412x915-paigares-light).
5. The restore toast and the empty-trash dialog have no shot, so their look is unjudged.

## Nice to have
7. A page row would show the course only in the meta line; a small kind label (Seite, Vorlesung, Kurs) in the name is already used ("Seite 4, Vorlesung 3").

States seen: ready, empty, loading, error, menu, row-menu, confirm. Missing: page row, course row, restore toast, empty-trash dialog, failed purge.
Open: 0 defects, 4 cosmetic (items 1-4; 5 is a shot gap).
