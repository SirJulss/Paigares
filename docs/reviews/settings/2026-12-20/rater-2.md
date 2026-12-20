Rubric ea3574be2877
Anchors: none. No anchor folder exists yet because the owner chooses anchors later, so I skipped the anchor check.

**Scope.** I looked at all 144 images (18 states × 4 viewports × light/dark) and read `metrics.json`. The `pair` screen covers four parts:
- the section Einstellungen › Heimserver (section-none, section-ready, offline, revoked)
- the page „Mit Heimserver verbinden“ (ready, identity, checking, code-wrong, code-expired, rate-limited, unreachable, insecure, done)
- the sheet or dialog „Weiteres Gerät koppeln“ (show, loading, show-expired, show-error)
- the confirmation „„Android“ trennen?“ (revoke)

The settings above the section (Stifte, Gesten, Schreibhand, Sprache, Thema) are not part of this change and I did not rate them.

**Frequency rule.** The whole screen sits behind Einstellungen, so every action on it is R by nature. I applied the rule inside the screen: does anything here belong one level deeper? Nothing from this flow reaches the writing page.

**Metrics.**
- Clean: `errors`/`consoleErrors` empty everywhere, overflow 0, smallest font 14 px (16 on done), smallest target 48 (coarse) or 40 (1280x800, fine pointer), at most 4 type sizes, 3 weights, `caps` [] everywhere, `pageShare` null (no page on this screen, so Seitenanteil does not apply).
- Gap in the control count: `counted` registers only `nav.back`. The two fields, the primary button and the section rows are not counted; the section states report 0 even though a row is visible. My counts below are by eye.
- Missing data: metrics has no step counts, contrast results or radii, so the Schritte and Kontrast caps cannot be checked from metrics.
- My own pixel samples: muted text 5.4:1 light and 9.0:1 dark; error text 6.0:1 light and 6.5:1 dark.

---

