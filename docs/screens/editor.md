# Screen: Vorlesung, Editor (Lecture editor)

| Field | Value |
| --- | --- |
| Id | `editor` |
| Milestone | Test 1 (20 December 2026); bar changes of 19 December 2026: Stift and Textmarker with the next build, "+" and the Reinschrift button with Test 3 (31 December 2026) |
| Scope tier | v1; Test 1: Handschrift only (no Beides, Reinschrift, Inhalt, +, search, photos) |
| Spec status | built for Test 1; of the bar of 19 December 2026 (owner decisions 1, 2 and 4 of that day, plan "Entscheidungen beim Bau") the Stift and the Textmarker are built (20 December 2026), and "+" with PDF… and the slides under the ink (20 December 2026; Bild… and the placing of an image follow), and the Reinschrift button (20 December 2026); round of 23 December 2026 on the bar and ⋮ |
| Beauty tier | frequent (bar 9): Stift, Textmarker, Radierer and Rückgängig are M at rest (ADR-0036) |
| Depends on | `course`; the ink engine `@paigares/ink` (README is the API); from Test 3 `latex-panel` (the Reinschrift beside the page), `export` (from ⋮) and `pdf-import` (its editor entry moves into "+") |

## Job

The student writes during a 90-minute lecture with the pen on R1 (convertible, niri on Wayland), mostly expanded in landscape and medium upright: many switches between the pen and the highlighter and several undos a minute, the eraser and the lasso a few times per lecture, an image or the slide PDF now and then, a look at the Reinschrift beside the page after a formula, the page overview and zoom now and then.

## Pattern

Skills: `vectorlab-ux-skills:page-patterns` (canvas exception E2), `vectorlab-ux-skills:surfaces`.

