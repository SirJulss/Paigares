# Screen: Einstellungen (Settings)

| Field | Value |
| --- | --- |
| Id | `settings` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1; Test 1 shows only Darstellung, Sprache, Schreiben and the Linux pen helper; Test 2 adds the section Heimserver (`pair.md`), Test 3 the row Handschrift lesen |
| Spec status | built; the official beauty round has not run |
| Depends on | none |

## Job

A few times per semester the student changes the theme, the language, the Stift or the Textmarker, the gestures, the writing hand or the finger mode; mostly on R1 with pen or mouse. A rare screen (tier 8).

## Pattern

- **Pattern:** Settings (Pattern 5). One column capped at the page width, stacked sections; no section nav (three short sections; at 1280 × 800 Darstellung and Sprache fit with the start of Schreiben, the rest is one scroll away).
- **Anatomy:** header: ‹ Zurück, H1 "Einstellungen"; it stays at the top while the page scrolls under it, with a hairline once it scrolls, so Zurück is always in reach (bar round 2 of 20 December 2026: opening Stift on a phone scrolled the title away). Sections:
  1. **Darstellung:** System, Hell, Dunkel as a segmented control (its name "Hell oder dunkel" is for assistive technology only; the section heading names it on screen); the theme fields Helles Thema and Dunkles Thema, only the one the chosen mode uses (both for System), each the name (the select's label) over the select; the select holds the variants of its tone (19 in total; "angepasst" marks adjusted ones), drawn as the app's field with the rows' chevron turned down instead of the native arrow, and leads with the theme's swatch as its icon: a small chip of the theme's paper with three ink dots rendered in that theme, so a light theme stays a small spot in dark mode. The swatch is a picture inside the field, not a separate control. With System, side by side from medium, stacked 16 px apart on phones.
  2. **Sprache:** System, Deutsch, English (radio group; "System" as in Darstellung), without an explanation under it (design round of 23 December 2026: the reload shows itself).
  3. **Schreiben:** the rows Stift and Textmarker, with no sub-heading over them (bar round 2 of 20 December 2026: "Stift und Textmarker" said what the rows say) (two rows since the owner's decision of 19 December 2026, which replaced the four saved pens: dot with a ring in the strong border colour, the Stift's ink in its own colour and the Textmarker in its bright base colour, `--hl-<id>-swatch`, the same on light and dark (owner decision E8); name and summary ("Stift: Füller, Tinte", "Textmarker: Gelb"; English in sentence case, "Pen: Fountain pen, ink"), a chevron pointing down (it unfolds in place, it does not lead away); each row unfolds the same editor as the editor's popover in place below it, as a disclosure, so it never covers another section; while it is open the row shows its name without the summary, since the editor names the kind, the colour and the width (round 2: an open row named its colour twice); for the Stift it takes the row's full width: Stiftart (one segmented control in one row with Füller, Kugelschreiber, Bleistift, names only, as wide as its names like Darstellung, Sprache and Schreibhand (round 2), without a note under it), then Farbe and Breite, which share one row where each has room for a full row of colours (the editor at least 680 px wide), so both columns end together; the Textmarker's editor holds Farbe (5 colours) and Breite only, side by side from 560 px; Farbe names the chosen colour at the label's end, as Breite shows its width, so "Tinte" in the row's summary is a colour one can learn; the seven inks span their column and the chosen one's ring ends on the labels' edge, and the five highlighter colours keep the inks' pitch from the same edge (round 2); the slider's track keeps 3:1 (bar round of 20 December 2026); one row open at a time, the chevron turns up, the opened row scrolls just into view below the header, Escape folds it and returns focus to the row); Gesten (two switches whose right edge lines up with the Stift and Textmarker card and the theme fields; only the label text keeps the 65ch measure); Schreibhand (Rechts, Links); Mit dem Finger schreiben (Automatisch, Immer); Linux-Stifthelfer (Automatisch, Aus), shown only in the desktop app on Linux (not in the browser, not on Android).
  4. **Heimserver** (since Test 2): a status line, the entry row "Mit Heimserver verbinden" (not connected) or "Weiteres Gerät koppeln" (connected), and the list of paired devices, where tapping a row asks to unpair it (read-only while the home server cannot answer). It is specified in [`pair.md`](pair.md) and rated in that screen's beauty round; its rows are rows of the Settings pattern and do not count against the controls at rest. It loads its own data, so a home server that does not answer never hides the settings above.
- **Handschrift lesen** (since Test 3, the last field of Schreiben, `id="reading"`; the Reinschrift panel leads here): who sets the handwriting in LaTeX on this device (preference `reader`, `docs/api/test3.md` §5): Automatisch, Dieses Gerät, Aus. Heimserver is left out while this version answers it with "off". Under it one line says what the reader does now (`reader.status`, then `reader_changed`): it reads with a model, the model is missing, its program is missing or keeps failing (with the reason and what to do, which the panel leaves to this place: `docs/screens/latex-panel.md`, "Copy"; on the warning fill with its sign, as wide as the cards, the names one types in the code font, and Erneut versuchen while it keeps failing), this device cannot read at all (Android without a home server that reads), it starts, or nobody reads (only with Aus). Back in the window the line asks again, so what was installed meanwhile shows.
- **One card style:** the cards of Stift, Textmarker and Heimserver share fill, border, radius and the inset of the chevron. Every section heading, "Schreiben" included, has the same distance to what it heads, also in the skeleton; the two switches under Gesten have the space of the other fields between them.
- Every control saves itself (`prefs.set`), no save button. A change shows at once and only the changed field is sent, so two quick changes (Stiftart, then Farbe) both stay. When the core refuses one, that control returns to the value the core holds, and the message stands under it.
- **Narrow line:** one column at full width; the theme fields stack; the pen editor stays one column.
- **Headings:** section headings in `type-h3`; the group heading Gesten in `type-label`, like the field labels, with extra space above. Four type sizes on the screen.

## Behaves

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page | `page.loading` | `prefs.get` after 100 ms | the shell mounts the screen without waiting for the session or the preferences: the header with Zurück at once; three skeleton sections after 100 ms that take the ready layout, so nothing moves when the preferences arrive (bar round of 20 December 2026): Darstellung with its segmented control at its real width (the real names, unseen) over one theme field; Sprache with its control; Schreiben with the card with the two rows Stift and Textmarker; every part has the height of what it stands for; the busy region is a named section |
| | `page.ready` | loaded | the form |
| | `page.error` | `prefs.get` failed | the editor's pattern: the heading "Die Einstellungen ließen sich nicht laden", under it "Deine Notizen sind auf diesem Gerät sicher." and the filled Erneut versuchen, no card around it |
| Control | `status.error` | `prefs.set` failed | the control goes back to the stored value; "Die Einstellung ließ sich nicht speichern. Versuche es erneut." under the control |

## Compare

No real product opened (UXKIN unreachable). Platform settings lists group by topic with instant toggles; Paigares does the same and keeps only what Test 1 can do.

## Copy

| Key | Deutsch | English |
| --- | --- | --- |
| `settings_title` | Einstellungen | Settings |
| `settings_error_title`, `settings_load_error` | Die Einstellungen ließen sich nicht laden; Deine Notizen sind auf diesem Gerät sicher. | Settings could not be loaded; Your notes are safe on this device. |
| `settings_appearance`, `appearance_mode` | Darstellung; Hell oder dunkel | Appearance; Light or dark |
| `theme_light`, `theme_dark` | Helles Thema; Dunkles Thema | Light theme; Dark theme |
| `settings_language` | Sprache | Language |
| `settings_gestures` | Gesten | Gestures |
| `gesture_taps` | Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt | Two-finger tap undoes, three-finger tap redoes |
| `gesture_barrel` | Stift umdrehen oder Seitentaste drücken radiert | Eraser end and barrel button erase |
| `settings_hand`, `hand_hint` | Schreibhand; Die Auswahlleiste erscheint auf der Seite der freien Hand. | Writing hand; The selection bar appears on the side of your free hand. |
| `settings_finger`, `finger_hint` | Mit dem Finger schreiben; Ein Finger schreibt, bis Paigares einen Stift erkennt. Danach scrollen Finger nur. | Write with finger; A finger writes until Paigares detects a pen. … |
| `settings_reader`, `reader_auto`, `device_this`, `reader_off` | Handschrift lesen; Automatisch, Dieses Gerät, Aus | Read handwriting; Automatic, This device, Off |
| `reader_ready`, `reader_ready_server` | Dieses Gerät liest deine Handschrift. Der Heimserver liest deine Handschrift. | This device reads your handwriting. The home server reads your handwriting. |
| `reader_no_model`, `reader_starting`, `reader_nobody` | Zum Lesen fehlt noch das Modell ({size}). Das Modell startet. Deine Handschrift wird nicht gelesen. | Reading still needs the model ({size}). The model is starting. Your handwriting is not being read. |
| `reader_no_runtime`, `reader_failing`, `reader_not_here` | as in `docs/screens/latex-panel.md`, "Copy" | |
| `settings_pen_helper`, `helper_hint` | Linux-Stifthelfer; Liefert Druck, Neigung und das Radierende. … | Linux pen helper; … |

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | header | header | header | |

The form controls are the rows of the Settings pattern (list content); they carry `data-place="row"` and do not count against the budget. Controls at rest: 1.

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready | `#/settings` | `settings-ready` |
| Pen editor open (in place) | Schreiben › Stift | `settings-pen` |
| Highlighter editor open (in place) | Schreiben › Textmarker | `settings-marker` |
| Handschrift lesen and what follows | scrolled to it | `settings-reading` |
| Loading | `latency=1500` | `settings-loading` |
| Error | `?mock=fail` | `settings-error` |
| Dark theme | all above | `*-dark` |

## Acceptance criteria

1. Choosing Dunkel sets `data-theme="paigares-dark"` at once and survives a reload.
2. Choosing a dark theme variant changes its swatch and, while dark, the whole app.
3. Choosing English stores the choice and reloads into English.
4. The tap gesture is off at first (UX-2FTAP: a palm can look like it). Turning it on brings two-finger undo to the editor, turning it off stops it.
5. When `prefs.set` fails, every control (the segmented controls, Stiftart, Farbe, Breite, the switches, the theme fields) shows the stored value again and the message stands under it.
6. Handschrift lesen: choosing Aus stores `reader: "off"`, and the line under it follows `reader_changed` without a reload.
7. Keyboard alone reaches every control in reading order; arrow keys move within radio groups.

## Performance

Row 5: each change is one call.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 3 | 8 | 8 | 7 | 6 | Nein | pass (uncalibrated), tier 8, below the bar after three loops; open findings become issues | [docs/reviews/settings/2026-12-13/](../reviews/settings/2026-12-13/summary.md) |
| 13 December 2026 (fresh round) | 2 | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated), tier 8, every score at the bar; open findings become issues | [docs/reviews/settings/2026-12-13-2/](../reviews/settings/2026-12-13-2/summary.md) |
| 20 December 2026 (with Koppeln) | 3 | | | | | Nein | pass (uncalibrated), rated as part of the round of Koppeln; not blocked after three loops (ADR-0036) | [docs/reviews/settings/2026-12-20/](../reviews/settings/2026-12-20/summary.md) |
| 20 December 2026 (Stift und Textmarker) | 2 | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated) | [docs/reviews/settings/2026-12-20-2/](../reviews/settings/2026-12-20-2/summary.md) |
| 23 December 2026 | 2 | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated), tier 8, every score at the bar; open points become issues | [docs/reviews/settings/2026-12-23/](../reviews/settings/2026-12-23/summary.md) |
| 24 December 2026 (reading program missing or failing) | 2 | 8 | 8 | 8 | 8 | Nein | pass (uncalibrated), tier 8, every score at the bar; open points become issues | [docs/reviews/settings/2026-12-24/](../reviews/settings/2026-12-24/summary.md) |

## Open questions

1. The section Stift und Textmarker changed on 19 December 2026 (four rows became two), built on 20 December 2026; `settings` is rare (bar 8), so the change gets a short round of its own (states `settings-pen` and `settings-marker`). On a 360 px phone the seven inks inside the card wrap into a second row rather than shrink below 48 dp (plan line of 20 December 2026).
2. The Linux pen helper row is decided by the Tauri shell plus `navigator.userAgent`; the app shell could report the platform instead.
