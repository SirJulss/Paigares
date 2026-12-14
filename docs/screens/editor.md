# Screen: Vorlesung, Editor (Lecture editor)

| Field | Value |
| --- | --- |
| Id | `editor` |
| Milestone | Test 1 (20 December 2026) |
| Scope tier | v1; Test 1: Handschrift only (no Beides, Reinschrift, Inhalt, +, search, photos) |
| Spec status | built; first round blocked on 13 December 2026, fresh round running (owner decision) |
| Depends on | `course`; the ink engine `@paigares/ink` (README is the API) |

## Job

The student writes during a 90-minute lecture with the pen on R1 (convertible, niri on Wayland), mostly expanded in landscape and medium upright: several pen switches and undos a minute, the eraser and the lasso a few times per lecture, the page overview and zoom now and then.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns` (canvas exception E2), `vectorlab-ux-skills:surfaces`.

- **Pattern:** canvas exception E2 of `.ux-profile.md`. No panels in Test 1.
- **Anatomy, medium and expanded:** one 56 dp top bar: ‹ Kurs (the course name, as in the plan's tablet bar "[‹ ThI]", in a fixed width with an ellipsis, so Stift 1–4 start at the same x in every course; on a medium window too narrow for the whole bar the width gives way, never for a longer name), Stift 1–4 | Radierer, Lasso, Rückgängig, (Wiederholen) | ⋮: 9 controls at rest, 10 with Wiederholen. Until Test 3 brings the Reinschrift views the bar has no Ansicht (plan, "Ansicht bis Test 3"); zoom and Seitenübersicht are in ⋮, and Ansicht comes back to the bar with Handschrift, Beides and Reinschrift. Below it the desk with the page stack (the ink engine's host). Transient: the page indicator "Vorlesung 8, Seite 3 von 12" at the trailing edge while scrolling (it names the lecture, which no other visible text does on a phone), the selection toolbar next to a lasso selection, popovers, the toast (at the bottom centre, 16 dp above the window's bottom edge and its safe area; plan, "Hinweise unten").
- **Compact (phones, phones sideways):** Test 1 has no reading mode (it needs the Reinschrift), so the editor is always in write mode: a 64 dp bottom bar ‹, Stift 1, Stift 2, Radierer, Rückgängig, (Wiederholen), ⋮ (6 at rest, 7 with Wiederholen); Lasso, Seitenübersicht and zoom move into ⋮. The toast sits 8 dp above the bottom bar. While the Lasso is the tool and nothing is selected, ⋮ shows the pressed look (accent background; its description "Lasso ist an"), so the bar says which tool is active. Once a selection exists, the selection toolbar starts with the Lasso, pressed (pressing it ends the selection and returns to the pen used before), and ⋮ is plain again: one pressed Lasso on screen, not two.
- **Pen popover** (tap the active pen; anchored, non-modal): Stiftart as one segmented control (Füller, Kugelschreiber, Bleistift, Marker, two by two in one frame), Farbe (7 inks in one row at every width, down to 360 px, each a full target; or 5 highlighter colours for the Marker; no colour name beside the heading, the chosen swatch shows it), Breite (slider with the value in mm). No hint text: the pressure note lives in Einstellungen. Changes apply at once to the preset (`prefs.set pens`); a pen-down on the page closes it.
- **Eraser popover** (tap the active eraser): Radierart (Ganze Striche, Genau), Größe (Klein, Mittel, Groß).
- **Selection:** the selected strokes carry a 2 px outline in the lasso colour at 45 % under the ink, and a dashed frame with four corner handles shows their box (for dragging and scaling); no tint fills the box, so unselected ink that crosses it does not look selected.
- **Selection toolbar** (≤ 6): Farbe, Kopieren, Auf Seite verschieben…, Löschen; on compact the pressed Lasso first (ends the selection). On medium and expanded it sits above the selection and flips below when there is no room; on compact it docks 8 px above the bottom bar, in thumb reach, and where it would cover the selection there it sits above the selection. It aligns with the selection's edge on the side of the free hand (left edge for right-handers).
- **Names on touch:** every icon control shows its tooltip (label and shortcut) on mouse and pen hover and on keyboard focus; on touch a long press (500 ms) shows it, and the lift does not run the action. A tap runs at once; nothing shows while the pen is down.
- **View block in ⋮** (until Test 3): Seitenübersicht, then the zoom row (ux-design §8.13): Verkleinern and Vergrößern as icons with their names and shortcuts as tooltips, Seitenbreite as text between them, starting in the text column of the other rows, with its shortcut at its end like the other rows (where a pointer can hover; Strg+0); one row, each a full target. The same entries, order and wording at every width. Ansicht (`view.menu`) stays in the registry for Test 3 with no place at any width, and its shortcut V does nothing until then, so no key opens an empty menu.
- **⋮ menu:** medium and expanded: the view block first, then Einfügen (only with something copied); compact: Lasso and Einfügen first (so ⋮ shows the tool it stands for at its top), then the view block. Then at every width Mit dem Finger schreiben (a checkbox item: the hand icon, and its state as a box at the trailing edge, empty when off), Seite in den Papierkorb, Einstellungen…, and last, behind its own separator, Vorlesung in den Papierkorb: away from Seite in den Papierkorb, so one mis-tap does not take the whole lecture (short round of 13 December 2026). Both trash entries show the toast with Rückgängig.
- **Seitenübersicht:** a full-height sheet (slide-over on medium and expanded, full screen on compact) with one thumbnail per page, the blank page after the last one with a dashed edge and "Leere Seite"; tapping one scrolls there and closes the sheet; Esc closes.
- **Page share:** compact ≥ 80 %, medium ≥ 88 %, expanded ≥ 90 %: only the bar is not page.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-active` and `ui-ux-passive`.

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page stack | `page.loading` | open | the paper draws at once; ink fades in; no spinner over the page |
| | `page.ready` | first page loaded | writable |
| | `page.error` | `page.list` failed | A visible heading "Die Vorlesung lässt sich nicht öffnen" (the screen's H1), "Deine Notizen sind auf diesem Gerät sicher." and the primary button Erneut versuchen, which opens the lecture again; the bar keeps only Zurück (with the course name on medium and expanded), the way back; no tool acts on a page that did not open. No label names a lecture number that was not loaded |
| | `status.error` | a save failed with a retryable error | toast (stays): "Die letzte Änderung ist noch nicht gespeichert. Paigares versucht es weiter, die Tinte bleibt sichtbar."; the op is retried with the same ids. Closed or replaced, the toast comes back with the next change made while saving still fails. A change saved only after the lecture was closed and opened again shows once it is saved |
| | `status.error` | the core refused a change for good | toast (stays): "Die letzte Änderung ließ sich nicht speichern und wurde zurückgenommen. Mach sie noch einmal."; the page shows the ink the core has, so the refused stroke leaves the screen, also on the empty page after the last one |
| | `status.warning` | ink went to a page in the trash (`in_trash`) | toast "Diese Seite liegt im Papierkorb. Die Tinte darauf ist gespeichert." with Seite wiederherstellen |
| Undo | `action.undo` | Rückgängig, Ctrl+Z, two-finger tap | the change reverts and scrolls into view; another lecture or the course opens if the step happened there. Pressed while the pen is down, it runs at the lift and takes back the stroke being written. A page that comes back from the trash shows its ink |
| Trash | `action.undo` | Seite/Vorlesung in den Papierkorb | toast with Rückgängig, 10 s, at the bottom centre (above the bottom bar on compact); it never covers the top of the page |

P5: toasts wait while the pen is down and 2 s after; the UI writes nothing to the DOM while the pen is down. The toast's region is fixed and exists before the text, so nothing moves when a toast appears.

## Compare

No real product opened (UXKIN unreachable). Conventions of pen note apps: a top toolbar of tools with colour dots, the active tool opens its options, undo and redo next to the tools. Paigares differs: four saved pens instead of a tool plus a colour picker (one tap switches tool, colour and width), Redo only after an Undo, and no page counter at rest.

## Copy

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_pen` | Stift 1 | Pen 1 | tooltip; the accessible description names tool and colour |
| `pen_summary` | Füller, Tinte | Fountain pen, ink | accessible description of the pen; sentence case after the comma |
| `action_pen_edit` | Stift anpassen | Edit pen | popover title |
| `pen_type`, `pen_width` | Stiftart, Breite | Pen type, Width | |
| `eraser_mode`, `eraser_stroke`, `eraser_precise` | Radierart: Ganze Striche, Genau | Eraser type: Whole strokes, Precisely | the heading names the choice, like Stiftart |
| `editor_page_of` | Seite 3 von 12 | Page 3 of 12 | indicator, tabular figures |
| `editor_lecture_page_of`, `editor_lecture_blank_page` | Vorlesung 8, Seite 3 von 12; Vorlesung 8, leere Seite | Lecture 8, page 3 of 12; Lecture 8, blank page | the page indicator once the lecture number is known; `editor_page_of` and `editor_blank_page` before |
| `editor_blank_page` | Leere Seite | Blank page | the empty page after the last one (A4): indicator and its Seitenübersicht tile, which has a dashed edge; it becomes Seite n with its first stroke |
| `editor_tools_label`, `editor_pages_label` | Werkzeuge; Seiten von Vorlesung 8 | Tools; Lecture 8 pages | accessible names of the bar and the page stack; the screen is the `main` landmark with a hidden h1 "Vorlesung 8" |
| `editor_title_fallback` | Vorlesung | Lecture | the hidden h1 while neither the lecture nor its course is known, and the page stack's name until the lecture number is; popovers, menus and the page overview sit inside the `main` landmark |
| `editor_error_title` | Die Vorlesung lässt sich nicht öffnen | The lecture can’t be opened | visible H1 of `page.error` |
| `editor_load_error` | Deine Notizen sind auf diesem Gerät sicher. | Your notes are safe on this device. | body of `page.error`, with Erneut versuchen (`action_retry`) |
| `editor_lasso_active` | Lasso ist an | Lasso is on | compact: description of ⋮ while it shows the Lasso |
| `editor_lasso_end` | Beendet die Auswahl | Ends the selection | compact: description of the pressed Lasso in the selection toolbar |
| `editor_back_named` | Theoretische Informatik, zurück | Theoretische Informatik, back | accessible name of Zurück on medium and expanded, where it shows the course name (WCAG 2.5.3: the name starts with the visible text) |
| `action_pages_overview` | Seitenübersicht | Page overview | |
| `action_move_to_page` | Auf Seite verschieben… | Move to page… | |
| `trash_page_moved` | Seite 4 liegt im Papierkorb. | Page 4 moved to trash. | toast |
| `error_save_retry` | see above | | stays until saved |
| `error_change_refused` | Die letzte Änderung ließ sich nicht speichern und wurde zurückgenommen. Mach sie noch einmal. | The last change could not be saved and was taken back. Make it again. | toast (stays) when the core refused a change for good |

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Freq. | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | bar | bar | bar | |
| `pen.1`–`pen.4` | Stift n / Pen n | by tool | 1–4 | M | bar (1–2) | bar | bar | |
| `pen.edit` | Stift anpassen / Edit pen | – | tap active | W | context | context | context | |
| `tool.eraser` | Radierer / Eraser | eraser | E | M | bar | bar | bar | |
| `eraser.edit` | Radierer anpassen / Edit eraser | – | tap active | R | context | context | context | |
| `tool.lasso` | Lasso / Lasso | lasso | L | L | menu | bar | bar | |
| `edit.undo` | Rückgängig / Undo | undo-2 | Mod+Z | M | bar | bar | bar | |
| `edit.redo` | Wiederholen / Redo | redo-2 | Mod+Shift+Z | L | slot | slot | slot | after an Undo |
| `view.menu` | Ansicht / View | file-search | V (inert until Test 3) | L | – | – | – | from Test 3 (Reinschrift views) |
| `view.pages` | Seitenübersicht / Page overview | layout-grid | G | W | menu | menu | menu | |
| `zoom.out`, `zoom.fit`, `zoom.in` | Verkleinern, Seitenbreite, Vergrößern | zoom-out, move-horizontal, zoom-in | Mod+-, Mod+0, Mod+= | L | menu | menu | menu | |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | bar | bar | bar | |
| `edit.paste` | Einfügen / Paste | clipboard-paste | Mod+V | L | menu | menu | menu | something copied |
| `input.finger` | Mit dem Finger schreiben / Write with finger | hand | – | R | menu | menu | menu | |
| `page.trash` | Seite in den Papierkorb | trash-2 | – | W | menu | menu | menu | the page exists |
| `app.settings` | Einstellungen… / Settings… | settings | Mod+, | R | menu | menu | menu | |
| `lecture.trash` | Vorlesung in den Papierkorb | trash-2 | – | W | menu | menu | menu | |
| `sel.colour`, `sel.copy`, `sel.move`, `sel.delete` | Farbe, Kopieren, Auf Seite verschieben…, Löschen | palette, copy, file-input, trash-2 | –, Mod+C, –, Delete | L | context | context | context | a selection |

| Width class | Controls at rest | Budget |
| --- | --- | --- |
| Compact | 6, 7 with Wiederholen | ≤ 8 |
| Medium | 9, 10 with Wiederholen | ≤ 12 |
| Expanded | 9, 10 with Wiederholen | ≤ 12 |
| Selection toolbar; pen popover; eraser popover; ⋮ | 4 (5 on compact with the Lasso); 1 control + content choices; content choices; ≤ 9 (view block 4, Einfügen, Mit dem Finger schreiben, two trash entries, Einstellungen; 10 on compact with the Lasso) | ≤ 6 (menus exempt) |

| Gesture | Action | Visible substitute |
| --- | --- | --- |
| Pinch, ctrl + wheel | zoom 0.25–6 | ⋮ › Vergrößern, Verkleinern |
| Two-finger tap | Rückgängig | Rückgängig |
| Three-finger tap | Wiederholen | Wiederholen |
| Eraser end, barrel button | erase | Radierer |
| Drag a selection or its corner | move, scale | Auf Seite verschieben… |

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready, with ink | demo, Theoretische Informatik › Vorlesung 8 | `editor-ready` |
| Blank lecture | Mitschreiben | `editor-blank` |
| Redo visible | after one Undo | `editor-redo` |
| Pen popover | tap the active pen | `editor-pen` |
| Eraser popover | tap the active eraser | `editor-eraser` |
| Lasso selection | lasso around the demo ink | `editor-selection` |
| ⋮ menu, with the view block | ⋮ | `editor-more` |
| Seitenübersicht | ⋮ › Seitenübersicht | `editor-pages` |
| Toast | Seite in den Papierkorb | `editor-toast` |
| Endless paper | course paper Endlos | `editor-endless` |
| Error | unknown lecture | `editor-error` |
| Dark theme | all of the above | `*-dark` |

## Acceptance criteria

1. Given the demo lecture, when the student draws a stroke with the pen, `ink.add` is called once at pen-up and nothing in the DOM changes while the pen is down.
2. Rückgängig removes the stroke, Wiederholen appears in its reserved slot without moving any other control, and Wiederholen brings the stroke back.
3. Tapping the active pen opens its popover; picking Rot changes the pen's dot at once (2 steps).
4. With the keyboard alone: 1–4, E, L switch tools; Ctrl+Z and Ctrl+Shift+Z undo and redo; G opens the page overview; Ctrl+−, Ctrl+0 and Ctrl+= zoom; V opens nothing until Test 3; Esc closes any popover and returns focus.
5. With touch alone: a finger writes before any pen was seen; a two-finger tap undoes; a three-finger tap redoes.
6. A lasso selection shows at most 4 controls, on the free-hand side (5 on compact, where the pressed Lasso ends the selection).
7. At every width class no control is smaller than 48 px on touch devices, and the page share meets 80/88/90 %.
8. Given an unknown lecture, the screen shows the heading "Die Vorlesung lässt sich nicht öffnen" and Erneut versuchen, and no label names "Vorlesung 0".
9. Until Test 3, at 800x1280 and 1280x800 the bar has no Ansicht (9 controls at rest), and ⋮ starts with Seitenübersicht and the zoom row Verkleinern, Seitenbreite, Vergrößern, in the same order and wording as on compact.
10. At every width, "Seite in den Papierkorb" shows its toast with Rückgängig at the bottom centre: above the bottom bar on compact, else 16 dp above the window's bottom edge; at 1280x800 it sits in the lower half of the window and the bar and the page do not move.
11. ⋮ ends with Einstellungen… and then, behind a separator, Vorlesung in den Papierkorb; with a mouse the zoom row shows Strg+0 at the end of Seitenbreite, and on 412x915 the Seitenbreite label starts at the same x as the other rows' text.

## Performance

Rows 1, 2 (pen path) belong to the ink engine and its bench; the editor adds no DOM write while the pen is down. Row 5: tool switch to visible feedback ≤ 100 ms. Row 7: the first page is loaded before the other pages' ink. Row 12: at rest the editor runs no timer and no animation frame; the page indicator's one hide timer ends 800 ms after the last scroll.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 3 | 9 | 8 | 8 | 8 | Nein | blocked (uncalibrated; Gesamtwirkung and Praktikabilität stay at 8, bar 9) | [docs/reviews/editor/2026-12-13/](../reviews/editor/2026-12-13/summary.md) |
| 13 December 2026 (fresh round after the owner's decision) | 3 | 9 | 9 | 9 | 8 | Nein | pass with the owner's written exception ([decision](../reviews/editor/2026-12-13-2/decision.md)), uncalibrated; counts on 412x915; Minimalismus 8 on 800x1280 and 1280x800, R1 8 in all four, Praktikabilität 8 everywhere | [docs/reviews/editor/2026-12-13-2/](../reviews/editor/2026-12-13-2/summary.md) |
| 13 December 2026 (confirming round after Ansicht left the bar) | 1 | 9 | 9 | 9 | 8 | Nein | blocked (uncalibrated; Praktikabilität 8 everywhere, R1 Gesamtwirkung 8 in both themes; bar 9; Test 1 runs under the owner's written exception, [decision](../reviews/editor/2026-12-13-2/decision.md)) | [docs/reviews/editor/2026-12-13-3/](../reviews/editor/2026-12-13-3/summary.md) |
| 13 December 2026 (confirming round after the toast and menu fixes) | 1 | 9 | 9 | 9 | 8 | Nein | pass under the owner's written exception (uncalibrated; no new defect, the toast defect of the round before fixed; Praktikabilität 8 everywhere, R1 Gesamtwirkung 8 in both themes; [decision](../reviews/editor/2026-12-13-2/decision.md)) | [docs/reviews/editor/2026-12-13-4/](../reviews/editor/2026-12-13-4/summary.md) |

## Open questions

1. Decided on 13 December 2026 (plan, "Ansicht bis Test 3"): until Test 3 the bar has no Ansicht, and zoom and Seitenübersicht are in ⋮ at every width. Ansicht returns to the bar with the Reinschrift views; a short round checks the editor after the change (`docs/reviews/editor/2026-12-13-3/`).
2. The pen popover has no pressure curve: `PenPreset` has no field for it and the ink engine has no setting. Needs a model field and an engine option first.
3. Compact has no reading mode in Test 1 (no Reinschrift), so "Fertig" is replaced by ‹.