### pair, 412x915 (compact)
Zu viel auf dem Bildschirm? Nein: at most 4 controls at rest (form page: ‹, Adresse, Code, primary). Section 1 (plus 3 list rows), done 2, pair sheet 2 and revoke sheet 2 (limit 6). No duplicate routes.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Metrics passes none and I saw none (no overflow, nothing under 12 px, no console errors, every state captured, no layout shift).

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| „Mit Heimserver verbinden ›“ (section-none, revoked) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Weiteres Gerät koppeln ›“ (section-ready) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Device rows „Dieses Gerät ›“, „Android ›“, „Windows ›“ (list rows, not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | The chevron promises a detail page, but the captures only show „„Android“ trennen?“ opening over the list. I can't tell what „Dieses Gerät ›“ does. |
| „Erneut versuchen“ (offline) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | The only underlined text link in the section; the same action is a filled button on the form and in the sheet. |
| „‹“ (form, done) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Adresse“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Pasting the Koppel-Link already fills both fields. |
| Field „Code“ | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Right edge at 335 px while Adresse and the primary end at 396 px. |
| Primary „Heimserver prüfen“ → „Mit Zuhause verbinden“ / „Erneut versuchen“ | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Two presses (check, then connect). The check could run when the Adresse field is left or a link is pasted. |
| „Zu den Kursen“ (done) | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sheet primary „Koppel-Link kopieren“ / „Neuen Code zeigen“ / „Erneut versuchen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Sheet „Schließen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „„Android“ trennen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Names the device. |
| „Abbrechen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- **Pair sheet warning box.** It has an icon, a tint, a bold lead and runs 4 lines (y 614–722). It is the heaviest block in the sheet, heavier than the code „K7QM-4XPA“. It also contradicts the line above it: „Öffne auf dem neuen Gerät …“ against „Vorerst kann sich nur Paigares auf diesem Computer verbinden“. On a phone it still says „Computer“.
- **Form intro.** „Adresse und Code zeigt ein verbundenes Gerät unter Einstellungen › Heimserver › Weiteres Gerät koppeln, den ersten Code paigares pair auf dem Heimserver.“ The sentence leaves out a verb and packs two sources into one line, so it is hard to read the first time.
- **Right edges don't line up.** The Code field ends at 335 px; Adresse and the primary end at 396 px.
- **Uneven gaps on the form.** Intro→Adresse 36 px, Adresse group→Code 57 px, Code group→button 64 px. The space reserved for error messages prevents layout shift, which is good, but it reads as a hole when the helper text is short.
- **Gap in the sheet.** In the expired, error and loading states, about 60 px stay empty where „Gilt bis 15:17“ was.
- **Ragged sheet intro.** The text breaks after „Öffne auf dem neuen Gerät“, leaving the first line about 140 px short.
- **Dark only.** The code skeleton in the loading sheet is about 1.15:1 against the sheet and barely visible (about 1.3:1 in light). Cosmetic.
- **Must survive a change:** errors replace the helper inside reserved space; error copy says what to do and that notes stay on the device; the code is selected after a wrong or expired code; the destructive confirmation names the device; on the phone, sheet buttons sit in the bottom 15 %.

### pair, 800x1280 (medium)
Zu viel auf dem Bildschirm? Nein: at most 4 controls at rest (form page). Section 1, done 2, dialogs 2 each.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| „Mit Heimserver verbinden ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Weiteres Gerät koppeln ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Device rows (not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Same as compact: chevron vs. direct trennen confirmation. |
| „Erneut versuchen“ (offline) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text link vs. button elsewhere. |
| „‹“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Adresse“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Code“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | Shares the 320 px edge with the primary. |
| Primary (prüfen → verbinden) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Two presses, as on compact. |
| „Zu den Kursen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Dialog primary | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Dialog „Schließen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „„Android“ trennen“ / „Abbrechen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- The dialog's warning box (4 lines, tinted) still outweighs the code, and the copy contradicts itself as on compact.
- Form gaps of about 33, 55 and 49 px. In the expired, error and loading dialog states, an empty band of about 60 px sits above the buttons.
- Form intro sentence as on compact.
- In the loading state, the background list „Gekoppelt“ is one flat grey block with no hint of rows.

### pair, 1280x800 (expanded)
Zu viel auf dem Bildschirm? Nein: at most 4 controls at rest. Dialogs 2 each.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Targets are 40 px, which is acceptable only because metrics treats this viewport as mouse-only.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| „Mit Heimserver verbinden ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Weiteres Gerät koppeln ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Device rows (not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Chevron vs. direct trennen confirmation. |
| „Erneut versuchen“ (offline) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text link vs. button elsewhere. |
| „‹“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Adresse“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Code“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Primary (prüfen → verbinden) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Two presses. |
| „Zu den Kursen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Dialog primary / „Schließen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „„Android“ trennen“ / „Abbrechen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Same three findings as medium: warning box weight and contradiction, the form intro sentence, and gaps of about 33, 54 and 49 px plus the empty band in the dialog.
- In the loading state the list „Gekoppelt“ is a flat skeleton block.

### pair, R1 1920x1080 (expanded)
Zu viel auf dem Bildschirm? Nein: at most 4 controls at rest. Dialogs 2 each.
Minimalismus 8/10, Gesamtwirkung hell 8/10, Gesamtwirkung dunkel 8/10, Praktikabilität 8/10
Caps: none. Targets are 48 px.

| Control | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | Reason |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| „Mit Heimserver verbinden ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „Weiteres Gerät koppeln ›“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Device rows (not counted) | Ja | Nein | Nein | Ja | Ja | Nein | Ja | Ja | Chevron vs. direct trennen confirmation. |
| „Erneut versuchen“ (offline) | Ja | Nein | Ja | Ja | Ja | Nein | Nein | Ja | Text link vs. button elsewhere. |
| „‹“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Adresse“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Field „Code“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Primary (prüfen → verbinden) | Ja | Ja | Ja | Ja | Ja | Nein | Ja | Ja | Two presses. |
| „Zu den Kursen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| Dialog primary / „Schließen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |
| „„Android“ trennen“ / „Abbrechen“ | Ja | Nein | Ja | Ja | Ja | Nein | Ja | Ja | |

- Same as 1280x800: warning box weight and contradiction, the intro sentence, and the uneven gaps on the form and in the dialog.
- In the loading state the list „Gekoppelt“ is one flat skeleton block.

---

**Five most important changes** (by effect per effort):
1. **Pair sheet or dialog warning box, all viewports.** Remove the tinted box and turn it into one plain line next to „Adresse“. Only show it while the address is http://127.0.0.1, and word it so it no longer contradicts „Öffne auf dem neuen Gerät …“ (and doesn't say „Computer“ on a phone). The code becomes the strongest element.
2. **Form intro, all viewports.** Rewrite it as two short sentences, one per source (the address and code come from a connected device under Weiteres Gerät koppeln; the first code comes from `paigares pair` on the Heimserver).
3. **Code field and the gaps, compact.** Make the Code field full width, or match the primary to the field, so the column shares one right edge. Even out the group gaps (now 36, 57 and 64 px). On all viewports, close the empty band above the dialog buttons when „Gilt bis“ is hidden.
4. **Device rows, all viewports.** Match the affordance to the action. If tapping a row only asks „… trennen?“, swap the chevron for an explicit „Trennen“, or open a real detail page. Make clear what „Dieses Gerät ›“ does.
5. **Primary „Heimserver prüfen“ → „Mit Zuhause verbinden“, all viewports.** Run the server check when the Adresse field is left or a Koppel-Link is pasted. Keep the line „Heimserver „Zuhause“ antwortet …“ and leave one primary button, so connecting takes one press instead of two.

**Summary of my rating:** every viewport scores 8 on all four scores, and „Zu viel“ is Nein everywhere. From my side the screen meets bar 8 for a rare screen, with no margin. Separately from the UI, the control counter in `metrics.json` should register the form fields, the primary button and the section rows, and the run should add step counts.
