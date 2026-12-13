# Screen: Einstellungen (Settings)

| Field | Value |
| --- | --- |
| Id | `settings` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1; Test 1 shows only Darstellung, Sprache, Schreiben and the Linux pen helper |
| Spec status | built; the official beauty round has not run |
| Depends on | none |

## Job

A few times per semester the student changes the theme, the language, a saved pen, the gestures, the writing hand or the finger mode; mostly on R1 with pen or mouse. A rare screen (tier 8).

## Pattern

- **Pattern:** Settings (Pattern 5). One column capped at the page width, stacked sections; no section nav (three sections fit on one screen at 1280 × 800).
- **Anatomy:** header: ‹ Zurück, H1 "Einstellungen". Sections:
  1. **Darstellung:** Hell oder dunkel (System, Hell, Dunkel as a segmented control); two theme cards, Helles Thema and Dunkles Thema, each on the current surface with a page sample (paper and three inks) rendered in that theme, the sample of the tone in use ringed in the accent, and a select with the variants of its tone (19 in total; "angepasst" marks adjusted ones).
  2. **Sprache:** System, Deutsch, English (radio group; "System" as in Darstellung); a hint that the app reloads.
  3. **Schreiben:** Stifte (four rows: dot with a ring in the strong border colour, name "Füller, Tinte", a chevron; each opens the same pen editor as the editor's popover); Gesten (two switches); Schreibhand (Rechts, Links); Mit dem Finger schreiben (Automatisch, Immer); Linux-Stifthelfer (Automatisch, Aus), shown only on Linux.
- Every control saves itself (`prefs.set`), no save button; a failure shows under the control and the old value returns.
- **Narrow line:** one column at full width; theme cards stack.

## Behaves

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page | `page.loading` | `prefs.get` after 100 ms | skeleton sections |
| | `page.ready` | loaded | the form |
| | `page.error` | `prefs.get` failed | message with Erneut versuchen |
| Control | `status.error` | `prefs.set` failed | "Die Einstellung ließ sich nicht speichern. Versuche es erneut." under the control |

## Compare

No real product opened (UXKIN unreachable). Platform settings lists group by topic with instant toggles; Paigares does the same and keeps only what Test 1 can do.

## Copy

| Key | Deutsch | English |
| --- | --- | --- |
| `settings_title` | Einstellungen | Settings |
| `settings_appearance`, `appearance_mode` | Darstellung; Hell oder dunkel | Appearance; Light or dark |
| `theme_light`, `theme_dark` | Helles Thema; Dunkles Thema | Light theme; Dark theme |
| `settings_language`, `language_hint` | Sprache; Paigares lädt neu, sobald du die Sprache wechselst. | Language; Paigares reloads when you switch the language. |
| `settings_pens`, `settings_gestures` | Stifte; Gesten | Pens; Gestures |
| `gesture_taps` | Mit zwei Fingern tippen macht rückgängig, mit drei wiederholt | Two-finger tap undoes, three-finger tap redoes |
| `gesture_barrel` | Radierende und Seitentaste radieren | Eraser end and barrel button erase |
| `settings_hand`, `hand_hint` | Schreibhand; Die Auswahlleiste erscheint auf der Seite der freien Hand. | Writing hand; The selection bar appears on the side of your free hand. |
| `settings_finger`, `finger_hint` | Mit dem Finger schreiben; Automatisch: Ein Finger schreibt, bis Paigares einen Stift erkennt. Danach scrollen Finger nur. | Write with finger; Automatic: … |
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
| Pen editor open | Stifte › Stift 2 | `settings-pen` |
| Loading | `latency=1500` | `settings-loading` |
| Error | `?mock=fail` | `settings-error` |
| Dark theme | all above | `*-dark` |

## Acceptance criteria

1. Choosing Dunkel sets `data-theme="paigares-dark"` at once and survives a reload.
2. Choosing a dark theme variant changes its card's sample and, while dark, the whole app.
3. Choosing English stores the choice and reloads into English.
4. Turning off the tap gesture stops two-finger undo in the editor.
5. Keyboard alone reaches every control in reading order; arrow keys move within radio groups.

## Performance

Row 5: each change is one call.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | 1 | | | | | | not run | none yet |

## Open questions

1. The Linux pen helper row is decided by `navigator.userAgent`; the app shell could report the platform instead.
