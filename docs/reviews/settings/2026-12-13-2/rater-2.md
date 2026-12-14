Rubric ea3574be2877
Anchors: none

Applies to all viewports. `metrics.json` counts only `nav.back` at rest (plus "Erneut versuchen" in the error state). It treats the settings fields as the screen's content, like list rows, and I agree. On a settings screen the fields are the job, and every one of them is W or R by nature. Settings is a rare-tier screen (ADR-0036, bar 8). `errors`/consoleErrors: none in all 32 captures. Overflow 0 everywhere. Smallest font 14 px. Type sizes 14/16/20/26 (4 of 5 allowed), weights 400/500/600 (3). All four states (ready, pen open, loading, error) were captured in both themes.

### settings, 412x915
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); the rest are the settings themselves, and nothing duplicates another route.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Only way out besides system back |
| Darstellung: System / Hell / Dunkel | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles/Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Swatch inside the field shows the palette without opening it |
| Sprache: System / Deutsch / English | Ja | Nein | Ja | Ja | Ja | Ja | Ja | Ja | A third language would push the segment to a select; fine while v1 ships de/en |
| Stift 1-4 (rows) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Icon plus colour dot plus "Füller, Tinte" summary read at a glance |
| Gesten toggles | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Label wraps to two lines on the phone but stays readable |
| Erneut versuchen (error) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The loading skeleton does not match the ready layout. Its first bar is full width where the ready screen has a hugging segmented control, and it has a two-column row that does not exist on the phone. Content jumps when it loads (consistency, Gesamtwirkung 8).
- Segmented controls hug their content and sit flush left, while the theme select and pen card run full width. The two edges compete on a 412 px screen.
- Pen editor (Stift 2 open): the 2x2 "Stiftart" grid, five swatches and the "Breite" slider with "5 mm" are clean. The selected swatch ring is clear in both themes.
- No sticky header: once you scroll into the pen editor the back button is gone. Android system back covers it, so this is not a failure.
- The error state is calm and reassuring ("Deine Notizen sind auf diesem Gerät sicher"), with one 48 px action.

### settings, 800x1280
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`); fields are content, all W/R.
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments, Thema select, Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Same as phone |
| Stift 1-4, pen editor | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Editor uses the width: Stiftart in one row of 4, Farbe and Breite side by side |
| Gesten toggles, Schreibhand, Mit dem Finger schreiben | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Hints under Schreibhand and Finger explain behaviour a newcomer could not guess; they keep their place |

- The skeleton mismatch is the same here: a full-width bar plus two half-width bars, where the ready screen has a 230 px segment and a full select.
- The content column fills 752 px, so the Gesten toggles sit about 700 px from the start of their labels. That is readable but a long way for the eye. A narrower column (as on r1) would hold the toggles closer.

### settings, 1280x800
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`; 0 in the scrolled pen state).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments, Thema select, Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 40 px tall here |
| Stift 1-4, pen editor | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles (below the fold) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- smallestTarget 40 px. The fine-pointer rule allows that, but 1280x800 is also the convertible size where pen and finger are used. r1 gets 48 px with the same layout, so the controls shrink on exactly the device class that is touched. I count this as borderline (Praktikabilität 8).
- The skeleton mismatch is the same as on the other viewports.
- The centred 776 px column is well proportioned. The pen editor's one-row Stiftart and the Farbe/Breite split read well.

### settings, r1
Zu viel auf dem Bildschirm? Nein: 1 control at rest (`nav.back`).
Minimalismus 9/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 9/10
Caps: none

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung segments, Thema select, Sprache segments | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | 48 px |
| Stift 1-4, pen editor | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten toggles, Schreibhand | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The loading skeleton (dark): a full-width first bar and two half bars, while the ready screen has a 230 px segment and a full-width select. It shifts on load.
- Dark theme: the pen card surface, borders and selected segment tint are quiet. The teal toggles are the only strong colour, and they carry state, so they have a job.

## Five most important changes
1. Loading skeleton, all viewports: rebuild it from the ready layout. Use a short bar for each segmented control, a label line plus a full-width bar for the theme select, and no two-column row. The content then no longer jumps on load.
2. Segmented controls and pen editor, 1280x800: enlarge them to 48 px, as on r1. This size is used with pen and finger on convertibles.
3. Segmented controls (Darstellung, Sprache, Schreibhand, Mit dem Finger schreiben), 412x915: stretch them to full column width so they share the right edge with the theme select and the Stifte card.
4. Content column, 800x1280: cap it at the same max width as r1 (about 776 px) or less, so the Gesten toggles sit closer to their labels.
5. Header with Zurück, 412x915 and 800x1280: make it sticky while the pen editor is open. The way back then stays visible after scrolling into Stift 2 to 4.
