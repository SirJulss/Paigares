# Review of the drafts: product and UX

Cross-check of the four drafts from the product and UX side, written on 2026-12-13 before the plan was integrated. The critique came back as JSON; this file renders it as Markdown. The wording of every requirement, gap, problem, fix and finding is unchanged; only headings, the table and the counts were added.

The critique numbers the drafts: Doc 1 is the product specification ([product-spec.md](../product-spec.md)), Doc 2 the architecture ([architecture.md](../architecture.md)), Doc 3 the interface and design system ([ux-design-system.md](../ux-design-system.md)) and Doc 4 the build process ([process.md](../process.md)). Issue ids start with P.

The plan ([docs/plan.md](../../plan.md)) resolved these findings. Where this review and the plan differ, the plan wins.

## Requirement coverage

36 requirements: 10 covered, 25 partial, 1 missing.

| # | Requirement | Verdict | Gap |
|---|---|---|---|
| 1 | R1 Rebuild from scratch with a concrete plan that settles up front how the app should be and what it should do (request) | partial | Each document is a plan, and together they contradict each other. There are two milestone plans (Doc 2 §16 M0–M5, Doc 4 §1 M0–M8), spike and ADR numbers collide, crate names differ, and v1 scope tiers differ (P01, P04). |
| 2 | R2 Use the downloaded skills again and again, above all for the UI (request) | partial | Doc 3 §11 and Doc 4 §6 map skills to steps, but no artefact proves a skill ran for a screen. copy-check and the behave audit are described as CI tools, which they are not. Skill hard rules (destructive confirmation, canvas pattern, 3 weights, target sizes) are contradicted without a signed .ux-profile.md (P25, P26). |
| 3 | R3 Plan the architecture from the start (request) | covered | Doc 2 is thorough. Remaining gaps: undo across pages (P23), no outbox for strokes written in the browser (P17), private data stored in shared docs (P07), and naming collisions with Doc 4 (P01). |
| 4 | R4 Research how to make an app everyone wants for this purpose (request) | partial | The competitor and UX research is used well. Students are first asked in M0 (5 interviews), then tested at M3/M8. The classmate persona who does not know LaTeX meets 'TeX' jargon and typed-LaTeX correction on pen-less laptops until MathLive arrives in v1.1 (P09). |
| 5 | R5 Beauty/practicality rounds that only move on at 9/10 (request) | partial | Doc 3 blocks the merge; Doc 4 blocks only at milestone ends; Doc 2 runs the rounds in its last phase. Thresholds differ (≤3 vs ≤5 type sizes, 32 vs 40 px mouse targets), and Doc 4's rater leaves out two of the owner's own questions (P02, P25, P26). |
| 6 | R6 Keep thinking about performance (request) | partial | Doc 4 §2 gates 16 budgets. None covers the phone reader, card review start, R1 ink latency and battery while local reading runs, or board photo end to end. Search and export numbers conflict across Docs 1, 2 and 4 (P27). |
| 7 | R7 Hunt and fix bugs continuously (request) | covered | Doc 4 §3–4 has a weekly hunt with a failing test written first, monthly failure injection, and fuzz, property and mutation suites. Only the new private-data invariant is missing (P07). |
| 8 | R8 Minimal (request) | partial | Doc 1's tablet bar reaches 14–17 focusable targets. Doc 3 shows weekly and rare actions at rest, its compact ⋮ sheet holds about 26 entries and its photo screen 11–12 controls. M7 is overloaded (P06, P11, P12). |
| 9 | R9 One consistent, beautiful design (request) | partial | Doc 3's design system is strong. But the documents disagree on the UI font (Inter vs Atkinson), on 7 vs 8 inks, on preview vs PDF fonts, and on copy style (middle dots) (P24, P30, P34). |
| 10 | R10 Consider everything that happens in a lecture and add what is useful (request) | covered | Doc 1 §5 has a catalogue with tiers, and every type has a floor of 'sketch with labels read'. Tier conflicts remain (P04). |
| 11 | R11 Example: flowchart | partial | Doc 1 §5.4 gives a full flow (0 taps, plus 1 per fix). Doc 3 adds a template mode. Arrow-end taps on phones are below 48 dp, and the step count leaves out switching to the typeset view (P13, P32). |
| 12 | R12 Example: UML class diagram | partial | Doc 1 §5.5 takes 0–2 taps, with tapping an edge end to cycle its arrowhead; '+ → UML class' is agreed across documents. The phone tap-target problem applies here too (P13). |
| 13 | R13 Example: function graph in maths | partial | 'Plot exactly' is v1 in Docs 1/4 but v1.x in Docs 2/3. Hatching an area triggers scribble-erase. No converter from LaTeX to pgfplots/SVG expressions is specified (P04, P14, P33). |
| 14 | R14 Example: code snippet | covered | There is a handwritten path (language chip, indentation from where lines start) and a typed path (CodeMirror). The parser (tree-sitter vs Lezer) and the pseudocode package still conflict (P33). |
| 15 | R15 More organisation (request) | partial | Doc 1's model (semester derived from dates, courses, sessions, Now card, sheets, 3 marks, outline, Study tab) is simpler than competitors and fits a semester. Doc 3 has no sheets and no Now card, Doc 4 schedules no learned lecture times, and Doc 2 brings folders and semester nodes back (P05, P06, P31). |
| 16 | R16 Question every control: simplify, combine, intuitive, right place, fingers only, not too much, compact, clear, good position (request) | partial | The registry and the rubric implement this. Concrete leftovers: the badge on Ansicht doubles as a button, there are 4 rating buttons, and Filter and Teilen sit at rest (P11, P12, P43). |
| 17 | R17 Common themes such as Catppuccin and Gruvbox (request) | covered | 19 variants in 8 families with a blocking contrast gate. Minor: highlighter tints on lighter dark papers, and Gruvbox sub-options that add palettes nobody checks (P35). |
| 18 | R18 The home server can do everything, all through the web (request, mode a) | partial | The editable web UI, server reading and the LaTeX container exist. But strokes written in the browser are lost when the WebSocket drops, the offline web app is v1.1, and WireGuard-only setups cannot log in (P17, P18). |
| 19 | R19 Or local AI on each device while the server only syncs (request, mode b) | partial | The modes are one config setting with synced readings. The documents disagree on the mode (b) web default (view vs edit) and on the Android runtime, and Doc 4 has no M0 spike for phone AI (P01, P16). |
| 20 | R20 Think through coherently how to make this app perfect (request) | partial | Each document is coherent on its own; the set is not (P01, P04, P09). |
| 21 | R21 New repository, the old one stays as it is (answer) | missing | Doc 4 §8 renames SirJulss/Paigares to Paigares-0.3 and reuses its name for the new repository (P03). |
| 22 | R22 German and English UI from the start (answer) | partial | Paraglide de/en with key parity from M1. But there are two conflicting glossaries, and a glossary check is assigned to copy-check, which cannot do it (P09). |
| 23 | R23 v1 extra: several people work on one document through the home server, or at least it is designed in (answer) | partial | Accounts, roles, presence and undo per person appear in all documents. But marks, card acceptance and student IDs sit in shared docs; presence and invite rules differ; the People and 'Shared with me' screens are missing; and the group exercise sheet, the actual group task, is not designed (P07, P19, P20). |
| 24 | R24 v1 extra: photograph the blackboard (answer) | partial | Capture, corners, 3 filters and placement by time are specified. It arrives in week 4–6 of the semester (M5), the ink-view card covers writing, encodings differ, transparent mode is invisible on dark paper, and the OCR tier conflicts (P06, P21). |
| 25 | R25 v1 extra: flashcards (answer) | partial | FSRS, append-only reviews and suggestions from definitions and theorems are in place. Open: 2 vs 4 rating buttons, no inbox in the UX doc, acceptance state shared with the whole group, and v1.1 items built in M6 (P07, P08). |
| 26 | R26 No audio in v1; keep each stroke's start and end time (answer) | covered | Stroke v1 stores t0, duration and a time delta per point, and the item kind 'audio' is reserved (Doc 2 §4.3–4.4). |
| 27 | R27 Phone mainly for reading (answer) | partial | The phone opens in the typeset view with search, cards, photo and block fixes. But its home pushes 'Take notes' (Doc 1) or a permanent photo button (Doc 3), the reader leaves out slides, and no budget gates reading speed (P10, P27, P42). |
| 28 | R28 Works without the home server, offline first (answer) | covered | Every app keeps a full replica and writes offline. The copy must say that phone photos reach the convertible only through the server (P21). |
| 29 | R29 Linux, Windows, macOS, Android phone and tablet; no iOS app; iPad through the web (answer) | covered | Tauri 2 on four platforms plus the web. macOS is mouse-only, and Android tablets are 'best effort' unless an R3 is borrowed. Only Doc 2 has an iPad pen spike (S11). |
| 30 | R30 Devices reach the server through Tailscale/WireGuard (answer) | partial | The tailscale serve design with identity headers is sound. Web login over WireGuard alone fails on the Secure cookie, and J5 hides the Tailscale onboarding steps for classmates (P18, P37). |
| 31 | R31 Tauri 2 (answer) | covered | Tauri 2.13.1, with the app crate kept under 1,000 lines so a later move to Tauri 3/CEF stays cheap. |
| 32 | R32 Writes on a Linux convertible (CachyOS + niri; maybe Fedora GNOME/KDE) (answer) | partial | The GTK pen helper spike covers all three desktops. Missing: rotation, the barrel button triggering menus, palm rejection across the whole app including the TeX pane, a pen path for corrections without an on-screen keyboard, and panning with the other hand (P15, P38). |
| 33 | R33 Everything matters for CS: formulas, tables, diagrams, running text, lists (answer) | covered | v1 covers text, maths, environments, tables, truth tables, matrices, node-link diagrams, plots, code and pseudocode; everything else works as a sketch with its labels read. |
| 34 | R34 Recognition preferably local in the app, with an optional server mode (answer) | partial | 'Automatisch' prefers this device when models exist. The first-run download prompt conflicts between Doc 1 and Doc 3, and no budget covers latency and battery while the device reads during lectures (P27, P28). |
| 35 | R35 Licences: MIT app, permissive bundled dependencies, no weights trained on non-commercial data bundled (fixed scope) | partial | A CI licence gate exists. But the allowlist was widened without the owner (CC0, Unicode-3.0, SQLite public domain), the Uni-MuMER mirror rule differs between documents, and the PDF font licence (GUST) is open (P29, P24). |
| 36 | R36 Usable with a pen and with fingers only (fixed UX demand) | partial | Every gesture has a visible alternative. Diagram corrections on phones miss the 48 dp targets, and corrections without a keyboard need the pen pad (P13, P15). |

