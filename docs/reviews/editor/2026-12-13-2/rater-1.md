Rubric ea3574be2877
Anchors: none

General notes, all viewports:
- `metrics.json` has no console errors, overflow 0 and no text under 12 px (smallest is 12 px, the shortcut hint "G" and the tooltip "Strg+Z" at 1280x800). It has no caps.
- `metrics.json` gives action ids only. It has no labels, no frequencies, no contrast results and no step counts. So I could not check the Schritte cap or the contrast gate from the data. The frequencies below come from what Paigares is for (writing is M, navigation is L).
- All 12 states are captured, light and dark: ready, blank, redo, pen, eraser, selection, view, more, pages, toast, endless and error. At 412x915, "view" and "more" are the same image because the phone has no Ansicht button.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 when Wiederholen is available), budget 8. All of them are M or L. Lasso, Seitenübersicht and zoom sit behind ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.80, smallest target 48, every bar control is in the bottom bar)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller, black dot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker, yellow dot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Q6: the menu already has 7 entries of mixed kinds (Lasso, view, input mode, two trash entries, settings). Q7: Lasso, an M tool on the pen, sits between Papierkorb and Einstellungen. |

- The ⋮ row "Seitenbreite" puts a label between zoom-out and zoom-in icons. A newcomer cannot tell whether the label is a button that fits the page to its width, or whether the row only shows the current zoom. This affects use.
- "Seite in den Papierkorb" and "Vorlesung in den Papierkorb" sit next to each other with near-identical icons. One mis-tap moves a whole lecture to the trash, which the undo toast softens. "Vorlesung in den Papierkorb" is an R action on the writing screen.
- In the selection bar, the third icon (a page with an arrow) gives no hint of what it does: export, move to another page, or convert. That is a finding in itself. The bar has 5 controls including the lasso chip, within the limit of 6.
- "Einstellungen…" has an ellipsis, but it navigates; it does not open a dialog. Cosmetic.
- Seitenübersicht is a full-screen sheet with its close button at the top right, out of thumb reach. It is a W action, so this is acceptable.
- What must survive later changes: the bottom bar keeps every M action within thumb reach; the error state is calm, says the notes are safe and offers one action ("Erneut versuchen"); the blank state needs no hint text.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12. Still, view.menu ("Ansicht") holds only two entries and costs a bar slot that the phone layout does without.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.956 ≥ 0.88, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back ("Theoretische Informatik") | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 (Füller, black) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 (Marker, yellow) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 (Füller, blue) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 (Bleistift, red) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.menu (Ansicht) | Nein | Ja | Nein | Nein | Ja | Nein | Ja | Nein | Q1/Q8: only Seitenübersicht and Seitenbreite, both W or L. Q2: the phone already keeps both in ⋮. Q3: the icon, a page with a magnifier, does not say "view". Q4: it sits apart from the tools, next to ⋮. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- view.menu is a bar button for two entries, and its icon is not guessable. Folding it into ⋮ would match the phone and take the bar to 9.
- The Seitenbreite row in the Ansicht menu has the same ambiguity as on the phone: a label between − and +.
- The third icon in the selection bar (a page with an arrow) is unclear, as on the phone. The bar has 4 controls.
- The toast "Seite 1 liegt im Papierkorb. Rückgängig" appears at the top, on top of the handwriting and next to the page indicator. On the phone it appears at the bottom. Two positions for the same message across viewports. Cosmetic.
- Light and dark: the eye goes to the page first. The bar is quiet, with equal gaps and one 16 px size. The dark highlighter band is the decided opaque tone. The selection glow in dark is strong but has a job.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12. Same controls as 800x1280, with the same doubt about view.menu.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 ≥ 0.90; smallest target 40, which passes for a mouse)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.menu (Ansicht) | Nein | Ja | Nein | Nein | Ja | Nein | Ja | Nein | Two entries only; icon not guessable; the phone has no such button. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `smallestTarget` is 40 here, while it is 48 at 800x1280 and r1. That passes for a mouse only. If 1280x800 stands for a landscape tablet or a convertible used with the pen, it fails 48 dp. Borderline.
- In the Ansicht menu, the shortcut hint "G" and the tooltip "Strg+Z" use 12 px. That is the allowed minimum and adds a third type size (12, 14, 16) in the redo state.
- The Seitenbreite row and the unclear selection icon: same as above.
- The toast covers the formula at the top of the page; same as 800x1280.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), budget 12.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (page share 0.948 ≥ 0.90, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| pen.4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.eraser | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| tool.lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.undo | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| edit.redo (only when available) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| view.menu (Ansicht) | Nein | Ja | Nein | Nein | Ja | Nein | Ja | Nein | Two entries; at 1920 px it sits about 1,250 px from the tools it belongs with. |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- At Seitenbreite, the page fills all 1,888 px. The handwriting is shown at about 2.5 times its tablet size, and only about 40 % of a page fits on screen. On the desktop the student mostly reads and fixes things, so this costs scrolling. It is a desktop layout scaled up, not one made for the desktop. This affects use.
- The tool group sits at the left edge next to "Theoretische Informatik", followed by a strip of about 1,250 px with nothing in it before Ansicht and ⋮. The bar loses its relation to the page and looks unbalanced in the first three seconds, in light and dark alike.
- Seitenübersicht: the sheet is 480 px wide with three small thumbnails in a row, and "Leere Seite" (add a page) is the only tile in its row. It works, but it is narrow for the screen size. Cosmetic.
- The Seitenbreite row and the unclear selection icon: same as above.

## Five most important changes
1. view.menu (Ansicht): remove it from the bar on 800x1280, 1280x800 and r1, and put Seitenübersicht and zoom into ⋮ as the phone already does. This saves a slot, removes an unguessable icon and makes the viewports consistent.
2. The "Seitenbreite" row in ⋮ and Ansicht: make it clear on all viewports. Either give a labelled fit button plus separate −/+ buttons with tooltips, or use two clear entries ("Ganze Seite", "Seitenbreite").
3. The selection bar's third icon (a page with an arrow): replace it with an icon that says what it does, and give every selection icon a tooltip or long-press label, on all viewports.
4. "Vorlesung in den Papierkorb" in ⋮: move it out of the editor to the course or Bibliothek row (an R action). This keeps it away from "Seite in den Papierkorb" on all viewports.
5. The r1 layout: open wide landscape screens at "Ganze Seite" (or a capped page width) instead of Seitenbreite, and centre the tool group over the page instead of pinning it to the left edge. At 1280x800, raise the targets to 48 px when the pointer is coarse.
