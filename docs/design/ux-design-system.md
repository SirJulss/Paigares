# Paigares 1.0: interface and design system

Lead-designer spec for the rebuild in the new repository, dated 2026-12-13. Paigares 0.3 (`/home/user/kladde`) served as reference only. Everything below is decided unless it is marked **SPIKE** (§12).

**How to read the source tags.**
- Skills: `[vl:…]` vectorlab-ux-skills, `[bh:…]` ui-ux-behaves (`bh:masters H1–H10` is its heuristics reference), `[ds:…]` design plugin, `[fd]` frontend-design, `[uir]`/`[uip]`/`[uic]` ui-design-review (review, polish, compare), `[schoen]` the 0.3 schoenheit skill plus the schoenheitsbewerter agent, `[unslop]`.
- Research: `[research:…]` and `[critic]` refer to the journal reports.
- Status marks: *(computed)* means I calculated it in this session, *(verified)* means I checked it against a primary source in this session, *(unverified)* means nobody has checked it.

**Checked in this session**
- **Lucide 1.91.0 (ISC).** Every icon name in this document is canonical in the package's `tags.json` (2,184 canonical names), checked against the npm tarball. Five names I first planned turned out to be aliases and were replaced: `trash-2`→`trash`, `circle-help`→`circle-question-mark`, `triangle-alert`→`triangle-exclamation-point`, `file-plus-2`→`file-plus-corner`, `archive-restore`→`archive-arrow-up`.
- **Atkinson Hyperlegible Next and Mono.** Both OFL-1.1, version 2.001, variable weight axis 200–800 (Google Fonts METADATA.pb). Fontsource woff2 sizes: Next latin 34.0 KB plus latin-ext 19.1 KB; Mono latin 17.8 KB.
- **Theme syntax roles** *(verified)*: Catppuccin from its style guide, Gruvbox from `gruvbox.vim`.
- **Colour numbers** *(computed)*: WCAG contrast and colour-blindness distances (Machado 2009 at severity 1.0, ΔE in OKLab ×100) for the inks, highlighters and house tokens.

**Where skills conflicted, and how I resolved it**

| Conflict | Resolution |
|---|---|
| [vl:surfaces] wants a named confirmation for every destructive action; [bh:active] says reversible actions run at once with undo | Deleting ink, pages, lectures or courses moves them to a 30-day trash and shows a 10 s undo toast, with no dialog. A named confirmation appears only for irreversible actions: delete permanently, empty trash, remove a member, revoke a device, wipe the device. vl's own `destructive-actions.md` limits its dialog to "irreversible or hard-to-reverse" actions. |
| [vl:viewports] uses 375/768/1280 px; the owner uses the Android classes 600/840 | Keep vl's three tokens but give them Android's values: compact is under 600 dp wide (or under 480 dp tall), medium is 600–839 dp, expanded is 840 dp and up. 360/412/800/1280/1920 stay as the widths each screen is proven at. |
| [vl:viewports] asks for 44 px targets; the owner asks for 48 | 48 dp on every device that has a touchscreen or pen (`any-pointer: coarse`); 40 px on mouse-only desktops. |
| [vl:page-patterns] says a canvas is not a page pattern: stop and ask | **E1:** the lecture editor is a canvas by product definition. Its side panels follow the rules of Pattern 8 (Split Pane). **Owner sign-off needed.** |
| [vl:page-patterns] List rule: pagination always renders | **E2:** lists that cannot pass 50 rows show a count footer; pagination appears only above 50 rows. **Owner sign-off needed.** |
| [bh:passive] self-dismissing messages ≥10 s; [vl:errors] success toasts 4–8 s | Every self-dismissing toast stays 10 s and pauses on hover or focus. Errors never dismiss themselves. |
| Control budgets: [schoen] 8/14/18; [research:ux] 8/12/12 | 8 on compact, 12 on medium and expanded, as the owner set and [critic] chose. |

**Decisions at a glance**
1. **The page owns the screen.** Compact screens get one bottom bar with 7 slots; medium and expanded screens get one top bar with 12 slots. Visible controls: 0.3's desktop editor had 17 (`docs/screenshots/notebook.png`); 1.0 has 11 plus a reserved Redo slot.
2. **Four pen presets** (tool, colour and width in one button) replace the separate tool, colour and width buttons. The defaults are Füller (black), Marker (yellow), Blau and Rot. The trio ink/blue/red stays distinguishable under all three colour-blindness types on both paper tones: minimum ΔE 15.7 *(computed)*.
3. **One `Ansicht` control** holds Tinte / Beides / TeX, Contents and Page overview. One search-and-command field (Ctrl+K) handles text (search), `>` (commands) and `:12` (go to page). One `+` sheet holds all templates, ordered by the course's profile.
4. **Structure: Semester › Kurs › Vorlesung › Seiten.** A course is one continuous notebook, and each lecture is a time window inside it [research:extras], [critic].
5. **The phone reads first.** A lecture opens in the TeX reader; writing is one tap away; "Tafel fotografieren" is the phone's primary action.
6. **Recognition never interrupts.** There are no margin chips. Unsure readings get a dotted underline and a count badge, and are checked after the lecture.
7. **House theme "Paigares".** The chrome is neutral with a single teal accent (`#2f6f6a` light, `#5fb3a9` dark), and the paper is warm. Teal leaves the ink set, which removes the two worst colour-blind collisions. v1 ships 19 theme variants [critic].
8. **Typefaces.** The UI uses Atkinson Hyperlegible Next: it keeps l/I/1 and O/0 apart, the exact confusions a CS and maths app shows all day. Code uses Atkinson Hyperlegible Mono. The typeset view uses KaTeX's Computer Modern.

---

## 1. Design principles

| # | Principle | Test that decides whether a screen follows it | Shaped by |
|---|---|---|---|
| P1 | **The page owns the screen.** | Page share at rest: ≥80% on compact while writing, ≥88% on medium, ≥90% on expanded with TeX hidden. Nothing permanent sits on the paper except the bar. | [schoen], [research:ux], [vl:colour-palette] |
| P2 | **Ink is the source; everything else is a view of it.** | No action deletes or replaces ink as a side effect (recognition, correction, conversion, export). Every typeset block maps to its strokes: tapping it highlights the ink within 100 ms. Every export can include the ink. | [research:competitors], [critic] |
| P3 | **A control earns its place by frequency.** | Every bar control has registry frequency "every lecture" or higher. No weekly or rare action is visible at rest. No action has two visible routes on one screen. Budgets 8 / 12 hold. | [research:ux], [bh:masters H8], [vl:icon-buttons] |
| P4 | **One system, one way to do each thing.** | The token lint finds zero raw colours or sizes. Per screen: at most 5 type sizes, 3 weights, 1 accent hue, 1 icon family and 1 selection style (0.3 had three in one bar, `docs/reviews/2026-12-12-baseline.md:82`). | [ds:design-system], [bh:masters H4], [vl:typography] |
| P5 | **Writing is never interrupted.** | No dialog, toast or focus change while the pen is down or within 2 s of pen-up. Status messages queue. Banners appear only when data is at risk, and never over the paper. | [bh:active] ("user in flow → no modal"), [bh:passive] |
| P6 | **Pen, finger or keyboard alone is enough.** | The 17 flows in §6 pass in scripted runs with pen only, finger only and keyboard only (desktop). Every gesture has a visible alternative (WCAG 2.5.1, 2.5.7). | [vl:keyboard], [bh:masters H7], [research:ux] |
| P7 | **Quiet unless it matters.** | The resting state shows no status. Every message says what is safe and offers one way to recover. Being offline shows nothing unless data is at risk. | [bh:passive], [vl:errors], [research:sync] |

## 2. Navigation model and screen inventory

**Information architecture** [critic decision 3], [research:extras], [research:lecture]

```
Bibliothek (Kurse, grouped by semester)
└─ Kurs (one continuous notebook; tabs: Vorlesungen, Markiert, Karten, Zu prüfen)
   └─ Vorlesung n (time window start–end; header page; pages; board photos)
      └─ Seite → Blöcke (typed: text, formula, table, code, diagram, plot, sketch)
Global: Suchen (Ctrl+K), Einstellungen, Heimserver und Geräte, Papierkorb
```

- **Lectures are time windows.** A phone photo or other item that arrives without a page lands in the lecture whose window contains its timestamp, after correcting for the clock offset measured at sync [research:extras]. Items that match no window go to a tray "Ohne Vorlesung" in the course.
- **Hierarchical back.** The `‹` control and Android back always go one level up; Esc never navigates.
- **Shell per width.** Compact and medium have no persistent sidebar. On expanded, the editor's Contents panel may dock on the left ([vl:viewports] allows a rail from medium up).
- **Web UI.** The home server's web UI ships the same build and the same screens. When the server is set to `WEB=view`, every screen renders in the viewer state (§7).

| Screen | Purpose | Pattern [vl:page-patterns] | Regions | One primary action | Deliberately not on it |
|---|---|---|---|---|---|
| Bibliothek (home) | Pick a course, continue, see what is due | 1 List/Index (+E2) | Header: H1 "Kurse", search trigger "Suchen  Strg K" (icon + visible name [vl:labels]), one Filter control (Semester: Aktuell/Alle/Archiv; sort inside), ⋮. Group "Jetzt": continue row, due-cards row. Course list in an L1 frame with hairlines | Expanded/medium: **Vorlesung starten**. Compact: **Tafel fotografieren** (bottom, thumb zone) | KPI tiles, card grid (0.3 used cards), cover art, help article (0.3 baseline found the help larger than the list), activity feed |
| Kurs | One course: its lectures and study state | 2 Detail/Record | Header: name (inline edit, zero layout shift [vl:surfaces]), meta line "Wintersemester 2026/27, 8 Vorlesungen", Teilen, ⋮. Tabs: Vorlesungen, Markiert, Karten, Zu prüfen (n); each tab loads on its own | **Vorlesung starten** (compact: Tafel fotografieren) | Statistics, grades, timetable editor, LMS sync, exam countdown |
| Vorlesung (editor) | Write; check readings | Canvas (E1); panels follow Pattern 8 rules | Bar; page stack (desk + paper); optional Contents panel (left); optional TeX pane (right on expanded, bottom sheet on medium); transient: selection toolbar, page indicator, toast | **Write** with the active preset | Margin chips per paragraph (0.3), page up/down buttons, page counter, colour and width buttons, LaTeX-source tab, PDF tab, fullscreen button, recognition status at rest |
| Phone reader | Read, jump, mark, small corrections | View mode of the editor route, not a new page [vl:page-patterns] | Top: ‹, view toggle. Reflowed TeX document with inline ink crops and photos. Bottom bar (labelled) | **Read**; tapping a block opens its sheet | Editing toolbar, page thumbnails |
| Suchen | Find across ink, readings and PDF text; run commands; jump to a page | Overlay (L3) holding a Pattern 1 result list (E2) | Field with prefixes; scope chips (Diese Vorlesung / Kurs / Alle); block-type and mark chips; results: ink crop, reading snippet, place | **Open top result** (Enter) | Query builder, date filters, saved searches |
| Zu prüfen (review queue) | Confirm or fix unsure readings after the lecture | 8 Split Pane (narrow: list → detail sheet with "Nächste") | List of blocks sorted by confidence; detail: ink crop, reading, up to 3 alternatives, LaTeX field, "Für gleiche Lesarten übernehmen" | **Übernehmen** | Confidence percentages, model names, "accept all" |
| Karteikarten lernen | Study due cards (FSRS) | 10 Inbox A (due queue), one card at a time | Top: course, n/N, close. Card face. Bottom: action row in thumb zone | **Antwort zeigen**, then rate | Streaks, confetti, timers, deck statistics |
| Tafelfoto | Capture the board before it is wiped | 3 Form (wizard), 1 screen after the camera | Preview with 4 corner handles (48 dp, loupe), filter segmented Original / Whiteboard / Tafel, toggle "Hintergrund entfernen", destination prefilled from the time window | **Foto speichern** (secondary: Noch ein Foto) | OCR editing, annotation, gallery |
| Export | Get a PDF, LaTeX, Markdown, ink PDF or Anki deck out | Slide-over (expanded) or bottom sheet [vl:surfaces] holding a ≤6-field form [bh:dialog] | Format radio list with one-line hints; scope (Diese Vorlesung / Ganzer Kurs / Auswahl); ≤2 format options | **"<Format> exportieren"** (e.g. "PDF exportieren") | Page-range text field, engine choice, preamble editor |
| Teilen / Mitglieder | Let home-server users work on a course | Slide-over or sheet, short form [bh:dialog] | Invite field (combobox, visible label), role (Kann bearbeiten / Kann ansehen), member rows with role menu | **Einladen** | Public links (later), permission matrix, audit log |
| Einstellungen | Configure this device and the app | 5 Settings (narrow: stacked list) | Sections: Darstellung, Schreiben, Erkennung, Heimserver und Geräte, Sprache, Barrierefreiheit, Speicher, Über; danger zone last | None: switches save themselves; grouped fields get "Änderungen speichern" | Per-course settings (those live in Kurs ⋮), record fields |
| Heimserver und Koppeln | Connect, see status, pair, revoke | 5 Settings section + 3 Form (wizard) route for pairing | Connection card (name, version, capabilities, last sync), device list (last seen), "Handschrift lesen" setting | **Mit Heimserver verbinden** / **Gerät koppeln** | Ports, tokens, raw URLs, logs (behind "Details") |
| Erster Start | Get from install to writing | Empty state of the Bibliothek (Pattern 1 skeleton kept) | Heading, one sentence, primary, secondary "Mit Heimserver verbinden", link "Beispiel öffnen" | **Kurs anlegen**, which then opens lecture 1 ready to write | Carousel, account, upfront permission prompts, theme picker, model download |
| Papierkorb | Restore within 30 days | 1 List (E2) | Rows with "Wiederherstellen"; ⋮ "Endgültig löschen" | **Wiederherstellen** | Bulk "empty" as the primary action |

