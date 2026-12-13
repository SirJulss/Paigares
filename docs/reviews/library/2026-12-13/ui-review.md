# ui-review, Bibliothek, loop 3 (UXKIN not reachable, review without it; uncalibrated)

Hierarchy: the H1 is the largest thing; course names in the text colour lead each row in 16 px medium; meta is muted 14 px; the chevron is the one resting tap signal. Layout: 776 px column centred on wide screens, 16 px margin on the phone, 72 px rows, hairlines in one rounded frame. Dark mode has the same structure, no shadow. States: loading keeps the place of the count line; the empty and error states use the same structure (heading, sentence, one primary action) and, on the phone, the same placement (card above a full-width action at the foot). The create form keeps the button's full width on the phone and puts Abbrechen under it. The form from the menu is the first row of the frame, count line above. With the keyboard open nothing is cut.

Findings
1. The meta date shows a slashed zero ("06.12.2026"), which makes it read like code beside the proportional text. The font has no other zero. Cosmetic.
2. The demo data gives all seven courses the same date (06.12.2026), so "newest change first" and the date rhythm cannot be seen in the shots. This is data, not layout (the mock is outside the round's paths). Cosmetic.

Not findings (spec-conform): the large blank area between header and card on the phone in the empty, create and error states; the ellipsis on "Einstellungen…"; Kurs anlegen only in the menu once courses exist.