## Issues

43 issues. Each has an id, a severity, the documents it concerns, the problem and the proposed fix.

- **Blocker** (4): P01, P02, P03, P04
- **Major** (25): P05, P06, P07, P08, P09, P10, P11, P12, P13, P14, P15, P16, P17, P18, P19, P20, P21, P22, P23, P24, P25, P26, P27, P28, P29
- **Minor** (14): P30, P31, P32, P33, P34, P35, P36, P37, P38, P39, P40, P41, P42, P43

### P01 (blocker)

**Documents:** Doc 2 §2–3, §14, §16; Doc 3 §12; Doc 4 §1, M0 spikes, ADR table; Doc 1 §2.3

**Problem**

The four documents are four plans, not one. (1) Milestones: Doc 2 §16 has M0–M5 (sync after recognition, beauty rounds last); Doc 4 §1 has M0–M8 (sync before recognition). (2) Spike IDs collide: S5 is the PDF engine in Docs 2/4 but scratch-out erase in Doc 3; S6 is models (Doc 2), tailnet (Doc 4) and Linux pen (Doc 3); S3 is Loro (Docs 2/4) and two-finger undo (Doc 3). Doc 4 has no M0 spike for Android IPC, phone AI, llama on Android or iPad (Doc 2 S4/S7/S10/S11). (3) ADR numbers collide: in Doc 2, 0004 is the stroke format (33 ADRs); in Doc 4, 0004 is recognition (13 ADRs). (4) Crate names differ: geom/doc/store/testkit (Doc 2) vs layout/api (Doc 4); the codec lives in ink (Doc 2) or model (Doc 4). (5) The same decision has different gates. Default reader: '≤0.5 pt worse and faster' (Doc 1), 'beats or equals' (Doc 2), 'CER ≤+0.5, formula EM ≥−3, p50 ≤2 s' (Doc 4). Uni-MuMER: optional if a permissive path comes within 5 pt (Doc 2) vs offered only if it adds ≥5 pt (Doc 4). Confidence: ≥90 % of wrong readings flagged at ≤20 % false flags (Doc 1) vs precision ≥0.5, recall ≥0.8 (Doc 2). Phone memory: 350 / 150 / 60 MB. Codec: 10-bit pressure and 0.5 ms dt (Doc 2) vs 8-bit and 1 ms (Doc 4 S3). Android runtime: llama-server from nativeLibraryDir (Doc 2) vs llama-cpp-2 in an ':ai' process (Doc 4).

**Fix**

Before M0 starts, write docs/decisions.md as the single register; every document cites it. Decide: (1) Doc 4 §1 is the only milestone plan; delete Doc 2 §16. (2) Spikes get stable ids SP-01…SP-13 (Doc 2's S1–S11 plus Doc 4's golden-set S4 and tailnet S6). Doc 3's S1–S9 become tuning studies UX-01…UX-09 that run inside M1/M4/M5. (3) Keep Doc 2's 33 ADR numbers and map Doc 4's table onto them. (4) Use Doc 2's crate set (geom, doc, store; codec in ink) and drop layout/api. (5) Codec = Doc 2 §4.3. Reader gate = CER ≤+0.5 pt, formula exact match ≥−1 pt (same as budget row 10), p50 ≤2 s on R7. Uni-MuMER is an opt-in only if it adds ≥5 pt exact match on the owner's set. Confidence = recall ≥0.9 on wrong blocks at ≤20 % false flags, which measures the errors a student actually misses. Memory = app + renderer PSS ≤350 MB on R4. Android runtime = SP-10 (llama-server from nativeLibraryDir), with llama-cpp-2 in ':ai' as the fallback.

### P02 (blocker)

**Documents:** Doc 4 §5 'When', E3; Doc 2 §16 M5, §13 Release row; Doc 3 §11; Doc 1 §2.2

**Problem**

The owner wants rounds that 'erst bei 9/10 weiter machen'. Doc 4 gives UI PRs only a 'non-blocking mini round with one rater' and blocks at milestone ends, so work builds on sub-9 screens for 3–4 weeks. Doc 2 puts 'beauty and practicality rounds to 9/10 on every screen' in its last phase. Doc 3 blocks before merge, but after three failed loops it stops all UI work, while Doc 4 stops only screens that depend on the failing one. Doc 1's definition of done demands ≥9 'at every size and in every theme': 19 themes × 7 widths × ~30 states is about 4,000 shots per round, and Docs 3/4 use a smaller matrix.

**Fix**