**Primary action per width.** Compact screens use "Tafel fotografieren" as primary and tablet or desktop screens use "Vorlesung starten". I chose this on purpose: the owner gave the phone a reading and photo role, and a board photo is time-critical because the board gets wiped. "Vorlesung starten" stays in the compact header.

## 3. Layouts per width class, orientation and input

**Layout classes** [vl:viewports]: compact is `width < 600 dp` or `height < 480 dp` (height threshold from Android window classes, *unverified* here); medium is 600–839 dp; expanded is 840 dp and up. **Bar arithmetic** *(computed)*:
- **Compact.** At 360 dp the usable width is 344 dp, so 7 slots of 48 dp fit.
- **Medium.** At 600 dp, 11 slots fit with three 8 dp group gaps (552 dp); 12 slots need 616 dp.
- **Overflow.** Controls never wrap. When the row cannot fit, the lowest-priority control moves into ⋮ (registry priority, not a fourth breakpoint).

| Context | Bar | TeX / Split | Panels and sheets | Notes |
|---|---|---|---|---|
| Phone upright (compact) | Read mode: top (‹, view toggle) plus a labelled bottom bar of 5. Write mode: the top bar hides; bottom 7 slots, icons only | Opens in the TeX reader; Tinte ↔ TeX toggle; no split | All overlays are bottom sheets, full width [bh:dialog] | Bottom bar sits above Android's gesture inset (edge-to-edge, SDK 35 [research:ux]); no edge swipes |
| Phone sideways (compact by height) | The same slots as a vertical rail on the side of the writing hand (7×48 = 336 dp ≤ 396) | Same as upright | Sheets come from the rail side | Labels hide in the rail and appear as tooltips on long-press |
| Tablet upright, convertible upright (medium) | One top bar of 12 slots | **Beides** = TeX as a bottom sheet (40% of height, drag handle, snaps at 25/40/60%) | Contents opens as an overlay panel from the left (320 dp) | The main writing posture [research:ux] |
| Tablet sideways, convertible landscape, desktop (expanded) | One top bar, 12 slots; back control shows course and lecture on two lines | **Beides** = side by side, ink 60% / TeX 40%, draggable divider (min 360 dp each) | Contents docks at 280 dp; slide-overs enter from the right at 400–480 dp [vl:surfaces] | Main content capped at 1280 dp except the page stack [vl:viewports] |

| Input | Behaviour |
|---|---|
| **Pen** | Pen writes. Finger pans and zooms. Touch is ignored for 300–500 ms after pen proximity or contact, and contacts over 35 px are rejected [research:ink]. A hover cursor previews tool size and colour. Eraser end and barrel button erase (platform caveats in §12). |
| **Finger only** | **Phones:** an explicit write mode; in it, one finger writes and two pan. **Tablets without a pen:** finger mode by default (one finger writes, two pan, pinch zooms), switchable in ⋮. The first pen contact on any device switches to pen mode with a one-line notice and Undo [research:ux]. |
| **Mouse and keyboard** | Left-drag writes with the active preset. Space+drag or middle-drag pans. Wheel scrolls; Ctrl+wheel zooms (editor only). Right-click opens the context menu. Single-letter shortcuts work only while the page region has focus (WCAG 2.1.4). Tooltips show the shortcut [vl:icon-buttons]. Targets 40 px. |
| **Convertible (rotating, pen and touch mixed)** | Rotation swaps medium and expanded layouts with the **same 11 controls in the same order**, so the frame stays stable [bh:masters H4]; only the course label and the Split geometry change. A rotation while the pen is down is applied at pen-up. The block under the last pen position stays anchored. With the keyboard detached, targets stay 48 dp. Compositor gestures (niri, GNOME, KDE) keep the screen edges, so Paigares binds nothing to them. |

**Wireframes** (dp; `[ ]` is a 48 dp slot; `( )` is the reserved Redo slot, empty until an Undo)

Editor on a phone, reading first (412×915, ink view, read mode):
```
┌──────────────────────────────────────────┐
│ ‹ Theoretische Informatik          [ Σ ] │ 56: back to course | "TeX anzeigen"
├──────────────────────────────────────────┤
│ ┌──────────────────────────────────────┐ │ paper fitted to width, Karo 5 mm
│ │ Vorlesung 8              15.12.2026  │ │ generated lecture header (on paper)
│ │ ~~ Endliche Automaten ~~             │ │ handwriting
│ │ Def. Ein DFA ist ein 5-Tupel ...     │ │
│ │   (q0) --a--> ((q1))                 │ │
│ │                                   ┃3 │ │ page indicator: only while scrolling
│ └──────────────────────────────────────┘ │
├──────────────────────────────────────────┤
│  [✎]      [☰]      [⌕]      [◉]     [⋮]  │ 72 incl. 12 px labels:
│ Schreiben Inhalt   Suchen   Foto   Mehr  │ Schreiben Inhalt Suchen Foto Mehr
└──────────────────────────────────────────┘
Write mode (top bar hidden, 7 slots, icons only, ≥92% page share):
│ [Fertig] [Füller•] [Marker•] [Radierer] [↶] ( ) [⋮] │  64 + gesture inset
```

Tablet upright, writing (800×1280, Split as bottom sheet):
```
┌──────────────────────────────────────────────────────────────┐
│[‹ ThI]|[Füller•][Marker•][Blau•][Rot•]|[Rad][Lasso][↶]( )|[+][▾][⋮]│ 56
├──────────────────────────────────────────────────────────────┤
│   ┌───────────────────── A4, Karo 5 mm ───────────────────┐  │
│   │ Vorlesung 8                              15.12.2026   │  │
│   │ handwriting ...                                       │  │
│   │      ┌[Farbe][Lesen als][Markieren][Kopieren][Löschen][⋮]┐│ selection toolbar
│   │      └───────── lasso box with 48 dp handles ─────────┘│  │ (above, flips below)
│   └───────────────────────────────────────────────────────┘  │
├──────────────────────────── ═══ ─────────────────────────────┤ drag handle
│ 1  Endliche Automaten                                        │ TeX sheet 40%
│ Definition 1.1 (DFA). Ein DFA ist ...   δ(q, a) = p          │ dotted = unsure
└──────────────────────────────────────────────────────────────┘
```

Desktop or convertible landscape (1440×900, Split with Contents docked):
```
┌────────────────────────────────────────────────────────────────────────────┐
│[‹ Theoretische Informatik]|[Füller][Marker][Blau][Rot]|[Rad][Lasso][↶]( )|[+][Beides▾][⋮]│
│   Vorlesung 8, 15.12.                                                      │ 64
├──────────────┬──────────────────────────────────────┬──────────────────────┤
│ Inhalt    [×]│ desk                                 │ 1  Endliche Automaten│
│ VL 7   8.12. │  ┌────────── A4, Karo 5 mm ───────┐  │ Definition 1.1 (DFA).│
│ VL 8  15.12. │  │ handwriting ...                │  │ Ein DFA ist ein ...  │
│   1 Endl. A. │  │                                │  │ δ(q, a) = p  ┈┈┈     │
│   Def. 1.1   │  │                                │  │ [Automat, SVG]       │
│   Satz 1.2 ★ │  └────────────────────────────────┘  │                      │
└──────────────┴──────────────────────────────────────┴──────────────────────┘
  280 dp          flexible, min 480 dp                   40%, min 360, divider
```

Phone reader (412×915, TeX view):
```
┌──────────────────────────────────────────┐
│ ‹ Theoretische Informatik          [ ✎ ] │ "Tinte anzeigen"
├──────────────────────────────────────────┤
│ Vorlesung 8, 15.12.2026                  │ 14 muted
│ 1  Endliche Automaten                    │ KaTeX_Main 23
│ Definition 1.1 (DFA). Ein determi-       │ 17 serif, hyphenated (lang=de)
│ nistischer endlicher Automat ist ...     │ ≤ 70ch
│        δ(q, a) = p                       │ display math
│        ┈┈┈┈┈┈┈┈  •                       │ dotted underline + quiet dot = unsure
│ ★ Satz 1.2 (Potenzmengenkonstruktion)    │ mark shown as a symbol, not a colour
│ [Automat q0 → q1, SVG, full width]       │ diagram; text alternative for screen readers
│ [Tafelfoto 10:42 ................... ]   │ board photo inline; tap = full screen
├──────────────────────────────────────────┤
│ Schreiben  Inhalt  Suchen  Foto  Mehr    │ labelled bottom bar (72)
└──────────────────────────────────────────┘
Tapping a block opens a sheet: ink crop, reading, alternatives, ★ ? ☐, Lesen als, Bearbeiten, ⋮
```

## 4. Control inventory: the central action registry

**Fields** [research:ux], [critic decision 8]: `id, label{de,en}, icon (Lucide), shortcut, scope, frequency, priority, placement{c,m,e}, run, enabled, visibleWhen`. The bar, sheets, context menus, command palette (`>`), shortcut sheet (`?`), tooltips and the beauty metrics (`data-action` attributes) are all generated from this one list [ds:design-system].

**Counting rule for the budget.**
- **What counts.** Every focusable or clickable element visible at rest, excluding content (ink, TeX blocks, list rows) and the transient scroll indicator.
- **Reserved slots.** An empty reserved slot does not count.
- **Contextual surfaces** (selection toolbar, sheets, popovers) have their own cap of 6 controls plus content choices.