- **Pattern:** canvas exception E2 of `.ux-profile.md`. From Test 3 one panel: the Reinschrift beside the page, following the Split Pane rules of E2 (its own spec, `docs/screens/latex-panel.md`). Inhalt (the outline) comes with 0.6 and is not in this spec.
- **What changed on 19 December 2026** (owner decisions, plan "Entscheidungen beim Bau"):
  1. One Stift and one Textmarker replace the four saved pens (Stift 1–4).
  2. "+" sits in the bar: pick an image or a PDF and drag the image straight to its place on the page.
  3. Export stays in ⋮ and gets its own surface (`docs/screens/export.md`).
  4. A Reinschrift button (the owner's "LaTeX button") sits directly left of ⋮ at the right end of the bar. It slides the Reinschrift in from the right, beside the handwriting.

Answers of the owner on 19 December 2026 (PR #38): the button is named "Reinschrift" with the Lucide icon `sigma` (Σ), no new glossary term; "+" ships with Test 3; a PDF through "+" is always appended as pages. The remaining questions are decided by this spec's recommendations, marked "default, owner may change".

### Anatomy, medium and expanded

One 56 dp top bar, in this order:

| Group | Controls | From |
| --- | --- | --- |
| Back | ‹ Kurs (the course name, as in the plan's tablet bar "[‹ ThI]", in a fixed width, so Stift starts at the same x in every course; a longer name takes a second line and is cut with an ellipsis only after two (round of 23 December 2026: "Interkulturelle Kommu…" stood beside an empty bar); on a medium window too narrow for the whole bar the width gives way, never for a longer name, below two syllables' room the name stays on one line, and where fewer than about six letters fit (600 dp with touch) only the arrow is left, as on a phone, with the whole name for screen readers) | Test 1 |
| Writing | Stift, Textmarker | next build |
| Editing | Radierer, Lasso, Rückgängig, (Wiederholen) | Test 1 |
| Right end | +, Reinschrift, ⋮ | Test 3 for + and Reinschrift |

- **Controls at rest:** 7 until Test 3 (8 with Wiederholen); 9 from Test 3 (10 with Wiederholen). Even gaps of 8 dp between all controls (bar round of 20 December 2026: they were 0, 8 and 0 between the tools); the right-end group is aligned to the trailing edge, so Reinschrift and ⋮ never move when Wiederholen appears.
- **The active tool** shows the accent's tint inside a hairline in the accent, so it stands out from the bar by at least 3:1 in every theme (the tint alone measured 1.2:1 on the light bar). The active Stift, the active Textmarker and the active Radierer also show a small caret at the button's end, pointing where their popover opens (down from the top bar, up from a phone's bottom bar): the plan's "tap the active pen" made visible, the same for every tool with options (the Radierer since bar round 2 of 20 December 2026). The three buttons are 48 dp wide also with a mouse, with the icon toward the start and one column beside it for the caret, level with the icon's top, so the caret clears the icon and taking a tool moves nothing. The tint stays while the button is pressed and while its popover is open (round of 23 December 2026: the grey of an open menu read as a tool that was let go).
- **The ink dot** of the Stift and the Textmarker is 8 dp, beside the glyph on its base line and not on it, so the nib and the highlighter's chisel stay whole (bar round 2 of 20 December 2026: the 12 dp dot on the corner hid half of the Textmarker). It has the same place on both tools, under the caret in the same column, with room to the glyph and to the button's edge (round of 23 December 2026). It shows the ink as it lands on the page in the middle of the view: over a slide, which is light paper in every theme, the light theme's ink with a gap in the paper's colour around it. The Stift popover's swatches show the same inks.
- **Reinschrift replaces Ansicht** (default, owner may change: the owner decided the button, not the end of the Ansicht menu). The plan's Ansicht menu (`view.menu`: Handschrift, Beides, Reinschrift, "7 Lesarten prüfen", Inhalt, Seitenübersicht) does not come back to the bar. The Reinschrift button is its replacement: closed panel is the plan's Handschrift, open panel is Beides, the panel's Vollbild is Reinschrift. The count "7 Lesarten prüfen" is the first row of the panel (`latex-panel.md`); Seitenübersicht and zoom stay in ⋮ as since 13 December 2026. Inhalt finds its place with 0.6 (open question 1).
- **Below the bar** the desk with the page stack (the ink engine's host). The paper and its grid are drawn in tiles at one scale at a time: a lecture opens at the zoom its page fits at, and after a zoom the tiles of the new scale appear together once the screen is painted at it, never one by one beside stretched tiles of the old scale (bar round 2 of 20 December 2026; `packages/ink/src/render/tiles.ts`). With the panel open (from Test 3), the panel takes the right part of the window under the bar (widths in `latex-panel.md`); the bar keeps its full width and its order.
- **Transient:** the page indicator "Vorlesung 8, Seite 3 von 12" at the trailing edge of the page column while scrolling (it names the lecture, which no other visible text does on a phone; a screen reader hears the same text once the scroll has come to rest, and finds it as the description of the pages), the selection toolbar next to a lasso selection or a placed image, popovers, the toast (bottom centre, 16 dp above the window's bottom edge and its safe area; plan, "Hinweise unten").

### Anatomy, compact (phones, phones sideways)

Test 1 has no reading mode (it needs the Reinschrift), so the editor is in write mode: a 64 dp bottom bar.

| | Bar | At rest |
| --- | --- | --- |
| Until Test 3 | ‹, Stift, Textmarker, Radierer, Rückgängig, (Wiederholen), ⋮ | 6, 7 with Wiederholen |
| From Test 3 | the same; Reinschrift is in ⋮ | 6, 7 with Wiederholen |

- **The phone keeps two writing tools**, as the plan's "Handy 2" did: Stift and Textmarker are exactly those two.
- **Reinschrift is in ⋮ on compact** until the phone's reading mode has its spec (open question 2): with it in the bar, 8 controls of 48 dp plus the gaps overflow a 360 px phone.
- **"+" is in ⋮ on compact** (the plan's compact ⋮ already holds "Hinzufügen"): with "+" in the bar, compact would have 8 controls with Wiederholen, and 8 targets of 48 dp plus the gaps overflow a 360 px phone. While a PDF is the one thing to add, the row reads PDF hinzufügen… and opens the file dialog. Default, owner may change: placing images is a desk and tablet job.
- Lasso, Seitenübersicht and zoom are in ⋮. While the Lasso is the tool and nothing is selected, ⋮ shows the pressed look (accent background; its description "Lasso ist an"), so the bar says which tool is active. Once a selection exists, the selection toolbar starts with the Lasso, pressed (pressing it ends the selection and returns to the tool used before), and ⋮ is plain again: one pressed Lasso on screen, not two.
- **Reinschrift on compact** (⋮ › Reinschrift) opens the panel full screen (E2: on compact a panel becomes a sheet). Its header has "7 Lesarten prüfen" and Schließen; Vollbild does not exist there. The page and the bar behind it are inert, Esc closes it, and the focus returns to ⋮. The phone's reading mode of the plan (Reinschrift first, bottom bar Schreiben, Inhalt, Suchen, Foto, Mehr) is a screen of its own, specified once Test 3 brings the Reinschrift (open question 2).
- The toast sits 8 dp above the bottom bar.

### Popovers and surfaces

- **Stift popover** (tap the active Stift; anchored, non-modal): Stiftart as one segmented control in one row, names only, the same as in Einstellungen (Füller, Kugelschreiber, Bleistift; the Marker left the Stiftart, it is the Textmarker now), Farbe (7 inks spanning the column, in one row wherever seven full targets fit, else four and three, never below 48 dp; the chosen colour's name at the label's end in muted text, as Breite shows "0,5 mm"; the chosen swatch's outer ring ends on the edge the labels, the segments and the slider share), Breite (slider with the value in mm; its track in the strong border colour, at least 3:1 on the popover, filled in the accent up to the thumb; the value follows the drag and is stored at the release). No hint text: the pressure note ("Der Füller reagiert auf Druck.") lives in Einstellungen. Changes apply at once (`prefs.set pens`); a pen-down on the page closes the popover. The popover is 336 dp wide on medium and expanded.
- **Popovers on a phone** (Stift, Textmarker, Radierer, the selection's Farbe and Auf Seite verschieben…, ⋮): inside the page's 16 dp side margins and 8 dp above the bottom bar, like the selection toolbar; the Stift, Textmarker and Radierer popovers span the page's width between the margins (bar round of 20 December 2026; the Radierer's in round 2).
- **Room for popovers and menus** (every one, also outside the editor; round of 23 December 2026: at 915x412 the last entries of ⋮ lay outside the window): a popover or menu starts beside the bar, never on it, and is never taller than the room between the bar and the window's edge, safe areas included. What does not fit scrolls inside it, the focused entry comes into view, an edge with more behind it is shaded, and the page behind does not scroll. ⋮ on a phone opens at the entry next to its button.
- **Edges of floating surfaces** (popovers, phone sheets, ⋮, the selection toolbar): the token `float-edge`, the same for every menu, popover, card, dialog and sheet of the app: on a light theme the hairline `border`, with the soft shadow `shadow-2`; on a dark theme, which has no shadow, a line of 1.6:1 on the surface it frames (1.73:1 on the paper of the house theme; the hairline measured 1.25:1 against the paper grid's 1.31:1, bar round 2 of 20 December 2026, and the strong border was the loudest line on the screen, design round of 23 December 2026), plus the dark themes' top highlight.
- **Textmarker popover** (tap the active Textmarker): Farbe (5 highlighter colours, swatches in their bright base colour, E8, at the inks' pitch from the same left edge, so the two popovers share one swatch rhythm; bar round 2 of 20 December 2026), Breite (slider in mm). The same frame and order as the Stift popover, without Stiftart.
- **Eraser popover** (tap the active eraser, which shows its caret): Radierart (Ganze Striche, Genau), Größe (Klein, Mittel, Groß). On a phone the same full-width sheet as the Stift's.
- **"+" popover** (from Test 3; tap "+" or press I; anchored under "+", non-modal): a short menu of content choices, each a 48 dp row with icon and name: Bild… and PDF…. **While there is one thing to add, there is no menu:** until Bild… comes, "+", I and the row in compact ⋮ open the PDF dialog directly and are named after it, PDF hinzufügen… (round of 23 December 2026: a menu of one row cost a tap for every PDF); the menu is back by itself with the second entry. The later entries of the plan's "+" sheet (Text, Code, Tabelle and the templates) join it in the order of the course's Fachprofil when their release brings them (getippte Textbox and Foto with 0.6, templates with 0.7). Choosing Bild… or PDF… opens the system file dialog; cancelling it returns focus to "+".
- **Placing an image** (from Test 3): see "Placing an image" below.
- **Selection:** the selected strokes carry a 2 px outline in the lasso colour at 45 % under the ink, and a dashed frame with four corner handles shows their box (for dragging and scaling); no tint fills the box, so unselected ink that crosses it does not look selected. A selected image shows the same frame and handles; scaling an image keeps its aspect ratio.
- **Selection toolbar** (≤ 6): Farbe, Kopieren, Auf Seite verschieben…, Löschen; Farbe is absent when only images are selected; on compact the pressed Lasso first (ends the selection). On medium and expanded it sits above the selection and at least 8 px below the top bar, and below the selection when there is no room above (bar round of 20 December 2026: at 800x1280 it covered the bar by 8 px); on compact it docks 8 px above the bottom bar, in thumb reach, inside the page's 16 px margins, and where it would cover the selection there it sits above the selection. It aligns with the selection's edge on the side of the free hand (left edge for right-handers).
- **Names on touch:** every icon control shows its tooltip (label and shortcut) on mouse and pen hover and on keyboard focus; on touch a long press (500 ms) shows it, and the lift does not run the action. A tap runs at once; nothing shows while the pen is down. A press puts the tooltip away until the pointer or the focus comes back, so it never hangs over what the press opened (rating of 23 December 2026).
- **⋮ menu:** one list from the ⋮ button outward with one separator only, before the two trash entries at the far end (bar round of 20 December 2026: a hairline under every row read as a list of groups, and the two trash entries stood apart). Medium and expanded, top down: the view block (Seitenübersicht, then the zoom row: Verkleinern as an icon in the icon column, the zoom in percent, Vergrößern as an icon, and Seitenbreite at the end of the row, each action a full target (48 dp on touch, 40 with a mouse) without a frame, as every other row; the icons have their names and shortcuts as tooltips, Seitenbreite has Strg+0, so the shortcut column of the other rows keeps one straight edge. The menu stays open for the next step, and a screen reader hears "Zoom 160 %" after each (round of 23 December 2026: three steps cost six taps without a readout, and the row had the menu's only frames; bar round 2 of 20 December 2026: a label beside − and + read as the row's name)), then Suchen (`find.open`, Mod+K; `search.md`), then Einfügen (only with something copied), then Exportieren… (from Test 3; `export.md`), then Mit dem Finger schreiben (a checkbox item: the hand icon, and its state as a box at the trailing edge, empty when off; it shows what is true, so it is checked on a device that has not seen a pen, where a finger writes by itself; taking the check away there makes fingers scroll only, as after the first pen), Einstellungen…, the separator, Seite in den Papierkorb and last Vorlesung in den Papierkorb (the far end from the frequent entries, so one mis-tap there does not take the whole lecture; short round of 13 December 2026). Compact: ⋮ opens upward from the bottom bar, so the list runs from the bottom up: next to the button the Lasso, Hinzufügen… and Reinschrift (both from Test 3) and Einfügen, then the view block, Mit dem Finger schreiben and Einstellungen…, and at the top, behind the separator, Seite in den Papierkorb and Vorlesung in den Papierkorb, the lecture topmost. Focus starts at the entry next to the button. Both trash entries show the toast with Rückgängig. Until Test 3, PDF importieren… stays in ⋮ after Einfügen, as `pdf-import.md` specifies for Test 2; from Test 3 it leaves ⋮ for "+" › PDF… (one route, not two).
- **Seitenübersicht:** a full-height sheet (slide-over on medium and expanded, full screen on compact) with one thumbnail per page, the blank page after the last one with a dashed edge and "Leere Seite"; tapping one scrolls there and closes the sheet; Esc closes.
- **Page share** with the panel closed: compact ≥ 80 %, medium ≥ 88 %, expanded ≥ 90 %: only the bar is not page. With the panel open the page share is the panel spec's (`latex-panel.md`); the student chose to see both.

### Placing an image (from Test 3)

Owner decision 2: tap "+" in the bar, pick an image, drag it to the place on the page where it belongs.

1. **Pick:** "+" › Bild… opens the system file dialog for PNG, JPEG and WebP. On the desktop a file dragged from the file manager onto a page does the same in one move and lands where it is dropped (see `pdf-import.md` for the drop hint).
2. **Appears selected:** the image appears at once on the page that fills most of the view, centred in the visible part of that page, at its own size but at most 60 % of the page width (never scaled up). It is selected: the dashed frame with four corner handles, and the selection toolbar. A screen reader hears "Bild hinzugefügt. Ziehe es an seine Stelle oder verschiebe es mit den Pfeiltasten."
3. **Drag to place:** pen, finger or mouse drag the image anywhere on the page, also to another page of the lecture by dragging past the page edge (the view scrolls at the edge as for a lasso selection). While the pen is down, the image, its frame and the edge scroll move only on the ink engine's canvas and view transform: no DOM write and no core call; the selection toolbar stays where it was and follows at the lift, and the core gets the new position at the lift; the arrow keys move it by 1 mm, with Shift by 10 mm.
4. **Resize:** the corner handles scale it with a fixed aspect ratio, from 10 mm on its shorter side to the page width.
5. **Done:** tapping or writing outside the image (at the lift of that contact), Esc or Enter ends the placement. There is no Fertig button and no placement mode to leave: a placed image is simply a selection.
6. **Later:** the Lasso selects an image whose centre lies inside the loop; it then moves, scales, copies, moves to another page or goes away (Löschen) like ink. The eraser never erases an image.

Rules:

- **One undo step.** Inserting the image together with every move and resize until the placement ends is one journal step; Rückgängig removes the image entirely. Each later lasso move or scale is its own step, as for ink.
- **The pen is never blocked.** During the placement a pen-down on the image or a handle moves or scales it; a pen-down anywhere else starts a stroke in the same contact, so no stroke is lost and no extra tap is needed. The placement ends at that stroke's lift, not at the pen-down: while the pen is down, the journal is not committed, the core is not called and the DOM does not change (CLAUDE.md §3); at the lift the core receives the stroke and closes the placement step, and the frame and the toolbar go in the same frame. Nothing waits for the file: the image is read and stored before it appears (typically well under 100 ms on R1 for a photo; budget row 5), and a pen-down during that time writes normally and the image appears after the lift.
- **Ink stays on top.** Images lie under all ink on their page, so writing on an image works and the highlighter marks it.
- **What is stored:** the file as a blob (BLAKE3, unchanged) and one item of the plan's existing kind `photo` in the page's `items` (plan, "Datenmodell und Speicher": `photo (processed, original mit Ablauf, quad, filter, mask)`): `processed` is the file's blob, there is no `original`, the quad is the whole image, no filter, no mask. The kind fits; what the plan does not list is the item's place on the page (rectangle and z-order, which every item needs) and a size limit for one image. Both are an open item for an architecture line before the build (open question 5). Exports carry it: the Handschrift-PDF and the image export draw it, the Lern-PDF and the LaTeX project include it as a figure (`graphicx`), recognition reads none of it (S, plan "Vorlesungsinhalte").
- **PDF via "+"** runs the import of `pdf-import.md`: its pages are appended to the open lecture, also for a one-page PDF (owner, 19 December 2026), with the progress card and the toast with Rückgängig. A PDF page is never placed as a picture.

### Three concepts for placing an image (CLAUDE.md, "An open design question")

| Concept | What happens | For | Against |
| --- | --- | --- | --- |
| A, appears selected | The image appears in the visible part of the page, selected; drag it where it belongs | works with pen, finger, mouse and keyboard; no new mode; the selection frame is already known from the lasso | one drag after the file dialog |
| B, follows the pointer | The image hangs at the pointer until a tap drops it | one tap places it with a mouse | no hover on touch; the pen's next contact is ambiguous (drop or write?); fails P6 |
| C, tray to drag from | The file goes into a tray in the "+" popover; the student drags its thumbnail onto the page | drag and drop in the literal sense | an extra surface on the page; a long drag from the bar across the page; awkward with a finger |

Recommendation and spec: A. It is the owner's "drag it straight to the place" with every input, and the pen never has to guess what its next contact does.

## Keyboard map

Single-letter shortcuts work only while the page has focus and can be switched off (Einstellungen › Barrierefreiheit). New on 19 December 2026 in bold.

| Key | Action | Note |
| --- | --- | --- |
| **1** | Stift | was Stift 1 |
| **2** | Textmarker | was Stift 2; **3 and 4 do nothing** from the next build, so no key switches to a pen that no longer exists |
| E | Radierer | |
| L | Lasso | |
| **I** | "+": the PDF dialog, or the popover once there is more than one thing to add | the plan's key for `insert.sheet`; from Test 3 |
| **V** | Reinschrift panel open or closed | the plan's key for Ansicht (inert since 13 December 2026); from Test 3 |
| **F** | Vollbild of the panel on or off | only while the panel is open on medium and expanded; does nothing otherwise. Mod+F stays Suchen (`search.md`) |
| G | Seitenübersicht | |
| Mod+Z, Mod+Shift+Z | Rückgängig, Wiederholen | |
| Mod+−, Mod+0, Mod+= | Verkleinern, Seitenbreite, Vergrößern | |
| Mod+C, Mod+V, Delete | Kopieren, Einfügen, Löschen | the selection, also a selected image |
| Arrow keys, Shift+arrow keys | move a selection or a placed image by 1 mm or 10 mm | |
| Enter, Esc | end the placement of an image | Esc also closes any popover and returns focus; with the panel in Vollbild, Esc returns to Beides; on phones Esc closes its sheet |
| **Mod+O** | "+" (PDF hinzufügen…) | `pdf-import.md` (Test 2: ⋮ › PDF importieren…) |
| **Mod+Shift+E** | Exportieren… | `export.md`; not Mod+E, which browsers use for the address bar |
| Mod+K, Mod+F | Suchen | `search.md` |
| Mod+, | Einstellungen… | |
| Alt+← | Zurück | |

**Text fields:** no single-letter or digit shortcut acts while focus is in a text field (the panel's LaTeX field, the search field, a rename field). In the LaTeX field only Enter (save), Shift+Enter (new line) and Esc (cancel) act; the Mod shortcuts of the field itself (Mod+Z inside the text, Mod+C, Mod+V) stay the field's own.

**Built (23 December 2026):** the whole bar: Stift, Textmarker, "+" with the PDF import, the Reinschrift button and the panel. 9 controls at rest on medium and expanded, 10 with Wiederholen, 12 with the panel open and Wiederholen. The key scope is the field `keys` on `Action` (`scope` already names what an action works on).

**Scope for the build pull request:** `checkShortcuts` in `budget.ts` has no focus scope today, so "1" for Stift and "1" for the first alternative would be reported as a conflict (or, worse, both would fire). The build pull request adds a field `scope: 'page' | 'panel' | 'field' | 'global'` to `Action` (`types.ts`): single-letter and digit keys are `page` or `panel`, Mod shortcuts are `global`; `checkShortcuts` reports two actions with the same key only when their scopes overlap (`global` overlaps all), and a test proves that a single-letter shortcut never fires with focus in a `field`. Until then the claim "no conflict" holds only per scope.

Inside the panel the keys of the check list (1 to 3 pick an alternative, J and K move between blocks, E edits; product spec §6.4) act only while focus is in the panel (scope `panel`), so they never switch the pen; the page's 1, 2 and E act only while the page has focus (scope `page`). The scoping is part of `latex-panel.md`.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with `ui-ux-active`, `ui-ux-passive` and `ui-ux-dialog` (for the "+" popover and the panel's entry).

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| Page stack | `page.loading` | open | the paper draws at once; ink fades in; no spinner over the page |
| | `page.ready` | first page loaded | writable |
| | `page.error` | `page.list` failed | A visible heading "Die Vorlesung lässt sich nicht öffnen" (the screen's H1), "Deine Notizen sind auf diesem Gerät sicher." and the primary button Erneut versuchen, which opens the lecture again; the bar keeps only Zurück (with the course name on medium and expanded), the way back; no tool acts on a page that did not open. No label names a lecture number that was not loaded |
| | `status.error` | a save failed with a retryable error | toast (stays): "Die letzte Änderung ist noch nicht gespeichert. Paigares versucht es weiter, die Tinte bleibt sichtbar."; the op is retried with the same ids. Closed or replaced, the toast comes back with the next change made while saving still fails. Closed and opened again meanwhile, the lecture shows the strokes that still wait, on their pages, and what is written, erased or undone there is saved after them. Closing the window meanwhile saves first; what is still not saved after 3 s is named in a confirmation (on any screen, `ConfirmDialog`): "Deine letzte Änderung ist nicht gespeichert", with Weiterschreiben (the filled button, first focus, Esc) and Trotzdem schließen (the danger button without a fill). While the question is open the window closes by itself once everything is saved ("Wartest du hier, versucht Paigares es weiter und schließt dann von selbst. Schließt du trotzdem, geht verloren, was du zuletzt geschrieben oder geändert hast."); after Weiterschreiben it stays open. The toast is hidden as long as the question is open, since it says the same |
| | `status.error` | the core refused a change for good | toast (stays): "Die letzte Änderung ließ sich nicht speichern und wurde zurückgenommen. Mach sie noch einmal."; the page shows the ink the core has, so the refused stroke leaves the screen, also on the empty page after the last one |
| | `status.warning` | ink went to a page in the trash (`in_trash`) | toast "Diese Seite liegt im Papierkorb. Die Tinte darauf ist gespeichert." with Seite wiederherstellen |
| Undo | `action.undo` | Rückgängig, Ctrl+Z, two-finger tap | the change reverts and scrolls into view; another lecture or the course opens if the step happened there. Pressed while the pen is down, it runs at the lift and takes back the stroke being written. A page that comes back from the trash shows its ink. An image placement is one step |
| Trash | `action.undo` | Seite/Vorlesung in den Papierkorb | toast with Rückgängig, 10 s, at the bottom centre (above the bottom bar on compact); it never covers the top of the page |
| "+" popover | `action.pick` | Bild… or PDF… | the system file dialog; cancel changes nothing and returns focus to "+" |
| Image | `insert.placing` | a file was chosen | the image selected in the visible part of the page (above); a polite announcement |
| | `insert.done` | the lift of a tap or stroke outside, Esc, Enter | the frame goes; no toast (the image on the page is the result) |
| | `insert.unsupported` | a chosen or dropped file that is neither a PDF nor a PNG, JPEG or WebP image | toast (stays): "Paigares fügt hier nur PDFs und PNG-, JPEG- und WebP-Bilder hinzu." The one editor message for every unsupported file (`pdf-import.md` uses it in the editor). Nothing was added |
| | `insert.multiple` | several files dropped at once, also an image with a PDF | toast (stays): "Lege eine Datei nach der anderen ab." Nothing of the drop is added, so a mixed drop never half succeeds |
| | `insert.tooLarge` | over the core's limit | toast (stays): "Das Bild hat {size}, erlaubt sind {limit}." and "Verkleinere es und füge es erneut hinzu." Nothing was added |
| | `insert.unreadable` | a broken image file | toast (stays): "Paigares kann dieses Bild nicht lesen." Nothing was added |
| | `insert.saveFailed` | the store could not write | toast (stays): "Das Bild ließ sich nicht speichern. Es wurde nichts hinzugefügt." with Erneut versuchen. The ink is untouched |
| Reinschrift button | `panel.open`, `panel.close` | tap, V | the panel slides in from the right, on medium from below (200 ms, `transform` only; instant with reduced motion) or out; the button shows the pressed state while open; focus stays where it was (on the button when it was pressed by tap or key) |

P5: toasts wait while the pen is down and 2 s after; the UI writes nothing to the DOM while the pen is down (the panel included). The toast's region is fixed and exists before the text, so nothing moves when a toast appears.

## Compare

Skill: `ui-design-review:ui-compare`. The UXKIN tools were not connected in this session (only their sign-in tool was offered), so no real product was opened; this compares with platform conventions only and describes no screen nobody looked at.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | not opened | unknown |
| Notability | not opened | unknown |
| OneNote or Samsung Notes | not opened | unknown |
| Xournal++ or another open-source peer | not opened | unknown |

Conventions of pen note apps: a top toolbar with a pen, a highlighter and an eraser as separate tools, each opening its options when tapped while active; an insert button that opens a short menu (image, PDF, text); an inserted image appears selected with handles; side panels open from the trailing edge. Paigares now follows the pen-plus-highlighter convention instead of four saved pens (owner decision 1), keeps Redo only after an Undo and no page counter at rest, and places the image without a placement mode.

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages. Proposed keys only; `packages/i18n` does not change in this pull request. Keys of Test 1 that stay are listed once at the end.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `action_pen` | Stift | Pen | tooltip and label; replaces "Stift 1" to "Stift 4"; the accessible description names type and colour |
| `action_highlighter` | Textmarker | Highlighter | new term; see the glossary note below |
| `pen_summary` | Füller, Tinte | Fountain pen, ink | accessible description of the Stift; sentence case after the comma |
| `highlighter_summary` | Gelb | Yellow | accessible description of the Textmarker: its colour |
| `action_pen_edit` | Stift anpassen | Edit pen | popover title |
| `action_highlighter_edit` | Textmarker anpassen | Edit highlighter | popover title |
| `pen_type`, `pen_colour`, `pen_width` | Stiftart, Farbe, Breite | Pen type, Colour, Width | the Textmarker popover uses Farbe and Breite |
| `action_insert` | Hinzufügen | Insert | tooltip of "+" (glossary: Hinzufügen, never Einfügen) |
| `action_insert_menu` | Hinzufügen… | Insert… | compact ⋮ row; "…" because a choice follows |
| `insert_image` | Bild… | Image… | "+" row |
| `insert_pdf` | PDF… | PDF… | row of the "+" popover; runs `pdf.import` |
| `action_insert_pdf` | PDF hinzufügen… | Insert PDF… | "+" and its row in compact ⋮ while a PDF is the one thing to add |
| `zoom_percent` | {percent} % | {percent}% | the readout in the zoom row |
| `zoom_label` | Zoom {percent} % | Zoom {percent}% | the zoom row's name, and what a screen reader hears after a step |
| `insert_image_placed` | Bild hinzugefügt. Ziehe es an seine Stelle oder verschiebe es mit den Pfeiltasten. | Image added. Drag it into place or move it with the arrow keys. | live region only, never visible |
| `error_editor_file_type` | Paigares fügt hier nur PDFs und PNG-, JPEG- und WebP-Bilder hinzu. | Paigares adds only PDFs and PNG, JPEG and WebP images here. | editor only; replaces `error_pdf_not_pdf` there |
| `error_editor_multiple` | Lege eine Datei nach der anderen ab. | Drop one file at a time. | editor; Kurs and Bibliothek keep `error_pdf_multiple` |
| `error_image_too_large` | Das Bild hat {size}, erlaubt sind {limit}. | The image is {size}; the limit is {limit}. | numbers from the core's error |
| `error_image_too_large_way` | Verkleinere es und füge es erneut hinzu. | Make it smaller and add it again. | |
| `error_image_unreadable` | Paigares kann dieses Bild nicht lesen. | Paigares can’t read this image. | |
| `error_image_save` | Das Bild ließ sich nicht speichern. Es wurde nichts hinzugefügt. | The image could not be saved. Nothing was added. | with Erneut versuchen (`action_retry`) |
| `action_typeset` | Reinschrift | Typeset | the button left of ⋮; pressed while the panel is open (`aria-pressed`); decided by the owner, 19 December 2026 |
| `typeset_description` | LaTeX aus deiner Handschrift | LaTeX from your handwriting | accessible description and second tooltip line; "LaTeX" is allowed by the glossary |
| `action_export` | Exportieren… | Export… | ⋮ row; `export.md` |
| `action_pen` (old values) | Stift 1 … Stift 4 | Pen 1 … Pen 4 | removed |

Kept from Test 1 unchanged: `eraser_mode`, `eraser_stroke`, `eraser_precise`, `editor_page_of`, `editor_lecture_page_of`, `editor_lecture_blank_page`, `editor_blank_page`, `editor_tools_label`, `editor_pages_label`, `editor_title_fallback`, `editor_error_title`, `editor_load_error`, `editor_lasso_active`, `editor_lasso_end`, `editor_back_named`, `action_pages_overview`, `action_move_to_page`, `trash_page_moved`, `error_save_retry`, `error_change_refused` (texts in the history of this file, 13 December 2026).

Glossary: "Textmarker" is new. The plan's Werkzeuge list "Marker" as a Stiftart; with decision 1 the highlighter is its own tool, and "Textmarker" is the owner's word and the everyday German one. Proposal for `glossary.json` in the build pull request: term `highlighter`, de "Textmarker", en "Highlighter", avoid de "Marker", "Leuchtstift"; and "Marker" leaves the Werkzeuge row (plan line of 19 December 2026). Checks: du-form; buttons name the action; no "OK"; no middle dots; "Vorlesung 8", never "Termin".

## Registry actions

| Action id | Label de / en | Icon | Shortcut | Freq. | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `nav.back` | Zurück / Back | chevron-left | Alt+← | L | bar | bar | bar | |
| `pen.main` | Stift / Pen | by type (pen, pen-tool, pencil-line) | 1 | M | bar | bar | bar | replaces `pen.1`–`pen.4` |
| `pen.marker` | Textmarker / Highlighter | highlighter | 2 | M | bar | bar | bar | |
| `pen.edit` | Stift anpassen / Edit pen | – (a caret on the active Stift) | tap active | W | context | context | context | |
| `marker.edit` | Textmarker anpassen / Edit highlighter | – (a caret on the active Textmarker) | tap active | W | context | context | context | |
| `tool.eraser` | Radierer / Eraser | eraser | E | M | bar | bar | bar | |
| `eraser.edit` | Radierer anpassen / Edit eraser | – | tap active | R | context | context | context | |
| `tool.lasso` | Lasso / Lasso | lasso-select | L | L | menu | bar | bar | |
| `edit.undo` | Rückgängig / Undo | undo-2 | Mod+Z | M | bar | bar | bar | |
| `edit.redo` | Wiederholen / Redo | redo-2 | Mod+Shift+Z | L | slot | slot | slot | after an Undo |
| `insert.sheet` | Hinzufügen / Insert | plus | I | W in this version (REST_EXCEPTIONS) | palette (I) | bar | bar | from Test 3; not read-only |
| `insert.menu` | Hinzufügen… / Insert… | plus | – | W | menu | – | – | compact ⋮; opens the "+" menu; with one entry ⋮ shows that entry in its place |
| `insert.pdf` | PDF hinzufügen… / Insert PDF… (in the popover PDF…) | file-plus | – | W | content (popover) | content (popover) | content (popover) | "+" open; runs the import of `pdf-import.md` (registered as `menu`, the popover is a menu) |
| `insert.image` | Bild… / Image… | image | – | W | content (popover) | content (popover) | content (popover) | "+" open |
| `pdf.import` | PDF importieren… / Import PDF… | file-plus | Mod+O | W | palette | palette | palette | Mod+O in the editor; in Kurs's ⋮ (`pdf-import.md`); the "+" entry is `insert.pdf` |
| `view.typeset` | Reinschrift / Typeset | sigma | V | L | menu | bar | bar | from Test 3; pressed while the panel is open |
| `view.menu` | Ansicht / View | file-search | – | – | – | – | – | removed: `view.typeset` replaces it (V moves to it) |
| `more.open` | Mehr / More | ellipsis-vertical | – | L | bar | bar | bar | |
| `view.pages` | Seitenübersicht / Page overview | layout-grid | G | W | menu | menu | menu | |
| `zoom.out`, `zoom.in`, `zoom.fit` | Verkleinern, Vergrößern, Seitenbreite | zoom-out, zoom-in, move-horizontal | Mod+-, Mod+=, Mod+0 | L | menu | menu | menu | |
| `find.open` | Suchen / Search | search | Mod+K, Mod+F | W | menu | menu | menu | `search.md` |
| `edit.paste` | Einfügen / Paste | clipboard-paste | Mod+V | L | menu | menu | menu | something copied |
| `export.open` | Exportieren… / Export… | file-down | Mod+Shift+E | W | menu | menu | menu | from Test 3 |
| `input.finger` | Mit dem Finger schreiben / Write with finger | hand | – | R | menu | menu | menu | |
| `page.trash` | Seite in den Papierkorb | trash-2 | – | W | menu | menu | menu | the page exists |
| `app.settings` | Einstellungen… / Settings… | settings | Mod+, | R | menu | menu | menu | |
| `lecture.trash` | Vorlesung in den Papierkorb | trash-2 | – | W | menu | menu | menu | |
| `sel.colour`, `sel.copy`, `sel.move`, `sel.delete` | Farbe, Kopieren, Auf Seite verschieben…, Löschen | palette, copy, file-symlink, trash-2 | –, Mod+C, –, Delete | L | context | context | context | a selection (Farbe only with ink in it) |

New icons for the sprite (Lucide, all in `lucide-static`): `image`, `file-down`, `sigma`, and for the panel `maximize-2`, `minimize-2` (`latex-panel.md`). `highlighter` is in the sprite already. Bar round of 20 December 2026: `chevron-down` and `chevron-up` for the caret on the active Stift and Textmarker, and `between-horizontal-start` (two stacked pages and an arrow into them) for Auf Seite verschieben…, whose `file-input` read as opening a file; `file-input` comes back with `pdf.import` in "+". Round 2: nobody read the stacked boxes either, so Auf Seite verschieben… takes `file-symlink` (a page with an arrow into it), and its name shows on hover, on focus and on a long press like every icon control ("Names on touch").

### Frequency of "+" and REST_EXCEPTIONS

The plan rates `insert.sheet` L, because its "+" sheet holds ten entries, the templates among them, used in most lectures. In this version "+" holds only Bild… and PDF…: slides come about once a week, images now and then, so on this screen it is honestly W. A W action at rest needs an entry in `REST_EXCEPTIONS` (`budget.ts`); the owner asked for "+" in the bar (decision 2 of 19 December 2026), so the build pull request adds:

```ts
{
  id: 'insert.sheet',
  when: (ctx) => ctx.screen === 'editor' && ctx.width !== 'compact',
  reason:
    '"+" stands in the editor bar by the owner\'s decision of 19.12.2026 (plan, Entscheidungen ' +
    'beim Bau), although it holds only Bild and PDF until the templates of 0.6 and 0.7 make it L.',
},
```

and `budget.test.ts` lists it next to `course.create`. When the "+" popover gains its template entries (0.6 and 0.7), the frequency becomes the plan's L and the entry goes. No other new control at rest needs an exception: Stift and Textmarker are M, Reinschrift is L (the plan's `view.menu` was L).

### Controls at rest

| Width class | Controls at rest | Budget |
| --- | --- | --- |
| Compact | 6, 7 with Wiederholen (also from Test 3: "+" and Reinschrift are in ⋮) | ≤ 8 |
| Medium | until Test 3: 7, 8 with Wiederholen; from Test 3: 9, 10 with Wiederholen; with the panel open below the page plus its 2 ("7 Lesarten prüfen", Vollbild); in Vollbild the bar keeps 4, 5 with Wiederholen | ≤ 12 |
| Expanded | as medium | ≤ 12 |
| Selection toolbar; Stift popover; Textmarker popover; eraser popover; "+" popover; ⋮ | 4 (5 on compact with the Lasso); 1 control + content choices; content choices; content choices; 2 content choices; 11 from Test 3 (view block 4, Suchen, Einfügen, Exportieren…, Mit dem Finger schreiben, two trash entries, Einstellungen); 14 on compact (plus Lasso, Hinzufügen… and Reinschrift) | ≤ 6 (menus exempt) |

"7 Lesarten prüfen" is a control of the panel's header, so the widest resting state is 12: 10 in the bar with Wiederholen, "7 Lesarten prüfen" and Vollbild.

One closing route in sight (design round of 23 December 2026): with the panel open, the pressed Reinschrift button closes it. Schließen is only in the sheet on phones, which covers the bar.

Vollbild hides Stift, Textmarker, Radierer, Lasso and "+" (`onPage` in `registry.ts`): there is no page to write on. Their keys do nothing there either.

| Gesture | Action | Visible substitute |
| --- | --- | --- |
| Pinch (touchscreen, trackpad), ctrl + wheel | zoom 0.25–6; the window itself never zooms. The page hangs on two fingers, past its edges too, and glides back within about 0.3 s once they lift | ⋮ › Vergrößern, Verkleinern |
| Flick (fingers, trackpad) | the page rolls on and slows down, for 1.6 s at most; the pen or a finger stops it at once; none with reduced motion | Page Down, Seitenübersicht |
| Drag to the side (fingers, trackpad) | the page leaves the middle and stays there, at every zoom | ⋮ › Seitenbreite brings it back |
| Two-finger tap (off by default, Einstellungen › Gesten) | Rückgängig | Rückgängig |
| Three-finger tap (with the same switch) | Wiederholen | Wiederholen |
| Eraser end, barrel button | erase | Radierer |
| Drag a selection, a placed image or a corner | move, scale | Auf Seite verschieben…, arrow keys |
| Drop an image file onto a page (desktop) | insert there | "+" › Bild… |

## States

| State | How to reach it | Screenshot name |
| --- | --- | --- |
| Ready, with ink | demo, Theoretische Informatik › Vorlesung 8 | `editor-ready` |
| Blank lecture | Mitschreiben | `editor-blank` |
| Redo visible | after one Undo | `editor-redo` |
| Stift popover | tap the active Stift | `editor-pen` |
| Textmarker popover | tap the active Textmarker | `editor-marker` |
| Eraser popover | tap the active eraser | `editor-eraser` |
| Lasso selection | lasso around the demo ink | `editor-selection` |
| ⋮ menu | ⋮ | `editor-more` |
| Seitenübersicht | ⋮ › Seitenübersicht | `editor-pages` |
| Toast | Seite in den Papierkorb | `editor-toast` |
| Endless paper | course paper Endlos | `editor-endless` |
| Error | unknown lecture | `editor-error` |
| Slide in view | "+", a PDF | `editor-slide`, `editor-slide-pen` |
| "+" popover (with the second entry) | tap "+" | `editor-insert` (comes with Bild…) |
| Image being placed (Test 3) | "+" › Bild…, `?mock=image` | `editor-image-placing` |
| Image placed, with ink over it (Test 3) | demo page with an image item | `editor-image` |
| Image error (Test 3) | `?mock=image-large` | `editor-image-error` |
| Panel open, Beides (Test 3) | Reinschrift | `editor-panel` (shots of the panel's own states: `latex-panel.md`) |
| Compact bar of Test 3 | 412 × 915 | `editor-compact` |
| Dark theme | all of the above | `*-dark` |

## Acceptance criteria

1. Given the demo lecture, when the student draws a stroke with the pen, `ink.add` is called once at pen-up and nothing in the DOM changes while the pen is down.
2. Rückgängig removes the stroke, Wiederholen appears in its reserved slot without moving any other control, and Wiederholen brings the stroke back.
3. Tapping the active Stift opens its popover with Stiftart (Füller, Kugelschreiber, Bleistift), Farbe (7 inks) and Breite; picking Rot changes the Stift's dot at once (2 steps). Tapping the active Textmarker opens Farbe (5 colours) and Breite.
4. One tap switches between Stift and Textmarker; each keeps its own type, colour and width across a reload.
5. With the keyboard alone: 1 and 2 switch to Stift and Textmarker, 3 and 4 do nothing, E and L switch tools; Ctrl+Z and Ctrl+Shift+Z undo and redo; G opens the page overview; Ctrl+−, Ctrl+0 and Ctrl+= zoom; Page Down and Page Up scroll the page by nine tenths of its height, ↓ and ↑ by a tenth, while no menu is open and the focus is on the page or the bar; from Test 3 I runs "+", V opens and closes the panel, F toggles its Vollbild; Esc closes any popover and returns focus, also after Tab has left the popover.
6. With touch alone: a finger writes before any pen was seen; a two-finger tap undoes; a three-finger tap redoes.
7. A lasso selection shows at most 4 controls, on the free-hand side (5 on compact, where the pressed Lasso ends the selection); at 800x1280 a selection near the top gets its toolbar below it, at least 8 px under the bar.
8. At every width class no control is smaller than 48 px on touch devices, and with the panel closed the page share meets 80/88/90 %. On a phone every popover keeps the page's 16 px side margins and 8 px above the bottom bar. At 915x412 every entry of ⋮ is in reach by touch scroll and by the arrow keys, and at 1280x800 and 800x1280 no popover or menu covers the bar.
9. Given an unknown lecture, the screen shows the heading "Die Vorlesung lässt sich nicht öffnen" and Erneut versuchen, and no label names "Vorlesung 0".
10. At 800x1280 and 1280x800 the bar reads ‹ Kurs, Stift, Textmarker, Radierer, Lasso, Rückgängig, then at the trailing edge +, Reinschrift, ⋮ (from Test 3; 9 controls), 8 px apart; Wiederholen appearing moves none of them, and neither does taking another tool. The active tool stands out from the bar by at least 3:1, and the active Stift, Textmarker or Radierer shows its caret. At 360x800 and 412x915 it reads ‹, Stift, Textmarker, Radierer, Rückgängig, ⋮ without overflow, and ⋮ holds Reinschrift.
11. At every width, "Seite in den Papierkorb" shows its toast with Rückgängig at the bottom centre: above the bottom bar on compact, else 16 dp above the window's bottom edge; at 1280x800 it sits in the lower half of the window and the bar and the page do not move.
12. ⋮ has one separator, before Seite in den Papierkorb and Vorlesung in den Papierkorb at the far end from the ⋮ button (the bottom on medium and expanded, the top on compact, where the Lasso sits next to the button); the zoom row reads −, the percentage, + and Seitenbreite, each action a full target (48 dp on touch, 40 with a mouse) without a frame, and stays open while you zoom, and with a mouse every shortcut in the column ends on the same edge (Strg+0 in Seitenbreite's tooltip). From Test 3, ⋮ holds Exportieren… and no PDF importieren….
13. Given "+" › Bild… and a 3 MB JPEG, the image appears selected in the visible part of the page within 100 ms of the file being read; dragging it with the pen moves it; a corner scales it with a fixed aspect ratio; a tap outside ends the placement; one Rückgängig removes the image entirely.
14. While an image is being placed, a pen-down outside it starts a stroke that is saved; no stroke is lost and the image stays where it was.
15. A placed image lies under the ink: a stroke across it is visible and erasing the stroke leaves the image; the eraser never removes the image; the Lasso selects it and Löschen removes it (Rückgängig brings it back).
16. A dropped or chosen file that is neither a PDF nor PNG, JPEG or WebP (one message naming all four), a drop of several files (also an image with a PDF; nothing added), a file over the limit, a broken file and a write failure each show their own message; nothing is added and no ink changes.
17. With the panel open, the widest bar (10 with Wiederholen) and the panel's "7 Lesarten prüfen" and Vollbild add up to 12 controls at rest, and `checkBudgets` passes with the one new exception for `insert.sheet`.
18. With focus in a text field (the panel's LaTeX field, the search field), pressing 1, 2, E, L, I, V, F or G types the character and switches no tool, opens nothing and toggles nothing; in the LaTeX field only Enter, Shift+Enter and Esc act.
19. While the pen drags an image or writes outside it during a placement, no DOM node changes and no core call happens until the lift; at the lift the placement ends and is one journal step.
20. A new lecture's first screen shows its paper grid at one scale: from the first frame no tile of another zoom stands beside it, and after a zoom the new tiles appear together. On a dark theme every popover, sheet, the ⋮ menu and the selection toolbar has an edge of at least 3:1 against the paper.

## Performance

Rows 1, 2 (pen path) belong to the ink engine and its bench; the editor adds no DOM write while the pen is down, with the panel open too. Row 5: tool switch to visible feedback ≤ 100 ms; opening "+" and the panel ≤ 100 ms; an image appears ≤ 100 ms after its file is read. Row 7: the first page is loaded before the other pages' ink. Row 12: at rest the editor runs no timer and no animation frame; the page indicator's one hide timer ends 800 ms after the last scroll. A new hot path brings its measurement: the image insert (read, hash, store, first paint) is measured on R1 with a 3 MB and a 12 MB photo before Test 3; a budget row follows if it is over 100 ms.

## Beauty round

| Date | Loop | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 13 December 2026 | 3 | 9 | 8 | 8 | 8 | Nein | blocked (uncalibrated; Gesamtwirkung and Praktikabilität stay at 8, bar 9) | [docs/reviews/editor/2026-12-13/](../reviews/editor/2026-12-13/summary.md) |
| 13 December 2026 (fresh round after the owner's decision) | 3 | 9 | 9 | 9 | 8 | Nein | pass with the owner's written exception ([decision](../reviews/editor/2026-12-13-2/decision.md)), uncalibrated; counts on 412x915; Minimalismus 8 on 800x1280 and 1280x800, R1 8 in all four, Praktikabilität 8 everywhere | [docs/reviews/editor/2026-12-13-2/](../reviews/editor/2026-12-13-2/summary.md) |
| 13 December 2026 (confirming round after Ansicht left the bar) | 1 | 9 | 9 | 9 | 8 | Nein | blocked (uncalibrated; Praktikabilität 8 everywhere, R1 Gesamtwirkung 8 in both themes; bar 9; Test 1 runs under the owner's written exception, [decision](../reviews/editor/2026-12-13-2/decision.md)) | [docs/reviews/editor/2026-12-13-3/](../reviews/editor/2026-12-13-3/summary.md) |
| 13 December 2026 (confirming round after the toast and menu fixes) | 1 | 9 | 9 | 9 | 8 | Nein | pass under the owner's written exception (uncalibrated; no new defect, the toast defect of the round before fixed; Praktikabilität 8 everywhere, R1 Gesamtwirkung 8 in both themes; [decision](../reviews/editor/2026-12-13-2/decision.md)) | [docs/reviews/editor/2026-12-13-4/](../reviews/editor/2026-12-13-4/summary.md) |
| 23 December 2026 | 3 | 9 | 8 to 9 | 8 | 8 | Nein | pass with a written exception ([decision](../reviews/editor/2026-12-23/decision.md)), uncalibrated; open points become issues | [docs/reviews/editor/2026-12-23/](../reviews/editor/2026-12-23/summary.md) |
| 24 December 2026 (waiting slide, closing with unsaved ink) | 2 | 9 | 8 | 8 | 8 | Nein | pass with a written exception ([decision](../reviews/editor/2026-12-24/decision.md)), uncalibrated; open points become issues | [docs/reviews/editor/2026-12-24/](../reviews/editor/2026-12-24/summary.md) |

## Skills run

Before a screen (CLAUDE.md §4), for the changes of 19 December 2026: `vectorlab-ux-skills:page-patterns` (canvas exception E2; the panel is not a page), `vectorlab-ux-skills:surfaces` (the "+" popover is a non-modal popover, a placed image is a selection, not a mode; no stacked modals), `ui-ux-behaves:ui-ux` with `ui-ux-active`, `ui-ux-passive` and `ui-ux-dialog`, `ui-design-review:ui-compare` (UXKIN not connected: conventions only, no products described), `design:ux-copy` and `unslop:unslop` on the German and English texts (cut: a hint line in the placement, "Fertig" for the placement, a sentence of narration per error).

## Open questions

Decided by the owner on 19 December 2026: the button is "Reinschrift" with Lucide `sigma` (Σ) and its description "LaTeX aus deiner Handschrift", no new glossary term; "+" ships with Test 3; a PDF through "+" is appended as pages, also a one-page PDF; "+" on the phone stays in ⋮ (default, owner may change). The rest are defaults, owner may change:

1. **Where Inhalt goes in 0.6** now that the Ansicht menu is gone: a row in ⋮ until 0.6 decides with its own spec.
2. **The phone's reading mode** (plan, "Kompakt, Lesen") gets its own spec with Test 3; until then Reinschrift on the phone opens the panel full screen.
3. The Stift popover has no pressure curve: `PenPreset` has no field for it and the ink engine has no setting. Needs a model field and an engine option first (unchanged since Test 1).
4. **Migration of the four saved pens.** Default, owner may change: the Stift takes the first saved pen that is not a Marker, the Textmarker the first Marker (else yellow); the other two are dropped from `prefs` on this device. Strokes keep their own tool and colour, so no ink changes. Built so (plan line of 20 December 2026): the private document keeps `pen` and `highlighter`, and reading takes a missing one from the old `presets`, which stay for older builds; a save writes only what changed.
5. **Item place and image size limit** (before the build): the plan's `photo` item has no rectangle or z-order on the page and no size limit for one image. Needs an architecture line (or an ADR if the format changes) that adds both, for example `rect` and `z` on every item and a limit per image file; the screen shows the core's numbers in `insert.tooLarge`.
