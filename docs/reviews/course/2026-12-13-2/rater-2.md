Rubric ea3574be2877
Anchors: none

Sources: the screenshots and `metrics.json` in /tmp/claude-0/s/148651424614/scratchpad/fresh/course/loop-1/shots/. I read /home/user/paigares-next/docs/screens/course.md to tell intended behaviour (stack edges on the newest row, slashed zero E7, sticky header from medium up) from defects. I looked at every state: ready, thumbs-pending, lecture-blank, long, menu, paper, rename, rename-invalid, empty, loading and error, in light and dark.

Common to all four viewports, from `metrics.json`: `consoleErrors` empty everywhere; `overflow` 0; `smallestFont` 14; `unregistered` empty; type sizes 14/16/26; weights 400/500/600; `contextControls` 0. Smallest target: 48 on 412x915, 800x1280 and r1 (touch), 40 on 1280x800 (shoot.mjs sets `touch: false` there, so 40 is the right bar). `metrics.json` has no frequencies. I took them from the spec's registry table: `nav.back`, `lecture.start` and `more.open` are L; Umbenennen, Papier… and Kurs in den Papierkorb are R and sit in the ⋮ menu. The sheets and lecture tiles are page content and do not count. Every state is captured: loading (static skeleton), error, empty with undo toast, thumbnail pending, blank page, rename, rename invalid, menu and paper popover.

### course, 412x915
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (‹, Mitschreiben, ⋮), 4 while renaming (plus the field "Name des Kurses"), well under the compact budget of 8. Only L actions at rest; the R actions are in ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Full width at the foot, in thumb reach |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds the three R actions; new rare actions can go in here too |
| Name des Kurses (rename state only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inline in the H1's box; the empty-name error replaces the meta line |

- Newest row (Vorlesung 8, "3 Seiten"): the phone shows only "Seite 2" and "Seite 3". Page 1 is implied only by the stack edges behind "Seite 2". The spec intends this, but a newcomer cannot tell how to open page 1 from here, and the stacked "Seite 2" sheet looks exactly like an older lecture tile one row below. This affects use: it is the reason for Praktikabilität 8.
- H1 "Theoretische Informatik" wraps to two lines at 26 px, the same size as on r1 (`typeSizes` is [14, 16, 26] on every viewport). The spec's narrow line asks for the H2 size on compact. The header takes about 110 px before the first sheet.
- In both themes the eye goes to the paper first. Mitschreiben is the only accent colour; dark sheets keep the ink and highlighter readable.
- Paper popover opens above the foot bar and leaves Mitschreiben and the meta line visible. Its 6 segments are within the context limit of 6.
- The header is not sticky on compact, by design (lecture-blank: ‹ and ⋮ scroll away). This is acceptable because ⋮ holds only R actions and the system back remains.

### course, 800x1280
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 while renaming), under the medium budget of 12. Only L actions at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Header, sticky; 48 px |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Three columns: the newest row shows Seite 1 to 3 completely, and the page sheets line up with the tiles below to the pixel. Name, meta line, captions and sheets share one left edge.
- The menu entry "Kurs in den Papierkorb" is red, although .ux-profile E1 says moving to the trash is not destructive. Cosmetic: a colour without a job.

### course, 1280x800
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 while renaming), under the expanded budget of 12. Only L actions at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- lecture-blank (scrolled): the sticky header ends about 8 px above the cut bottom edges of the newest row's sheets and their "Seite 1/2/3" labels. Under the H1 they read as three stray rules. Cosmetic.
- 40 px targets are fine here: this viewport is shot without touch.
- Only about 1.3 rows of lectures fit above the fold, and the newest row leaves the fourth column empty under Mitschreiben. The spec intends this and it has no effect on use.

### course, r1
Zu viel auf dem Bildschirm? Nein: 3 controls at rest (4 while renaming), under the expanded budget of 12. Only L actions at rest.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mitschreiben (lecture.start) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px on the convertible |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (rename state only) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Five columns, centred. The right edge of the last tile (Vorlesung 3) lines up with ⋮, and nothing sits flush left. The layout holds at 1920 px.
- Empty state: "Noch keine Vorlesung" with one sentence; the undo toast is centred at the bottom. Nothing extra.
- The same red trash entry as on the other viewports.

### Five most important changes
1. Newest row, leftmost stacked sheet: on 412x915 (and on any width where a lecture has more pages than columns), label it as the stack it is, for example "Seite 1–2" instead of "Seite 2". The student can then see where page 1 is, and the sheet no longer looks like an older lecture tile.
2. H1: on 412x915, set the course name to the H2 size the spec asks for, so "Theoretische Informatik" fits in one line or wraps less and the first sheets move up.
3. ⋮ menu entry "Kurs in den Papierkorb": on all viewports, take the red off and use the normal text colour, because E1 says moving to the trash is not destructive.
4. Sticky header: on 800x1280, 1280x800 and r1, leave more room under the controls (for example `--space-16` instead of `--space-8`), so the scrolled sheets' bottom edges and the "Seite" labels stop reading as stray rules under the H1.
5. Header meta line "8 Vorlesungen, Kariert 5 mm, A4": on all viewports, check whether the paper names need a permanent place. The sheets already show the pattern, and the setting changes a few times a semester behind Papier…. Low effect; do it only if the owner agrees.