**Codes used in the table**
- Frequency: **M** several times a minute, **L** every lecture, **W** weekly, **R** rare.
- Placement for compact / medium / expanded: **B** bar, **C** contextual, **S** sheet or menu (⋮, +, Ansicht, preset or eraser sheet), **P** palette or keyboard only, **G** gesture, **–** absent.

| id | de / en | Lucide | Shortcut | Scope | Freq | c/m/e | Why |
|---|---|---|---|---|---|---|---|
| nav.back | Zurück / Back | chevron-left | Alt+← | app | L | B/B/B | Stable exit [bh:masters H3]; label = course (m/e) |
| pen.1–4 | Stift 1–4 (Füller, Marker, Blau, Rot) / Pen 1–4 | pen-tool, highlighter, pen, pencil (by tool) + ink dot | 1–4 | device | M | B(1–2)/B/B | One tap switches tool + colour + width [research:ux], [schoen] |
| pen.edit | Stift anpassen / Edit pen | (active pen) | tap active | device | W | C/C/C | Colour, width, tool and pressure in one sheet |
| tool.eraser | Radierer / Eraser | eraser | E | page | M | B/B/B | Also eraser end and barrel button |
| eraser.opts | Radierer-Einstellungen / Eraser settings | eraser | tap active | device | R | C/C/C | Striche/Genau, size S/M/L (0.3 had these in the bar) |
| tool.lasso | Lasso / Lasso | lasso | L | page | L | S/B/B | On phones, corrections go through TeX blocks |
| edit.undo | Rückgängig / Undo | undo-2 | Ctrl+Z; two-finger tap | lecture | M | B/B/B | Most frequent repair |
| edit.redo | Wiederherstellen / Redo | redo-2 | Ctrl+Shift+Z, Ctrl+Y; three-finger tap | lecture | L | C/C/C | Appears in the reserved slot only after Undo, so nothing shifts [vl:transitions] |
| insert.sheet | Hinzufügen / Insert | plus | I | lecture | L | S/B/B | One sheet for every template, ordered by course profile |
| view.menu | Ansicht / View | pen-line, columns-2 or sigma (current) | V cycles | device | L | B/B/B | Compact: a toggle "TeX anzeigen"/"Tinte anzeigen"; m/e: menu |
| nav.contents | Inhalt / Contents | list-tree | O | course | L | B/S/S | Phone read bar; inside Ansicht on m/e |
| nav.pages | Seitenübersicht / Page overview | layout-grid | G; pinch out | course | W | S/S/S | Replaces 0.3's permanent grid button |
| nav.indicator | Seitenanzeige / Page indicator | – | PgUp/PgDn, Home/End | course | L | C/C/C | Visible only while scrolling; drag to scrub |
| find.open | Suchen / Search | search | Ctrl+K, `/`; apps also Ctrl+F | course→all | W | B/S/S | Search, `>` commands and `:n` pages in one field |
| more.open | Mehr / More | ellipsis-vertical | – | – | L | B/B/B | Bottom of every hierarchy |
| mode.write | Schreiben ↔ Fertig / Write ↔ Done | pen-line ↔ check | W; Esc leaves | device | L | B/–/– | Finger-only phones need a mode; pen contact switches on its own |
| photo.board | Tafel fotografieren / Photograph board | camera | – | lecture | L (phone) | B/S/S | The phone's job in a lecture |
| lecture.start | Vorlesung starten / Start lecture | notebook-pen | N | course | L | S/S/S | Primary on library and course pages |
| ins.flowchart | Flussdiagramm / Flowchart | workflow | – | page | W | S/S/S | Region with direct shape snapping |
| ins.uml | UML-Klasse / UML class | rows-3 | – | page | W | S/S/S | 3-compartment stencil |
| ins.plot | Funktionsgraph / Function plot | chart-spline | – | page | W | S/S/S | Axes frame; sketch stays a sketch |
| ins.code | Code / Code | code-xml | – | page | W | S/S/S | Handwrite or type; language chip |
| ins.table | Tabelle / Table | table | – | page | W | S/S/S | Grid stencil |
| ins.truth | Wahrheitstabelle / Truth table | binary | – | page | W | S/S/S | Inputs prefilled [research:lecture] |
| ins.tree | Baum oder Graph / Tree or graph | network | – | page | W | S/S/S | |
| ins.automaton | Automat / Automaton | waypoints | – | page | W | S/S/S | |
| ins.text | Text tippen / Typed text | type | T | page | W | S/S/S | Keyboard text, Markdown + `$math$` |
| ins.photo | Foto / Photo | camera | – | lecture | W | (B)/S/S | |
| ins.image | Bild aus Datei / Image from file | image | Ctrl+V pastes | page | W | S/S/S | |
| ins.pdf | PDF-Folien / PDF slides | presentation | Ctrl+O (apps) | lecture | W | S/S/S | Also drag and drop |
| ins.page | Leere Seite / Blank page | file-plus-corner | – | lecture | W | S/S/S | Pages also appear by themselves at the end |
| sel.colour | Farbe / Colour | palette | – | selection | L | C/C/C | Recolour to any preset colour |
| sel.readas | Lesen als / Read as | scan-text | – | selection | L | C/C/C | Text, Formel, Code, Tabelle, Diagramm, Funktionsgraph, Skizze, Nicht übernehmen |
| sel.mark | Markieren / Mark | star | M | block | L | C/C/C | ★ Wichtig, ? Unklar, ☐ To-do |
| sel.copy | Kopieren / Copy | copy | Ctrl+C | selection | L | C/C/C | |
| sel.delete | Löschen / Delete | trash | Del | selection | L | C/C/C | Undo toast, no dialog |
| sel.more | Mehr / More | ellipsis-vertical | – | selection | L | C/C/C | The rest of this group sits inside |
| sel.cut | Ausschneiden / Cut | scissors | Ctrl+X | selection | W | S/S/S | |
| sel.duplicate | Duplizieren / Duplicate | copy-plus | Ctrl+D | selection | W | S/S/S | |
| sel.move | Auf Seite verschieben… / Move to page… | file-input | arrows nudge | selection | W | S/S/S | Alternative to dragging (WCAG 2.5.7) |
| sel.resize | Größe… / Resize… | scaling | – | selection | W | S/S/S | 50/75/150/200% instead of corner drag |
| sel.straighten | Form glätten / Straighten shape | shapes | – | selection | W | S/S/S | Visible alternative to hold-to-snap |
| sel.latex | Als LaTeX kopieren / Copy as LaTeX | code-xml | – | selection | W | S/S/S | Derivations copy as one `aligned` block [research:stem] |
| sel.reread | Neu lesen / Read again | refresh-cw | – | block | W | S/S/S | |
| sel.card | Karteikarte erstellen / Make flashcard | square-stack | – | block | L | S/S/S | |
| edit.paste | Einfügen / Paste | clipboard-paste | Ctrl+V | page | L | C/C/C | Long-press or right-click menu |
| block.open | Lesart prüfen / Check reading | – (tap block) | Enter on focused block | block | L | C/C/C | Popover (m/e) or sheet (c) |
| block.accept | Übernehmen / Accept | check | Enter | block | M* | C/C/C | *inside the review queue |
| block.alt | Lesart 1–3 / Reading 1–3 | – | 1–3 | block | M* | C/C/C | Rendered chips ≥48 dp |
| block.edit | LaTeX bearbeiten / Edit LaTeX | text-cursor-input | E | block | L | C/C/C | Live preview; one block at a time [research:stem] |
| zoom.* | Vergrößern / Verkleinern / Seitenbreite: Zoom in / out / Fit width | zoom-in, zoom-out, move-horizontal | Ctrl+= / Ctrl+− / Ctrl+0 (editor only) | device | L | G+S | Visible alternative to pinch |
| chrome.hide | Leisten ausblenden / Hide bars | fullscreen | F11; four-finger tap | device | W | S/S/S | |
| input.finger | Mit dem Finger schreiben / Write with finger | hand | – | device | R | S/S/S | Detected automatically |
| export.open | Exportieren… / Export… | file-down | Ctrl+P | lecture/course | W | S/S/S | PDF preselected |
| share.open | Kurs teilen… / Share course… | user-plus | – | course | R | S/S/S | Also in the course header |
| course.settings | Kurs-Einstellungen… / Course settings… | sliders-horizontal | – | course | R | S/S/S | Paper, profile, note language |
| app.settings | Einstellungen… / Settings… | settings | Ctrl+, | device | R | S/S/S | |
| sync.now | Jetzt synchronisieren / Sync now | refresh-cw | Ctrl+S | device | R | S/S/S | Status row in ⋮ |
| help.keys | Tastenkürzel / Keyboard shortcuts | keyboard | ? | app | R | –/P/P | Generated from the registry |
| lib.search | Suchen / Search | search | `/`, Ctrl+K | library | W | B/B/B | Visible name on m/e [vl:labels] |
| lib.filter | Filter / Filter | list-filter | – | library | W | B/B/B | One control [vl:page-patterns] |
| course.create | Kurs anlegen / Create course | plus | – | library | R | S/S/S | Last row of the start sheet; primary in the empty state |
| study.start | Lernen / Study | square-stack | – | course | L | row/tab | "Karteikarten: 23 fällig" row |
| import.pdf | PDF importieren / Import PDF | file-input | Ctrl+O (apps) | library | W | S/S/S | |
| trash.open | Papierkorb / Trash | trash | – | library | R | S/S/S | |
| course.archive | Kurs archivieren / Archive course | archive | – | course | R | S/S/S | End of semester |
| member.invite | Einladen / Invite | user-plus | Enter | course | R | sheet | |
| member.remove | Aus Kurs entfernen / Remove from course | – | – | course | R | member ⋮ | Named confirmation |
| server.connect | Mit Heimserver verbinden / Connect home server | server | – | device | R | settings, first run | |
| device.pair | Gerät koppeln / Pair device | qr-code | – | device | R | settings | Shows a QR code and an 8-character code |
| trash.purge | Endgültig löschen / Delete permanently | trash | – | library | R | trash row ⋮ | Named confirmation |
| card.reveal | Antwort zeigen / Show answer | – | Space | card | M* | study bar | |
| card.rate | Nochmal, Schwer, Gut, Einfach / Again, Hard, Good, Easy | – | 1–4 | card | M* | study bar | FSRS (fsrs-rs, BSD-3 [critic]) |
| photo.save | Foto speichern / Save photo | check | Enter | lecture | L | wizard | Secondary: "Noch ein Foto" |

**The editor toolbar per width class**

| Class | Bar (left → right) | At rest | Maximum |
|---|---|---|---|
| Compact, read mode | Top: ‹ Kurs, TeX/Tinte toggle. Bottom (labelled): Schreiben, Inhalt, Suchen, Foto, ⋮ | 7 | 7 (no Redo in read mode) |
| Compact, write mode | Bottom: Fertig, Stift 1, Stift 2, Radierer, Rückgängig, (Redo), ⋮ | 6 | 7 |
| Medium and expanded | ‹ Kurs \| Stift 1–4 \| Radierer, Lasso, Rückgängig, (Redo) \| +, Ansicht, ⋮ | 11 | 12 |

- **Status badges.** Status is a badge, not a control. A count badge on `Ansicht` ("7") opens "Zu prüfen". A dot on ⋮ means sync needs attention; the ⋮ sheet's first row explains it.
- **Order inside ⋮.** Status row (only when there is something to say); Suchen; Exportieren…; Kurs teilen…; Zoom row (− 100% + Seitenbreite); Leisten ausblenden; Mit dem Finger schreiben; Kurs-Einstellungen…; Einstellungen…
- **Scope groups.** The items fall into three groups (this lecture, course, device) separated by hairlines, which fixes 0.3's mixed-scope menu (`docs/reviews/2026-12-12-baseline.md:88`).
- **Extra items on compact.** The phone's ⋮ also holds Lasso and the `+` content (templates first in write mode) [research:ux].

