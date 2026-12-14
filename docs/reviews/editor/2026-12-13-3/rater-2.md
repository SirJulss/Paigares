Rubric ea3574be2877
Anchors: none

Inputs read: all 11 states at 412x915, 800x1280, 1280x800 and R1 in light and dark (the ready, more, pen, selection, pages, toast, error, redo, eraser, blank and endless shots across the viewports), `metrics.json` (88 entries), and the frequencies in `packages/ui/src/actions/registry.ts` and `docs/screens/editor.md`. `metrics.json` has no labels, frequencies, contrast results or step counts per shot. I took frequencies from the registry and step counts from the caller's e2e summary. Console errors: none in any shot (`consoleErrors` is empty in all 88 entries). No overflow, no text under 12 px, page share 0.93 / 0.956 / 0.93 / 0.948.

### editor, 412x915
Zu viel auf dem Bildschirm? Nein: 6 controls at rest (7 with Wiederholen), under the budget of 8. Every one is M or L, and Lasso, Seitenübersicht and zoom sit in ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; the only way out; bottom left, in thumb reach |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; the colour dot names the ink |
| Stift 2 (Marker) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; marker icon with a yellow dot |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; also a two-finger tap |
| Wiederholen (only after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; its reserved slot avoids a shift but leaves a visible gap at rest (117 px against about 58 px between the other icons) |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | L; Q6: ⋮ already holds 9 entries (10 with Einfügen), so each new feature makes it longer |

- Thumb reach passes: all M actions (Stift 1, Stift 2, Radierer, Rückgängig) are in the 64 dp bottom bar. The selection toolbar docks above the bar.
- ⋮ menu, zoom row: the leading zoom-out icon is a button, but it sits in the column where every other row has a plain icon. A newcomer taps it expecting the row's action and zooms out. "Seitenbreite" also starts about 5 px further right than "Lasso" and "Seitenübersicht", so the label edge breaks. This affects use.
- Selection toolbar, "Auf Seite verschieben…" (file-input icon): a newcomer cannot guess it. The name only appears after a 500 ms long press. This affects use.
- Seitenübersicht is full screen with its close button (X) at the top right, out of thumb reach. This is acceptable for a W action, so it is not counted.
- Blank state: an empty grid with no hint. That is right for a canvas (.ux-profile exception).
- Error state: only Zurück and Erneut versuchen, with a clear heading. Good; keep it.
- Dark: calm, and the bar and page separate well. The highlighter band is dark by owner decision.

### editor, 800x1280
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen), under the budget of 12. Ansicht is gone, and all remaining controls are M or L.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ Theoretische Informatik | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; the course name gives orientation, in a fixed width |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L; the lasso-with-cursor icon is common in pen apps |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (only after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | L; Q6: the menu grows with every feature (9 entries now) |

- Zoom row in ⋮: same finding as on the phone (leading zoom-out button in the icon column, label edge offset).
- Selection toolbar: "Auf Seite verschieben…" icon cannot be guessed. Same finding.
- Toast ("Seite 1 liegt im Papierkorb. Rückgängig") sits at the top centre, over the ink just below the tools. That is where the pen travels most. It is short-lived and waits for pen-up, so it is cosmetic.
- Pen popover: anchored below Stift 1 and covers only part of the page. Seven inks in one row. Good.

### editor, 1280x800
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen), under 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none (40 px targets are allowed because this capture uses a mouse)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ Theoretische Informatik | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M; tooltip "Rückgängig Strg+Z" at 12 px, not under 12 |
| Wiederholen (only after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | L; Q6 as above |

- Zoom row in ⋮ (the same finding as at 412x915) and the "Auf Seite verschieben…" icon (also the same) both affect use.
- The ⋮ menu shows shortcuts ("G", "Strg+,") in a second, smaller size. That is useful on a desktop, and with 2 type sizes the menu stays within the limit.
- Seitenübersicht slide-over: three columns, the current page outlined, "Leere Seite" with a dashed edge. Calm.

### editor, r1
Zu viel auf dem Bildschirm? Nein: 9 controls at rest (10 with Wiederholen), under 12. All are M or L.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ Theoretische Informatik | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Stift 1 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 2 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 3 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Stift 4 | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Radierer | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Lasso | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Rückgängig | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | M |
| Wiederholen (only after Undo) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | L |
| Mehr (⋮) | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | L; about 1,300 px from the tool group; Q6 as above |

- The page opens at Seitenbreite across 1920 px. The handwriting appears about 2.5 times its size on the tablet, and only the top third of an A4 page fits. On the owner's main writing device, a student cannot see the previous lines while writing. That is a borderline Praktikabilität check, and in the first three seconds the page reads as blown up (Gesamtwirkung 8 in both themes).
- The tool group sits at the top left (Rückgängig at x≈560). With the pen on the right half of the page, the way to the tools is more than 1,300 px. ⋮ is alone at the far right edge with nothing between.
- Zoom row in ⋮ and the "Auf Seite verschieben…" icon: same findings as on the other viewports.
- Toast at the top centre over the ink (cosmetic, as at 800x1280).

## Five most important changes

1. Zoom row in ⋮ (Verkleinern, Seitenbreite, Vergrößern): put Verkleinern and Vergrößern together at the trailing edge as one − / + pair, give the row a plain leading icon (move-horizontal, the spec's icon for Seitenbreite), and align the label with the other entries. All viewports.
2. Selection toolbar, "Auf Seite verschieben…": swap the file-input icon for one a newcomer reads as "to another page", or show the short word "Verschieben" next to it where there is room (800x1280, 1280x800, R1). Keep the icon on the phone. All viewports.
3. Opening zoom on R1: open the page at a capped writing scale (about the tablet's handwriting size, page centred) instead of Seitenbreite across 1920 px. Keep Seitenbreite in ⋮. R1.
4. Toast on 800x1280, 1280x800 and R1: move it to the bottom centre (as on the phone) so it no longer covers ink just under the tools. Medium and expanded.
5. Reserved Wiederholen slot in the phone bar: keep the slot, but spread the six controls evenly at rest and place Wiederholen without a visible gap (for example by letting the gap between Rückgängig and ⋮ match the others until Undo). 412x915.
