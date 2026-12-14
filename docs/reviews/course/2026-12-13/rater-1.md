Rubric 7895750d2a4c
Anchors: none

Evidence I read: all 48 PNGs in `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/loop-3/shots` (each state at each viewport, both themes, with the light and dark pairs compared), `metrics.json`, the two hand-taken loading shots in `/tmp/claude-0/s/148651424614/scratchpad/rounds/course/loop-3/shots-extra` (412 and 1280, light only), `axe.txt`, `behave.txt`, `walk.txt`, and `docs/screens/course.md` for action frequencies.

Errors from `metrics.json`: none at any viewport (`consoleErrors` empty in all 48 shots). Overflow is 0 everywhere and the smallest font is 14. Axe shows only moderate findings: `region` on the ⋮ menu (.floating) and `page-has-heading-one` in course-rename, because the H1 is gone while the field is open.

Caps I apply at every viewport:
- **Robustheit, Praktikabilität ≤ 6.** beauty-shots did not capture course-loading. The hand-taken shots cover only 412 and 1280, light theme. Dark, 800x1280 and R1 are missing. I read the cap strictly.
- **Ziele, Praktikabilität ≤ 7 (800x1280, 1280x800, R1).** The rename field ("Name des Kurses") is 32 px high.
- **Functional failures in `walk.txt`** that I score as failed checks, not as caps:
  - AC5: after Rückgängig the library still has 6 rows, so the toast's undo does nothing.
  - AC3: Esc saves "Neuer Name", but the hint says "Esc bricht ab".
  - AC4: Ctrl+Z inside the Paper popover does nothing.

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open), all L; Umbenennen, Papier… and Kurs in den Papierkorb are R and sit in ⋮.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 5/10
Caps: Robustheit (loading not captured by the tool; dark loading missing) Praktikabilität ≤ 6. I score one lower for AC5, AC3 and AC4.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start (Mitschreiben, foot) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full width at the foot, in thumb reach |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only route to the three R actions |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px here. The frame starts 5 px under the top edge and 20 px from ‹, which is cramped |
| Rückgängig (toast, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Nein | Does not restore anything (AC5 for the course): a button that lies |
| Toast ✕ | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant if the toast times out. Could go |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Zurück (error) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | In a card at the top of the phone, while ‹ is gone from the header, the usual place for Back |

- Ready: the left edges do not line up. The list frame is at x 16, row text at 33, H1 and meta at 60.
- The header has 8 px above it but 16 px gutters at the sides, so the title is jammed against the top. It is worse in rename, where the frame sits at y 5.
- Every row carries two signals for the same affordance: a link-coloured title and a chevron (Minimalismus).
- The meta line "8 Vorlesungen" repeats a count that the list shows directly below it (Minimalismus).
- The slashed zeros in the dates ("06.12.2026", "01.11.2026") add grain to every meta line. This is cosmetic.
- Loading (shots-extra): Mitschreiben and ⋮ look fully live before the course has loaded. It is not clear what Mitschreiben does in that state.
- Error: the body says only that the notes are safe. The card frame around one sentence and two buttons is a frame with no job. There are 3 weights here (400/500/600), one more than in loop 2.
- Paper popover: the confirmation in the meta line stays visible, which is good and has to survive. The Muster segments have uneven widths, while Format has two equal halves.
- The dark theme is clean: teal titles hold up on the dark grey, and the primary button has dark text on light teal.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open), all L.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 5/10
Caps: Robustheit (no loading shot at this size) Praktikabilität ≤ 6. Ziele (rename textarea 32 px < 48) ≤ 7. I score one lower for AC5, AC3 and AC4.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start (Mitschreiben, header) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | Textarea 32 px, under 48 for touch and pen |
| Rückgängig (toast) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Nein | AC5: the undo does not work |
| Toast ✕ | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant with the timeout |
| Erneut versuchen / Zurück (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The header sits 8 px from the top edge (Mitschreiben at y 8) while the gutters are 24 px, so the spacing does not hold.
- H1 and meta start at x 68, row text at 41 and the frame at 24, giving three left edges in the first 80 px.
- On a tablet the rename hint "Tippe daneben, um zu speichern." is correct. Pressing Esc on a hardware keyboard saves the name instead of cancelling (AC3).
- The ⋮ menu has 3 entries and a red destructive item, and is anchored right. It is fine.
- Paper popover: it covers rows 8 to 6 and has no visible way to close it, apart from tapping outside.
- The light and dark themes are equal in quality.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open), all L.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 5/10
Caps: Robustheit (loading captured only by hand, light only) Praktikabilität ≤ 6. Ziele (rename textarea 32 px < 40) ≤ 7. I score one lower for AC5, AC3 and AC4.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px, mouse-grade. Borderline on a convertible held by hand |
| lecture.start (Mitschreiben) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px high (smallestTarget 40) |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 32 px, under 40 even for the mouse |
| Rückgängig (toast) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Nein | AC5 broken |
| Toast ✕ | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant |
| Erneut versuchen / Zurück (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The ready light shot shows row "Vorlesung 8" with a hover tint. The evidence is contaminated by the pointer position, and at a glance it reads as a selection.
- The edges do not line up: the frame is at x 252, ‹ at 264, row text at 269, H1 and meta at 292. The header is 12 px from the top.
- Error: the H1 sits at x 252, flush with the card, while the ready H1 is at 292. The title jumps between states.
- Rename: the frame grows to y 8 to 55 around a 32 px textarea, so the visible box promises more hit area than the field has.
- In the loading shot Mitschreiben is drawn as active over skeletons.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (nav.back, lecture.start, more.open), all L.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 5/10
Caps: Robustheit (no loading shot at R1) Praktikabilität ≤ 6. Ziele (rename textarea 32 px < 48) ≤ 7. I score one lower for AC5, AC3 and AC4.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| nav.back (‹) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| lecture.start (Mitschreiben) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| more.open (⋮) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 32 px textarea. The frame touches y 4 |
| Rückgängig (toast) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Nein | AC5 broken |
| Toast ✕ | Nein | Ja | Ja | Ja | Ja | Nein | Ja | Nein | Redundant |
| Erneut versuchen / Zurück (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The 776 px column centred in 1920 is calm and keeps the list readable. Keep it.
- The left edges are again not shared: frame at 572, ‹ at 584, rows at 589, H1 at 616. The header starts 8 px from the top.
- The empty space below the list is about 400 px. That is acceptable for a list of 8 rows.
- Missing states across the whole screen:
  - beauty-shots has no loading shot at any size.
  - Loading has no dark shot.
  - EN-US shows dates as "06/12/2026" (`walk.txt`), but the spec's English copy is "12/15/2026", so the dates are wrong for US readers.

## Five most important changes
1. **Rückgängig in the toast after "Kurs in den Papierkorb" (all viewports).** Make it restore the course: library rows back to 7, with an e2e assertion. A toast that promises undo and does nothing is the worst finding on the screen. It is one handler, and it fails AC5.
2. **Name des Kurses, the rename field (800x1280, 1280x800, R1; Esc on every viewport).**
   - Enlarge the textarea itself to the frame's height, at least 48 px (40 px with a mouse only). It is 32 px now.
   - Make Esc restore the old name instead of saving it (AC3).
   - Keep 4 px more above the frame so it does not touch the top edge.
3. **Paper popover (all viewports).** Route Ctrl+Z inside the popover to the course undo, so that Liniert returns to Kariert 5 mm (AC4).
4. **course-loading (all viewports, light and dark).** Add the state to beauty-shots. While loading, show Mitschreiben and ⋮ as disabled, or show nothing in their place, so they do not look live over skeletons.
5. **Header spacing (all viewports).**
   - Set the top padding to the side gutter (16 compact, 24 medium and expanded) instead of 8.
   - Put H1, meta and row text on one left edge, for example by moving ‹ into the gutter.
   - In the error state, keep the H1 on the same edge as in ready.