**Where controls were combined** (before = 0.3, `docs/screenshots/notebook.png`, `pens.png`)

| Before | After | Saved |
|---|---|---|
| Pen, highlighter and pencil tool buttons + colour dot + width popover + Fountain/Ballpoint (popover) | 4 presets; tap the active one for its sheet | 5 bar controls → 4; switching pen and colour 3 taps → 1 |
| Preview / LaTeX / PDF tabs + preview toggle | One `Ansicht`: Tinte / Beides / TeX. LaTeX source moves into per-block "LaTeX bearbeiten"; PDF becomes an export | 4 → 1 |
| Search field + page up/down + "1/3" + page grid button | Ctrl+K field (text, `>` commands, `:12` page) + transient page indicator + grid inside `Ansicht` | 5 → 0 at rest |
| Scattered insert actions, PDF pages in the drawer | One `+` sheet, ordered by course profile | 1 control |
| Undo + Redo always visible | Redo appears in a reserved slot after Undo | 1 at rest |
| Margin chip on every paragraph | Quiet dot in TeX view only for unsure blocks; correction by tapping in TeX or "Lesen als" on a lasso | 1 chip per paragraph → 0 |
| Eraser-mode buttons | Inside the eraser sheet (tap the active eraser) | 2 → 0 |
| Recognition-ready status pill | Badge on `Ansicht` only when readings wait | 1 → 0 at rest |

**`+` ordering by course profile.** The profile is inferred from the course name when the course is created ([vl:defaults]; keyword table de/en) and can be edited in Kurs-Einstellungen. The order is fixed per profile, never learned, so positions stay stable. The sheet has two parts: a template grid (8) and media (Foto, Bild, PDF-Folien, Text tippen, Leere Seite).

| Profile | Template order |
|---|---|
| Theoretische Informatik, Logik | Automat, Baum oder Graph, Tabelle, Wahrheitstabelle, Code, Flussdiagramm, Funktionsgraph, UML-Klasse |
| Programmierung, Softwaretechnik | Code, UML-Klasse, Flussdiagramm, Baum oder Graph, Tabelle, Automat, Wahrheitstabelle, Funktionsgraph |
| Algorithmen und Datenstrukturen | Baum oder Graph, Code, Tabelle, Flussdiagramm, Automat, Funktionsgraph, UML-Klasse, Wahrheitstabelle |
| Analysis, Lineare Algebra, Stochastik | Funktionsgraph, Tabelle, Baum oder Graph, Code, Flussdiagramm, Wahrheitstabelle, Automat, UML-Klasse |
| Technische Informatik | Wahrheitstabelle, Tabelle, Automat, Flussdiagramm, Code, Baum oder Graph, Funktionsgraph, UML-Klasse |
| Datenbanken | Tabelle, Code (SQL), UML-Klasse, Baum oder Graph, Flussdiagramm, Automat, Wahrheitstabelle, Funktionsgraph |

## 5. Gestures

Every gesture has a visible alternative [research:ux], WCAG 2.5.1 and 2.5.7. Switches live in Einstellungen › Schreiben.

| Gesture | Input | Action | Visible alternative | Can be switched off | Default |
|---|---|---|---|---|---|
| Pinch | finger | Zoom 0.25–6× | ⋮ Zoom row; Ctrl+= / − / 0 | yes [research:competitors] | on |
| Pinch out past page width | finger | Page overview | Ansicht › Seitenübersicht; G | with pinch | on |
| One-finger drag | finger (pen mode, read mode) | Scroll | Page indicator; PgUp/PgDn | no (essential) | on |
| Two-finger drag | finger (finger mode) | Scroll | same | no | on |
| Two-finger tap (<250 ms, <10 px, no contact >35 px) | finger | Undo | Rückgängig | yes | on; **SPIKE S3** |
| Three-finger tap | finger | Redo | Wiederherstellen | yes | on |
| Four-finger tap | finger | Hide or show bars | ⋮ Leisten ausblenden; F11 | yes | on (tablets), off (phones) |
| Scratch over existing ink | pen or finger-write | Erase covered strokes, then an Undo toast | Radierer | yes | on; never inside Funktionsgraph regions (hatching); **SPIKE S5** |
| Hold still at the stroke end (450–600 ms, stroke ≥10 mm) | pen or finger-write | Snap to line, circle, rectangle, diamond or arrow | `+` templates snap directly; selection › Form glätten | yes | on; **SPIKE S4** |
| Barrel button held | pen | Erase while held | Radierer | yes | on (needs native helpers, §12) |
| Eraser end | pen | Erase | Radierer | no (hardware tool) | on |
| ★ ! ? ☐ drawn in the left margin | pen | Mark the adjacent block | Block sheet ★ ? ☐; selection › Markieren | yes | on; **SPIKE S8** |
| Long-press on paper | finger | Menu: Einfügen, Hier hinzufügen, Hier neue Vorlesung beginnen | Right-click; ⋮ and `+` | no | on |
| Drag a selection or its handles | pen, finger, mouse | Move or scale | Auf Seite verschieben…, Größe…, arrow keys | n/a | on |
| Drag a page in the overview | finger, mouse | Reorder | Verschieben nach… | n/a | on |
| Drag the Split divider | any | Resize panes | Focus + ←/→ (24 dp steps) | n/a | on |
| Swipe from an edge | – | none (Android back and compositor gestures own the edges) | – | – | – |

## 6. Key flows with step counts

One tap, click or key chord counts as one step; typing counts once. Targets come from [research:ux].

| Flow | Path (pen or finger) | Steps | Keyboard | Target |
|---|---|---|---|---|
| Switch pen | Tap preset (phone: Stift 1 ↔ 2; others via tap active → pick) | 1 (phone 1–2) | 1–4 | 1 |
| Change colour | Tap active preset → swatch; pen-down on the page closes the sheet **and** draws | 2 | Ctrl+K "›Farbe rot" | 2 |
| Recolour existing ink | Lasso stroke → Farbe → swatch | 3 | – | – |
| Insert flowchart | `+` → Flussdiagramm → draw (shapes snap on pen-up inside the region). Or just draw: auto-detected, hold to snap | 2 (or 0) | I, arrows, Enter | 2 |
| Insert UML class | `+` → UML-Klasse → write into the compartments; tap an arrow end to cycle → ▷ ◇ ◆ none | 2 + 1 per relation | I … | 2 |
| Insert function plot | `+` → Funktionsgraph → sketch the curve (axes snap; sketch kept) | 2 | I … | 2 |
| Insert code | `+` → Code → handwrite, or tap "Tippen" for the keyboard; language chip defaults from profile and last use | 2 (+1 typed, +1 language) | I … T | 2 |
| Correct a reading | TeX or Beides: tap block → alternative chip. If no chip fits: Bearbeiten → type → Enter. From ink: lasso → Lesen als / Bearbeiten | 2 (3 + typing) | ↓ to block, Enter, 1–3 | 2 + typing |
| Mark important or unclear | Pen: draw ★ or ? in the margin. Finger: tap block (TeX) → ★/?. Lasso route: lasso → Markieren → ★ | 1 / 2 / 3 | M, 1–3 | 2 |
| Photograph the board (phone) | Library: Tafel fotografieren → shutter → camera ✓ → Foto speichern; lecture chosen by time window | 4 (3 after **SPIKE S1**) | – | ≤4 |
| Start a new lecture | Library: Vorlesung starten → Starten (course preselected by weekday and time, else last opened); course page: 1 | 2 (1) | N, Enter | 2 |
| Create a course and write | Empty state: Kurs anlegen → name → Kurs anlegen; lecture 1 opens ready to write; profile inferred | 2 + typing | – | 2 |
| Review flashcards | Row "Karteikarten: 23 fällig" → per card: Antwort zeigen, rate | 1 + 2 per card | Space, 1–4 | – |
| Share a course | Teilen → type name → pick suggestion → Einladen (role defaults to Kann bearbeiten) | 3 + typing | – | – |
| Export a PDF | ⋮ → Exportieren… → PDF exportieren → system save or share | 3 + system | Ctrl+P, Enter | 3 |
| Pair a device | First run: Mit Heimserver verbinden → scan QR → Verbinden (from Einstellungen: +2) | 3 (5) | Server address + code, Enter | ≤4 |
| Go to page N | Drag the page indicator; or Ctrl+K, `:12`, Enter | 1 / 3 | 3 | 2 |

**Insert details**
- A template places a dotted region frame below the last ink, or at a long-press point. The region carries its block type, so the recognizer reads it the right way, and the type chip in the block sheet can change it [research:lecture].
- Free drawing plus hold-to-snap stays the main way to draw diagrams [research:ux].
- A function plot keeps the sketch; "Exakt zeichnen" from a recognized `f(x)=…` comes in v1.x [research:extras].

## 7. States

**Loader timing** [vl:loaders], [bh:passive]
- **Under 100 ms:** nothing. A 100 ms debounce runs before any loader mounts.
- **100 ms – 1 s:** inline progress on the control (`aria-busy`, verb+ing label: "PDF wird erstellt …").
- **Over 1 s:** a skeleton shaped like the result. **Over 5 s:** skeleton plus a progress line with a Cancel action.
- **No spinner over a page, ever.** The paper is its own skeleton: rules draw at once, ink tiles fade in (opacity, 100 ms).
- **Reduced motion:** skeletons are static blocks.
- **Budgets that make loaders rare** [research:quality]: first page writable ≤300 ms on desktop and ≤700 ms on Android; UI actions p95 ≤100 ms.

