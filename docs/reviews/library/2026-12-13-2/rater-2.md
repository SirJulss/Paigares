Rubric ea3574be2877
Anchors: none

Scope: 120 screenshots (ready, empty, loading, error, menu, create, create-menu, create-keyboard on the phone; light and dark) and metrics.json. All 60 entries show `consoleErrors: []`, `overflow: 0`, no text under 12 px (the smallest is 12 px, the "Strg+," hint in the ⋮ menu at 1280x800), at most 4 type sizes and 3 weights, `caps: []`. metrics.json has no frequency field. The frequencies below are my own reading: opening a course is M/L, "Kurs anlegen" is W, Papierkorb and Einstellungen are R.

### library, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready (⋮ `more.open`), 2 in empty and error, 4 in create (⋮, field, "Kurs anlegen", "Abbrechen"). Well under the budget of 8. Every W and R action ("Kurs anlegen", "Papierkorb", "Einstellungen…") sits behind ⋮.
Minimalismus 9/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only route when the list is empty; sits in the thumb zone |
| Name des Kurses (field, create) | Ja | Nein | Ja | Nein | Ja | Nein | Ja | Ja | create-menu: field at y≈137, its submit at y≈818, seven course rows in between |
| Kurs anlegen (submit) | Ja | Nein | Ja | Nein | Ja | Nein | Nein | Ja | Cut off from its field in create-menu. Looks enabled with an empty name, and no validation state was captured |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The create-from-menu layout (library-create-menu-412x915) puts "Name des Kurses" at the top and "Kurs anlegen"/"Abbrechen" at the bottom, with the whole course list between them. The course rows stay tappable while the form is open. With the soft keyboard up (create-keyboard) the buttons sit just above the keyboard, so typing works. Without a keyboard the form and its action read as two separate things.
- Nothing shows what happens when "Kurs anlegen" is pressed with an empty name or a duplicate name. The submit button has no disabled look, and no validation state was captured. This is a missing state.
- What should survive: ready is one header row plus content, and the M action (a course row) fills the screen. The phone empty and error messages are frameless with the action at the bottom.
- Loading skeleton: the card top at y=101 matches ready, so nothing shifts when the list arrives.

### library, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready, 2 in empty and error, 4 in create. The budget is 12, and no W or R action is visible at rest.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | No validation state captured |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The list spans the full 750 px. Each chevron sits about 480 px from the end of its title, and the lower 50 % of the screen is empty. This is the phone layout made wider, not a tablet layout.
- The empty and error messages are wrapped in a bordered card here (library-empty-800x1280, library-error-800x1280) but are frameless on the phone. The frame does no job, and the same message looks different on each viewport.
- The same missing empty-name and duplicate-name state as on the phone.

### library, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready, 2 in empty and error, 4 in create. Budget 12.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px, fine pointer, passes |
| Kurs anlegen (empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | No validation state captured |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The empty and error messages sit in a bordered card (library-error-1280x800). This is a frame without a job, and the phone does not use it.
- ⋮ menu: "Einstellungen…" carries an ellipsis but "Kurs anlegen", which also opens a form, does not. The "Strg+," hint is 12 px and adds a fourth type size in that state; that is allowed but at the limit.
- create-menu pushes the list down by about 200 px. That is intended, but the list moves under the user's eye.
- The same missing empty-name and duplicate-name state.

### library, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest in ready, 2 in empty and error, 4 in create. Budget 12.
Minimalismus 8/10, Gesamtwirkung hell 9/10, Gesamtwirkung dunkel 9/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ⋮ (more.open) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px on touch |
| Kurs anlegen (empty state) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Name des Kurses (field) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Kurs anlegen (submit) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | No validation state captured |
| Abbrechen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Erneut versuchen | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The same bordered message card for empty and error as at 1280x800.
- The same ellipsis inconsistency in the ⋮ menu.
- The same missing empty-name and duplicate-name state.

## Five most important changes

1. "Kurs anlegen"/"Abbrechen" in create-from-menu (412x915): move the buttons directly under "Name des Kurses", or open the form as a bottom sheet that holds the field and its buttons together, so the course list no longer sits between a field and its submit.
2. "Kurs anlegen" submit (all viewports): add the empty-name and duplicate-name states and capture them, either by disabling the button with an empty name or by showing an inline message under the field.
3. Empty and error messages (800x1280, 1280x800, r1): remove the bordered card so they are frameless, as on the phone.
4. Course list (800x1280): limit the list width as on the expanded viewports, so each chevron sits near its title.
5. ⋮ menu entries (all viewports): make the ellipsis consistent ("Kurs anlegen…" because it opens a form, or drop it from "Einstellungen…").
