Rubric ea3574be2877
Anchors: none (no anchor folder exists yet; the owner chooses the anchors later, so the anchor check is skipped)

Rater 1, Einstellungen, 20 December 2026. Change: Einstellungen shows the rows Stift and Textmarker in place of four pens. Tier: rare, bar 8.

Inputs read: all 40 settings shots (5 states × 4 viewports × 2 themes: ready, pen, marker, loading, error) and `metrics.json`. All five states in `docs/screens/settings.md` are captured. `metrics.json` has no frequency, contrast or step-count fields, so I measured the text contrast below myself. Caps: none from `metrics.json` (0 of 136), and I add none. `consoleErrors` is empty and overflow is 0 in all 40 shots. The smallest text is 14 px. There are 4 type sizes (14, 16, 20, 26) and 3 weights.

Counting: `metrics.json` counts 1 control at rest (Zurück), or 2 in the error state (with Erneut versuchen). It treats the settings as the page's content. I follow that count. Because the change is in the settings, I still put each setting in the table.

Owner's questions: 1 Verdient es den Dauerplatz? 2 Lässt es sich vereinfachen oder kombinieren? 3 Errät ein Neuling, was es tut? 4 Hat es den richtigen Platz? 5 Geht es nur mit Fingern? 6 Wird es zu viel, wenn Funktionen dazukommen? 7 Ist es übersichtlich? 8 Will ich es hier auf dem Screen haben?

### settings, compact 412×915 (phone)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (Zurück). The page holds W and R settings, which is the job of a rare screen. There is no second route on this screen, and the hints explain consequences (reload, toolbar side, finger behaviour).
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (smallest target 48; no overflow; no console errors; all states captured)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The only control of the frame. |
| Darstellung (System, Hell, Dunkel) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles/Dunkles Thema (select) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The swatch dots preview the palette. |
| Sprache (System, Deutsch, English) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The reload hint is a consequence, not filler. |
| Stift (row, opens in place) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Replaces four pen rows. The subtitle "Füller, Tinte" uses "Tinte" as a colour name, which a newcomer reads as "ink", not as a colour (cosmetic). |
| Textmarker (row, opens in place) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Subtitle "Gelb". |
| Gesten: Mit zwei Fingern tippen … (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The label wraps to two lines on the phone, but stays readable. |
| Gesten: Stift umdrehen … (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand (Rechts, Links) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The hint says what it changes. |
| Mit dem Finger schreiben (Automatisch, Immer) | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Q2/Q3: the editor's ⋮ has a checkbox with the same name (on/off). A newcomer cannot tell how Automatisch/Immer here relates to that checkbox. |

- Errors: none.
- The sub-heading "Stift und Textmarker" repeats both row titles directly below it ("Stift", "Textmarker"): a stutter.
- An open row repeats its value. "Gelb" is the Textmarker row's subtitle and appears again at the end of Farbe 50 px lower. "Füller, Tinte" sits above the selected Füller segment and the label "Tinte".
- State pen: opening Stift scrolls the page 39 px. The title row with Zurück is cut in half at the top edge, and the open editor's end (the Breite slider) touches the bottom edge, so neither the way back nor the end of the editor is fully visible.
- Stiftart is a segmented control spanning the column (x 34–378). Darstellung, Sprache and Schreibhand hug their text. That is two shapes of one control on one page.
- Under "Schreiben" there are three patterns: a framed card list (Stift, Textmarker), bare label-and-toggle rows (Gesten) and label-and-segmented (Schreibhand, Mit dem Finger schreiben). The section reads as three styles.
- Contrast measured: hint and row subtitle 5.4:1 and 5.7:1 light, 9.0:1 and 8.4:1 dark. These pass.
- Loading: the skeleton matches the first five groups. Gesten and below appear under it without moving anything above. Error: a clear heading, "Deine Notizen sind auf diesem Gerät sicher." and one action.
- Keep: the open Stift and Textmarker editors use the same order, swatches and slider as the editor's popovers, plus the pressure hint that the popover leaves out.

### settings, medium 800×1280 (tablet)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (Zurück). The whole page fits in one screen in the ready state, with no W/R action outside its own screen.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (smallest target 48; no overflow; no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles/Dunkles Thema | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | When open, Farbe and Breite sit side by side and Stiftart spans both columns. "Tinte" as a colour name (cosmetic). |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Q7: its 5 swatches spread at ~77 px pitch against the Stift's 7 at ~51 px, so the open row looks sparse. |
| Gesten: zwei Finger (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten: Stift umdrehen (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Same name as the ⋮ checkbox in the editor, with other options. |

- Errors: none.
- "Stift und Textmarker" repeats the row titles. The open row repeats its value ("Gelb" twice, "Tinte" twice).
- Stiftart spans the column (x 41–759) while the other segmented controls hug their text.
- Three patterns under "Schreiben", as on the phone.
- Below the last hint, the page is empty from y ≈ 1100 (fine for a settings page).

### settings, expanded 1280×800 (mouse profile, 40 px)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (Zurück). It is a centred 776-px column.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (smallest target 40 with a mouse; no overflow; no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Mouse profile. |
| Darstellung | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles/Dunkles Thema | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | The row header keeps a grey hover band while open, fine with a mouse. |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Q7: 5 swatches at ~80 px pitch against 7 at ~53 px look sparse. |
| Gesten: zwei Finger (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten: Stift umdrehen (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Below the fold at 800 px height. |
| Mit dem Finger schreiben | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Same name as the ⋮ checkbox, with other options. |

- Errors: none.
- State pen: the page scrolls 18 px, so the title "Einstellungen" is clipped at the top edge (Zurück stays reachable).
- "Stift und Textmarker" repeats the row titles. The open row repeats its value.
- Stiftart spans the column (x 269–1011) while the other segmented controls hug their text.

### settings, R1 1920×1080 (laptop, touch profile, 48 px)
Zu viel auf dem Bildschirm? Nein: 1 control at rest (Zurück). It is a centred 776-px column.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none (smallest target 48; no overflow; no console errors)

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Zurück ‹ (nav.back) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Darstellung | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Helles/Dunkles Thema | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sprache | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Stift (row) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | "Tinte" as a colour name (cosmetic). |
| Textmarker (row) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Q7: 5 swatches at ~80 px pitch against 7 at ~53 px. |
| Gesten: zwei Finger (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Gesten: Stift umdrehen (toggle) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Schreibhand | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Mit dem Finger schreiben | Ja | Ja | Nein | Ja | Ja | Nein | Ja | Ja | Same name as the ⋮ checkbox, with other options. |

- Errors: none.
- "Stift und Textmarker" repeats the row titles. The open row repeats its value.
- Stiftart spans the column (x 589–1331) while Darstellung, Sprache and Schreibhand hug their text.
- Three patterns under "Schreiben".
- At 1080 px height, the last group's hint is cut at the bottom edge in the ready state (it scrolls, so this is not overflow).

**Five most important changes**

1. Sub-heading "Stift und Textmarker": remove it. It repeats the two row titles directly below. All viewports.
2. Row subtitle of an open Stift or Textmarker row: hide it while its editor is open (the selected segment, swatch and "Gelb"/"Tinte" already show the value). All viewports.
3. Header (Zurück and title) when a row opens: keep it in view, either with a sticky header or by scrolling only as far as the row's top edge. Compact and 1280.
4. Stiftart: give it the same hugging segmented control as Darstellung, Sprache and Schreibhand, or make all of them span the column. All viewports.
5. Mit dem Finger schreiben: one model in both places, either the same options in the editor's ⋮ and here or two distinct names. All viewports.