| State | Where | Form (behave key) | Copy and rules |
|---|---|---|---|
| Empty: first run | Library | Empty state inside the list frame [vl:empty-states], `table.empty` | "Noch keine Kurse" / "Lege für jede Vorlesungsreihe einen Kurs an. Die Notizen bleiben auf diesem Gerät." / **Kurs anlegen**; secondary "Mit Heimserver verbinden"; link "Beispiel öffnen" |
| Empty: course, lecture | Course tab; editor | Inside the frame | No lectures: "Noch keine Vorlesung" + **Vorlesung starten**. New lecture: just paper (no hint) [research:ux] |
| Empty: filtered or search | Search, Markiert | `table.noResults` | "Keine Treffer für „Pumping-Lemma“ in diesem Kurs" + **In allen Kursen suchen** (the "clear filters" escape) |
| Empty: queues | Zu prüfen, Karten | Inside the frame | "Alle Lesarten geprüft." + next step "Karteikarten lernen (12)"; "Heute nichts fällig. Morgen: 12 Karten." |
| Loading: course, initial sync | Library, course | `page.loading` skeleton rows | Initial sync of a new device: skeleton + "Kurse werden geladen: 12 von 40"; the app is usable meanwhile |
| Loading: export, model | Export sheet; Einstellungen › Erkennung | `action.pending`, progress bar | Model: bytes, total, Pause/Fortsetzen; Wi-Fi only by default; asks before using mobile data over 100 MB [bh:active warn] |
| Offline | ⋮ status row only | `status.offline` | "Offline. Änderungen werden übertragen, sobald der Heimserver erreichbar ist." Nothing on the bar: offline is normal [research:ux], [research:sync] |
| Data at risk | Banner below the bar (never on paper) | `status.warning` | When changes exist only on this device for >24 h: "Änderungen der letzten 3 Tage gibt es nur auf diesem Gerät." + **Jetzt synchronisieren**; dot on ⋮ after 10 min unsynced |
| Syncing | ⋮ status row | `status.saving` | "Synchronisiert vor 1 Min." No spinner anywhere |
| Another person editing | On the page; ⋮ status | `status.live` | Their ink streams in. An initials label sits at their last stroke and fades after 5 s. Polite announcement once per minute: "Lena schreibt auf Seite 3" |
| Concurrent change on the block you are correcting | Block popover | `status.conflict` | "Lena hat diese Lesart geändert: „…“." **Ihre übernehmen** / **Meine behalten**. Your draft is never overwritten [bh:passive] |
| Recognition pending | TeX block | Skeleton lines at the ink's height | "Wird gelesen …". In server mode: "3 Blöcke vor deinem" [research:sync]. Paused: "Erkennung pausiert: Heimserver nicht erreichbar." + **Auf diesem Gerät lesen** (only if a model is installed) |
| Low confidence | TeX view | Dotted `confidence-low` underline + quiet dot; sheet text "Lesart unsicher" | Never during writing. After 10 min of pen idle or at lecture end: badge on `Ansicht` and "Zu prüfen (7)" |
| Viewer without edit rights | Bar, page | `action.hidden` + `status.tag` | Writing tools hidden. Tag "Nur ansehen" (eye icon + text) with "Lena Vogel hat dir Lesezugriff gegeben." Way out: ⋮ **Eigene Kopie anlegen**. Pen contact shows that toast once per session |
| Error: sync | ⋮ row; banner if data at risk | `status.error` | "Synchronisieren hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher." **Erneut versuchen**, **Details kopieren** [vl:errors] |
| Error: export or typesetting | Export sheet stays open | `dialog.error` | "Das PDF ließ sich nicht setzen: 2 Formeln sind ungültig." **Formeln prüfen** (opens the queue filtered), **Details kopieren** |
| Error: import, photo, pairing | Inline at the control | `status.error` | "Diese PDF ist beschädigt. Versuche eine andere Kopie." / "Der Code ist abgelaufen. Erzeuge auf dem anderen Gerät einen neuen." / "Heimserver nicht erreichbar. Prüfe, ob Tailscale auf diesem Gerät verbunden ist." **Erneut versuchen** (Android allows one VPN at a time [critic]) |
| Storage full | Einstellungen › Speicher; ⋮ dot; library banner below 50 MB | `status.warning` → `action.blocked` | Under 500 MB: warning. Under 200 MB: photos and model downloads blocked with an explanation, ink keeps saving (3–5 bytes per point [research:stack]). "Fast kein Speicher mehr frei (180 MB). Tinte wird weiter gespeichert, Fotos nicht." **Speicher verwalten** |
| Model missing | TeX view banner, dismissible, stays dismissed [bh:passive `page.hint`] | `page.hint` | "Zum Lesen der Handschrift fehlt ein Modell (1,0 GB)." **Modell laden** / **Heimserver verbinden**. Ink stays fully usable |
| Model licence | Download sheet | `action.notice` | "Uni-MuMER wurde mit Daten trainiert, die nur nichtkommerziell genutzt werden dürfen (MathWriting, CC BY-NC-SA 4.0). Paigares liefert es deshalb nicht mit." **Formelmodell laden (2,6 GB)** / Abbrechen [critic] |

## 8. Design system

### 8.1 Token architecture [ds:design-system], [research:design], [critic decision 9]

- **Layer 1, palette.** Raw values copied from upstream, one file per family. Each file records licence, source URL and version, e.g. Catppuccin `palette.json` 1.8.0, MIT.
- **Layer 2, slots.** The palette's own role names (Catppuccin `base, mantle, crust, surface0–2, overlay0–2, subtext0–1, text`, 14 accents; Gruvbox `bg0_h…bg4, fg0…fg4, bright/faded`). The slot a palette's own docs give for a role wins. A hue is never invented.
- **Layer 3, semantic tokens.** These are the only names components may use (§8.2).
- **Build-time resolver** (Rust `palette` 0.7.7 or `culori` 4.0.2 [research:design]):
  1. Maps slots to tokens.
  2. Runs the contrast gate (§8.8).
  3. Fixes a failure first with the next palette step, then with an OKLCH lightness shift, and logs ΔL.
- **Resolver output:** `themes.css` (one `[data-theme]` block per variant; switching theme flips one attribute plus one canvas redraw) and `themes.json` (canvas renderer, server rasteriser, exporter). There is no runtime `color-mix()` or `oklch()`, because WebKitGTK support is *unverified*.

### 8.2 Semantic tokens (complete list)

| Group | Tokens |
|---|---|
| Surfaces | `bg` (L0), `surface` (L1 bars, lists, panels), `surface-raised` (L2/L3 menus, sheets, dialogs), `scrim`, `desk`, `paper`, `paper-edge` |
| Lines | `border` (hairline), `border-strong` (inputs, toggles, ≥3:1), `rule-minor`, `rule-major`, `rule-margin`, `rule-dot` |
| Text | `text`, `text-muted`, `text-on-accent`, `text-on-danger`, `link` (= accent, always underlined) |
| Interaction | `accent`, `accent-hover`, `accent-pressed`, `accent-soft` (the one selection style), `focus`, `selection`, `hover-overlay` (text at 6%), `pressed-overlay` (text at 10%) |
| Status | `danger`, `warning`, `success`, `danger-soft`, `warning-soft` (banner fills); the message itself stays in `text` |
| Page interaction | `lasso` (= accent), `lasso-fill` (accent at 8%), `snap-ghost` (accent at 50%), `search-hit`, `block-outline`, `confidence-low` (= warning), `confidence-bad` (= danger), `presence` (= accent + initials) |
| Ink (per paper tone) | `ink-ink`, `ink-blue`, `ink-red`, `ink-green`, `ink-orange`, `ink-violet`, `ink-grey` |
| Highlighter (per tone) | `hl-yellow`, `hl-green`, `hl-blue`, `hl-pink`, `hl-orange`, `hl-mode` (multiply α 0.35 on light paper; opaque under-layer on dark) |
| TeX view | `pv-paper` (= notebook paper), `pv-text`, `pv-muted`, `pv-link`, `pv-rule`, `pv-code-bg` |
| Syntax | `syn-keyword`, `syn-string`, `syn-number`, `syn-comment`, `syn-function`, `syn-type`, `syn-operator` |
| Diagram | `dg-stroke`, `dg-fill`, `dg-label`, `dg-muted` (axes, ticks, helper lines), `dg-series-1…4` (= ink blue, red, green, violet of the paper tone) |
| Elevation | `shadow-1/2/3` (light only), `edge-highlight` (dark only) |
| Non-colour | `space-*`, `radius-*`, `size-target`, `size-icon`, `type-*`, `motion-*`, `ease-*`, `z-*` (§8.9–8.12) |

### 8.3 Theme families and variants

| Family (licence) | v1 variants | Accent slot | Changes for the gate | Picker label |
|---|---|---|---|---|
| Paigares (MIT, own) | Hell, Dunkel | teal | none | – |
| Catppuccin (MIT) | Latte, Frappé, Macchiato, Mocha | mauve; on-accent = base (style guide *(verified)*) | Latte: mauve ΔL 0.002, muted → subtext1, focus → accent. Frappé: muted ΔL 0.016, mauve ΔL 0.014 [research:design] | – |
| Gruvbox (MIT/X11) | Light, Dark; Soft/Medium/Hard as a sub-option | yellow (dark), faded blue (light) | Dark: muted fg4 → fg3 | – |
| Nord (MIT) | Nord | nord8 | nord8 on nord2 ΔL 0.012 | – |
| Rosé Pine (MIT) | Main, Moon, Dawn | iris (Dawn: pine) | Moon: subtle ΔL 0.058; Dawn: subtle ΔL 0.026, iris → pine | Moon, Dawn: "angepasst" |
| Tokyo Night (MIT; folke palettes Apache-2.0) | Night, Storm | blue | pass unchanged | – |
| Dracula (MIT) | Dracula, Alucard | purple | Dracula: purple ΔL 0.054; muted derived (comment is only 1.94:1) | Dracula: "angepasst" |
| Kanagawa (MIT) | Wave, Dragon, Lotus | crystalBlue | Lotus: muted ΔL 0.044, accent ΔL 0.026 | Lotus: "angepasst" |
| **v1.1** | Tokyo Night Day (accent ΔL 0.118), Solarized Light and Dark (body text 3.64:1), Everforest (light green ΔL 0.156), One Dark and Light, GitHub Light and Dark, Ayu (accent 2.2:1) | | ΔL > 0.08 needs the owner's approval | "angepasst" where shifted |

- **Label rule.** A variant is labelled "angepasst" / "adjusted" when any token moved by ΔL > 0.02 or a role uses a derived colour.
- **Count.** v1 has 19 variants [critic].
- **Picker** [research:design]: Darstellung (System/Hell/Dunkel), plus one picker for "Helles Thema" and one for "Dunkles Thema". Each card shows paper, three ink strokes and the accent.

### 8.4 House theme "Paigares" (values from [research:design]; ratios *(computed)*)

| Token | Hell | Dunkel | Contrast |
|---|---|---|---|
| desk / bg / surface / surface-raised | `#e8e8e6` / `#f5f5f4` / `#fbfbfa` / `#ffffff` | `#111214` / `#17181b` / `#1d1f23` / `#25272c` | – |
| border / border-strong | `#e2e2df` / `#868b94` | `#2f3238` / `#6b7280` | border-strong ≥3.09 on all surfaces |
| text / text-muted | `#1d2433` / `#5f6470` | `#e6e4df` / `#b4b9c1` | text ≥11.8; muted ≥5.43 (light), ≥7.58 (dark) |
| accent / text-on-accent | `#2f6f6a` / `#ffffff` | `#5fb3a9` / `#0f1a19` | accent ≥5.34; on-accent 5.83 / 7.20 |
| accent-soft (accent 14% over surface) | `#dee7e6` | `#263436` | accent icon on it: 4.63 / 5.23 |
| focus | = accent | = accent | 4.75–7.59 against bg, surface, paper, desk |
| danger / warning / success | `#b3261e` / `#9c5700` / `#1f7a45` | `#f2766b` / `#e0a24a` / `#5fc08a` | ≥5.16 on surface |
| paper / paper-edge | `#fffdf8` / `#afb1b4` | `#1f2125` / `#4d4d4d` | paper vs desk only 1.21 / 1.16, so the 1 px edge (1.75 / 2.22 against desk) is required |
| rule-minor / rule-major / rule-margin | `#e8e7e4` / `#d6d6d5` / `#c6c7c7` | `#333538` / `#434446` / `#4b4c4e` | 1.22 / 1.43 / 1.67 and 1.31 / 1.65 / 1.88 (≤2.0) |
| pv-code-bg | `#f4f2ee` | `#292b2e` | – |

**Direction** [fd]. Warmth lives only in the paper. The chrome stays neutral, so the student's ink is the colourful thing on screen. The one memorable element is the page: a true 5 mm Karo grid at 100% (A4 = 1000 units, so 23.81 units per 5 mm) beside its Computer Modern twin. I checked this against fd's list of AI defaults:
- Not cream + serif + terracotta: the cream is paper, the chrome is neutral, and the serif appears only in the typeset document.
- No dark + acid-green look.
- No SaaS card kit: the library is a framed list.

### 8.5 Paper per course (set in Kurs-Einstellungen)

- **Tone:** Wie Thema (default) / Hell / Dunkel. PDF slides always render as they are: no inversion, no CSS filter [research:design]. A course created from a PDF defaults to Hell.
- **Pattern:** Kariert 5 mm (default for CS and maths profiles; the German Collegeblock standard), Liniert 8 mm with margin, Punkte 5 mm, Blanko. **Format:** A4 portrait (default) or Endlos.
- **Theme papers must pass the ink gate:** light papers need luminance Y ≥ 0.76, dark papers Y ≤ 0.035 [research:design]. Checked: Latte 0.879, Gruvbox light 0.875, Mocha 0.014, Gruvbox dark 0.021, Nord 0.034 *(computed)*.