One rule in Doc 4 §5 that every document cites. A PR that adds or changes a screen merges only after a full round: two raters in fresh contexts, the lower score counts, house light and dark at 412×915, 800×1280, 1280×800 and R1's native resolution, all objective caps clear, ≥9/9/9 and 'zu viel = Nein'. Milestone ends re-rate Doc 3's full matrix as a regression check. Other themes must pass on home and writing only (replace Doc 1 §2.2's wording). Independent screens may proceed in parallel. A screen that fails three loops blocks itself and the screens built on it; the owner decides within 48 h, and the decision is logged in docs/reviews/. Delete Doc 2's M5 'rounds' line.

### P03 (blocker)

**Documents:** Doc 4 §8 owner steps 1–4 and 'What the rename and the new repo change'

**Problem**

The owner answered 'Neues Repo', with the old repository staying as it is. Doc 4 renames SirJulss/Paigares to Paigares-0.3 and then creates a new SirJulss/Paigares. This breaks the redirects to 0.3, moves 0.3's image to ghcr.io/sirjulss/paigares-0.3 (apps.yml:171), and forces every 0.3 clone to be re-pointed, /home/user/kladde included. GitHub repository names are case-insensitive, so the name cannot be reused without that rename.

**Fix**

Leave SirJulss/Paigares untouched. The owner creates a new public, empty repository under a new name, proposed: SirJulss/paigares-next, with the image ghcr.io/sirjulss/paigares-next. The app ids io.github.sirjulss.paigares(.dev) stay as in Doc 4 §7. Delete owner steps 1–3. The swap (old → Paigares-0.3, new → Paigares) becomes an optional owner decision after 1.0, with Doc 4's redirect caveats.

### P04 (blocker)

**Documents:** Doc 1 §2.1; Doc 2 §4.8, §6.6, §16; Doc 3 §6, §7, §9; Doc 4 'Not in 1.0', M3–M6

**Problem**

v1 scope differs by document, so agents will build different products:

- Plot exactly: v1 (Docs 1, 4 M4) vs v1.x (Docs 2, 3).
- Anki: v1.1 (Doc 1) vs v1 (Doc 2 M5, Doc 4 M6 TSV).
- Markdown/Mermaid: v1.1 (Doc 1) vs v1 (Doc 2 M5; Doc 4 M4 exit 'Mermaid parses').
- Study sheet: v1.1 vs v1 (Doc 4 M6).
- Image occlusion: v1.1 vs v1 (Doc 4 M6).
- Photo OCR: v1.1 (Docs 1, 2) vs v1 (Doc 4 M5).
- Slide import with writing space: v1 (Doc 1) vs 'Not in 1.0' (Doc 4).
- Tutorials: v1 (Doc 1) vs v1.x (Doc 3).
- Live strokes: v1.1 (Doc 1) vs v1 ('their ink streams in', Doc 3).
- Exercise sheets: v1 (Docs 1, 2, 4) vs absent (Doc 3).
- Page history UI: v1 (Doc 1) vs absent (Doc 3) vs M5 (Doc 4).

**Fix**

An owner-signed table in docs/decisions.md, using Doc 1's test 'needed in the first weeks of a semester':

- v1: Plot exactly (the owner's example; a fixed function set in Rust, about 1 week in M4).
- v1: slide import with writing space below as the only default, with no chooser (add rect to page.meta.bg in Doc 2).
- v1: tutorials (just a session kind) and sheets with hand-in (P05).
- v1: page history as page ⋯ → 'Versionen', restoring as a new version.
- v1.1: Anki, Markdown/Mermaid, study sheet, image occlusion, photo OCR and live strokes.

Remove the v1.1 items from Doc 4's M4–M6 exits and from Doc 2 §16.

### P05 (major)

**Documents:** Doc 3 §2 IA, screen inventory, §4 registry, §6, §9; Doc 1 §4.3, J3; Doc 4 M5

**Problem**

Exercise sheets have a spec (Doc 1 §4.3), data (Doc 2 section kind 'sheet') and a milestone (Doc 4 M5), but no UX. Doc 3 has no sheet screen, no due date, no 'Abgeben' action, no hand-in sheet and no glossary entry; its course tabs are Vorlesungen, Markiert, Karten and Zu prüfen. research:lecture calls sheets 'the second flagship' that brings students back every week. Doc 1 J3's '1 tap' to create a sheet assumes dragging a file on a desktop; on a tablet it takes + → PDF → pick file → create, i.e. 3 taps plus the file pick.

**Fix**

Add to Doc 3:

- The course page gets 3 tabs: 'Mitschriften' (lectures and tutorials by date), 'Blätter' (due first: 'Blatt 5, fällig Do 10:00') and 'Lernen' (Zu prüfen, Markiert, Karten, Gliederung).
- A sheet is the editor plus a sheet header: number, due chip, group, and 'Abgeben' as the primary action.
- The hand-in sheet offers Reinschrift or Handschrift, the file name Blatt05_Mueller_Schmidt.pdf and the group. If readings are unchecked, it offers 'Erst prüfen' or 'Als Handschrift abgeben'.
- Registry: sheet.create (from a PDF drop or + → PDF) and sheet.handin (sheet header only).
- Step targets: create 1 after a drop, or 3 plus the file pick; hand in 2 plus the system dialog. Add both to the beauty matrix.

### P06 (major)

**Documents:** Doc 4 §1 M1–M7; Doc 1 J1, §4.2; Doc 2 §16

**Problem**

The plan misses the owner's first semester with the app, the summer semester starting mid-April 2027:

- The board photo (an owner-chosen v1 extra) and exercise sheets ('Sheet 1 is due in week 2', Doc 1) land in M5 (05-03 → 05-23), weeks 4–6 of lectures.
- Learned lecture times and the Now card, the main journey J1, are in no Doc 4 milestone.
- M1 builds and beauty-rates a 'notebook' home with 'New notebook', which M2 replaces with courses; Doc 3 bans the word Notebook.
- M7 packs collaboration, 13 theme variants, Android on-device AI and the accessibility pass into 3 weeks.

**Fix**

Reorder Doc 4:

1. M1 home = a course list with 'Kurs anlegen' (one implicit lecture). No notebook concept.
2. M2 adds learned lecture times, the Now card and all 19 theme variants. The resolver and contrast gate are automatic, and the beauty gate applies on home and writing.
3. Swap M4 and M5: lecture material (board photo, slides, sheets with hand-in, marks, outline, search) runs 04-05 → 04-25, and CS diagrams 04-26 → 05-23. Until then diagrams work as sketches with their labels read (Doc 1 §5.1).
4. M7 = collaboration, accessibility and Android on-device reading, decided by SP-07 in M0.
5. Add one buffer week before M8 for blocked screens.

### P07 (major)

**Documents:** Doc 2 §4.2 PAGE.marks, NOTEBOOK.cards, structure.sheet.group; Doc 1 §4.3, §4.4, §7.3; Doc 4 §3.2

**Problem**

Data meant to be private sits in shared documents:

1. Doc 1 makes marks private ('? unclear' shows what someone did not understand). Doc 2 stores them in the shared PAGE doc and only hides others' marks 'behind a filter', so every member can read them.
2. Card state (suggested/active/suspended) lives in the shared NOTEBOOK doc, so one member's 'Accept all' or 'Skip' decides for the whole group. Doc 1's 'Hide card for me' has no field.
3. Group members' student IDs (sheet.group [{name, student_id}], and Doc 1's shared submission header) are visible to everyone in the course. That is personal data under the GDPR.

**Fix**

Doc 2:

- PRIVATE gets marks: Map MarkId → {page, anchor, kind, done, at}. Marks derived from margin symbols count only for the stroke's author.
- PRIVATE gets cards_state: Map CardId → {state, hidden, enrolled_at}.
- PRIVATE gets profile {name, student_id}.
- Shared NOTEBOOK.cards keeps the card content and 'suggested'.
- Shared sheets store member user ids. IDs of members without an account live in the submitter's PRIVATE doc.

Add invariant I15: no PRIVATE-only field appears in a shared doc, checked by property tests over all operations.

### P08 (major)

**Documents:** Doc 1 §7.2, §8.2; Doc 3 §2 Karteikarten, §4 card.rate, §8.13 RatingBar, §9; Doc 2 §4.2 cards; Doc 4 M6

**Problem**

Rating uses 2 buttons, 'Nochmal/Gewusst' (Doc 1), or 4, 'Nochmal, Schwer, Gut, Einfach' (Doc 3, Doc 4 M6). Doc 3 has no suggestion inbox, although '6 new cards from VL 9, Accept all' is Doc 1's core flow. Doc 2's cards.source lacks the ★-formula cloze, and front and back are stored as strings, so 'a corrected reading updates the card' (Doc 1) cannot happen. A course whose cards arrive mid-semester gets one inbox per past session, e.g. 18.

**Fix**

Decide 2 buttons, 'Nochmal / Gewusst' (Again / Got it), on keys 1 and 2, mapped to FSRS grades 1 and 3. Reason: one decision fewer per card on the phone, and FSRS accepts any subset of grades. Usability test 1 checks the choice (Doc 1 §2.4). Doc 3: one inbox per course on the Lernen tab plus one home row, e.g. '142 Vorschläge aus 18 Vorlesungen' with 'Alle übernehmen' and 'Einzeln ansehen'. Doc 2: add the source star_formula. Cards made from a block render front and back from their anchor at display time; strings are stored only for the user's own edits.

### P09 (major)

**Documents:** Doc 1 §8.1–8.2; Doc 3 §9; Doc 2 §3 packages/ui; Doc 4 M3

**Problem**

Two glossaries disagree on words that appear on every screen:

- View switch: 'Handschrift · Nebeneinander · Reinschrift' (Doc 1) vs 'Tinte / Beides / TeX' (Doc 3).
- Redo: 'Wiederholen' (Doc 1) vs 'Wiederherstellen' (Doc 3). Doc 3 also uses 'Wiederherstellen' for restoring from the trash, so one word names two actions.
- '+': 'Einfügen' (Doc 1) vs 'Hinzufügen' (Doc 3, which keeps 'Einfügen' for paste).
- Roles: 'Darf' vs 'Kann bearbeiten'. Marks: 'Zu erledigen' vs 'To-do'. Pen: 'Kugelschreiber' vs 'Kuli'.
- Type chip: 'Art' vs 'Lesen als' vs 'Treat as' (Doc 4).
- 'Fach' allowed (Doc 1) vs banned (Doc 3). Home action: 'Mitschreiben' vs 'Vorlesung starten'.

Doc 1 says copy-check enforces the glossary in CI. copy-check only finds stutter (a word 3+ times within 4 lines) and is an agent command (ui-ux-behaves commands/copy-check.md).

**Fix**

One glossary, with Doc 3 §9 as the base:

- Views: de 'Handschrift / Beides / Reinschrift', en 'Ink / Split / Typeset'. These are plain words for a classmate who does not know LaTeX, and 'Beides' stays accurate on medium widths, where the TeX pane is a bottom sheet.
- Redo 'Wiederholen'; restore 'Wiederherstellen'.
- '+' = 'Hinzufügen / Insert'; 'Einfügen' means paste only.
- 'Kann bearbeiten / Kann ansehen'; 'Zu erledigen'; 'Kugelschreiber'.
- Type chip 'Lesen als / Read as'; 'Fach' only as the profile label; home action as in P10.

Enforce it with i18n/glossary.json (term → banned alternatives per locale) and a small CI script over messages/{de,en}.json. copy-check stays a step in each screen's review.

### P10 (major)

**Documents:** Doc 1 §3.3 home, J1; Doc 3 §2 primary action per width, §3 phone wireframes; Doc 4 M2 'Phone'

**Problem**

The phone is meant mainly for reading, yet there are three phone designs. Doc 1 docks a Now card with 'Take notes' and 'Photo', and writing is the phone's minor job. Doc 3 makes 'Tafel fotografieren' the compact primary all day, also in the evening when the phone is used for reading and cards. Doc 4 M2's reader has 'no toolbar until Write', Doc 3's reader has a labelled bottom bar of 5, and Doc 1's a top bar of 3.

**Fix**

One time-aware 'Jetzt' card docked at the bottom on compact:

- During a lecture slot (−15 min … end +15 min): primary 'Tafel fotografieren', secondary 'Öffnen', which opens today's lecture in Reinschrift.
- Otherwise: 'Weiterlesen' (last position) and, when cards are due, 'Karten lernen (23)'.
- Labels change; the position never does.

Medium/expanded: 'Mitschreiben' during a slot, 'Weiterschreiben' otherwise. The reader uses Doc 3's bar (Schreiben, Inhalt, Suchen, Foto, Mehr), with registry frequency set per device class (search is L on phones). Step targets: photo 4 taps (3 with CameraX), today's lecture 1, cards 1.

### P11 (major)

**Documents:** Doc 1 §3.3; Doc 3 §4 counting rule; Doc 2 §13 action-registry budget; Doc 4 §5

**Problem**

Doc 1's tablet/desktop bar (‹ + title, pens 1–4, eraser, lasso, undo, +, a 3-segment view switch, search, ⋯) has 14 focusable targets. Doc 1 then exempts Redo, the sync icon, presence initials and the check count from the limit, so the bar can reach 17 and the phone ink view 11 against a budget of 8. Doc 3 counts every focusable element and includes Redo in the maximum. The CI check 'visible controls ≤ 8/12/12' in Docs 2/4 cannot be built while the counting rule differs.

**Fix**

Adopt Doc 3's rule everywhere:

- Every focusable element visible at rest counts.
- A segmented control counts once per segment.
- A reserved slot counts once toward the maximum.
- Redo, the sync dot and the presence chip count whenever they are shown.

The tablet/desktop bar becomes Doc 3's 11 controls plus the reserved Redo slot: search moves to ⋮ and Ctrl+K, and the view switch becomes one 'Ansicht' menu button. The phone ink view becomes Doc 3's write mode (7 at most). Delete Doc 1's 'not counted' sentence.

### P12 (major)

**Documents:** Doc 3 §2 Bibliothek/Kurs/Tafelfoto, §4 registry (lib.filter, lib.search, find.open, share.open, chrome.hide), ⋮ order; Doc 1 §3.3 home

**Problem**

Doc 3 breaks its own P3 ('no weekly or rare action at rest'):

- lib.filter (W) and lib.search (W) sit in the library bar, find.open (W) in the compact read bar, and share.open (R) 'also in the course header'.
- The compact ⋮ in write mode holds about 26 entries: status, Suchen, Exportieren, Kurs teilen, a zoom row of 4, Leisten ausblenden, finger writing, two settings items, Lasso, 8 templates and 5 media items.
- The board-photo screen on a phone shows 11–12 controls: 4 handles, 3 filter segments, the background toggle, destination, Speichern, Noch ein Foto and close.
- Doc 1's phone home shows 9: search, Take notes, Photo, 4 status rows, New course and ⋯.

**Fix**

- Library: drop Filter, since the semester is derived; put 'Frühere Semester' in ⋮. Search stays, because the List pattern requires it, with frequency L on that screen.
- Course header: move Teilen into ⋮.
- Compact ⋮ in write mode = Lasso, Hinzufügen…, Zoom, Mehr… (4 entries). Everything else goes to the read-mode ⋮, grouped by scope.
- Board-photo screen by default: a preview with automatic corners, the chips 'Filter: Tafel' and 'In VL 9', Speichern, Noch ein Foto and close (6). The handles appear after 'Ecken anpassen'.
- Home: merge the Check, Cards, To-do and Sheet rows into one 'Heute' row with up to 3 counts.
- Remove 'Leisten ausblenden' and its four-finger tap from v1: the page already fills ≥88–92 % of the screen, and four fingers collide with palm contacts.

### P13 (major)

**Documents:** Doc 1 §5.4–5.6 fix steps, §3.3 targets; Doc 3 §6 'Insert UML class', block sheet

**Problem**

Diagrams are corrected by tapping an arrow end, a shape or an edge in the typeset SVG. On a 360 dp phone a 6-node flowchart is about 330 dp wide, so arrowheads and edge ends sit 10–30 dp apart. That is below the 48 dp target both documents require and too small for a finger. The phone's 'small corrections' job and finger-only use therefore fail for two of the owner's four examples.

**Fix**

Tapping a diagram opens 'Diagramm prüfen': a full-screen sheet on compact, a popover on medium/expanded. It renders the graph at ≥1.5× with a 48 dp hit area per node, edge end and label. When two hit areas lie within 24 dp of the tap, a chooser lists them ('Pfeil q0 → q1, Ende bei q1'). Keyboard: Tab moves through the elements and Space cycles arrowheads. Step target: 2 + 1 per edit. Add the sheet to the beauty matrix.

### P14 (major)

**Documents:** Doc 1 §2.1 Writing, §5.6 step 2; Doc 2 §10 gestures; Doc 3 §5, §12 S3–S5, S8; Doc 4 M1, M4

**Problem**

Scribble-to-erase is on by default, but the owner's function-graph flow (Doc 1 §5.6) says to hatch an area over the curve. That is a scribble over existing ink, so it erases the curve. Only Doc 3 exempts function-graph regions, and such a region exists only after the geometry pass has found the axes. Shading in Venn diagrams and filled automaton nodes run into the same rule. Two-finger undo and margin marks also ship 'on' while their false-trigger studies (Doc 3 S3, S8) are in no milestone exit; snapping has one test case (Doc 4 M4) but no rate limit. Snapping also needs a fixed 10 mm of ink, although writing size varies; this is Samsung's slow-'d' complaint (research:competitors §1.3).

**Fix**

Scribble-erase fires only when all of these hold: the stroke reverses direction ≥4 times within 1.5 s; ≥60 % of its length lies over the boxes of existing ink; it is outside every diagram or plot block and ≥2 S from detected axes; and the tool is neither highlighter nor pencil. The Undo chip always appears. Snapping needs max(10 mm, 3 S) of ink. Each gesture's study becomes a milestone exit:

- two-finger undo: <1 false trigger per 90 min (M1);
- snap: <1 false snap per page and 0 on a corpus of slow d, l and 1 (M1);
- scribble: 0 false erases on the owner's hatching and shading corpus (M4);
- margin marks: ≥95 % recognised (M5).

A gesture that fails ships switched off, with its button.

### P15 (major)

**Documents:** Doc 3 §3 Input table; Doc 2 §10 Linux helper and palm rule; Doc 4 S1 exit; Doc 1 §6.4

**Problem**

The owner's convertible has six unhandled cases:

1. Palm rejection covers only the canvas. In landscape 'Beides' the TeX pane sits right of the ink, under a right-hander's palm, so the palm scrolls it or opens a block popover mid-writing, which breaks Doc 3's P5.
2. Doc 3 says a rotation during a stroke is 'applied at pen-up'. That cannot work: the compositor resizes the window at once, and later samples arrive in a new coordinate frame. S1 tests scales 1–2 but no rotated outputs.
3. WebKitGTK delivers barrel presses as mouse button 2 or 3 (unverified per pen), and Doc 3 binds right-click to the context menu.
4. niri ships no on-screen keyboard (unverified), and Doc 3's review queue corrects by typing, without Doc 1's pen pad.
5. 'Touch ignored while the pen hovers' (Docs 2–4) also blocks panning with the other hand, the pen-writes, touch-manipulates model (research:competitors §1.4).
6. Whether WebKitGTK reports touch width/height is unverified, so the 35 px palm rule may never fire.

**Fix**

- Reject palms across the whole app (canvas, TeX pane, bars) while the pen is in proximity and for 500 ms after. Accept touches only on the non-writing-hand side, more than 60 mm from the pen tip (starting value, tune in the spike).
- On a resize or rotation during a stroke, commit the stroke at the last sample before the resize and drop samples until pen-up.
- Call preventDefault on contextmenu and auxclick while the helper reports the pen.
- Put Doc 1's pen rewrite pad on every correction surface.
- Extend SP-01's exit criteria: 4 output rotations × niri/GNOME/KDE with ≤1 px error; the barrel button never opens a menu; touch width/height are present, else fall back to proximity-only rejection; helper p95 ≤4 ms while llama-server runs a job.

### P16 (major)

**Documents:** Doc 1 §3.2, §9; Doc 2 §7 [web] mode; Doc 4 M2 'Web UI'

**Problem**

Doc 1 makes the mode (b) web UI read-only by default ('Edit when server reading is on, View when it is off'). This matches the fixed scope, which lists 'an editable web UI' under mode (a). Doc 2's config defaults web mode to edit in both modes, and Doc 4 M2 says 'WEB=edit is the default'.

**Fix**

Default web = edit when recognition = on and view when it is off (Doc 1); the admin can change it. Update Doc 2's config comment and Doc 4 M2. Reason: the fixed-scope wording, and in mode (b) blocks edited in the browser stay unread until a device that reads syncs.

### P17 (major)

**Documents:** Doc 2 §1 (browser via WsBackend), ADR-0033; Doc 4 M2 'Web UI'; Doc 1 §3.4 Browsers

**Problem**

Mode (a) is meant to work entirely through the web, for example on an iPad in a lecture hall. But browsers in Doc 2 hold no replica: every stroke is an RPC to a session replica on the server, so a dropped WebSocket loses strokes until the offline web app arrives in v1.x. Doc 4 M2 promises 'Open documents are buffered in IndexedDB', which Doc 2's architecture does not contain.

**Fix**

Doc 2: WsBackend keeps an IndexedDB outbox of AddStrokes and item commands keyed by their UUIDv7 ids, so replaying them is idempotent. It shows 'Offline: 12 Striche warten' in the ⋮ status row, replays on reconnect, and warns when a tab with pending items is closed. Doc 4 M2 exit: in Safari and Chromium, with the network cut for 5 min mid-writing, 0 strokes are lost in 20 of 20 runs.

### P18 (major)

**Documents:** Doc 2 §6.2 cookie, §6.10 QR fp, §12 network row; Doc 1 §3.4

**Problem**

The owner chose Tailscale/WireGuard. Doc 2 logs browsers in with a __Host-pg_s cookie, which is Secure, yet allows 'plain HTTP only inside WireGuard'. Browsers refuse Secure and __Host- cookies on origins that are not secure, so in a WireGuard-only setup nobody can log in to the web UI. Service workers need HTTPS as well.

**Fix**

Serve the web UI over HTTPS in every setup. tailscale serve is the default. For plain WireGuard, use the server's self-signed certificate: its fingerprint is already in the pairing QR (the apps pin it), and a runbook explains how to trust it on the browser device. Alternatively, state that the web UI needs Tailscale and that WireGuard-only users use the apps. Native apps may keep plain HTTP inside WireGuard, with a token and the fingerprint.

### P19 (major)

**Documents:** Doc 1 §1.2 persona, §4.3, §7.3, J5; Doc 2 §6.8; Doc 4 M7

**Problem**

Group work is designed for two people writing on one page at once (strokes appear at pen-up, overlaps are allowed, ink is never moved), which students rarely do in lectures. The group task the persona actually has, a weekly sheet handed in by 2–3 people, is not designed. Nobody can assign tasks. Solution pages appended at the same time merge in arbitrary order (movable list). The submission PDF follows page order. Two members writing at the end of the same last page overlap.

**Fix**

Make the shared sheet the centre of v1 collaboration:

- Tasks detected from 'Aufgabe n' or 'Task n' get an optional, shared assignee chip.
- Auto-appended pages belong to one author: if someone else wrote on the last page in the last 2 min, a new page is appended for you.
- The submission PDF orders solution pages by task number, then by author.
- The presence chip shows 'Lena, Aufgabe 2'.

Step target: assigning a task takes 2 taps. Add 'two members solve sheet 5' to the M7 device checklist.

### P20 (major)

**Documents:** Doc 1 §7.3, J5; Doc 2 §6.6, §6.8, §6.10; Doc 3 §7 states, §8.13; Doc 4 M7

**Problem**

- Presence differs four ways: initials in the header (Doc 1); initials at the page edge, viewport frames and 'Anna is typing' (Doc 2); a fading label at the last stroke plus 'Lena schreibt auf Seite 3' announcements (Doc 3); initials on the page indicator (Doc 4). Docs 1/2 give each person a colour; Doc 3 forbids colour coding of people.
- Invite codes last 7 days in Doc 1; the only code rules in Doc 2 are 10 min and 5 tries.
- Doc 3 has no server-level 'Personen/Einladen' screen (needed for J5) and no place for 'Mit mir geteilt' (Doc 2 §6.10). Its viewer action 'Eigene Kopie anlegen' has no data operation.
- Concurrent corrections: the later wins and the earlier becomes an alternative (Doc 1); plain last-writer-wins (Doc 2); a dialog 'Ihre übernehmen / Meine behalten' (Doc 3), which can also be read as the formal 'Sie'.

**Fix**

- Presence: initials chips in the page header (at most 3, then '+2'), a pen glyph for someone who wrote in the last 10 s, no colour per person, and one polite screen-reader announcement per join.
- Invites: a separate invites table (single use, 7 days, revocable), listed in Einstellungen › Heimserver › Personen. Pairing codes stay at 10 min.
- Add the Doc 3 screens 'Personen' (admin) and a 'Mit mir geteilt' group in the library. 'Eigene Kopie anlegen' moves to v1.1.
- Store corrections per author (key <op>:<anchor>:<user>). Show the newest, and list the other as the first alternative in both check lists (Doc 1's rule). No dialog; where a button is needed, use 'Lenas übernehmen'.

### P21 (major)

**Documents:** Doc 1 §7.1, §1.3; Doc 2 §4.4 photo, §5.2 GC, §6.5; Doc 3 Tafelfoto, §11 checklist; Doc 4 M5

**Problem**

1. Ink view: Doc 1 places a card 'about 25 % of the page width in the margin beside the strokes'. Grid paper has no margin and ink is never moved, so the card covers the student's writing and fades in next to the pen.
2. Encoding: JPEG q85 ≤2560 px with the original dropped after 30 days (Doc 1); the original at ≤4096 px q0.9, still referenced by the item so garbage collection never drops it (Doc 2); 'WebP or JPEG ≈80' (Doc 4).
3. 'Transparent background' keeps the cleaned writing dark, which is invisible on dark paper.
4. OCR is v1 in Doc 4 M5 and v1.1 in Docs 1/2.
5. Without a server a phone photo never reaches the convertible. On Linux, the in-app camera depends on a WebKitGTK media-stream setting that wry does not enable (unverified, research:extras §3).
6. Corner accuracy is tested on 50 photos (Doc 1) or 20 (Doc 3), and not at all in Doc 4's exit.

**Fix**

- Ink view: a 40 dp photo chip in the desk gutter beside the page, at the y position of the capture time, never on the paper. Tapping it opens the viewer; 'Auf Seite legen' places the photo explicitly. Compact: shown inline in Reinschrift only.
- Encoding: the processed 2560 px JPEG q85 syncs everywhere. The 4096 px q90 original stays on the capturing device and the server only; its field is cleared after 30 days so garbage collection removes it.
- Transparent mode stores an alpha mask that is drawn in the paper tone's ink colour.
- OCR moves to v1.1.
- The copy says that phone photos reach other devices through the home server. On Linux, '+ → Foto' opens the file picker unless SP-01 shows getUserMedia works.
- Exit: ≥80 % of 50 owner photos need no corner change; processing ≤1.5 s on R2; capture → chip on R1 ≤5 s p95.

### P22 (major)

**Documents:** Doc 3 §8.5–8.6, §8.8; Doc 1 §9 paper tone; Doc 2 §4.2 page.meta.paper

**Problem**

Ink colours follow the page's paper tone, and slides 'always render as they are', i.e. white. In a course with dark paper, ink written on an imported slide uses the dark-paper set: the default ink #ebe9e4 on white is about 1.2:1, so annotations disappear. Doc 3 only makes courses created from a PDF light by default; slides imported later into a dark course are not covered, and the contrast gate never tests inks on white.

**Fix**

Pages with a PDF or photo background always use the light ink set and light paper (a tone override per page). The contrast gate adds 'each ink ≥4.5:1 on #ffffff'. Reinschrift shows slide figures on light paper. Add the screenshot state 'Folie mit Tinte, dunkles Thema'.

### P23 (major)

**Documents:** Doc 2 §6.8 undo, §15 sheet.js undo row; Doc 1 §2.1 Undo; Doc 4 M1 Undo

**Problem**

Undo is the most frequent repair. Doc 2 gives each page doc its own Loro UndoManager ('200 steps per page'), yet promises 0.3's single history across pages that scrolls to a change off screen. Lasso 'Move to…' and dragging onto another page touch two docs that must undo as one step. The depth is 200 per page (Doc 2), per device (Doc 4) or unspecified (Doc 1).

**Fix**

Doc 2: a session-level undo log, an ordered list of (doc, undo id, group id), drives the UndoManagers of the individual docs. Operations across docs share a group id and undo atomically. Undo scrolls to the change; the depth is 200 steps per session. Property test: write on p3 and p4, move a selection from p4 to p5, and three undos restore the exact earlier state. Two-finger tap, button and Ctrl+Z use the same log.

### P24 (major)

**Documents:** Doc 2 §2 Fonts; Doc 4 M1 design system; Doc 3 decision 8, §8.9

**Problem**

UI font: Inter 4.1 plus JetBrains Mono (Doc 2, Doc 4 M1) vs Atkinson Hyperlegible Next plus Mono (Doc 3). Doc 3 also promises 'TeX view = what the PDF will look like', but there are three different looks: the TeX view uses KaTeX's Computer Modern; the Study PDF uses Libertinus or STIX Two, because New Computer Modern's GUST licence is not on the list; and the .tex compiled on Overleaf uses Computer Modern.

**Fix**

UI = Atkinson Hyperlegible Next and code = Atkinson Hyperlegible Mono, for Doc 3's reason: l/I/1 and O/0 are exactly the recogniser's confusions, and frontend-design asks for a family that is not a default. Update Doc 2's stack table and Doc 4 M1, and keep the tnum check (Doc 3 S2). PDF: ask the owner one question, whether the GUST Font License may be allowed for unmodified fonts (said to be based on LPPL; unverified). If yes, Typst uses New Computer Modern with NCM Math, and screen, PDF and Overleaf share one look. If no, keep Libertinus and delete the 'TeX view = PDF' sentence.

### P25 (major)

**Documents:** Doc 3 skill-conflict table, E1/E2; Doc 4 E5, §5, §8 .ux-profile.md; vectorlab ux-audit gate 4, surfaces/reference/destructive-actions.md, page-patterns catalog, typography

**Problem**

Doc 4 makes the vectorlab ux-audit hard gate blocking (E5), yet plan decisions fail it:

- Gate 4 requires explicit confirmation for destructive actions, and destructive-actions.md lists 'Toast-only undo for delete' as an anti-pattern. Doc 3 deletes courses, lectures and pages with only an undo toast and quotes that file selectively.
- page-patterns: canvases are not a pattern, 'ask before building'. Doc 3 asks the owner (E1); Doc 4's profile records the editor as 'Detail with view modes'.
- page-patterns: 'Pagination always renders'; Doc 3's E2 hides it below 50 rows.
- typography: 3 weights app-wide; Doc 3 exempts the TeX view.
- Targets on mouse-only devices: 40 px (Doc 3) vs 32 px (Doc 4's profile).
- Type sizes per screen: ≤3 (Doc 4) vs ≤5 (Doc 3, matching vectorlab's 4–5).

**Fix**

M0 deliverable: an owner-signed .ux-profile.md whose exceptions the raters and ux-audit read:

1. Moving to the trash and edits reversible with Ctrl+Z are not destructive. Deleting a course, lecture or page is labelled 'In den Papierkorb' and shows a 10 s undo toast. A named dialog appears only for purge, remove member, revoke device and wipe.
2. The editor is canvas exception E1; its panels follow the Split Pane rules.
3. Lists show a count footer and paginate only above 50 rows (E2).
4. The TeX view is exempt from the 3-weight rule.
5. Targets: 48 dp on coarse pointers, 40 px on fine pointers.
6. ≤5 type sizes per screen, ≤2 per bar.

Doc 4 §5 and the metrics script read the same file.

### P26 (major)

**Documents:** Doc 1 §2.2, §8.1; Doc 2 §13 'Skills at each step'; Doc 3 §11; Doc 4 §5–6, §3.7 pr-fast

**Problem**

Nothing proves the skills ran: no PR artefact shows page-patterns, the behave keys, ui-compare, ux-copy or unslop before a screen is built, nor the review skills after. Doc 4 runs ui-ux-behaves:audit 'in CI', but the command ships no scripts (commands/audit.md: 'the same config can drive a small script of your own'). Doc 1 misuses copy-check as a glossary check (P09). The documents use different entry points (ui-design-review:review vs :ui-review). Doc 4's rater asks 6 questions and leaves out two of the owner's own: 'Ist das übersichtlich?' and 'Will ich das hier auf dem Screen haben, ist die Position gut?'. Doc 3 keeps all 8.

**Fix**

- A docs/screens/<id>.md template with sections filled by named skills: Pattern (page-patterns), Behaves (ui-ux-*), Compare (ui-compare), Copy (ux-copy + unslop).
- docs/reviews/<id>/<date>/ holds the ux-audit, walkthrough, copy-check, accessibility-review, ui-review, anti-slop and rater reports. A CI check fails a ui PR when a report is missing or older than the screen's last change.
- Write tools/behave-audit (ripgrep --pcre2 over ui-ux-audit.json, as a ratchet against ui-ux-baseline.json) for CI.
- Use the installed ids: ui-design-review:ui-review, ui-polish, ui-compare.
- Rater v2 asks Doc 3's 8 questions.

### P27 (major)

**Documents:** Doc 4 §2; Doc 1 §3.5, §7.1; Doc 2 §8 scheduler

**Problem**

No budget gates the phone's main job: opening a lecture in the reader (about 150 lines, 30 KaTeX formulas and 5 SVGs), or starting a card session. Ink latency and energy are measured with AI off (row 12), although Doc 1 has the convertible read its own handwriting during lectures (llama-server at nice 10 on all cores but one). Only Doc 1 has a board-photo budget. Search budgets conflict (first results ≤150 ms in Doc 1, p95 ≤100/300 ms in Doc 4), and so do export budgets (a 30-page PDF on Android in 8 s in Doc 2, 10 s in Doc 4).

**Fix**

Add to Doc 4 §2:

- (17) Phone reader: tap → first screen of Reinschrift ≤500 ms p95 on R2; scrolling p95 frame ≤ T.
- (18) Card session start ≤300 ms; the next card falls under row 5.
- (19) R1 with local reading active: rows 1 and 3 unchanged, and a 90-min lecture uses ≤5 % more battery than with AI off.
- (20) Board photo as in P21.

Keep Doc 4's search and export numbers and delete Doc 1's and Doc 2's.

### P28 (major)

**Documents:** Doc 1 §2.1 first start, §9 Models; Doc 3 §2 Erster Start, §7 Model missing, §9 model.missing; Doc 2 §6.10

**Problem**

Doc 1 offers the model download on first start, plus 'Import Paigares 0.3 notebooks' and an example course in German and English. Doc 3's first start forbids the model download and has neither the importer nor a language choice for the example. Both the owner's own data and his wish 'am besten lokal in der App' depend on this screen. Doc 3's string 'Modell (1,0 GB)' fixes the size of the 0.8B model, while a 16 GB convertible gets the 2B model (≈2 GB at Q4_K_M with projector). Two devices that start offline each create the example course, and it is duplicated at the first pairing.

**Fix**

Keep Doc 3's library empty state:

- Primary action 'Kurs anlegen'.
- A row 'Notizen aus Paigares 0.3 übernehmen', shown only when ~/Paigares exists: one tap, progress inline, then a report.
- A link 'Beispiel öffnen' in the UI language.

The model download is not on the first screen. It appears as the hint in Reinschrift the first time something needs reading, with the model and size taken from the manifest for this device's tier. The example course's docs get fixed deterministic ids (UUIDv8 of example-de/example-en), so pairing merges them instead of duplicating.

### P29 (major)

**Documents:** Doc 2 §2 licence gate, §8 model roster; Doc 4 S4; Doc 3 §7 model licence copy

**Problem**

The owner's allowlist is MIT, Apache-2.0, BSD, ISC, Zlib and OFL, plus MPL-2.0 unmodified. Doc 2's gate adds CC0 and Unicode-3.0 without the owner, and bundles SQLite (public domain). Some of this is needed: unicode-ident 1.0.27 is '(MIT OR Apache-2.0) AND Unicode-3.0' (checked on crates.io). For Uni-MuMER, Doc 2 lets the home server mirror it to its users if the admin enables that, while Doc 4 S4 says 'never mirrored'.

**Fix**

One owner decision in M0: add the SQLite public-domain dedication, Unicode-3.0 (data only) and CC0-1.0 (only where it is offered as an alternative licence) to the allowlist; everything else stays as listed. Uni-MuMER: an opt-in download from Hugging Face. The home server may cache it for its own users only after the admin accepts the same licence notice (Doc 2's rule); align the text of Doc 4 S4.

### P30 (minor)

**Documents:** Doc 2 §4.3 byte 4, §15 importer; Doc 1 §2.1; Doc 3 §8.6; Doc 4 M1

**Problem**

Doc 3 offers 7 inks and drops teal, because teal and grey merge under protanopia (ΔE 0.5) and green and teal under tritanopia (ΔE 1.4). Docs 1, 2 and 4 keep 8 inks with teal at id 6, and the importer maps 0.3's hex colours to 'the nearest of the 8 ink ids'.

**Fix**

Offer 7 inks in swatches and presets (Doc 3). Keep id 6 = teal in stroke format v1 as a legacy id, drawn with research:design's teal (#0b6670 / #6fd3da) and covered by the contrast gate, so imported 0.3 teal strokes are not silently recoloured. Change Doc 1 to '7 ink colours' and update Doc 4 M1.

### P31 (minor)

**Documents:** Doc 1 §4.1–4.2; Doc 2 §4.2 LIBRARY tree, §4.6; Doc 3 §2, §5 long-press, §6; Doc 4 M5 exit

**Problem**

- Doc 1 derives the semester from dates and has no folders; Doc 2's library tree adds folder and semester nodes and plain notebooks; Doc 3 adds a semester filter and manual archiving.
- Lecture lifecycle: automatic sessions at learned slots (Doc 1); 'Start lecture' and an end after 20 min idle (Doc 2), so a student who listens for 20 min without writing ends the lecture and later photos fall outside it; 'Vorlesung starten → Starten' in 2 steps (Doc 3); and a long-press 'Hier neue Vorlesung beginnen' that the data cannot represent, since Doc 2's sections hold whole pages.
- Photo window: −10/+15 min (Doc 1) vs ±2 min (Doc 2).
- Past exams have no place in v1.

**Fix**

- Library tree in v1 = course nodes only (notebook/shared, archived), with the semester derived from dates (Doc 1).
- A session ends at its learned slot end, else at last activity + 15 min; never on idle time inside a slot.
- Photo window −10/+15 min after correcting the clock offset.
- Starting a lecture takes 1 tap from the Now card or the course. Remove the long-press item: a lecture starts on a new page with its header.
- Allow the session kind 'Klausur' (Doc 2 already has 'exam') for past-exam PDFs; the exam view stays v1.1.

### P32 (minor)

**Documents:** Doc 1 §2.1 Insert, §4.6; Doc 3 §4 ins.*, '+ ordering' table, §6 'Insert flowchart'; Doc 4 M4

**Problem**

There are three '+' inventories:

- Doc 1: 9 items (Photo, PDF, Text, Code, Table, Truth table, Plot, Matrix, UML class).
- Doc 3: 8 templates, including Flussdiagramm, Automat and Baum oder Graph but no Matrix although Lineare Algebra needs one, plus 5 media items: 13 in total.
- Doc 4 M4: 10, including formula, flowchart, tree and automaton.

Doc 3's flowchart template switches snapping to 'on pen-up inside the region'. That is a second mode for drawing the same diagram, the MyScript 'insert a block first' pattern that students dislike (research:competitors §1.3).

**Fix**

Use Doc 1's 9 items: templates only where typing or a grid beats drawing (code, plot, table, truth table, matrix, the 3-part UML box). Flowcharts, automata and trees are drawn; the block's type chip then offers 'Formen glätten', which snaps all shapes of the block in one tap. Order the sheet per Doc 1 §4.6, and update Doc 3's profile table so Lineare Algebra starts with Matrix.

### P33 (minor)

**Documents:** Doc 1 §5.6–5.7, §8.4; Doc 2 §2 code editor, §9; Doc 4 M4

**Problem**

Code checking: tree-sitter grammars with 'licences to check' (Doc 1) vs Lezer error nodes and 'no tree-sitter WASM' (Doc 2). Pseudocode: algpseudocodex (Doc 1) vs algpseudocode (Docs 2, 4). 'Plot exactly' needs a converter from the LaTeX subset KaTeX accepts to sampled SVG and a pgfmath expression (implicit multiplication, frac, e^{…}, sqrt, |x|); no document specifies one.

**Fix**

Lezer (MIT, already part of CodeMirror 6) for Java, C/C++, Python and SQL; Haskell and assembly go unchecked in v1. Use algpseudocode: it is part of algorithmicx and has been in TeX Live for many years, so older Overleaf images compile it. Add export::plotexpr (LaTeX subset → AST → SVG samples and a pgfmath string), with 100 golden expressions in M4.

### P34 (minor)

**Documents:** Doc 1 §3.4, §4.3, §6.5, §7.2, §7.5, §8.3; Doc 2 §6.8, §8; Doc 4 §7 update notices; Doc 3 §8.14

**Problem**

The copy in Docs 1, 2 and 4 joins details with middle dots: 'Theoretische Informatik · VL 9 · Di 10:15–11:45', 'Read by home server · Qwen3.5-2B · 13 Dec 10:42', 'Blatt 5 · due Thu 10:00', 'Satz 9.3 · Pumping-Lemma', 'Moved to trash by A · Restore', 'Version X available · What's new'. Doc 3 §8.14 and the frontend-design skill both list middle-dot meta strings as a slop tell.

**Fix**

Add a copy rule to Doc 3 §9: use commas, words or parentheses, e.g. 'VL 9, Di 10:15–11:45', 'Satz 9.3 (Pumping-Lemma)', 'Gelesen vom Heimserver mit Qwen3.5-2B, 13.12., 10:42'. Actions are buttons, never suffixes after a dot. Run unslop and ux-copy over Doc 1's strings before they enter messages/de.json and messages/en.json.

### P35 (minor)

**Documents:** Doc 3 §8.3, §8.6, §8.8

**Problem**

The gate checks inks on the highlight tint, but not the tint against the paper; research:design measured dark tints at only 1.14–1.23:1 on Frappé. Gruvbox's Soft/Medium/Hard sub-option adds 4 palettes that are in neither the 19-variant count nor the screenshot matrix.

**Fix**

Add a gate row: highlight band or tint vs paper ≥1.3:1, with a per-theme lightness shift of the tint where it fails. Ship Gruvbox Medium only in v1, which also removes a control from the picker.

### P36 (minor)

**Documents:** Doc 4 §2 row 6; Doc 1 §3.4 J1, §3.5

**Problem**

Row 6 measures 'cold start until the last page accepts ink', which implies the app reopens the last page. J1 starts on the home screen's Now card (1 tap). Which screen opens at launch is never decided.

**Fix**

At launch, open the last page if the app was closed less than 2 h ago or a slot of that course is running; otherwise open the home screen. Row 6 measures both: first interactive screen ≤1 s, and Now card → writable page ≤300 ms (row 7).

### P37 (minor)

**Documents:** Doc 1 J5; Doc 3 §6 'Pair a device'; Doc 4 §5 step budget

**Problem**

Lena's '4 steps' leave out installing Tailscale, signing in and accepting the machine share, and Android allows only one VPN at a time (critic, open risk 5). The owner's network step is 'outside Paigares (unverified)'. 'Pair a device: 3' counts only the joining device; the other device needs Einstellungen → Heimserver und Geräte → Gerät koppeln, 3 more steps.

**Fix**

Count steps end to end, across both devices and both people, in Doc 1 J5 and Doc 3 §6. Write docs/runbooks/invite-classmate.md (Tailscale share, accept, install the app, scan) and test it with one real classmate in M7. The join screen's reachability check names the cause ('Tailscale ist auf diesem Gerät nicht verbunden').

### P38 (minor)

**Documents:** Doc 3 §8.4 Direction, §3 expanded layout; Doc 1 §3.1

**Problem**

Doc 3 promises 'a true 5 mm Karo grid at 100%', but CSS px are not physical millimetres in WebKitGTK or WebView2. With 'Beides' as the landscape default, the ink pane gets 60 % of 1280 dp, about 768 dp, so an A4 page shows at about 84 % of its 100 % size and handwriting gets cramped in lectures.

**Fix**

Default zoom = page width fits the ink pane. Drop the 'true 5 mm' claim until a calibration exists (v1.1). In landscape 'Beides', the ink pane takes max(60 %, window width − 360 dp), so the TeX pane sits at its 360 dp minimum (72 % ink at 1280 dp).

### P39 (minor)

**Documents:** Doc 1 §9; Doc 2 §4.7, §7 Automatic step 3; Doc 3 §2 Einstellungen, §10; Doc 4 M1

**Problem**

Doc 1 says animation and shortcuts are not settings; Doc 3 adds an in-app reduced-motion override and a switch for single-letter shortcuts (WCAG 2.1.4 requires the latter). Doc 2's 'help read other devices' pages' has no UI anywhere. Saved pens: 4 (Doc 1) vs 6 stored (Doc 2). Doc 3's settings lack Diagnostics (Doc 4 M1) and the per-course 'Keep offline' (Docs 1, 2).

**Fix**

Amend Doc 1 §9 into the single settings inventory: keep Doc 3's two accessibility switches; make 'help read' automatic (a desktop with models, on power); store 4 pens; put Diagnostics under 'Über' and 'Offline behalten' in the course ⋮.

### P40 (minor)

**Documents:** Doc 4 M5 'Marks'; Doc 1 §4.4; Doc 3 §6

**Problem**

Doc 4 sets marks 'by a long press on a block's margin mark', but Docs 1 and 3 removed margin marks. Their routes are a drawn margin symbol, a tap on the block in the typeset view, or the lasso.

**Fix**

Marks are set by (a) a drawn margin symbol once its study passes, (b) tapping the block in Reinschrift, then ★ ? ☐ (2 taps), or (c) lasso → Markieren (3 taps). Replace the sentence in Doc 4 M5.

### P41 (minor)

**Documents:** Doc 2 §3 Action interface; Doc 3 §4 registry; Doc 4 M1

**Problem**

Doc 2's Action has the frequencies minute/sometimes/rare and the scopes page/notebook/device. Doc 3 uses M/L/W/R, a placement per width class, and the scopes app, device, page, lecture, course, selection, block, library and card. The CI budget rules ('no W/R at rest') need one schema.

**Fix**

Put Doc 3's schema into the @paigares/ui types: frequency M/L/W/R, placement {c, m, e}, priority, and a frequency override per screen. Update Doc 2's interface. CI rule: only M and L actions may be visible at rest.

### P42 (minor)

**Documents:** Doc 3 §3 phone reader wireframe; Doc 1 §3.1

**Problem**

The phone reader shows blocks, ink crops and photos, but annotated slide pages are never mentioned. A slide-heavy course read on the phone would be mostly missing.

**Fix**

Slide pages render in Reinschrift as figures, in page order: the slide raster with an ink overlay, on light paper (P22). Tapping one opens it full screen with pinch zoom.

### P43 (minor)

**Documents:** Doc 3 §4 status badges, §7 Low confidence; Doc 1 §6.3

**Problem**

A count badge on 'Ansicht' opens 'Zu prüfen', so one button does two things. Doc 3 shows low confidence 'never during writing', but in landscape 'Beides' the TeX pane is visible during the lecture, and Doc 1 draws dotted underlines there live.

**Fix**

Tapping Ansicht always opens its menu. The menu's first item is '7 Lesarten prüfen', and the badge only signals that it exists. Underlines and dots show in the TeX pane at all times, quietly and without motion; counts and badges appear only after 10 min without pen input or at the end of the lecture.

## What is solid

- Ink is the record: readings, types and typeset output are derived from it. Corrections are anchored by area (≥50 % overlap) and stroke ids, and are kept and flagged when the ink changes. This fixes 0.3's loss of corrections keyed by an FNV hash (research:current §3).
- Readings are synced data keyed by region hash and model, so mode (a)/(b) and the per-device 'Handschrift lesen' setting are configuration, and switching modes migrates nothing (critic decisions 6–7).
- No HTTP server inside the apps: Tauri IPC, a GET-only pg:// scheme and chunked uploads close 0.3's loopback hole (research:current §3.2).
- UUIDv7 stroke ids and a fresh Loro peer per window or tab, with 'two windows, one device' and 'two browsers, one hub' as the first sync property tests.
- Access control is held by the server in SQLite, never in the CRDT, and incoming updates are validated on a fork before import.
- A geometry kernel finds structure, and the vision model reads only 64–256-token crops. One scheduler per machine runs one CPU job at a time (research:recognition, research:quality §6).
- Typst vs Tectonic is decided by a spike with a ≥99 % formula-conversion gate. The .tex export stays first-class for Overleaf: no fontspec, no minted, no shell-escape.
- Saved pens replace separate tool, colour and width buttons. One '+'. One action registry builds bar, sheets, palette and shortcut list and is checked in CI.
- Docked bars: bottom on compact, top on medium/expanded. A reserved Redo slot so nothing shifts. No floating toolbar, no edge swipes (Doc 3 §3–4).
- Recognition never interrupts: no margin chips, quiet dots, a check list after the lecture, and the pen rewrite pad for keyboard-free fixes (Doc 1 §6.4).
- A build-time theme resolver with a blocking contrast gate. Inks are stored by id and reach ≥4.5:1 on every paper and highlight. The default ink/blue/red trio is checked for colour blindness, ΔE ≥15.7 (Doc 3 §8).
- Width classes at 600/840 dp, with 48 dp targets on coarse pointers.
- Deleting moves items to a 30-day trash with an undo toast; named confirmation only for irreversible actions, once the profile records the exception (P25).
- Exercise-sheet detection from file name and first page, a due-date chip never applied silently, and a submission PDF with group header and file-name pattern (Doc 1 §4.3).
- Coverage floor: every content type works in v1 at least as a smoothed sketch with its labels read; richer recognisers ship in tiers, ordered by subject profile.
- Board photo via <input capture> (no camera plugin), imageproc four-point warp, three filters, EXIF and GPS stripped, and placement by lecture time window corrected by the measured clock offset.
- FSRS (fsrs 7.0, BSD-3-Clause) with append-only review events merged as a union, and card GUIDs stable from v1, so a later Anki export updates cards instead of duplicating them.
- Every uncertain platform question is a spike with an exit criterion and a fallback. Ink latency is budgeted per refresh rate and measured with a 240-fps camera, since WALT cannot detect active pens.
- An Android plugin for renderer-loss recovery (wry has no onRenderProcessGone), the S Pen button rewrite and gesture-exclusion rects.
- The measurement lab pulls main into a throwaway container instead of acting as a self-hosted runner for a public repository.
- A weekly 90-minute bug hunt that writes a failing test first, a regression-proof CI job, a monthly failure-injection day, and fuzz, property and mutation suites with the I1–I14 invariants.
- Rater calibration: two raters in fresh contexts, the lower score counts, a third rater when they differ by more than 2, frozen 9 and 5 anchor screenshots, and a monthly blind rating by the owner.
- Phones hold partial replicas (last 14 days plus 'keep offline' per course) and evict only documents the server has fully acknowledged.
- No AI chat or summaries; 'Handschrift lesen: Aus' on every device; models are separate downloads pinned by SHA-256 and Hugging Face revision.
- The sharing UI says honestly that v1 has no end-to-end encryption and that the server admin can read every note.
