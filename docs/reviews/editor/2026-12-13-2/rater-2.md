Rubric ea3574be2877
Anchors: none

Input notes: `metrics.json` lists controls by action id only, with no frequencies, contrast results or step counts. I took frequencies from the registry table in /home/user/paigares-next/docs/screens/editor.md. `consoleErrors` is empty, `overflow` is 0 and `unregistered` is empty in all 96 entries. The smallest font is 12 px (1280x800, redo and view and more), so nothing is under 12 px. No caps were passed, and I found none that apply.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen), against a budget of 8. Every control at rest is M or L: Zurück, Stift 1, Stift 2, Radierer, Rückgängig, (Wiederholen), Mehr. The selection bar has 5 controls, inside the context limit of 6.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 against 80 %, smallest target 48, no errors, no overflow)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mehr (⋮) | Ja | Ja | Nein | Ja | Ja | Ja | Nein | Ja | The menu holds a tool (Lasso), view entries (Seitenübersicht and three zoom steps), a setting and two trash actions, 9 rows. While Lasso is on, ⋮ shows as pressed (selection shots), and a newcomer will not see why. The menu grows with every later feature. |

- Selection toolbar (`sel.*`, 5 controls with the pressed Lasso): the selection sits in the upper half, so the bar follows the spec and sits below it, at about y 205 of 915. That is the top quarter, not the thumb's reach. These are L actions, so no cap, but the change named "thumb-side" does not reach the thumb here.
- Pen popover: "Farbe Tinte". The grey word "Tinte" next to the heading does not say whether it is a colour name, a palette or a state. In "0,5 mm" the zero is slashed, so the value reads like "Ø,5".
- Eraser popover: the heading "Radiert" over "Ganze Striche / Genau" reads as a past participle, not as a choice.
- Pens 3 and 4 have no route on compact (the bar shows Stift 1 and 2 only). That is acceptable because the phone is mostly for reading, but on the phone a colour change means editing a preset.
- States: the shots do not include `status.error` (the save-failure toast that stays), `status.warning` (ink on a trashed page) or `page.loading`. Blank and error are covered, and the error screen in dark is clean: heading, reassurance and one primary button.
- Toast at the bottom above the bar, with Rückgängig and ×: fine. Seitenübersicht is full screen with ×. The "Leere Seite" tile with its dashed edge does not show whether tapping it adds a page or scrolls to one (per spec it scrolls).

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), against a budget of 12. All are M or L. The selection bar has 4 controls.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.956 against 88 %, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | An eye means show/hide or preview. Today the menu holds Seitenübersicht and zoom, so a newcomer will not guess it. A tooltip does not help with pen or finger. |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht (eye icon): its meaning cannot be guessed (see the row above).
- Toast in the toast state: centred at the top over the page and partly covering the first line of the formula, next to "Seite 1 von 2". The phone puts it at the bottom. Reading the toast and the ink at the same spot is a minor collision.
- Pen popover: "Farbe Tinte" and the slashed zero in "0,5 mm", as on compact.
- The same states are missing (`status.error`, `status.warning`, `page.loading`).
- Layout holds: tools start at the same x in every state, Wiederholen takes its slot without moving the others, and the popovers anchor to their button. Dark keeps the hierarchy, and the highlighter is muted to olive without losing the ink.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), against a budget of 12. All are M or L. The course name is the label of Zurück, not a separate control.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.93 against 90 %, smallest target 40, which is valid only with a fine pointer)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹ Theoretische Informatik) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | The eye does not say zoom or page overview (shortcuts G, Strg+-, Strg+0, Strg+= only show inside the open menu). |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- `smallestTarget` is 40. That is fine for a mouse, but 1280x800 is also a convertible width, and acceptance criterion 7 requires 48 on touch. No shot shows this width with a coarse pointer, so the 48 dp check stays borderline.
- Ansicht (eye icon): its meaning cannot be guessed.
- Same missing states, and the same "Farbe Tinte" and slashed zero.
- The fixed-width course name keeps Stift 1 to 4 at one x. It has to survive later changes.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 10 controls at rest (11 with Wiederholen), against a budget of 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (page share 0.948 against 90 %, smallest target 48)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹ Theoretische Informatik) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Wiederholen (after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Ansicht (eye) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Same eye problem, now on the owner's main writing device with the pen. |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Ansicht (eye icon): its meaning cannot be guessed, and with the pen on R1 there is no hover tooltip.
- At Seitenbreite in landscape the A4 page spans about 1890 px, so one screen shows roughly a third of a page and the ink is drawn very large. That suits writing, but looking back across the page means a lot of scrolling. Ansicht › Verkleinern covers it, so this is borderline, not a failure.
- In the toast state, the dark toast in light theme sits at the top centre beside "Seite 1 von 2", over the paper's top margin.
- The Seitenübersicht slide-over (dark) dims the page and marks the current page with the accent edge. The "Leere Seite" tile is ambiguous, as on compact.
- Same missing states, and the same "Farbe Tinte" and slashed zero.

**Five most important changes**
1. Ansicht (medium, expanded, r1): replace the eye icon with one that says zoom or page layout, at least until view modes arrive in Test 3. Today it hides Seitenübersicht and zoom behind a symbol for show/hide.
2. Pen popover (all viewports): drop the slashed zero in the Breite value ("0,5 mm" reads as "Ø,5"), and rename or remove the grey "Tinte" next to Farbe. Rename the eraser heading "Radiert" so it reads as a choice.
3. Lasso (412x915): move it out of ⋮ into the compact bar (7 at rest, 8 with Wiederholen, still within budget 8). Then ⋮ no longer needs its pressed look to say "Lasso ist an", and the menu drops from 9 rows to 8.
4. Selection toolbar (412x915): anchor it to the bottom edge above the bar instead of under a selection in the upper half, so Farbe, Kopieren, Auf Seite verschieben… and Löschen are in thumb reach.
5. Shots (all viewports): capture `status.error` (save-failure toast), `status.warning` and `page.loading`, and capture 1280x800 with a coarse pointer to show 48 px targets. Without them, the Robustheit and Ziele checks stay unverified.