### 8.6 Ink and highlighter colours

Inks are stored as semantic ids and resolved per paper tone. Exports always use the light (print) set; recognition always renders black on white [research:design].

**Teal is dropped from 0.3's eight inks.** It was the accent's hue, and it made the two worst colour-blind collisions: teal/grey under protanopia (ΔE 0.5) and green/teal under tritanopia (ΔE 1.4) *(computed)*.

| id | de / en | Light paper | Dark paper | Worst contrast across 11 light / 20 dark theme papers [research:design] |
|---|---|---|---|---|
| ink | Tinte / Ink | `#1b1f2a` | `#ebe9e4` | 12.7 / 10.2 |
| blue | Blau / Blue | `#1d4fb8` | `#8fb5ff` | 5.67 / 5.99 |
| red | Rot / Red | `#b3261e` | `#ff958c` | 5.05 / 5.82 |
| green | Grün / Green | `#146c3c` | `#7ed79c` | 5.01 / 7.09 |
| orange | Orange / Orange | `#9c4a00` | `#f2ab63` | 4.78 / 6.32 |
| violet | Violett / Violet | `#6a35a8` | `#c9a9ff` | 6.04 / 6.22 |
| grey | Grau / Grey | `#5b6270` | `#a9afb9` | 4.74 / 5.58 |

**Colour-blind distances** *(computed: Machado 2009 at severity 1.0, OKLab ΔE×100, minimum over normal vision, protanopia, deuteranopia and tritanopia)*
- **Default trio ink/blue/red:** 18.5 on light paper and 15.7 on dark paper, safe everywhere.
- **Best 4-ink set valid on both papers:** {ink, blue, orange, grey} at 6.8; {ink, blue, red, grey} at 6.3.
- **No set of 6 or more inks** stays above 1.0 on both papers.
- **Consequences:**
  - The preset editor warns when two presets fall below ΔE 8 on the current paper.
  - Every swatch and preset carries its colour name (tooltip and `aria-label`).
  - Meaning is never carried by ink colour alone: marks are symbols.

| Highlighter | Light: base colour drawn under the ink, multiply α 0.35 | Band on `#fffdf8` | Band vs paper | Worst ink on band | Dark: opaque tint under the ink [research:design] | Worst ink on tint |
|---|---|---|---|---|---|---|
| yellow | `#ffd83d` | `#ffefb6` | 1.13 | 5.35 (grey) | `#494003` | 4.72 |
| green | `#7ee08f` | `#d2f2d2` | 1.19 | 5.08 | `#1e4b2a` | 4.54 |
| blue | `#7cc0ff` | `#d1e7f8` | 1.25 | 4.82 | `#1d4266` | 4.70 |
| pink | `#ff8fc6` | `#ffd6e5` | 1.29 | 4.67 | `#5d2e45` | 4.90 |
| orange | `#ffaa55` | `#ffdfbe` | 1.24 | 4.85 | `#5c3510` | 4.83 |

All highlighter values *(computed)*.

### 8.7 Code syntax and diagram roles

| Role | Hell | Dunkel | Contrast on `pv-code-bg` *(computed)* | Catppuccin *(verified)* | Gruvbox *(verified)* |
|---|---|---|---|---|---|
| syn-keyword | `#6a35a8` | `#c9a9ff` | 6.99 / 7.17 | Mauve | red |
| syn-string | `#146c3c` | `#7ed79c` | 5.80 / 8.17 | Green | green |
| syn-number | `#9c4a00` | `#f2ab63` | 5.54 / 7.29 | Peach | purple |
| syn-comment | `#5f6470` | `#b4b9c1` | 5.30 / 7.20 | Overlay 2 | gray |
| syn-function | `#1d4fb8` | `#8fb5ff` | 6.56 / 6.91 | Blue | green bold |
| syn-type | `#2f6f6a` | `#5fb3a9` | 5.21 / 5.75 | Yellow | yellow |
| syn-operator | = text | = text | 13.89 / 11.17 | Sky | normal (fg) |

**Syntax rules**
- Every role must reach ≥4.5:1 on `pv-code-bg`; theme roles that fail are nudged by ΔL and logged. Dracula's comment colour is the known case.
- Comments are not italic, which avoids a second font file.

**Diagram rules**
- Typeset diagrams are monochrome like the LaTeX output: `dg-stroke` = `dg-label` = `pv-text`, and `dg-fill` = `pv-paper`.
- Colour appears only where the student wrote in colour; the ink id carries through to TikZ and to the print palette.
- Axes and helper lines use `dg-muted` (≥3:1).
- Plots with several functions use `dg-series-1…4`.
- Callouts are not filled. Definition and Satz render like amsthm: bold label, theorems in italic [vl:anti-slop].

### 8.8 Contrast gate (CI blocks the build) [critic decision 9], [ds:a11y]

| Pair | Threshold |
|---|---|
| `text`, `text-muted`, `link`, `accent` used as text, on `bg`, `surface`, `surface-raised`, `accent-soft` | ≥4.5:1 |
| `text-on-accent` on `accent`; `text-on-danger` on `danger` | ≥4.5:1 |
| `border-strong`, `focus`, icons, status icons, `confidence-*`, `lasso`, `dg-muted` against their backgrounds and `paper` | ≥3:1 |
| Focus ring against both neighbours (offset colour and outside colour) | ≥3:1 |
| Each of the 7 inks on each paper (theme, light, dark) and on each highlight band or tint | ≥4.5:1 |
| `rule-minor` / `rule-major` and `rule-margin` / `rule-dot` against paper | 1.15–1.35 / 1.4–1.8 / never >2.0 |
| `paper-edge` against `desk` | ≥1.5:1 |
| `syn-*` on `pv-code-bg` | ≥4.5:1 |
| Default presets: pairwise CVD ΔE (protanopia, deuteranopia, tritanopia, both paper tones) | ≥8 |

APCA runs only as an advisory development report. Its licence rules out shipping it [research:design].

### 8.9 Typography [vl:typography], [fd]

| Role | Font | Size / line height | Weight | Use |
|---|---|---|---|---|
| UI | Atkinson Hyperlegible Next (OFL, variable; latin + latin-ext ≈53 KB, preloaded; no italic file) | – | 400 / 500 / 600 only | All chrome |
| meta | UI | 12 / 16 | 400 | Timestamps, kbd, helper text, bar labels on compact |
| secondary | UI | 14 / 21 | 400 | Menus, list meta, tooltips |
| body | UI | 16 / 24 | 400; labels and buttons 500 | List rows, sheets, settings |
| H4 / H3 / H2 / H1 | UI, Major Second scale | 18/22, 20/24, 23/28, 26/32 | 500 / 600 / 600 / 600 | Headings; at most 5 sizes per screen, at most 2 per bar |
| code | Atkinson Hyperlegible Mono (OFL, 17.8 KB) | 14 / 21 | 400 | Typed code, LaTeX field |
| document | KaTeX fonts (MIT, ≈260 KB, loaded lazily with the TeX view) | 17 phone, 18 desktop; ≤70ch | as typeset | TeX view = what the PDF will look like; exempt from the 3-weight rule |

- **Why Atkinson Next.** It keeps l/I/1, O/0 and similar glyphs apart, the same confusions the recognizer struggles with (x×χ, 1l|, 0Oo [research:stem]). The reason is the subject matter, not a default pick [fd].
- **Counters.** Page numbers and due counts use tabular figures; the `tnum` feature is *unverified* (**SPIKE S2**). Either way, counters sit in fixed-width boxes so nothing shifts.
- **Text rules.** Nothing below 12 px; 0.3 had 11.5 px popover headings [research:design]. Sentence case throughout, no all-caps labels [fd]. German TeX text uses `hyphens: auto` with `lang="de"`; UI labels never hyphenate.

### 8.10 Spacing, radii, elevation, layers [vl:spacing], [vl:colour-palette]

- **Spacing tokens:** 4, 8, 12, 16, 24, 32, 48, 64.
- **Page margins:** compact 16, medium 24, expanded 32.
- **Bars:** compact top 56, compact bottom 64 (72 with labels), medium/expanded top 56 (64 with the two-line course label).
- **Targets:** 48×48 dp hit areas around 40 dp visual chips (40 px on mouse-only). Hit areas may touch; groups are separated by 8 dp.
- **List rows:** 56 dp (one line) or 72 dp (two lines). The selection handle's hit area is 48 dp around a 12 dp visual.
- **Radii:**
  - `radius-control` 8 (buttons, inputs, chips), `radius-float` 12 (menus, popovers, dialogs), `radius-sheet` 16 (top corners of bottom sheets), `radius-paper` 2.
  - Fully round only for swatches, switches and avatars.
  - Any one surface uses at most 2 radii.
- **Elevation:**
  - L1 = 1 px `border`. L2 adds `0 4px 12px rgba(0,0,0,.06)`. L3 adds `0 8px 24px rgba(0,0,0,.08)` plus a scrim of 0.5 (light) or 0.6 (dark).
  - Dark themes use no shadows; they get `inset 0 1px 0 rgba(255,255,255,.06)` instead.
  - Paper on the desk gets the 1 px edge only, no `shadowBlur`: 0.3 used 0.45-alpha shadows (`static/css/app.css:28`) and blurred on every frame [research:current].
- **Layers (z):** 0 flow, 10 sticky, 100 menus and tooltips, 200 sheets and slide-overs, 300 dialogs and palette, 400 toasts.

### 8.11 Iconography [vl:icon-buttons], [research:design]

- **One family:** Lucide 1.91.0 (ISC), shipped as a sprite of about 70 icons.
- **Sizes:** 24 px in bars, 20 px in menus; stroke 1.75; colour `currentColor` (`text`, `text-muted`, or `accent` when active).
- **Every icon-only button has:**
  - a real tooltip on hover and keyboard focus (long-press on touch), never `title`;
  - a verb-first label matching its `aria-label`;
  - the platform-aware shortcut (Ctrl or ⌘) in a Kbd element.
- **Visible text labels stay on:** primary actions, destructive actions, and the phone's read bar.
- **Not allowed:** emoji, a second icon set, filled variants (except the ink dot on presets), and sparkle icons for recognition (`scan-text` is the recognition icon).

### 8.12 Motion [vl:motion], [vl:reduced-motion], [vl:transitions]

| Token | Value | Use |
|---|---|---|
| motion-100 | 100 ms | Press feedback, tile fade-in, view-switch cross-fade |
| motion-150 | 150 ms | Exits, popovers (opacity + scale ≤1.02), toasts |
| motion-200 | 200 ms | Sheets and slide-overs entering (translate) |
| motion-300 | 300 ms | Full-height sheet on compact only |
| ease-out / ease-in | `cubic-bezier(.16,1,.3,1)` / `cubic-bezier(.7,0,.84,0)` | Enter / exit |

- **What may animate:** only `transform` and `opacity`. Ink, pan and zoom are never animated or eased (direct manipulation). The Split divider and pane widths change instantly; no width animation.
- **Never:** bounce, decorative loops, staggered lists.
- **Escape:** works during any exit animation.
- **Reduced motion** (system setting or the in-app override):
  - Changes are instant, or opacity-only fades ≤150 ms.
  - Skeleton shimmer stops.
  - Jumping to a search hit scrolls instantly and shows a static 2 s outline instead of a pulse.

### 8.13 Components (variants and states) [ds:design-system], [bh:ui-ux]

**States every component supports:** default, hover (pointer:fine only), focus-visible, pressed, selected (`aria-pressed` or `aria-checked`), busy. Disabled is avoided in favour of `action.blocked` with an explanation [bh:active].

