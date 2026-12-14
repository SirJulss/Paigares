# ux-audit, Bibliothek (library), loop 3 (uncalibrated; shots at 412x915, 800x1280, 1280x800, R1, light and dark, plus the two hand-captured states; .ux-profile.md E1, E3 applied)

| Skill | Result |
| --- | --- |
| page-patterns | List pattern named in the spec; count line instead of pagination (E3). Pass. |
| surfaces | Kurs anlegen is an inline form, no dialog; from the menu it is the first row of the list frame. Pass. |
| typography | Ready, menu, create, loading: sizes 14, 16, 26 (12 for the field hint); error and empty: 16, 20, 26; weights 400, 500, 600. Within 5 sizes and 3 weights. Pass. The date still shows the font's slashed zero (finding 1). |
| spacing, viewports | Overflow 0 in all 96 shots and in the two extra states; 72 px rows; 776 px column centred on wide screens; 16 px margin on the phone. With the keyboard open (412x585) the card, field and both buttons fit without scrolling. Pass. |
| colour-palette | Names in text colour, muted meta, accent only on the primary button and the focus ring; no gradient, glass or shadow, dark included. Pass. |
| icon-buttons | One icon button (Mehr), 48 px with touch, 40 px with mouse, aria-label "Mehr". Pass. |
| keyboard | e2e flow "with the keyboard alone" passes in Chromium. Pass. |
| forms, labels | Visible label "Name des Kurses", hint as helper text, Enter creates. Pass. |
| verbs | Kurs anlegen, Abbrechen, Erneut versuchen. Pass. |
| loaders | Three skeleton rows after 100 ms, count line place kept. Pass. |
| empty-states | Title, two sentences, one action, no illustration. The error state has the same structure and the same phone placement. Pass. |
| motion | Not measured here (budget row 12 is a separate gate). |

Findings
1. The date in the meta line ("06.12.2026") shows the font's slashed zero, so it reads like code next to the proportional text. The UI font has no other zero. Cosmetic.
2. In the empty state the words "Kurse", "Noch keine Kurse", "einen Kurs an" and "Kurs anlegen" sit within one screen height (see copy-check). Cosmetic.
