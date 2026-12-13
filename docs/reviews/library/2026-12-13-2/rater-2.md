Rubric ea3574be2877
Anchors: none

Scope note: I looked at every state (ready, empty, create, create-menu, create-keyboard, menu, loading, error) in both themes on all four viewports. I checked them against `metrics.json` and `docs/screens/library.md`. `metrics.json` reports no console errors, no overflow and no text under 12 px. It reports `pageShare` as null, which is fine for a list screen. No caps were passed to me, and I computed none myself.

### library, 412x915

Zu viel auf dem Bildschirm? Nein: 1 control at rest with courses (⋮ Mehr); 2 at the first start (⋮, Kurs anlegen); 4 while creating; 2 in the error state. Everything is far under the budget of 8. The ⋮ menu has 3 entries, under its limit of 6.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ Mehr (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Holds only R actions (Kurs anlegen, Papierkorb, Einstellungen…), so top right is acceptable. |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only job of the first start. Full width at the foot, in thumb reach. |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Visible label and helper text, no placeholder. Stays above the keyboard (create-keyboard). |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Same place as the opener, at the foot. |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button under the primary, clearly secondary. |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only appears in the error state. |

- Ready state: the list sits at the foot, so about 300 px of empty band lies between "Kurse" and "7 Kurse". In the first three seconds this reads like content that failed to load. It is deliberate (thumb reach), but it looks like a gap, not like calm.
- State jump: in the empty, error and create states the surface hugs the title at the top. In the ready state the content sits at the foot. After the first course is created, the content moves from the top of the screen to the bottom.
- In the empty state the explanation (top) and Kurs anlegen (foot) are about 650 px apart, so the action and its reason are not seen together.
- The meta-line dates show slashed zeros ("1Ø.12.2Ø26", "Ø7.12.2Ø26") on every viewport. That makes them look like code. The spec asks for "proportional figures, so the date reads as text"; the zero glyph contradicts it.
- The ⋮ menu opens as a dropdown at the top right, not at the foot. Its entries are R, so this is no reach failure, but on the phone the whole menu sits outside thumb reach.
- Targets are 48 px and type sizes are 14/16/26. Loading keeps the skeleton at the foot, so nothing jumps when the rows arrive. This must survive a change.

### library, 800x1280

Zu viel auf dem Bildschirm? Nein: 1 control at rest (⋮ Mehr); first start 2; create 4; error 2. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ Mehr (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Header, aligned with the frame's right edge. |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Inside the frame under the text, 16 px inset like the rows. |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | As wide as the frame's inner width. |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px high. |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button beside the primary. |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Error state only. |

- The slashed zeros in the dates are the one cosmetic finding.
- In create-menu the form becomes the first row of the frame and the rows stay below it. The text edge holds at 16 px across states, so nothing jumps. This must survive a change.

### library, 1280x800

Zu viel auf dem Bildschirm? Nein: 1 control at rest (⋮ Mehr); first start 2; create 4; error 2. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ Mehr (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The menu shows "Strg+," for Einstellungen, which is fine with a mouse. |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px high. This screen's job is the convertible with pen and finger, and 40 px is below 48 dp. |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | About 40 px high, the same issue with touch. |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px. |
| Abbrechen | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px text button. |
| Erneut versuchen | Ja | Nein | Ja | Ja | Nein | Nein | Ja | Ja | 40 px. |

- `smallestTarget` 40 passes for a mouse only. The spec's job says the student opens the app every lecture "on the convertible (expanded, landscape)" with pen or finger. No coarse-pointer capture at 1280x800 exists, so it is not shown that the targets grow to 48 there. This check is borderline.
- The rows are 776 px wide, and the chevron sits about 740 px from the course name, so the eye has to travel across empty row. The rows could be narrower.
- Slashed zeros in the dates.
- The menu state has 4 type sizes (12, 14, 16, 26) because of the shortcut hint. That is within ≤ 5.

### library, r1

Zu viel auf dem Bildschirm? Nein: 1 control at rest (⋮ Mehr); first start 2; create 4; error 2. The budget is 12.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ Mehr (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Header, aligned with the frame edge. |
| Kurs anlegen (course.create, empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px. |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Visible label. |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px. |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Text button. |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Error state only. |

- On 1920 px the 776 px column leaves wide empty sides. Inside the column the chevron is about 740 px from the name, so the name and the affordance do not read as one target.
- Slashed zeros in the dates.
- Targets are 48 px and there are no errors.

Notes without a deduction: search is missing, and the List pattern says search is always present. The spec leaves search out of Test 1 on purpose, until it ships in Test 2, so I do not score it here. It must come back before the phone's "read, search" job is served. The count line "7 Kurse" has little to do below 50 rows. It is the screen's one piece of text chrome, kept under exception E3.

**Five most important changes**

1. Date figures, all viewports: switch off the slashed-zero glyph in the meta line ("zuletzt am 12.12.2026") so the date reads as text, as the spec requires. One CSS feature setting.
2. Targets on 1280x800 when the pointer is coarse (the convertible): enlarge Kurs anlegen, Abbrechen, Erneut versuchen, the field and the ⋮ menu rows to 48 px. Then capture a coarse-pointer 1280x800 shot as evidence.
3. Course rows on 1280x800 and r1: narrow the list column, or move the chevron closer, so the name and the chevron read as one row. This cuts the 740 px eye travel.
4. Phone (412x915), ready state: move the empty band so it does not open under the title. Either put the count line "7 Kurse" directly under the title and keep only the rows at the foot, or use a quieter transition, so the top of the screen does not look unloaded. This also reduces the jump from the empty state (content at the top) to the ready state (content at the foot).
5. Phone (412x915), ⋮ Mehr menu: open it as a bottom sheet instead of a top-right dropdown, so Kurs anlegen, Papierkorb and Einstellungen… are in thumb reach like every other action on this screen.
