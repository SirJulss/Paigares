Rubric ea3574be2877
Anchors: none

Basis: every state × viewport × theme in `/tmp/claude-0/s/148651424614/scratchpad/fresh/course/loop-3/shots/` (ready, thumbs-pending, lecture-blank, long, menu, rename, rename-invalid, paper, empty, loading, error) and `metrics.json`. `consoleErrors` is empty in all 88 shots, overflow 0, smallest font 14 px. Type sizes 14/16/20/23 (phone) or 14/16/20/26, weights 400/500/600. No caps apply.

Frequencies, as I read them: `nav.back` L, `lecture.start` ("Mitschreiben") L, `more.open` (⋮) is a menu (its entries Umbenennen, Papier…, Kurs in den Papierkorb are W/R and are correctly hidden in it).

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (`nav.back`, `lecture.start`, `more.open`); 4 while renaming, 1 while loading, 2 in the error state. Well under the compact budget of 8, and only L actions plus one menu.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full-width bottom bar, inside thumb reach |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 3 W/R entries, well under the context limit of 6 |
| Name des Kurses (rename field, rename state only) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Q7: the two-line selected title fills the whole header and makes it taller |

- The newest lecture ("Vorlesung 8, 3 Seiten") shows tiles "Seite 2" and "Seite 3" only. Seite 1 has no tile and nothing hints that it exists. On 800x1280 and wider all three show. A newcomer cannot tell where page 1 went (affects use, questions 3 and 7 for the content).
- Rename state: the field wraps "Theoretische Informatik" onto two lines with a full selection highlight, so the header grows and the meta line moves down. That is a layout shift (consistency).
- Loading skeleton: after "Vorlesung 8" the second row starts at about y=467, but in the ready state it starts at about y=506 behind a divider that the skeleton lacks. The content jumps when it arrives.
- "Papier…" popover: about 24 px margin on the left and about 5 px on the right. It does not share the 16 px page edge used by the tiles and the Mitschreiben bar (cosmetic).
- Must survive: Mitschreiben as the only bottom action, and the header scrolling away so the tiles get the screen (lecture-blank shot).

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest; Mitschreiben, ⋮ and Zurück in one header row.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Top right works for pen and both hands on a tablet |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Single line, error "Gib dem Kurs einen Namen." sits where the meta line was |

- Loading skeleton does not match the ready layout: no divider, and the rows are spaced differently, so the content shifts on load (the one cosmetic finding).
- The sticky header cuts the date line "06.12.2026, 3 Seiten" in half while scrolling (lecture-blank shot). That is normal scroll clipping and not scored.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Menu right-aligned to the 1028 px content edge |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Loading skeleton vs ready layout mismatch, as above (cosmetic).
- Rename state replaces the meta line with "Enter speichert, Esc bricht ab.". That is a hint nobody reads after day one, but it shows only while renaming, so it is not scored. Smallest target 40 px meets the mouse threshold.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (`nav.back`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (`lecture.start`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (`more.open`) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The loading skeleton draws a first row of 5 page tiles, but Vorlesung 8 has 3 pages. That is the most visible skeleton-to-content shift (cosmetic).
- The 5-column grid keeps the header edges (Zurück at 374, ⋮ at 1534, grid 406 to 1550). Dark paper and the dark highlighter bands follow the owner's decision and are not scored.

### Five most important changes
1. Newest-lecture page tiles on 412x915: show Seite 1 as well, or show a "+1" or "Alle Seiten" cue, so a 3-page lecture no longer starts at "Seite 2" without explanation. Phone only.
2. Loading skeleton: draw the newest lecture with its real page count (or a single row) and the divider, and use the ready-state row offsets, so content does not jump when it loads. All viewports, most visible on r1 and 1280x800.
3. Rename field on 412x915: keep the "Name des Kurses" field on one line (horizontal scroll inside the field) so the header height does not change while renaming.
4. "Papier…" popover on 412x915: give it the 16 px page edge on both sides, the same as the Mitschreiben bar.
5. Rename hint "Enter speichert, Esc bricht ab." on 1280x800 and r1: drop it, or put it in the field's tooltip; Enter and Esc are what anyone expects, and the check mark already shows how to save.
