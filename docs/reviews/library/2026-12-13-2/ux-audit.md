# UX audit: Bibliothek, loop 3 of the fresh round (13 December 2026)

Scope: ready, empty, create, create from the menu, create with the keyboard open, menu, loading, error; 412x915, 800x1280, 1280x800 and R1, light and dark, German and English. Shots: loop-3/shots and loop-3/shots-en (58 each, 0 caps hit). Several shots were opened and read (ready 412 light, ready 1280 dark, create-menu 412 light and 1280 dark, empty 412 dark and 1280 light, error 412 en, loading 412, menu 1280, keyboard 412).

| Skill | Result |
| --- | --- |
| page-patterns | List with E3 (count line, no pagination). Matches the spec. |
| surfaces | One field, so an inline form, the same layout at the first start and from the menu. No dialog, no destructive action. |
| typography | Sizes at rest 14, 16, 26; 16, 20, 26 in the empty and error states; 12 only with the open menu (shortcut hint, mouse only); weights 400, 500, 600. Never above 4 sizes. |
| spacing | One 16 px inset for rows, messages and the form; the form frame sits 8 px under the header on both paths. |
| colour-palette, anti-slop | One accent, hairlines, no shadows or gradients. |
| icon-buttons | One icon button at rest (more.open), 48 px on touch, 40 px with a mouse. |
| viewports | No overflow in 58 shots; smallest target 48 px (412, 800, R1) and 40 px (1280, mouse). The phone list starts under the title; with the form from the menu the list stays between the field and the pinned buttons. |
| keyboard | Tab order and Esc focus return pass in e2e (flow "with the keyboard alone"). |
| forms, labels, verbs, errors, empty-states | Visible label, helper as hint, action verbs, error with what is safe and one way out. |
| loaders | Skeleton after 100 ms, same frame, count-line place and row height as the loaded list. |
| motion, reduced-motion | Nothing animated at rest. |

## Findings
None.
