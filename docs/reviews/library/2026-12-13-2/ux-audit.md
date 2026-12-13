# UX audit: Bibliothek, loop 1 of the fresh round (13 December 2026)

Scope: states ready, empty, create, create from the menu, create with the keyboard open, menu, loading, error; 412x915, 800x1280, 1280x800 and R1, light and dark, German and English. Shots: loop-1/shots and loop-1/shots-en (58 each).

| Skill | Result |
| --- | --- |
| page-patterns | List with E3 (count line, no pagination). Matches the spec. |
| surfaces | One field, so an inline form; the same layout at the first start and from the menu (checked at 412, 800, 1280). No dialog, no destructive action. |
| typography | Sizes 14, 16, 26 at rest; 3 sizes while creating; never above 4 in any state; weights 400, 500, 600. |
| spacing | One 16 px inset for rows, messages and the form (e2e library-layout passes). Gutter 16 / 24 / centred 776 px column. |
| colour-palette, anti-slop | One accent, hairlines, no shadows. |
| icon-buttons | One icon button at rest (more.open), 48 px touch, 40 px mouse. |
| viewports | No overflow (metrics), no cap hit in 58 shots. Phone: list and actions in the lower part of the page. |
| keyboard | Tab order and Esc focus return covered by e2e (all pass). |
| forms, labels, verbs, errors, empty-states | Visible label, helper as hint, action verbs, error with what is safe and one way out. |
| loaders | Skeleton after 100 ms; see finding 1 for the phone. |
| motion, reduced-motion | Nothing animated at rest. |

## Findings

1. Loading on the phone (412x915): the skeleton shows 3 rows and the count line's reserved place at about y 665 to 898, while the loaded list shows 7 rows and its count line at about y 368 to 898. The list frame therefore grows upward by about 300 px and the count line jumps when the courses arrive. The spec (`table.loading`) says the count line's place is kept "so nothing moves when the list arrives". The bottom edge matches; the top edge and the count line do not. Not cosmetic: it is a visible layout shift on a state the spec names.

No other defect found.