| Component | Variants | Notes |
|---|---|---|
| Button | primary, secondary, ghost, danger; 48 / 40 | One primary per area; verb + object; danger never the default, never on Enter |
| IconButton | plain, toggle (pressed), menu (chevron), with badge | Square; tooltip + Kbd |
| PresetButton | fountain, ballpoint, pencil, highlighter | Ink dot; active = `accent-soft` + accent icon; tap active → sheet |
| Toolbar | compact bottom, compact rail, top | Registry-driven; priority overflow; reserved Redo slot |
| SelectionToolbar | ink selection, block | ≤6 controls; above the selection, flips below; offset away from the writing hand (floating-ui, MIT [research:ux]) |
| Sheet | bottom (compact), anchored popover (m/e) | Drag handle; Esc and scrim close; focus trapped; returns focus |
| SlideOver | form, list | 400–480 dp, from the right; full height on compact [vl:surfaces] |
| Dialog | confirm (alertdialog), short form | Confirm: title "Verb „Name“?", body with counts, Abbrechen focused [vl:surfaces] |
| Menu, Tooltip, Kbd | – | `role=menu`; arrow keys and typeahead [vl:keyboard] |
| Toast | status, success + undo, error | One at a time; 10 s, paused on hover or focus; deferred while the pen is down; compact: above the bottom bar; m/e: top centre |
| Banner | info, warning, error | Below the bar, never over paper; dismissible unless data is at risk |
| SearchField | library trigger, palette | Prefixes `>` `:`; scope chips |
| TextField, Combobox, Select, Switch, Checkbox, RadioList | – | Visible label, helper text, inline error on blur [vl:labels], [bh:form] |
| SegmentedControl | 2–3 options | Photo filter; settings |
| Swatch | ink, highlighter | Name in tooltip; CVD warning state |
| ListFrame, ListRow | one line, two lines; trailing meta; chevron | L1 frame + hairlines [vl:colour-palette] |
| Tabs | – | Scroll-snap on compact; no wrapping [vl:page-patterns] |
| EmptyState, Skeleton, ProgressBar | – | Inside the pattern frame |
| PageIndicator | – | Transient; scrubbable |
| ContentsTree | lectures > headings > blocks; marks filter | Virtualised |
| BlockPopover, ReadingChip, TypeChip | – | Rendered KaTeX chips ≥48 dp |
| CornerHandle | – | 48 dp + loupe; arrow keys |
| FlashCard, RatingBar | front, back | 4 equal buttons in the thumb zone |
| QRCode, QRScanner | – | Code expires in 10 min; countdown shown as text |
| ThemeCard | – | Paper + ink sample + "angepasst" label |
| Avatar, PresenceLabel | initials | Accent; no colour coding of people |

**Performance rules for UI code** [research:quality], [research:ink]
- No DOM writes while the pen is down.
- The TeX view, contents tree and search results are virtualised.
- KaTeX, CodeMirror 6 and the camera code load lazily.
- No `backdrop-filter`, no CSS filters on canvases.
- Idle screens schedule no animation frames.
- UI handlers stay ≤50 ms; tool switch to visible feedback ≤100 ms at p95.

### 8.14 Anti-slop bans [vl:anti-slop], [fd], [research:design]

- Glass or `backdrop-filter` panels; gradients on buttons, paper or headings; neon glows; drop shadows above 0.08 alpha or as the only separator.
- Cartoon people or illustrations in empty states; giant centred spinners; confetti or streaks in study mode.
- Sparkle "AI" icons and the words magic, smart or KI-gestützt; emoji as icons; a second icon set.
- Pastel pills around static metadata; pastel callout boxes for Definition or Satz.
- All-caps labels or eyebrows; meta strings joined with middle dots; "Wort – Fragment" labels; "→" appended to buttons; numbered 01/02/03 markers on non-sequences; monospace for small data labels.
- Card grids as the library; identical shadowed cards; radius ≥24 on everything.
- Paper textures or noise; fake handwriting fonts in the UI; inverting PDFs with filters.
- Icons inside inputs (except search and clear); `title` used as a tooltip; `user-scalable=no` (0.3 had it at `static/index.html:5`); native `confirm()` (0.3 had 4: `static/js/app.js:588, 1403, 1410, 1500`).

## 9. Copy and language

**Rules** [vl:verbs], [vl:errors], [vl:labels], [ds:ux-copy], [bh:masters §4], [unslop]

1. **Voice.** Plain, short, factual. German uses "du"; English uses "you". No exclamation marks, no "Bitte", no apologies, no jokes in errors, no "wir" or "we".
2. **Buttons.** English starts with the verb ("Export PDF"). German puts object first and infinitive last ("PDF exportieren"), the German form of verb-first. Banned: OK, Submit/Absenden, Proceed/Fortfahren, Yes/No (Ja/Nein), Click here (Hier klicken). "Weiter" only on a labelled wizard step.
3. **Case.** Sentence case in both languages (German nouns stay capitalised). Headings are noun labels [unslop].
4. **Errors.** Say what happened, what is safe, and one way to recover, in under two sentences. No codes; "Details kopieren" copies `{code, ref, time, route}` [vl:errors].
5. **No stuttering.** The heading carries the term; `bh:copy-check` runs on rendered de and en text.
6. **Formats.** Through `Intl`: de "1,0 GB", "15.12.2026", "50 %"; en "1.0 GB", locale date, "50%". Quotes: de „…“, en “…”. A trailing ellipsis marks menu items that ask for more input ("Exportieren…") and ongoing states ("Wird gelesen …").
7. **Words of the users' own work** [bh:masters H2]: Vorlesung, Übung, Tafel, Kurs. Never Session, Canvas, Dokument, Sync-Job.
8. **Length.** Design with German first (+30% [bh:ui-ux]). Compact button labels ≤20 characters; tooltips ≤24 characters plus the shortcut.
9. **Banned words in the UI** [unslop]: de nahtlos, mühelos, intuitiv (as self-praise), revolutionär, Magie; en seamless, effortless, magic, AI-powered, supercharge, unleash.

**Glossary** (one term per concept; never use the listed alternatives)

| de | en | Not / note |
|---|---|---|
| Kurs | Course | not Fach, Heft, Notebook (Moodle and ILIAS also say "Kurs") |
| Vorlesung (VL 8) | Lecture | the session; not Sitzung, Termin |
| Übung | Tutorial | v1.x as a lecture kind |
| Seite | Page | |
| Stift | Pen | a preset; not Werkzeug, Preset |
| Füller, Kuli, Bleistift, Marker | Fountain pen, Ballpoint, Pencil, Highlighter | Bleistift = private ink, never typeset |
| Radierer | Eraser | not Löschwerkzeug |
| Lasso | Lasso | |
| Tinte | Ink | also the view name |
| TeX | TeX | the typeset view |
| Beides | Split | not "Geteilt" (in German that also means "shared") |
| Lesart | Reading | the machine's reading of a block; not Ergebnis |
| Erkennung | Recognition | the process |
| Zu prüfen | To check | not "Review" (that word is taken by flashcards) |
| Lernen | Study | flashcards; not "Wiederholen" |
| Wiederherstellen | Redo | not "Wiederholen" (clashes with flashcards) |
| Rückgängig | Undo | |
| Hinzufügen (+) | Insert | Word uses "Einfügen" for both insert and paste; here "Einfügen" means paste only |
| Einfügen | Paste | |
| Markieren: Wichtig ★, Unklar ?, To-do ☐ | Mark: Important, Unclear, To-do | |
| Karteikarte, fällig | Flashcard, due | |
| Tafelfoto | Board photo | |
| Heimserver | Home server | not Hub, Server |
| Gerät koppeln | Pair device | |
| Synchronisieren | Sync | |
| Papierkorb | Trash | |
| Exportieren | Export | |
| Teilen, Mitglied, Kann bearbeiten / Kann ansehen | Share, Member, Can edit / Can view | |
| Inhalt, Seitenübersicht | Contents, Page overview | |
| Ansicht | View | |

**Key strings**

| Key | Deutsch | English |
|---|---|---|
| lecture.start | Vorlesung starten | Start lecture |
| library.empty | Noch keine Kurse. Lege für jede Vorlesungsreihe einen Kurs an. Die Notizen bleiben auf diesem Gerät. [Kurs anlegen] | No courses yet. Create a course for each lecture series. Your notes stay on this device. [Create course] |
| photo.primary | Tafel fotografieren | Photograph board |
| photo.save | Foto speichern / Noch ein Foto | Save photo / Another photo |
| status.offline | Offline. Änderungen werden übertragen, sobald der Heimserver erreichbar ist. | Offline. Changes sync when the home server is reachable. |
| status.atRisk | Änderungen der letzten 3 Tage gibt es nur auf diesem Gerät. [Jetzt synchronisieren] | The last 3 days of changes exist only on this device. [Sync now] |
| reading.pending | Wird gelesen … | Reading… |
| reading.unsure | Lesart unsicher [Prüfen] | Unsure reading [Check] |
| review.count | 7 Lesarten prüfen | Check 7 readings |
| trash.toast | Seite 4 liegt im Papierkorb. [Rückgängig] | Page 4 moved to trash. [Undo] |
| sync.error | Synchronisieren hat nicht geklappt. Deine Notizen sind auf diesem Gerät sicher. [Erneut versuchen] | Couldn't sync. Your notes are safe on this device. [Try again] |
| model.missing | Zum Lesen der Handschrift fehlt ein Modell (1,0 GB). [Modell laden] | Reading handwriting needs a model (1.0 GB). [Download model] |
| viewer | Nur ansehen. Lena Vogel hat dir Lesezugriff gegeben. [Eigene Kopie anlegen] | View only. Lena Vogel gave you view access. [Make your own copy] |
| purge.confirm | „Altklausuren“ endgültig löschen? 12 Seiten und 3 Fotos werden gelöscht. Das lässt sich nicht rückgängig machen. [Abbrechen] [Endgültig löschen] | Delete “Old exams” permanently? 12 pages and 3 photos will be deleted. This can't be undone. [Cancel] [Delete permanently] |
| card.reveal | Antwort zeigen; Nochmal, Schwer, Gut, Einfach | Show answer; Again, Hard, Good, Easy |

## 10. Accessibility (WCAG 2.2 AA; AAA where noted) [ds:a11y], [bh:ui-ux], [vl:keyboard]

- **Targets.** 48×48 dp on any coarse-pointer device (meets 2.5.5 AAA), 40 px on mouse-only devices (2.5.8 AA requires 24). Drag alternatives for 2.5.7 are listed in §5.
- **Zoom.** Chrome works at 200% zoom and at OS font scale 200%: bars stay icon-only, sheets scroll. Browser zoom is allowed; only the canvas sets `touch-action: none`.
- **Contrast.** The §8.8 gate blocks the build. `prefers-contrast: more` sets muted = text and border = border-strong. `forced-colors` maps to system colours.

**Keyboard map** (single letters work only while the page region has focus, WCAG 2.1.4; they can be turned off in Einstellungen › Barrierefreiheit)

