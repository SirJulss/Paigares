# UX audit, Kurs, loop 3 (VectorLab skills; exceptions E1, E2, E3, E7, E8 of .ux-profile.md applied)

Working set: the Kurs screen as built (packages/ui, the course screen and its components), 88 shots, DOM probes at 360, 412, 800, 1280, 1440 and 1920 px.

| Skill | Result |
| --- | --- |
| page-patterns | Detail (Pattern 2); header, lectures as sheets, no tabs in Test 1 as the spec says. Pass. |
| surfaces | Rename inline, paper in an anchored popover, trash reversible with an undo toast and no dialog (E1). Pass. |
| typography | Four sizes at most per state (14, 16, 20, 26 in the ready state), three weights (400, 500, 600). The slashed zero is intended (E7). Pass. |
| spacing | One left edge for the H1, meta line, captions and sheets on medium and expanded (h1 left equals first sheet left, 68 px at 800, 292 at 1280, 162 at 1440). On compact the grid starts on the margin (16 px) and the H1 at 60 px, as the spec says. Equal columns: 2, 2, 3, 4, 5, 5 at 360, 412, 800, 1280, 1440, 1920. Pass. |
| colour-palette | Only Mitschreiben uses the accent; sheets are paper with a border and no shadow; the dark highlighter band is dark on dark paper (measured rgb 81,64,0 on 31,33,37, E8). Pass. |
| icon-buttons | Three controls at rest; icons have names and tooltips; Mitschreiben keeps its label. Pass. |
| keyboard | Roving tab stop, arrows, Home/End, Enter/Space, Esc in rename, focus restored. Pass. |
| forms | Rename: visible commit (tick), validation message on an empty name, field keeps its height. Pass. |
| motion, reduced-motion, loaders | No animation; the loading skeleton is static and appears after 100 ms. Pass. |
| empty-states | "Noch keine Vorlesung" with the way out (Mitschreiben) in the header. Pass. |
| viewports | No horizontal overflow from 360 to 1920 px; Mitschreiben at the foot on compact, bottom 40 % reach; 48 px targets on touch. Pass. |
| verbs, labels, errors | Buttons name the action; error text does not blame the user and offers Erneut versuchen. Pass. |

Findings: one cosmetic (the "Seite" labels repeat the count of the caption, see copy-check.md); one cosmetic (empty H1 while loading, see accessibility-review.md). Behave audit: 98 files, all 15 counts 0, nothing above the baseline.