| Context | Keys |
|---|---|
| Global | Ctrl+K or `/` search and commands; Ctrl+F (apps only; the web UI keeps browser find [vl:keyboard]); `?` shortcuts; Ctrl+, settings; Alt+← back; N start lecture; Ctrl+P export; Ctrl+S sync now; F6 cycles regions (bar, page, panel, toast) |
| Esc order | Close the topmost overlay → clear the selection → leave write mode (compact). Never navigates |
| Editor | 1–4 pens; E eraser; L lasso; I insert; V view; O contents; G page overview; M mark; T typed text; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y; Ctrl+C X V D; Del; arrows nudge the selection by 1 unit (Shift: 10); PgUp/PgDn, Home/End; Ctrl+= / − / 0 zoom (editor only); Space+drag pan; F11 hide bars |
| TeX view | Tab enters the block list (roving tabindex); ↑/↓ move between blocks; Enter opens the block; 1–3 pick a reading; E edit; M mark |
| Lists | ↑/↓, Home/End, Enter, typeahead |
| Review queue | 1–3 pick, Enter accept, R read again, E edit, J/K next/previous |
| Study | Space show answer, 1–4 rate, Ctrl+Z undo the last rating, Esc end |
| Photo crop | Tab to the next corner; arrows 1 px (Shift: 10); Enter save |
| Dialogs and sheets | Focus trapped; Esc cancels; Enter activates the focused button (Cancel is focused first in destructive dialogs) |
| Split divider | Focus, then ←/→ in 24 dp steps; Home/End go to 25% / 60% |

**Focus**
- The focus ring is 2 px `focus` with a 2 px offset in the surface or paper colour, ≥3:1 *(computed 4.75–7.59)*.
- Bars, sheets and toasts never cover the focused element: `scroll-padding` equals the bar heights (2.4.11).
- Overlays restore focus to their trigger. After a delete, focus moves to the neighbouring item. Toasts never take focus, and Ctrl+Z does the same as their Undo.
- Skip links: "Zur Seite springen" in the editor, "Zur Liste springen" in the library.

**Screen readers in reading mode.** The TeX view is the accessible version of the page:
- Semantic headings (h1 lecture, h2 and h3 sections), lists, tables with `th`, `pre > code` with the language named.
- Maths in KaTeX `htmlAndMathml` (TalkBack's MathML support is *unverified*; a "LaTeX vorlesen" fallback exists).
- Diagrams get text generated from their recognized structure, e.g. "Automat, 3 Zustände, Start q0, akzeptierend q2, Übergänge q0 a nach q1 …".
- Sketches get "Skizze" plus an optional description written by the student. Board photos get "Tafelfoto 10:42".
- Marks and unsure readings are part of the block's accessible name.
- The ink canvas is `role=img`, labelled "Handschrift, Seite 3 von 12", with a "Als Text lesen" link.
- Live regions: polite for saved, accepted, presence and queue counts; assertive only for data at risk.

**Colour-blind-safe ink set** (§8.6)
- Default presets ink/blue/red: ΔE ≥15.7 under every simulation on both papers *(computed)*.
- Swatches and presets always show their names, and the preset editor warns below ΔE 8.
- Marks and status never rely on colour: ★ ? ☐ are symbols, unsure readings get an underline plus text, status gets text plus an icon.

**Reduced motion** (§8.12): follows the system setting, with an in-app override (System / Reduziert).

**Handedness setting:** mirrors the selection-toolbar offset, the side of the phone-landscape rail, and the palm-rejection heuristics.

## 11. The beauty and practicality round (the owner's 9/10 gate)

**When it runs.**
- After any screen is built or changed, before its PR merges.
- The full matrix before every release.
- **The next feature starts only when the current screen passes**, as the owner asked.

**Rubric** (rater: the extended `schoenheitsbewerter` [schoen]; its budgets change from 8/14/18 to 8/12, `.claude/agents/schoenheitsbewerter.md:32-33`)
1. **"Ist zu viel auf dem Bildschirm?"** Answer Ja or Nein first, with the control count and the main reason. Ja fails the round and caps Minimalismus at 7.
2. **For every visible control, the owner's questions** as a table:
   - Verdient es den Dauerplatz (registry frequency)?
   - Lässt es sich vereinfachen oder mit einem anderen kombinieren?
   - Errät ein Neuling, was es tut?
   - Hat es den richtigen Platz (Daumen- und Stiftweg, Gruppe)?
   - Ist es nur mit den Fingern bedienbar?
   - Wird es zu viel, wenn Funktionen dazukommen?
   - Ist es übersichtlich?
   - Will ich das hier auf dem Screen haben?
3. **Scores 1–10:** Minimalismus, Gesamtwirkung (light and dark judged separately), Praktikabilität.
   - 10: nothing more can be removed.
   - 9: every check passes, at most one cosmetic finding.
   - 8: one check borderline, or 2–3 findings.
   - 7 or less: a check failed [research:ux].

**Objective checks that cap the scores** (computed by the extended `beauty-shots.mjs`; every metric is a ratchet and may never get worse)

| Check | Measure | Cap |
|---|---|---|
| Control budget | ≤8 compact, ≤12 medium and expanded (§4 counting rule) | Min ≤7 and "zu viel" = Ja |
| Frequency placement | No W or R action visible at rest; no duplicate visible routes | Min ≤7 |
| Page share | ≥80 / 88 / 90% | Min ≤7 |
| Targets | 48 dp on coarse pointers, 40 on fine; axe `target-size` | Prak ≤7 |
| Thumb reach (compact) | Every M-frequency control in the bottom 40%, outside the back-swipe zones | Prak ≤7 |
| Overflow, clipping, text below 12 px, console errors | `scrollWidth`, clipped labels, computed font size | Prak ≤6 |
| Contrast gate | §8.8 | Ges ≤7 |
| States captured | Every state from §7 present and not blank | Prak ≤7 |
| Steps | §6 flows run by Playwright with pen events (DevTools `pointerType: pen`) | Prak ≤7 |
| System consistency | ≤5 sizes, 3 weights, 1 accent, 1 icon set, ≤2 radii per surface, 0 raw values | Ges ≤8 |
| Motion | Durations on tokens only; nothing moves under reduced motion | Ges ≤8 |
| Layout shift | Neighbours keep `top/left` when Redo, a badge or a toast appears | Ges ≤8 |
| axe | No serious or critical findings | Prak ≤7 |
| Behaves audit | `bh:audit` ratchet counts never rise | Prak ≤8 |

**Screenshot matrix**

| Axis | Values |
|---|---|
| Widths | 360×800, 412×915 (compact); 915×412 (compact by height); 800×1280 touch (medium, convertible upright); 1280×800 touch; the owner's convertible landscape (resolution to fill in); 1920×1080 mouse |
| Screens and states (≈30) | **Library:** empty, full. **Course:** 4 tabs, plus their empty states. **Editor:** read, write, finger mode, preset sheet, insert sheet, ⋮ sheet, selection toolbar, Beides, TeX, contents open, viewer, presence, pending, unsure, data at risk. **Phone reader** with block sheet. **Search:** empty, results, no results. **Review queue:** item, empty. **Study:** front, back, done. **Photo crop.** **Export:** idle, busy, error. **Share sheet.** **Settings:** each section. **Pairing:** steps, error. **Trash.** **Storage full.** **Model missing** |
| Themes | Paigares Hell and Dunkel: every screen at every width (≈420 shots). The 17 other variants: library at 412, editor (write) at 800, Beides at 1920, plus the generated contrast report |

**Real-device checklist (each release)**
- **Ink latency** measured with a 240 fps camera (WALT cannot measure active pens [critic]): median ≤40 ms at 60 Hz and ≤25 ms at 120 Hz [research:ink]. Devices: the owner's convertible (CachyOS + niri), an Android tablet with S Pen, the phone.
- **Palm rejection:** one A4 page written with the palm resting produces zero stray marks. **Pen hardware:** eraser end, barrel button and hover work.
- **Finger-only device:** finger mode switches on by itself; the pen-mode notice appears once.
- **Convertible rotation:** rotating mid-lecture keeps the same controls, loses no stroke and keeps the anchor.
- **Offline:** 90 minutes in airplane mode, then sync: no loss, no noise.
- **Board photos in a lecture hall:** ≤4 taps; automatic corners correct on ≥80% of 20 photos.
- **Light conditions:** dim hall and daylight, dark paper and light paper.
- **Accessibility:** TalkBack reads the TeX view through; a keyboard-only desktop pass; OS font scale 200%; left-handed writing.
- **Collaboration:** two people on one course through the home server: presence shows, no dialogs, no lost ink.
- **Real students:** at each milestone, five students do the core tasks; targets are SEQ ≥6/7 per task and SUS ≥80 [research:ux].

**Skills, in order**

| Phase | Skills | Output |
|---|---|---|
| Before building a screen | `vl:page-patterns` (name the pattern) → `vl:surfaces` (overlays) → `bh:ui-ux` + `bh:active` / `bh:passive` / `bh:dialog` (behave keys and states) → `uic` (only for judgement calls, e.g. preset UI against Goodnotes and Notability) → `ds:ux-copy` + `unslop` (de and en strings) → `fd` plan check | Pattern name, state list, strings |
| Automated gate (CI) | Token lint (`ds:design-system` audit), contrast gate, axe-core, `bh:audit`, extended beauty-shots metrics, step-count flows | Caps above |
| Review | `schoen` (first question) → `uir` → `bh:review` (H1–H10) → `bh:walkthrough` (each core flow touched) → `bh:copy-check` (de, en) → `ds:a11y` → `vl:ux-audit` + `vl:anti-slop` | Findings ranked by severity |
| Fix | `uip` on the five changes with the best effect per effort, then rerun the automated gate | New screenshots |
| Release | Real-device checklist; `ds:user-research` plan and `ds:research-synthesis` for the student tests | Release note in `docs/reviews/` |

**Pass rule**
- Every screen × width in both house themes scores ≥9 on all three scores, the answer to "zu viel" is Nein, and every cap is clear.
- The other variants score ≥9 Gesamtwirkung and pass the gate.
- Each screen is rated twice in fresh contexts and the lower score counts; if the two differ by more than 2, it is rated a third time.
- Every run includes calibration screenshots rated 9 and 5, so scores stay comparable between rounds [research:ux], [critic].

**Three failed loops**
- The screen is **blocked**. No further UI work starts until the owner decides.
- The report to the owner contains screenshots, scores, the remaining findings and 2–3 options with their consequences: accept with the findings recorded, cut scope, or give direction.
- The decision is logged in `docs/reviews/<date>-<screen>.md` [critic decision 10].

## 12. Spikes that only a measurement can decide

| # | Question | Exit criterion | Fallback |
|---|---|---|---|
| S1 | Native camera plugin (CameraX) instead of the system camera intent | Board photo saved in ≤3 taps and ≤4 s from app open over 20 shots | Intent route (4 taps; wry opens the camera for `<input capture>` [research:extras]) |
| S2 | Does Atkinson Hyperlegible Next have `tnum`? | Feature present in GSUB (fontTools at build time) | Fixed-width counter boxes |
| S3 | False triggers of two-finger-tap undo from palms | <1 per 90-minute lecture on the owner's devices | Off by default; the Undo button remains |
| S4 | Hold-to-snap thresholds | <1 false snap per page (a slow "d" must not become a line [research:competitors]) | Snap only inside template regions |
| S5 | Scratch-out erase | <1 false erase per lecture | Off by default |
| S6 | Linux pen data through the GTK helper ([critic decision 1]; WebKitGTK reports the pen as a mouse with force 0) | Pressure and eraser end reach JS with ≤1 frame of added latency | Chromium `--app` with a per-launch secret. The UI already works without pressure (constant width) and without the eraser end (Radierer button) |
| S7 | S Pen side button and automatic switch to write mode on Android (the button arrives as a left click [critic]) | The native helper flags barrel presses; `pointerType: pen` triggers the switch | Explicit "Schreiben" toggle only |
| S8 | Margin-symbol marks ($P recognizer, New BSD) | ≥95% on the owner's ★ ! ? ☐ | Marks only through the block sheet and the selection toolbar |
| S9 | Default paper tone in lecture halls | Owner's glare test over 2 lectures | Make "Hell" the default |

**Process note.** One failed shell command in this session created an empty file, `/tmp/claude-0/s/148651424614/scratchpad/rec.md` (0 bytes). Nothing else was written.
