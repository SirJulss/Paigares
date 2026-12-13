# Paigares 1.0: product specification

Status: proposal for the owner, 2026-12-13. Sources are the 13 research reports, cited as [research:…] and [critic], and Paigares 0.3 in `/home/user/kladde`, cited as path:line. Anything I could not check is marked (unverified). I checked these in this session: `fsrs` 7.0.0 is BSD-3-Clause, `ts-fsrs` 6.0.1 is MIT, `imageproc` 0.27.0 is MIT, `genanki-rs` 0.4.0 is MIT (last release 2023-07-29), and `loro` 1.20.0 is MIT. I also confirmed that Loro has an ephemeral presence store (`crates/loro-internal/src/awareness.rs`).

**Scope in one sentence** (requirements-scoping). Paigares 1.0 is a pen-first, offline-first notebook for a German CS bachelor and its maths. Handwritten ink is the record. A typeset LaTeX document, a searchable course and a flashcard deck are built from it. The student's devices, and optionally a study group, sync through a self-hosted home server.

## 1. Promise, student, why students stay and leave

### 1.1 Promise
Paigares is a notebook for CS lectures: you write with a pen as on paper, and Paigares keeps every stroke and builds a typeset LaTeX document from it, with formulas, tables, diagrams and code. Your notes live on your own devices and, if you run one, your own home server; every app works offline, only open-source models read your handwriting, and Paigares never changes your ink or hides a guess. After the lecture the same notes become a searchable course, a flashcard deck and a submission or LaTeX project you can share with your study group.

### 1.2 Target student
- **Primary: the CS student who writes by hand.**
  - B.Sc. Informatik at a German university, semesters 1–6.
  - 5–6 modules per term. Each module has two 90-minute lectures and one tutorial per week. Most have a weekly exercise sheet that groups of 2–3 hand in as a PDF.
  - Maths modules: Analysis, Lineare Algebra, Diskrete Mathematik, Stochastik.
  - Writes on a pen convertible or an Android tablet (the owner uses a Linux convertible with CachyOS and niri) and carries an Android phone.
  - Can read LaTeX and uses Overleaf for some sheets. Exams fall in Feb/Mar and Jul/Aug.
- **Secondary: a classmate on the owner's server.** May have only a laptop and a phone, may not know LaTeX, and never administers anything.
- **Not designed for:** people who only type, non-STEM subjects, or teachers presenting. They can use Paigares, but nothing is tuned for them.

### 1.3 A semester in numbers
These are assumptions; the counting study in §2.4 replaces them.

| Quantity | Assumption | Per semester |
|---|---|---|
| Sessions | 5 courses × (2 lectures + 1 tutorial) × 14 weeks | 210 |
| Pages | 6 per lecture, 3 per tutorial, 4 per exercise sheet (60 sheets) | ≈ 1,300 |
| Ink | 11.7k points per page [research:quality §8] at 4–6 bytes per point [research:ink P1-6] | 60–90 MB |
| Board photos | 4 per lecture at ≈ 0.6 MB | ≈ 340 MB |
| Slide PDFs | 5 courses × 14 lectures × 3 MB | ≈ 210 MB |
| Reading work | 150 lines, 30 formulas and 5 diagrams per lecture at ≈ 2 s each on a CPU [research:quality §6] | ≈ 6 CPU-minutes per 90-minute lecture |

What follows from this:
- A student produces about 0.6 GB per semester, mostly photos and PDFs. Phones therefore keep ink and metadata for every course and fetch photos and PDFs on demand (§9).
- A CPU-only home server keeps up with three people writing in the same lecture: 3 × 6 minutes of work fits into 90 minutes.

### 1.4 Why students stay, and Paigares' answer

| Students stay for… [research:competitors §1.2] | Paigares answer | Tier |
|---|---|---|
| Audio synced to ink (Notability's "killer feature") | Not in v1, by the owner's choice. From day one every stroke stores its start and end time plus a time offset per point, so audio can come later without a data migration | later |
| Handwriting that looks good | One stroke pipeline draws live ink, finished ink, thumbnails and PDFs: pressure curve, then a perfect-freehand outline (MIT). A stroke never changes look when the pen lifts [research:ink P0-3] | v1 |
| Shapes that snap when you hold the pen | Hold the pen still for 0.5 s after at least 10 mm of ink and the stroke becomes a line, arrow, circle, rectangle or diamond. The original stroke is kept [research:ink P1-8] | v1 |
| Zoom window and ruler close at hand | No control moves after 1.0. The zoom window comes as a toolbar slot the student pins | v1.1 |
| Organisation across folders (Goodnotes' tag request is ten years old) | Block types and three marks filter across courses; nothing is tagged by hand [critic, Tags] | v1 |
| Owning the app (Noteful's one-time price) | MIT licence, free, no account, open archive format | v1 |
| Every device (why mixed-device students pick OneNote) | Apps for Linux, Windows, macOS and Android, plus any browser (iPad included) through the home server; one UI build | v1 |
| Maths solved or plotted in place | A written f(x) plots exactly with one tap. Solving is a non-goal (§10) | v1 |

### 1.5 Why students leave, and Paigares' answer

| Students leave because… [research:competitors §1.3] | Paigares answer |
|---|---|
| Features they paid for move behind a paywall | Nothing is sold. |
| Forced redesigns (Goodnotes' floating toolbar drew a petition) | The toolbar is docked and never floats. After 1.0, any control that moves keeps a switch back to its old place for one release |
| AI bloat with no off switch | Reading handwriting is the only AI. "Read handwriting: Off" turns it off per device. Models are separate downloads, so the installer contains none |
| Pages lost in sync, backups that cannot be restored | A stroke is on disk ≤ 50 ms after pen-up, and a crash loses at most that stroke [research:quality R1-9]. Trash keeps items 30 days. Pages have a history. Server backups come with a verify command, and one action downloads everything |
| Slow ports to other platforms (7–10 s to open 20 pages) | A 100-page course is writable in ≤ 300 ms on desktop and ≤ 700 ms on Android [research:quality R1-7]. Native helpers fill in pen data where a WebView drops it [research:ink P0-1] |
| Accidental input (the palm triggers undo; a slowly written "d" becomes a straight line) | The pen writes and fingers pan. Contacts wider than 35 px are ignored. A two-finger tap counts only if it lasts under 250 ms and moves under 10 px. Snapping needs at least 10 mm of ink. Every gesture has a button and an off switch [research:ux P0-6] |
| Conversion that destroys ink, or a mode you must enter first (MyScript) | Ink is the record and the typeset text is derived from it. Nothing has to be inserted before writing; the type is corrected afterwards with one tap |
| Lock-in | Open archive (JSON per page with timestamps, PDFs, .tex), LaTeX export, Markdown and Anki export (v1.1). No account outside the student's own server |

## 2. Scope tiers

What the tiers mean:
- **v1** is release 1.0. A feature belongs here only if a student needs it in the first weeks of a semester.
- **v1.1** is the next release, due before the first exam period after 1.0.
- **later** means wanted but not scheduled.
- **never** means deliberately left out (§10).

### 2.1 Features

| Feature | Tier | Reason |
|---|---|---|
| **Writing** | | |
| Saved pens (tool, colour and width), 2 visible on phones and 4 elsewhere | v1 | Switching pens is the most frequent action; saved pens replace the colour and width buttons [research:ux P0-1] |
| Fountain pen with pressure, ballpoint, pencil (never typeset), highlighter | v1 | The 0.3 tool set, needed from day one [research:current §1] |
| 8 ink colours and 5 highlighter colours stored by name; every ink reaches ≥ 4.5:1 contrast on every paper | v1 | Ink stays readable when the theme changes [research:design §4] |
| Custom ink colours | v1.1 | The 8 checked inks cover lectures; custom colours need a lightness flip per paper |
| Stroke eraser and precise eraser (cuts at the touch point) in 3 sizes; the pen's eraser end and barrel button | v1 | Basic tools; the exact cut replaces 0.3's ragged gaps [research:ink §4] |
| Scribble over ink to erase, with an Undo chip | v1 | Fast. It can be switched off because shading looks like scribbling |
| Lasso: move, scale, recolour, copy, cut, paste, duplicate, delete, move to page, switch pen ↔ pencil | v1 | The 0.3 set; "Move to…" is the route that needs no dragging |
| Hold to snap shapes, plus "Snap to shape" in the lasso menu | v1 | Clean diagrams without a shape toolbar |
| Undo and redo of your own changes (200 steps); two- and three-finger taps | v1 | Basic tools |
| Palm rejection; finger or mouse writing on devices that never reported a pen | v1 | Laptops without a pen still need to write |
| Handedness setting that mirrors the selection bar and the phone's landscape bar | v1 | Left-handed students need it on day one |
| Start and end time per stroke, plus a time offset per point | v1 | Keeps audio and replay possible later |
| Zoom window as a pinnable toolbar slot | v1.1 | A 13–14" convertible needs it less; tablets want it |
| Insert space (push the ink below down) | v1.1 | Lasso plus move covers it in v1 |
| Pressure calibration screen | v1.1 | Per-device defaults come first |
| Ruler, set square, compass | later | Geometry stays a sketch |
| Radial menu at the pen tip | later | Barrel buttons behave differently per platform [critic §2] |
| Audio recording, replay synced to ink, transcripts | later | Not chosen for v1; the recording law is unverified [research:extras F5] |
| **Pages and PDFs** | | |
| Grid, lined, dotted or blank paper; A4 or endless pages; continuous scrolling; new pages added automatically | v1 | Basic tools |
| Page overview (pinch out); reorder by dragging or "Move to…" | v1 | Navigation |
| PDF import: landscape slides one per A4 page with writing space below; portrait PDFs as plain pages | v1 | Slides arrive in week 1; 0.3 only allowed writing on the slide itself |
| Slides beside the notes on wide screens | v1.1 | The import layout covers week 1 |
| Cornell template | later | Card fronts come from definitions instead |
| Template gallery, planners, stickers | never | Not lecture work |
| **Organisation** | | |
| Semester (automatic), then Course, Session and Pages | v1 | Nothing to file by hand (§4) |
| "Now" card that opens today's session in ≤ 2 taps; lecture times learned after two sessions | v1 | Journey J1 |
| Exercise sheets: a session kind with due date, solution pages and a submission PDF | v1 | Sheet 1 is due in week 2 |
| Marks ★ important, ? unclear, ☐ to do; set by lasso, in the typeset view, or by drawing a symbol in the margin | v1 | A lecture habit; replaces tags [research:lecture] |
| Outline per session and per course, with PDF bookmarks | v1 | Courses get long |
| Study tab per course: due cards, lists of marks, outline | v1 | Home of the flashcards |
| On first start: an example course (German and English) and "Import Paigares 0.3 notebooks" | v1 | Onboarding without a slideshow; brings over the owner's data |
| Exam view: exam date, past exams, study sheet | v1.1 | Needed from mid-semester on |
| Page links; recognised references such as "siehe Satz 4.7" | v1.1 | Useful, but not in week 1 |
| Glossary of defined terms | v1.1 | The search chip "Definition" covers v1 |
| Tally of exercise points needed for exam admission | later | Rare and spreadsheet-like |
| Timetable import (.ics) | later | Learned lecture times need no setup |
| Free-form tags | later | Types and marks come first [critic] |
| Smart folders | never | The filters already do this |
| **Recognition and typeset view** | | |
| Geometry analysis on every device without a model: lines, lists, tables, diagram structure, marks | v1 | Gives structure on phones and in mode (b) [research:lecture rec 2] |
| Reading text, formulas, labels and code, on the device or on the home server | v1 | Core promise |
| Three views: Ink, Side by side, Typeset | v1 | Core promise |
| Confidence marks, check list, ranked alternatives, LaTeX field with live preview | v1 | A third to a half of real formulas will need a fix [research:recognition §1] |
| Alternatives re-ranked by your own past fixes | v1.1 | Needs a correction history first |
| Visual formula editor (MathLive) for students who don't know LaTeX | v1.1 | Loaded only when needed |
| Pad for drawing a rare symbol (Detexify) | later | Rare need |
| Fine-tuning the model to one person's handwriting | later | Needs training data with a clean licence |
| **Content types** (details in §5) | | |
| Text, maths, environments, tables, truth tables, matrices, grammars; node-link diagrams (automata, flowcharts, trees, graphs, UML class); function plots; code; pseudocode | v1 | The research's first release, including the owner's four examples [research:lecture rec 3] |
| Proof trees, K-maps, logic gates, timing diagrams, bit fields, ER notation, sequence diagrams, arrays and lists, Turing tape, CYK, Venn, Nassi–Shneiderman, B-trees, Gantt charts, histograms | v1.1 | Each is frequent in one course. In v1 they work as sketches with their labels read |
| Commutative diagrams, Petri nets, BPMN, mind maps, railroad diagrams, 3D | sketch only | Rare [research:lecture P3] |
| **Insert** | | |
| "+" sheet with 9 items, ordered by course: Photo, PDF, Text, Code, Table, Truth table, Plot, Matrix, UML class | v1 | One entry point for everything that isn't handwritten |
| Typed text box (simple Markdown, `$…$` maths) | v1 | For laptops without a pen |
| Paste or drop images and PDFs | v1 | Needs no menu |
| Android "Share to Paigares" | v1.1 | Moodle downloads on the phone |
| Sticky notes | never | The pencil already makes private notes |
| **Board photo** (§7.1) | | |
| Capture, automatic corners, 3 filters; the photo lands in the running session | v1 | Owner's choice |
| Text in photos searchable | v1.1 | Uses the same reader, but each job needs 1,024 image tokens |
| Stitching several photos of one board | later | |
| **Flashcards** (§7.2) | | |
| Suggested cards from definitions, theorems and ★ formulas; a card inbox with "Accept all" | v1 | Owner's choice |
| Lasso → Make card (front/back, or cloze on the typeset text) | v1 | |
| FSRS scheduling; two-button review built for the phone | v1 | |
| Hiding parts of the ink on a card (image occlusion) | v1.1 | |
| Anki export (.apkg, TSV) | v1.1 | Paigares' own review covers week 1; stable card IDs exist from v1 |
| FSRS parameters fitted to your own reviews | v1.1 | Needs enough reviews first |
| **Collaboration** (§7.3) | | |
| Accounts on the home server; invites by QR code or link | v1 | Owner's choice |
| Sharing a course with the roles owner, can edit, can view | v1 | |
| Several editors on one page; strokes appear at pen-up; each person undoes only their own changes | v1 | |
| Who is on this page (initials in the header) | v1 | Cheap with Loro's presence store |
| Strokes shown live while they are drawn, "writing below" hints, follow mode | v1.1 | The owner asked to at least keep this in mind |
| Comments; a private layer on shared pages | later | |
| Public read-only links | later | They put the home server on the internet [research:sync P2-13] |
| **Sync, server and data** | | |
| Offline-first apps that sync through the home server over Tailscale or WireGuard | v1 | Fixed scope |
| Pairing by QR code or an 8-character code | v1 | 0.3's codes plus QR [research:sync P1-9] |
| Server modes (a) and (b) as settings of one server program | v1 | Fixed scope |
| Web UI: editable in mode (a), read-only by default in mode (b) | v1 | See §3.2 |
| LaTeX PDF compiled by the server (optional TeX container) | v1 | Mode (a) does LaTeX, per the fixed scope |
| Offline web app (iPad without a connection) | v1.1 | Needs HTTPS and a service worker [research:sync 1.5] |
| Phones keep recent courses and fetch photos and PDFs on demand | v1 | Storage (§1.3) |
| Trash (30 days), page history, server backups, archive of everything | v1 | Trust |
| Model manager: download with checksum, delete, size shown | v1 | 0.8–5.3 GB per device |
| Sync between devices without the server | later | Star topology first |
| End-to-end encryption | later | Reading and search on the server need readable data [research:sync P2-14] |
| **Export** (§7.4) | | |
| Study PDF, handwriting PDF, LaTeX project, submission PDF, copying a formula, full archive | v1 | Needed in the first weeks |
| Markdown (Obsidian), Anki, Typst source, study sheet | v1.1 | |
| InkML, Xournal++, copy for Word | later | |
| **Search** (§7.5) | | |
| One typo-tolerant field with filter chips; actions and page jumps on desktop | v1 | |
| Search by formula structure | later | Substring search on LaTeX and symbol names covers v1 |
| **Interface** | | |
| German and English | v1 | Fixed scope |
| 19 theme variants in 8 families: Paigares, Catppuccin (4), Gruvbox (2), Nord, Rosé Pine (3), Tokyo Night (2), Dracula/Alucard, Kanagawa (3) | v1 | The owner asked for them; each passes the contrast gate [research:design P1-7] |
| Solarized, Everforest, One, GitHub, Ayu, Tokyo Night Day, labelled "adjusted for contrast" where colours were changed | v1.1 | They need visible colour changes |
| Keyboard shortcuts, command palette, list of shortcuts | v1 | For laptops |
| Screen-reader labels, visible focus, reduced motion, system text size | v1 | Accessibility from the start |
| Reminders and notifications | later | Rows on the home screen already show due sheets and cards |
| Several windows; presentation mode | later | |
| Theme editor | never | One set of themes that all pass the contrast gate |

### 2.2 Definition of done for every v1 feature
1. **Beauty and practicality round.** Every screen the feature touches scores at least 9 out of 10 on minimalism, overall impression and practicality, at every size and in every theme, and the answer to "Is there too much on the screen?" is No.
   - If a screen still fails after three rounds, it stays blocked until the owner decides [critic decision 10]. The 0.3 rater reports scores but has no pass gate; the rebuild adds one.
   - Each round uses `schoenheit` (`/home/user/kladde/.claude/skills/schoenheit/SKILL.md`), `ui-design-review:review`, `ui-ux-behaves:walkthrough`, `ui-ux-behaves:copy-check`, `design:accessibility-review` and `vectorlab-ux-skills:ux-audit`.
2. **Budgets.** The feature meets its budgets in §3.5 on the reference devices.
3. **Input.** It works with fingers only and with a keyboard only.
4. **Language.** Both languages are complete and use the terms in §8.2.

### 2.3 Spikes that can change a v1 promise

| v1 promise | Spike | Exit criterion | Fallback |
|---|---|---|---|
| Pressure, eraser end and barrel button on the Linux convertible | A GTK3 helper reads GDK pen events beside WebKitGTK and streams them to the UI [research:ink P0-1] | All three work on niri, GNOME and KDE, adding ≤ 1 frame of latency | A Chromium app window with a secret that changes at every launch; later Tauri 3 with Chromium [research:stack P2-12] |
| Pen latency on Android | 240-fps camera test of the WebView canvas with prediction | Median pen-to-screen ≤ 40 ms at 60 Hz and ≤ 25 ms at 120 Hz [research:ink] | androidx.ink's live-stroke view placed above the WebView [research:stack P2-11] |
| Study PDF offline on every device | Typst versus Tectonic on the golden set [critic decision 5] | ≥ 99 % of formulas convert and render, and the fonts are on the licence list. New Computer Modern's GUST licence is not on it (unverified); Libertinus (OFL) would replace it | Tectonic on desktops and the server; Android fetches the PDF from the server |
| Confidence marks | Token probabilities for image input in llama-server [critic §3] | Flags ≥ 90 % of wrong readings while flagging ≤ 20 % of correct ones (calibration target) | Disagreement between two readers, or between two crop scales |
| Reader model | Qwen3.5-2B against today's Qwen3-VL-2B on the golden set [research:recognition P1-5] | Character error rate and formula exact match no more than 0.5 points worse, and faster | Keep Qwen3-VL-2B |
| Reading on the phone in mode (b) | Qwen3.5-0.8B Q4 on the owner's phone | ≤ 3 s per line, ≤ 5 % battery per lecture, no low-memory kills (targets) | The server reads, or the next desktop reads after sync |
| Reading delay | Waits of 1.0–2.5 s after pen-up, measured on real lectures | The shortest wait with ≤ 0.3 cancelled jobs per line | 1.5 s |
| Large courses | Loro documents for a 100-page course [critic §3] | The §3.5 opening budgets hold, using ≤ 350 MB on a 4 GB phone | Compact history into snapshots (documents are already per page) |
| Sync through Tailscale | A WebSocket through `tailscale serve`, held open for 90 minutes | No dropped connection; p95 ≤ 5 s through a relay | HTTP long-polling |
| Board corners | Automatic corner detection on 50 of the owner's board photos | ≥ 80 % need no corner change (target) | Manual corners, which are always available |

### 2.4 Validation with students (design:user-research)
- **Counting what gets written.** During the first four weeks of the next semester, the owner and 2–4 classmates use a beta. The app counts block types per course on the device (counts only, no content), and the counts re-rank the v1.1 content types. This replaces the estimated tiers [research:lecture, open questions].
- **Usability test at each milestone.**
  - 5 students, 45 minutes each: 5 min warm-up, 10 min on how they take notes today, 20 min on journeys J1–J5, 10 min of reactions, 5 min wrap-up.
  - Targets: a single-ease rating (SEQ) of at least 6 out of 7 per task, and an overall SUS score of at least 80 [research:ux].
  - The test also checks four assumptions: two-button review, the Now card docked at the bottom on phones, margin marks firing by mistake, and how long German labels get.
- **Golden set.**
  - At least 500 lines, 300 formulas, 60 diagrams, 40 code snippets and 20 tables, from at least 5 writers, in German and English. Each is stored as strokes plus the correct LaTeX.
  - No model or prompt change ships if the character error rate rises by more than 0.5 points [research:recognition, Evaluation plan].

## 3. Device roles and journeys

### 3.1 Roles

| Device | Main jobs | Opens in | Writing | Who reads handwriting ("Automatic") | Stored on the device |
|---|---|---|---|---|---|
| Phone, Android (< 600 dp) | Reading, search, flashcards, board photos, small fixes, marks | Typeset view | Possible with finger or stylus, using the bottom bar | The home server. A 0.8B model on the phone only after the battery spike | The library and courses opened in the last 14 days; photos and PDFs on demand (2 GB cache) |
| Tablet or convertible with a pen | Writing lectures and sheets | Ink view; Side by side in landscape at ≥ 840 dp | The main writing device | This device if models are installed and it runs a desktop OS or is charging; otherwise the server | Everything |
| Laptop or desktop without a pen | Organising, typing text and code, checking readings by keyboard, export, handing in | Side by side | Finger or mouse, if no pen was ever seen | This device if models are installed | Everything |
| Any browser through the home server (iPad included) | Reading anywhere, quick fixes | Typeset view | In mode (a), or when web editing is on. Apple Pencil works in Safari, which reports pressure [research:ink §1] | The server in mode (a); nobody in mode (b) | Nothing until the v1.1 offline web app |

### 3.2 Server modes
Both modes are settings of one server program [critic decision 7].

| | No server | Mode (a): the server does everything | Mode (b): the server only syncs |
|---|---|---|---|
| Writing, organising, searching on the device | yes | yes | yes |
| Reading handwriting | Devices that have models; others wait | The server, for devices set to Automatic or Home server; desktops may still read themselves | Devices that have models. A phone's pages are read by the next desktop that syncs [research:stack P1-9] |
| Study PDF | On the device | On the device or the server | On the device |
| LaTeX PDF (compiled .tex) | Only on a desktop with TeX installed | Optional server container, sandboxed [research:current P0-4] | no |
| Web UI | n/a | Editable | Read-only by default; the admin can turn editing on. Read-only fits the owner's "der Server synced nur" (the server only syncs) |
| Group work | n/a | yes | yes |
| Search beyond what a phone stores | n/a | Server | Server (an index only; no AI needed) |
| Server memory | n/a | Models take 3.5–5.3 GB while in use and are unloaded after 10 min idle [research:sync P1-7] | Under 1 GB (assumption) |

### 3.3 What is on screen
At most 8 controls on phones and 12 on tablets and desktops; touch targets of at least 48 px [critic]. 0.3's rater allowed 8, 14 and 18 (`/home/user/kladde/.claude/agents/schoenheitsbewerter.md`), and its phone menu still scored only 6/6/5 (`docs/reviews/2026-12-12-after-redesign.md`).

| Screen | Always visible | One level down |
|---|---|---|
| Phone, Typeset view (reading) | ‹ back, title, Ink/Typeset switch, ⋯ | ⋯: find in session, outline, export, page paper |
| Phone, Ink view (writing): 8 controls | Top: ‹, Ink/Typeset switch, ⋯. Bottom: pen 1, pen 2, eraser, lasso, undo | ⋯ opens with the insert row first (Photo, PDF, Text, Code, Table, Plot, …), so inserting takes 2 taps |
| Tablet, convertible, desktop: 12 controls | ‹ and title, pens 1–4, eraser, lasso, undo, +, view switch (Ink · Side by side · Typeset), search, ⋯ | Tap the active pen for its settings; + opens the insert sheet; ⋯ holds export, share, page, course settings, help |
| Home screen (all sizes) | Search field; the Now card with Take notes and Photo (docked at the bottom on phones); rows for Check, Cards due, To do and Sheet due, each only when non-zero; courses; New course; ⋯ | ⋯: settings, trash, import, help, earlier semesters |

Shown only when needed, and not counted toward the limit: Redo after an Undo; the sync icon when changes have waited over 10 minutes or sync failed; initials of others on the page; the check count in the typeset view's header.

Screen rules:
- While writing, the page takes at least 80 % of the screen on phones, 88 % on tablets and 90 % on desktops with the typeset view hidden.
- No dialogs while writing, no controls that appear only on hover, no edge swipes.
- Every gesture also has a button: Undo for the two-finger tap, the eraser for scribbling, "Snap to shape" for holding the pen, ⋯ → Zoom for pinching [research:ux P0-6, WCAG 2.5.1].

### 3.4 Journeys

**J1. Before the lecture** (convertible; target: at most 2 taps)

| Step | Taps |
|---|---|
| Open Paigares; the page is writable within ≤ 1 s | 0 |
| On the Now card "Theoretische Informatik · VL 9 · Di 10:15–11:45", tap Take notes. VL 9 opens with course, number, date and time filled in | 1 |
| If no lecture time has been learned yet: tap the course, then New lecture | 2 |
| First lecture of a new course: New course, type the name, Create course. The course opens in VL 1 | 2 + typing |
| Slides: drop the PDF onto the session (desktop), or + → PDF and pick the file | 0, or 2 + file pick |

**J2. During the lecture** (nothing pops up; recognition status shows only in the typeset view)

| Action | Taps |
|---|---|
| Write text, formulas, tables | 0 |
| Switch pen | 1 |
| Erase | 0 (eraser end, barrel button, scribble) or 1 |
| Undo | 1 (button or two-finger tap) |
| Flowchart, automaton, tree, graph, class diagram | 0: just draw; holding to snap is optional |
| UML class box template | 2 (+ → UML class) |
| Function plot | 0 to sketch, or 2 (+ → Plot) and then type f(x) |
| Code | 0 to write, or 2 (+ → Code) and then type |
| Mark something as unclear | 0 (draw a circled ? in the margin) or 3 (lasso tool, circle the ink, Mark → ?) |
| Board photo from the phone | 4: Photo on the Now card, the camera's shutter and confirm, then "Add to VL 9". It appears on the convertible within ≤ 5 s p95 (target) |

**J3. After the lecture** (any device; the phone works too)

| Step | Taps |
|---|---|
| Typeset header "7 to check" opens the check list | 1 |
| For each uncertain block: pick an alternative, or Edit and type | 1 each |
| Card inbox "6 new cards from VL 9": Accept all | 1 |
| ⋯ → Export → Study PDF, then the system share sheet or save dialog | 3 |
| Exercise sheet: drop the sheet PDF, then "Create sheet 5" with the due-date chip confirmed | 1 |
| Sheet header → Hand in: a PDF with the group header, then share or save | 2 |

**J4. Exam preparation**

| Step | Taps |
|---|---|
| Phone home screen, "23 cards due": the review starts | 1 |
| Per card: Show answer, then Again or Got it | 2 |
| Course → Study: lists Unclear (5), Important (31), To do (2), and the outline | 2 |
| Search "pumping" with the chips Course: ThI and Type: Theorem | 2 + typing |
| v1.1: pin blocks to get a study-sheet PDF; an empty A4 template at true size for exams that require a handwritten sheet [research:stem B] | n/a |

**J5. Group work**

| Who | Step | Taps |
|---|---|---|
| Owner (admin), once | Settings → People → Invite: a QR code or link with a code valid for 7 days | 3 |
| Owner, once | Give the friend network access to the server: Tailscale machine sharing or a WireGuard peer, set up outside Paigares (unverified details) | n/a |
| Owner | Course ⋯ → Share → Lena → Share ("Can edit" preselected) | 4 |
| Lena | Join a home server → scan the QR → Join (name prefilled) → open the course | 4 |
| Both | Write on the same page. Lena's strokes appear at her pen-up within ≤ 2 s p95 on a direct connection and ≤ 5 s via a relay; her initial shows in the header | 0 |

**Browsers.**
- **Mode (a).** On an iPad in the library, open `https://paigares.<tailnet>.ts.net` (HTTPS through `tailscale serve` [research:sync P1-10]). Sign in by Tailscale identity or a one-time code, then Home → course → session (2 taps). Read, fix and write with the Pencil.
- **Mode (b).** The same pages are read-only. Search, export and card review still work, because they change only the person's private data.

### 3.5 Quality bars (non-functional requirements)

| Bar | Budget | Source |
|---|---|---|
| Pen to screen, median | ≤ 40 ms at 60 Hz, ≤ 25 ms at 120 Hz, measured with a camera | [research:ink], [critic] |
| App's share of ink latency | p95 ≤ 4 ms per input event | [research:quality R1-1] |
| Cold start to a writable page | ≤ 1 s on desktop; time to full display ≤ 2 s on a 4 GB Android phone | R1-6 |
| Open a 100-page course | First page writable in ≤ 300 ms (desktop) or ≤ 700 ms (Android), whatever the page count | R1-7 |
| Stroke saved | On disk ≤ 50 ms p95 after pen-up; a hard kill loses at most the last stroke | R1-9 |
| Line typeset, counted from the end of the 1.5 s wait | p50 ≤ 2 s and p95 ≤ 4 s on an 8-thread CPU; ≤ 1 s with a GPU | R1-10, [critic] |
| Sync to another device | p95 ≤ 2 s direct, ≤ 5 s through a relay | R1-11 |
| UI action (switch tool, open menu, next card) | p95 ≤ 100 ms | R1-5 |
| Phone memory while editing | ≤ 350 MB for the app plus its renderer | R1-8 |
| Local search over one semester | First results ≤ 150 ms | Own target |
| Idle | No timers or animation frames running | R1-12 |

## 4. Organisation model

### 4.1 Levels
The student sees three levels: Course, Session, Page. The semester is a date range, not a folder.

| Level | How it is created | Fields | What happens automatically |
|---|---|---|---|
| Semester | Never by hand | WiSe 1 Oct–31 Mar, SoSe 1 Apr–30 Sep | Once a new semester starts, courses with no session for 30 days move under "Earlier semesters" |
| Course | "New course", asking only for a name | Name, short name, subject profile, notes language, colour, paper and format, lecture times, code language, members | Short name from the initials ("ThI"); profile guessed from the name; a distinct colour; lecture times learned |
| Session | Automatically at a lecture time, or "New lecture / tutorial / sheet" | Kind, number per kind (editable in the header), date, start, end, title, pages | Number, date, time window; title taken from the first heading; an empty session is removed when its time slot ends |
| Page | Automatically, when writing reaches the end of the last page | Paper, format, background (a PDF page or none) | Pages are appended; endless pages grow |

### 4.2 Sessions, lecture times and the Now card
- **Learning lecture times.** A time slot is a weekday, a time window and a kind. It is learned when two sessions of a course start within 30 minutes of each other on the same weekday. The course page shows it as "Usually Tue 10:15–11:45", with Edit and Forget.
- **What the Now card shows.** It shows, in this order:
  1. the session whose slot contains the current time, from 15 minutes before it starts;
  2. otherwise the next slot within 2 hours;
  3. otherwise "Continue …" for the session last edited.
- **Opening a course during its slot** opens today's session, creating it if needed.
- **Items that arrive without a page,** such as phone photos, are placed by time [research:extras P0-1]:
  - They go to the session whose window (10 minutes before start to 15 minutes after the end) contains their capture time.
  - The capture time is corrected by the phone's clock offset to the server, measured at every sync.
  - Outside any window, a photo goes to the latest session of the course the camera was opened from. Failing that, it goes to the home-screen inbox with a one-tap course suggestion.

### 4.3 Exercise sheets
- **Creating a sheet.** Drop or import the sheet PDF into the course.
  - If the file name or first page contains Blatt, Übungsblatt, Übung, Aufgabenblatt, Sheet, Exercise or Assignment plus a number, Paigares suggests "Übungsblatt 5"; one tap creates it.
  - Due dates written as "Abgabe bis …" or "Due …" appear as a chip. The student confirms the date or types another; typed dates are parsed tolerantly (skill: ui-ux-date).
- **Layout.** The sheet's pages come first, then solution pages on the course's paper. Headings such as "Aufgabe 1" or "Task 1" form the sheet's outline.
- **Reminder.** The home screen shows "Blatt 5 · due Thu 10:00" from three days before the due date until the sheet is handed in.
- **Hand in.**
  - The solutions are exported as a typeset PDF. If readings are still unchecked, the hand-in screen says "3 readings unchecked" and offers "Hand in as handwriting" or "Check first".
  - The PDF header lists course, sheet number, names, student IDs, tutorial group and date. The default file name is `Blatt05_Mueller_Schmidt.pdf`.
  - Group members are remembered per course.
- **Not in v1:** a tally of points and deadline notifications.

### 4.4 Marks
Marks are private to each person (§7.3). A mark recognised in the margin appears at once in the typeset view, with an Undo chip; nothing else moves.

| Mark | Meaning | Set by | Where it is listed |
|---|---|---|---|
| ★ Important | Relevant for the exam | Lasso → Mark; the block menu in the typeset view; a drawn star or circled ! left of a block | Study tab; search chip; ★ formulas become card suggestions |
| ? Unclear | Ask in the tutorial | The same routes, or a circled ? | "Unclear" list per course, ordered by session |
| ☐ To do | Follow up later | The same routes, or a box drawn at the start of a line. Tick it with the pen or in the list | Study tab; home row "To do 3" |

### 4.5 Outline and numbering
- The outline is built from headings (underlined, written larger, or numbered like "2.1"), definitions and theorems. It sits at the top of each session's typeset view and in the course's Study tab, and PDF bookmarks mirror it.
- Numbers count per session: "Definition 9.2" is the second definition in session 9. Exports use the same numbers (`\numberwithin`).

### 4.6 Subject profile
Each course has one profile, guessed from its name and changeable with one tap. The profile orders the "+" sheet, tells the recogniser what to expect, and sets the default code language. The code language is remembered per course after the first change; the Java defaults are an assumption, since some universities teach Python first.

| Profile | "+" sheet starts with | Recogniser expects | Code language |
|---|---|---|---|
| Theoretische Informatik | Truth table, Table | Circles → automaton; grammars | none |
| Algorithmen und Datenstrukturen | Code, Table | Circles → tree or graph; pseudocode | Java |
| Programmierung | Code | Code rather than pseudocode | Java |
| Logik, Diskrete Mathematik | Truth table, Table | Proofs, sets | none |
| Technische Informatik, Rechnerarchitektur | Truth table, Table | Columns of digits, tables | C |
| Betriebssysteme | Code, Table | State diagrams | C |
| Datenbanken | Table, Code | Tables, SQL, ER diagrams (v1.1) | SQL |
| Softwaretechnik | UML class, Code | Boxes with dividers → class | Java |
| Rechnernetze | Table | Layer stacks; sequence diagrams (v1.1) | none |
| Analysis | Plot, Matrix | Axes → function plot | none |
| Lineare Algebra | Matrix, Plot | Brackets → matrix | none |
| Stochastik | Plot, Table | Trees with probabilities | none |
| Allgemein | Photo, Text | Nothing special | none |

### 4.7 Automatic, or one tap

| Happens automatically | Takes one tap |
|---|---|
| Assigning courses to semesters; creating the session at its time slot, with number, date and window; adding pages | Accepting suggested cards ("Accept all") |
| Block types, outline, numbering, readings | Confirming a type chip that is marked unsure (class diagram, code language) |
| Placing phone photos by time | Confirming a detected exercise sheet and its due date |
| Learning lecture times (shown and editable) | Setting a mark (or zero taps by drawing it) |
| Card suggestions go to the inbox | Moving a misplaced item with "Move to…" |
| Detecting sheets and due dates (as suggestions only) | Sharing a course |

## 5. Lecture content catalogue

### 5.1 How content works
- **Blocks.** Every recognised region becomes a block: type, stroke IDs, area, reading, confidence, alternatives, corrections and marks [research:stem P0-1].
- **How content is created:**
  - **W**: just write;
  - **H**: holding the pen to snap a shape helps;
  - **+**: a template from the "+" sheet.
- **Recognition approach** [research:lecture]:
  - **A**: automatic;
  - **C**: detected, then confirmed with one tap when unsure (the chip shows a quiet dot);
  - **I**: a template you write into;
  - **S**: kept as a smoothed vector sketch with its labels read.
- **Coverage floor.** Every content type works in v1 at least as S. The tiers only decide how much structure is recognised.
- **Where corrections happen.** Tap the block in the typeset view, or lasso the ink and use Type or Read again. There are no permanent chips in the margin [critic, Correcting a reading].
- **Preview.** KaTeX renders maths and Paigares' own SVG renders diagrams and plots, both in theme colours. The Study PDF reuses the same SVG, so screen and PDF match.

### 5.2 Version 1

| Content | Create | Rec. | One-tap corrections | LaTeX (package) | Preview |
|---|---|---|---|---|---|
| Running text, headings, lists, framed results | W | A | Type chip (text, heading, list); word alternatives | article; frames with `tcolorbox` | Styled text |
| Inline and display maths, set-builder notation, O(·) | W | A + check list | Symbol alternatives, LaTeX field, rewrite with the pen | amsmath, amssymb, mathtools | KaTeX |
| Derivation chains (lines starting with =, ≤, ⇒, ⇔) | W | A | Split or join lines | `align*` | KaTeX, aligned |
| Definition, Satz, Lemma, Korollar, Beispiel, Bemerkung, Merke, Beweis; induction steps IA/IV/IS | W, with the keyword at the start of the line (`static/js/latex.js:14-23`) | A | Environment chip | amsthm, numbered per session | Titled block |
| Matrices, vectors, systems of equations, augmented matrices | W, or + Matrix | A (small); C (elimination chains with row operations) | Bracket type, augmenting bar, row-operation column | amsmath `pmatrix`/`bmatrix`, `array` | KaTeX |
| Tables: comparisons, complexity, traces | W (draw a grid), or + Table | A | Header row, column alignment | booktabs; a ruled `tabular` if every inner line is drawn | HTML table |
| Truth tables | W, or + Truth table (inputs filled in for up to 4 variables) | A | 0/1 ↔ w/f, output separator | `array` + booktabs | HTML table |
| Number systems, two's complement, written arithmetic | W | A, as a table or maths | Alignment | `array` | KaTeX |
| Grammars and BNF, regular expressions, FIRST/FOLLOW, relational algebra | W | A, as maths lines | Symbol alternatives (→, \|, ε) | `align*` | KaTeX |
| Automata: DFA, NFA, ε-NFA, PDA, TM, Mealy/Moore, Markov chains, process states | W, H | A | Tap a node for start or accepting; tap an edge end for its arrowhead; label alternatives | TikZ `automata`, `arrows.meta`, `positioning` | SVG |
| Flowcharts, activity diagrams | W, H | A | Cycle a node's shape; arrowhead; dashed line | TikZ `shapes.geometric` | SVG |
| Trees: BST, AVL, red-black, heap, trie, parse tree, AST, game tree | W | A | Root, child order, node colour (red ink gives a red node) | `forest` | SVG |
| Graphs: weighted, directed, Hasse diagrams, BDDs, network topologies | W, H | A (C for Hasse and BDD) | Directed ↔ undirected, weight alternatives | TikZ at the drawn positions | SVG |
| UML class and object diagrams | W, H, or + UML class | C | Cycle the edge end (→ ▷ ◇ ◆ none); dashed; edit a member | TikZ `shapes.multipart`, `arrows.meta` | SVG |
| Function plots | W (axes and curve), or + Plot | S for sketches; I for exact plots | Exact ↔ sketch; domain | Sketch: TikZ `plot[smooth]`; exact: `pgfplots` | SVG plotter |
| Code: Java, C, Python, Haskell, SQL, assembly | W, or + Code (typed) | C + language chip | Language; token alternatives at parse errors | `listings` | Highlighted monospace |
| Pseudocode (falls/solange/für, ←) | W | C | Keyword language | `algpseudocodex` | Styled monospace |
| Anything else: Venn diagrams, layer stacks, geometry, memory layouts… | W, H | S | The type chip offers whatever the recogniser can do | TikZ paths, or embedded vector ink | SVG |
| Board photos, slides, images | + Photo, + PDF, paste | n/a | Filter, corners | `graphicx` | Image |

### 5.3 Version 1.1, and sketch only
In v1 all of these already work as sketches with their labels read.

| Content | Create | Rec. | LaTeX (package) | Note |
|---|---|---|---|---|
| Proof trees (natural deduction, sequent calculus), resolution, Fitch proofs | W | C | `bussproofs` | Inference bars look like fraction bars [research:lecture] |
| K-maps (KV-Diagramme) | + K-map, with Gray-code labels filled in | I | `kvmap` | |
| Logic gates and circuits (IEC &, ≥1, =1) | + Gates: a stencil where wires snap | I | `circuitikz` or TikZ `circuits.logic.IEC` | |
| Timing diagrams | + Timing grid | I | `tikz-timing` | |
| Bit fields, IEEE 754, packet headers | + Bit field | I | `bytefield` | |
| ER diagrams (Chen, crow's foot) | W, H | A via the node-link recogniser plus ellipses; C for the notation | TikZ `er` | In v1 they come out as the same shapes and lines |
| UML sequence diagrams, message sequence charts | W | C (arrows snap to lifelines) | Plain TikZ | |
| Arrays, sorting traces, hash tables, linked lists, stack and heap | W | C | TikZ `rectangle split`, `matrix` | In v1 a row of boxes reads as a one-row table |
| Turing tape, configurations | + Turing tape | I | TikZ `matrix`, `chains` | |
| CYK triangle, DP tables with arrows, LR tables | + CYK; W | I / A | `tabular`, TikZ `matrix` | |
| Venn and Euler diagrams | W | C | `venndiagram` (up to 3 sets) | The v1 sketch is already close |
| Nassi–Shneiderman diagrams | W | C | `struktex` (licence unverified) | |
| B-trees, probability trees, recursion trees | W | C | `forest`, TikZ `rectangle split` | |
| Pipelines, Gantt charts, memory and page-table layouts | W, or + Gantt row | C / I | TikZ | |
| Histograms, distributions, box plots | + Plot with data | I / S | `pgfplots` | |
| Sketch only, never structured: commutative diagrams, Petri nets, BPMN, mind maps, railroad diagrams, 3D surfaces | W | S | TikZ paths | Rare (P3) |

### 5.4 Flow: flowchart
1. **Draw the shapes.** A rounded box for Start and Ende, rectangles for steps, diamonds for decisions, a parallelogram for input and output.
   - Optionally, hold the pen still for 0.5 s at the end of a shape stroke. A clean outline previews; lifting the pen accepts it, and the Undo chip brings back the original stroke.
2. **Draw the arrows.** Write "ja/nein" or "yes/no" next to the arrows leaving a diamond.
3. **Write the labels** into the shapes ("i := 0", "i < n?").
4. **0.3 s after pen-up,** the geometry analysis groups shapes, arrows and labels into one Flowchart block. Diamonds plus yes/no make it automatic (A). The side-by-side view shows the SVG at once, with grey placeholders for the labels.
5. **After 1.5 s without writing,** each label crop is read at 64 image tokens; labels that look like maths go to the formula reader. Labels fill in one by one. An uncertain label gets a dotted underline and goes to the check list.
6. **Fix in the typeset view:**
   - tap a shape to switch to the next shape type;
   - tap an arrow end to change or remove the arrowhead;
   - tap an arrow to toggle solid and dashed;
   - tap a label for alternatives or to edit it;
   - tap the type chip to change it to Graph, Automaton or Sketch.
7. **Export.** TikZ with `shapes.geometric` and `arrows.meta`, at the drawn positions snapped to 0.5 cm. Markdown (v1.1) uses Mermaid `flowchart TD`.

Taps: none when everything is read correctly, one per correction.

### 5.5 Flow: UML class diagram
1. **Draw a class box:** a rectangle with one or two horizontal dividers. Alternatively, + → UML class (2 taps) places an empty three-part box sized to the course's handwriting.
2. **Fill it in.** The class name goes at the top, with «interface» or «abstract» above it. Attributes such as "− name: String" go in the middle, operations such as "+ getName(): String" at the bottom.
3. **Draw the relations:**
   - hollow triangle: generalisation;
   - dashed line with a hollow triangle: realisation;
   - hollow diamond: aggregation;
   - filled diamond: composition;
   - open arrow: association;
   - dashed arrow: dependency.

   Write multiplicities (1, 0..*, *) and role names near the ends.
4. **After pen-up,** boxes with dividers suggest "Class diagram" (C). A confident result is accepted as is; an unsure one shows a quiet dot, and one tap confirms it.
5. **Members are read line by line** and normalised with a small UML line grammar: visibility, name, type, parameters.
6. **Fix:**
   - tap an edge end to cycle →, ▷, ◇, ◆ and none;
   - tap the edge to toggle solid and dashed;
   - tap a member for alternatives or to edit it;
   - tap a class name to make it abstract (italic) or an interface.
7. **Export.** Plain TikZ (`rectangle split`, `arrows.meta`). No `tikz-uml`, which has no licence and is not on CTAN [research:lecture rec 8]. Markdown (v1.1) uses Mermaid `classDiagram`.

Taps: 0–2 in a typical case.

### 5.6 Flow: function graph (Analysis)
**Path A: sketch.**
1. Draw two axes with arrowheads; holding the pen snaps them straight. Add tick marks and numbers, and write x and y.
2. Draw the curve, hatch an area, draw an asymptote dashed, and write "f" and "y = 1".
3. The geometry analysis recognises two perpendicular arrows with ticks as axes and creates a "Function plot (sketch)" block (S):
   - the curve is kept as a smoothed path in axis coordinates;
   - hatching becomes a fill;
   - dashed lines become asymptotes.

   The preview is an SVG in theme colours.
4. If "f(x) = …" is written in the block or right above it, the chip offers "Plot exactly f(x) = x² e^{−x}" (1 tap). The typeset view and the export switch to an exact plot over the drawn axis range, and the ink stays as it is. "Use sketch" switches back (1 tap).

**Path B: template.**
1. + → Plot (2 taps). An axes frame appears with a field "f(x) =" and the domain −5 to 5.
2. Type the function, or write it into the field with the pen, where it is read as a formula. "Add function" adds another curve.
3. The preview plots as you type, and the student can annotate on top in ink.

**Export.** An exact plot becomes `pgfplots` `\addplot[domain=a:b]{…}` (compat 1.18); a sketch becomes TikZ `\draw plot[smooth]`; Markdown gets an SVG.

**Plotter.** It evaluates a fixed set of functions in the Rust core: polynomials, rational functions, sin, cos, tan, exp, ln, √ and |x|. There is no computer algebra, and math.js is not used because it bundles LGPL code [research:extras F9].

### 5.7 Flow: code snippet
**Path A: handwritten.**
1. Write the code with your usual indentation.
2. The geometry analysis spots a code candidate from braces, semicolons, keywords and regular indentation steps. It shows the chip "Code · Java" (the course default), with a quiet dot when unsure. One tap confirms, or picks one of 3 ranked languages or "Other".
3. Lines are read with the code prompt. Indentation comes from where each line starts on the page, not from the model [research:recognition P2-9].
4. **Checking the code.**
   - v1 parses Java, C, Python and SQL with tree-sitter grammars (licences to check). Tokens near a parse error are underlined.
   - Keyword typos ("pubIic") get the fix as the top alternative with a dotted underline; nothing is replaced silently.
5. The typeset view shows monospace text in the theme's syntax colours.

**Path B: typed.**
1. + → Code (2 taps) opens a code box with the course's language chip.
2. Type on a keyboard. The editor is CodeMirror 6, loaded only when needed. Pen writing inside the box is read as code.

**Export.** `listings` with `language=…`; Markdown (v1.1) gets a fenced block. Never `minted`, because it needs shell-escape [research:stem].

**Pseudocode** follows the same flow with the language "Pseudocode". It exports to `algpseudocodex`, with German or English keywords according to the course language.

### 5.8 Maths details
- **Formulas.** Whether a line is a formula or text is decided from the strokes: fraction bars, raised and lowered parts, density of symbols. Formulas go straight to the formula reader, so nothing is read twice [research:recognition P1-6].
- **Derivations.** Consecutive lines starting with =, ≤, ≥, ⇒ or ⇔ become one `align*`, aligned at the relation sign. Copying takes the whole chain [research:stem P0-3].
- **Matrices.**
  - Brackets around a grid of entries give `pmatrix` or `bmatrix`, and a vertical bar gives an augmented `array`.
  - Row operations written to the right of a row ("II − 2·I") become a note column.
  - Gaussian elimination chains with ∼ between matrices stay in one aligned display.
- **Proofs and induction.** "Beweis:" or "Proof:" opens a `proof` environment, and □ or "q.e.d." closes it. The induction steps IA, IV and IS (Induktionsanfang, Induktionsvoraussetzung, Induktionsschritt) become labelled steps.
- **Decimal commas** stay as written (§8.4).

## 6. Recognition and correction

### 6.1 After pen-up

| When | What happens | Where it shows |
|---|---|---|
| 0–50 ms | The stroke is saved, then sent in a 200–500 ms batch | Ink view only |
| ≈ 0.3 s idle | Geometry analysis of the touched band in a background worker (Rust/WASM, on every device, no model): lines, blocks, tables, diagram structure, mark symbols, formula or text | Typeset view: structure with placeholders |
| 1.5 s idle on that block | A reading job is queued, keyed by stroke hash, kind, language, model version and prompt version. Priority: the block just written, then the visible page, then the rest. The job is cancelled if the strokes change [research:sync P1-7] | A "reading…" dot in the typeset view |
| +2 s p50 / +4 s p95 on a CPU server, +1 s with a GPU | The reading is stored in the page as data and synced. Any participant with a reader may produce it | The typeset text replaces the placeholder |

### 6.2 Where reading happens
- **Device setting** "Read handwriting": Automatic, This device, Home server or Off.
  - Automatic means this device, if its models are installed and it runs a desktop OS or is charging. Otherwise the home server, if it offers reading. Otherwise the block waits.
- **Models by device** [research:recognition P2-10]:
  - server or strong desktop: Qwen3.5-2B Q8;
  - laptop with 16 GB: Q4_K_M;
  - laptop with 8 GB: Qwen3.5-0.8B;
  - phone: the server.
- **One job at a time.** Each machine has one scheduler, and a CPU runs one model job at a time; two model servers on the same cores caused p90 times of 6–15 s in 0.3 [critic].
- **Without any reader** the app still works: headings, lists, tables and diagram structure come from geometry alone, unread blocks export as vector ink, and a chip "12 blocks waiting for a reader" shows only while the queue is not empty [research:recognition P2-11].

### 6.3 Confidence
- Confidence comes from llama-server's token probabilities. A block is uncertain when any token falls below the threshold, which starts at 0.75 and is then calibrated on the golden set [research:stem P0-5].
- Uncertain tokens get a dotted underline in the warning colour, in the typeset view only.
- A reading KaTeX cannot parse gets a solid underline, and the block shows its ink in the typeset view; broken output is never rendered.
- During the lecture the ink view stays clean, and the writing toolbar shows no counter. The count "7 to check" appears only in the typeset view's header.

### 6.4 The check list (Prüfen / Check)
- **Entry points:** the session header ("7 to check"), the course's Study tab, and the phone's home row ("Check 12").
- **Order:** one item per uncertain block, lowest confidence first, grouped by session.
- **What an item shows:**
  - the ink crop;
  - the rendered reading, where each uncertain symbol can be tapped;
  - up to three ranked alternatives as rendered chips of at least 48 px;
  - buttons Accept, Edit (a LaTeX field with live preview and snippets) and Change type;
  - for pen users, a pad below where they can rewrite the crop; only those new strokes are read.
- **Where alternatives come from:**
  - the model's top 5 at each uncertain position;
  - a confusion table: x/×/χ, 1/l/\|, 0/O/o, v/ν, u/μ, ε/∈, z/2, S/5, t/+;
  - from v1.1, re-ranking by the person's own past fixes.
- **Keyboard:** 1, 2, 3 pick an alternative, Enter accepts, E edits, J and K move between items.
- **Repeated readings.** When the same wrong reading occurs elsewhere in the course, the item offers "Same fix for 4 identical readings in this course" (1 tap).
- **Re-reading one part.** Lasso a sub-expression in the ink and choose "Read again"; only that crop is read.
- **When the list is empty** it says "Nothing left to check."

### 6.5 Rules
1. **Ink is the record.** Readings, types and typeset output are derived and can be rebuilt. Deleting a reading never deletes ink. Unread blocks export as vector ink.
2. **A user's correction is never overwritten** by a machine reading, a re-read or a model upgrade.
3. **Machine readings are replaced only by newer machine readings,** for example after a better model or changed strokes. Each batch is listed in the check list as "Re-read with <model>: 12 blocks changed", and each change can be reverted (skill: ui-ux-passive `status.conflict`).
4. **Corrections survive ink edits.**
   - A correction is anchored to the block's area (at least 50 % overlap) and to stroke IDs. In 0.3 it was keyed to a hash of all strokes, so any change lost it [research:current §3].
   - If the strokes under a correction change, the correction stays and the block appears in the check list as "Ink changed since your fix".
5. **Two people correct the same block at once:** the later correction wins, and the earlier one becomes the first alternative in both people's check lists.
6. **Provenance is visible.** Block ⋯ → "Read by home server · Qwen3.5-2B · 13 Dec 10:42".
7. **No dialog, sound or vibration while writing.**

## 7. Feature specs

### 7.1 Board photo
**Capture**
- **Phone:** the Now card's Photo button, or ⋯ → Insert → Photo. Android opens the system camera through a file input with `capture`, which wry already supports, so no plugin is needed [research:extras F7].
- **Convertible and desktop:** + → Photo uses the camera where the WebView allows it, otherwise a file. Paste and drop always work.

**Processing** (Rust core, on the device that took the photo)
1. Detect the board's four corners automatically. The four handles are at least 48 px, and "Reset corners" undoes changes.
2. Correct the perspective with `imageproc` 0.27 (MIT), using `Projection::from_control_points`.
3. Apply a filter, preselected by brightness: Original, Whiteboard (also for paper) or Blackboard.
   - Cleaning divides the image by a heavily blurred copy and stretches the contrast. The Blackboard filter inverts the image first.
   - The option "Transparent background" lets the board writing sit on any theme's paper like ink [research:extras P1-5].
4. Downscale to at most 2,560 px on the long side and save as JPEG at quality 85 with all EXIF removed, GPS included: about 0.4–0.8 MB.
   - The original is kept for 30 days so corners and filter stay editable, then dropped. Fixes happen in the first days, and phones have little room.

**Placement**
- The photo joins its session by time (§4.2) and appears on every device that holds the course.
- **Ink view:** a card about 25 % of the page width sits in the margin beside the strokes written within ±30 s of the capture. A 30 KB preview travels first.
- **Typeset view:** a figure after the paragraph written at that time, captioned "Tafel 10:42" or "Board 10:42".
- **On the writing device** the card fades in once over 150 ms (no animation with reduced motion). There is no sound and no dialog, and the page does not scroll.
- **Tapping the card** opens a full-screen viewer with pinch zoom and these actions:
  - Place on page: drag and resize; ink can annotate on top;
  - Edit corners or filter;
  - Delete, with an Undo chip;
  - Move to…
- **Offline:** the phone shows "Waiting to sync · will appear in VL 9" (skill: ui-ux-passive `status.offline`).
- **Budgets** (own targets): processing on the phone ≤ 1.5 s; from capture to the card on the convertible ≤ 5 s p95.

### 7.2 Flashcards
**Sources**

| Source | Front | Back | Kind |
|---|---|---|---|
| Definition block | The defined term, or "Definition 9.2" if no term is found | Definition, typeset, plus the ink crop | Basic |
| Satz, Lemma or Korollar block | Name or number ("Satz 9.3 · Pumping-Lemma") | Statement, without the proof | Basic |
| ★ formula | The formula with its right side hidden | The full formula | Cloze |
| Lasso → Make card | The nearest heading or term (editable) | The selection | Basic. "Hide parts" turns it into a cloze by tapping words or symbols in the typeset reading |

**Inbox and links to the notes**
- Suggestions collect per session. After the session they appear as "6 new cards from VL 9", with Accept all or Review one by one (Keep or Skip).
- Each card stays linked to its source block:
  - a corrected reading updates the card;
  - a deleted block suspends the card, with a note saying why;
  - while the source still has uncertain readings, the back shows the ink crop, so nobody learns from a wrong reading.

**Scheduling**
- FSRS through the `fsrs` crate 7.0.0 (BSD-3-Clause) in the Rust core, with default parameters and a target retention of 0.90.
- 20 new cards per day (a setting); due reviews are unlimited.
- Each review is stored as an event (card, time, grade, device, person) that is only ever appended. Merging is a union, and each card's state is recomputed from its events, so reviews done offline on the phone sync without conflicts [research:extras P2-9].
- Due cards from all courses are mixed; a course's Study tab shows only that course.

**Review on the phone**
- Start from the home row "23 cards due" (1 tap), or from a course's Study tab with "Study 8 cards".
- The front fills the screen, with a full-width "Show answer" button at the bottom, within thumb reach.
- The back shows the typeset answer; an "Ink" toggle shows the handwritten crop.
- Two buttons at least 56 px tall rate the card: "Again" on the left, "Got it" on the right.
  - FSRS accepts any of its four grades, so using only two is valid. Leaving out Hard and Easy means one decision less per card; the usability test checks this.
- "Undo" for the last grade sits at the top left. ⋯ offers Edit card, Hide card for me, Go to note.
- Keyboard: Space shows the answer, 1 is Again, 2 is Got it, U undoes.
- At the end: "Done for today. Tomorrow: 14 cards."

**Sharing.** The deck belongs to the course and is shared with its members. Review history, hidden cards and the daily limit are private.

**Anki export (v1.1)**
- One `.apkg` per course, written with `genanki-rs` 0.4.0 (MIT, no release since 2023) or a small writer of our own.
- Note types Basic and Cloze.
- Each note's id is a hash of course ID and card ID, so exporting again updates cards instead of duplicating them.
- Maths uses `\(…\)` and `\[…\]`, and `}}` inside cloze maths is escaped. The ink crop goes on the back as an image. Review history is not exported.
- Fallback: a TSV file with `#separator:tab`, `#html:true` and `#guid column` headers [research:stem E].

### 7.3 Collaboration
**Accounts and roles**
- **Admin.** The first account on a server is the admin, set up with a one-time code printed in the server log. The admin invites others with a QR code or link carrying a one-time code valid for 7 days. Members cannot administer.
- **Each account** has a display name, an initial and colour for presence, its own devices (each with a token that can be revoked), and a private library.
- **Roles per course:**
  - Owner: can share and delete;
  - Can edit;
  - Can view: may read, search, export, set private marks and study the course's cards.
- **Network.** Paigares does not run the VPN. A friend reaches the server through Tailscale (the owner shares the machine with the friend's account, or adds them to the tailnet) or through a WireGuard peer (unverified details). The join screen checks "Can this device reach the server?".
- **Web sign-in.** By Tailscale identity headers behind `tailscale serve`, otherwise by a one-time code. Passkeys come later; webauthn-rs is MPL-2.0, which the licence rule allows if unmodified.

**Sharing and removing access.** Sharing follows J5. To remove someone, open Share, pick the person and choose Remove (Undo for 10 s). Their devices stop syncing the course at the next contact. Copies already on their devices stay readable, and the screen says so.

**What the second person sees while the first writes (v1)**
- Lena's strokes appear on Jonas's screen when she lifts the pen, in her ink colours, within ≤ 2 s p95 on a direct connection and ≤ 5 s through a relay.
- The page header shows the initials of everyone who has the page open. A small pen beside an initial means that person wrote here in the last 10 seconds.
- Remote strokes go into the finished-ink layer, never into Jonas's stroke in progress. His view never scrolls or zooms by itself (skill: ui-ux-passive `status.live`).
- If Lena erases strokes that are inside Jonas's lasso selection, they leave the selection and a note says "Lena changed 3 strokes in your selection".
- Readings, the typeset view and the outline update block by block.
- v1.1 adds strokes shown while they are drawn (every 50 ms), a hint "Lena is writing below ↓" and follow mode.

**When both edit offline**
- Every stroke is its own entry, so ink from both is kept. Overlapping ink stays overlapping; Paigares never moves ink.
- After reconnecting, a single note "Lena wrote on 2 pages while you were offline · Show" highlights her strokes for 5 seconds.
- Typed text merges character by character.
- Page order merges as a movable list. 0.3 lost one of two reorders made at the same time [research:sync 1.1].
- A page deleted by one person and written on by the other comes back, with a note. Undo reverts only your own changes.

**Private and shared data**

| Shared with the course's members | Private to each person |
|---|---|
| Pages, ink (with author), typed text, PDFs, photos | Marks ★ ? ☐ |
| Readings, corrections, block types, outline | Card review history, hidden cards, daily card limit |
| Sessions, lecture times, course settings, exercise sheets and their submission header | Saved pens, theme, gestures, handedness, device settings |
| The course's card deck | Fix statistics used to rank alternatives; search history; last reading position |

**Built in from day one, even for a single user**
- Stroke IDs come from a per-device ID plus a counter, or UUIDv7. In 0.3, shared device numbers let two windows or two browsers overwrite each other's ink [research:current §3.1].
- Every stroke records its author, and undo works per person.
- Private data lives in a separate document per person.
- Access is checked when a client joins a course's document [research:sync P2-13].
- Presence uses Loro's ephemeral store.
- Recognition on the server takes turns across people, with the page someone is looking at first [research:sync P1-7].

### 7.4 Export

| Format | Contents | Options | Works on | Tier |
|---|---|---|---|---|
| Study PDF | Course and session headings with dates; outline as bookmarks; typeset blocks with numbered environments; diagrams and plots as vectors; code; photos; slides; unread blocks as vector ink; tagged PDF | Typeset only, or typeset beside the ink; print (light) or screen (theme); A4 or phone width; one session, the course, or a selection | Every device offline if the Typst spike passes, otherwise desktop and server | v1 |
| Handwriting PDF | Ink on its paper pattern with slides underneath as vectors; highlighter and pencil included; endless pages cut into A4 | Include pencil (on by default) | All | v1 |
| LaTeX project (.zip) | `main.tex`, one file per session, figures (photos, sketches as PDF), slides, and a preamble with only the packages used | none | All | v1 |
| LaTeX PDF | The project above, compiled with LuaLaTeX or pdfLaTeX in a sandbox | none | Server with the TeX container (mode a) | v1 |
| Submission PDF | Header with course, sheet, names, student IDs, group and date; solutions typeset or as handwriting | Typeset or handwriting; file name pattern | All | v1 |
| Copy a formula or derivation | LaTeX inline `$…$`, display `\[…\]` or an aligned chain; Typst; PNG or SVG image | Remembers the last format | Desktop. Android copies text only; images go through the share sheet [research:stem F] | v1 |
| Archive (.zip) | JSON per page with strokes, timestamps, readings and corrections; all files; .tex | none | All; can be imported again; also the backup format | v1 |
| Markdown (Obsidian style) | Front matter, `$`/`$$` maths, Mermaid for flowcharts, class and state diagrams, SVG for sketches and plots, callouts for definitions | none | All | v1.1 |
| Anki | See §7.2 | | | v1.1 |
| Typst source, study sheet | Built-in Typst only; pinned blocks in 2–3 columns of A4 | | | v1.1 |
| InkML, Xournal++ `.xopp`, copy for Word (MathML) | | | | later |

**LaTeX rules.**
- The project compiles unchanged with pdfLaTeX and LuaLaTeX on Overleaf: no `fontspec`, no `minted`, no shell-escape, and `listings` for code.
- German courses add `babel` with `ngerman`, `csquotes` and `icomma`. Theorem names follow the course language [research:stem P0-4].

**Where export lives.** ⋯ → Export on a session or course, at most 3 steps; "Hand in" sits on the sheet's header.

### 7.5 Search
- **One field.** On the home screen it searches all courses; Ctrl+F searches the open session. On desktop, Ctrl+K opens the same field with actions (`>`) and page jumps (`:12`) [research:ux P0-3].
- **What it finds:** readings and typed text; LaTeX, also by symbol name ("delta" finds δ); PDF text; course and session titles. Text in photos follows in v1.1.
- **Tolerance** (ported from 0.3's `search.rs` onto a SQLite FTS5 trigram index [research:current §2], [research:stack 5]):
  - typos (Damerau–Levenshtein distance);
  - umlauts and ß/ss;
  - words inside German compounds ("Übergang" finds "Zustandsübergang").
- **Results.** Grouped by course, then session. Each result shows the ink crop, the matching text highlighted, the session, page and date. Tapping jumps there and outlines the match for 1 second (a static outline with reduced motion).
- **Filter chips** below the field, each opening a short list. Inside a course, Course is preset.
  - Course;
  - Type: Definition, Theorem, Formula, Code, Diagram, Table, Photo, Slide;
  - Mark: ★ ? ☐;
  - Time: this week, this semester, all.
- **Phone offline.** It searches the courses it holds and says "3 of 7 courses on this phone · connect to search all". Online, the server searches everything.
- **No results.** "No results for 'Pumpimg'. Did you mean 'Pumping'?", plus "Clear filters" when chips are set.

## 8. Language

### 8.1 Rules
- **UI language** follows the system: a German system gets German, anything else English. Settings → Language switches it per device.
- **Notes language** is a course setting (de or en), separate from the UI language. It sets babel, the theorem names, the reader's language hint and the pseudocode keywords. Keywords are recognised in both languages regardless (`static/js/latex.js:14-23`).
- **Copy rules.**
  - The German UI addresses the student as "du".
  - Buttons start with a verb and use sentence case; no "OK", "Submit" or "Continue" (skill: vectorlab verbs).
  - Error messages never blame the user and always offer a way out.
  - §8.2 is binding: one term per thing in each language, enforced by `copy-check` in CI.
- **Layout.** German strings run about 30 % longer (assumption), so layouts are checked in German first.
- **Recognised content is never translated or localised.**

### 8.2 Glossary

| Deutsch | English | Note |
|---|---|---|
| Semester (WiSe, SoSe) | Semester (Winter, Summer) | Derived from the date |
| Kurs; Fach | Course; Subject | Subject is the course's profile |
| Termin | Session | Generic word, rarely shown |
| Vorlesung (VL); Übung (Ü); Übungsblatt (Blatt) | Lecture; Tutorial; Exercise sheet (Sheet) | Session kinds |
| Abgeben; Abgabe bis | Hand in; Due | |
| Jetzt; Mitschreiben | Now; Take notes | Home card and its button |
| Seite; Papier: Kariert, Liniert, Gepunktet, Blanko; Endlos | Page; Paper: Grid, Lined, Dotted, Blank; Endless | |
| Stift; Füller; Kugelschreiber; Bleistift | Pen; Fountain pen; Ballpoint; Pencil | Stift is a saved pen slot; the pencil is never typeset |
| Marker | Highlighter | |
| Radierer; Lasso | Eraser; Lasso | |
| Rückgängig; Wiederholen | Undo; Redo | "Wiederholen" is never used for flashcards |
| Einfügen; Vorlage; Tafelfoto | Insert; Template; Board photo | |
| Handschrift · Nebeneinander · Reinschrift | Ink · Side by side · Typeset | View switch. "Satz" is avoided (it means theorem), and so is "Geteilt" (it means shared) |
| Prüfen ("7 zu prüfen"); Vorschläge; Art | Check ("7 to check"); Suggestions; Type | Recognition check list, alternatives, block type |
| Formel; Tabelle; Wahrheitstabelle; Matrix | Formula; Table; Truth table; Matrix | |
| Diagramm; Flussdiagramm; Klassendiagramm; Automat; Baum; Graph; Funktionsgraph; Skizze | Diagram; Flowchart; Class diagram; Automaton; Tree; Graph; Function plot; Sketch | |
| Definition, Satz, Lemma, Korollar, Beweis, Beispiel, Bemerkung | Definition, Theorem, Lemma, Corollary, Proof, Example, Remark | Environments |
| Wichtig; Unklar; Zu erledigen | Important; Unclear; To do | Marks |
| Gliederung; Suche; Filter | Outline; Search; Filter | |
| Karteikarten; Karte; Lernen; Fällig | Flashcards; Card; Study; Due | |
| Antwort zeigen; Nochmal; Gewusst | Show answer; Again; Got it | Review buttons |
| Heimserver; Gerät koppeln; Synchronisiert; Offline – 12 Änderungen warten | Home server; Pair device; Synced; Offline – 12 changes waiting | |
| Handschrift lesen: Automatisch, Dieses Gerät, Heimserver, Aus | Read handwriting: Automatic, This device, Home server, Off | |
| Kurs teilen; Einladen; Besitzer; Darf bearbeiten; Darf ansehen | Share course; Invite; Owner; Can edit; Can view | |
| Exportieren; Teilen; Papierkorb; Wiederherstellen | Export; Share; Trash; Restore | |

### 8.3 Dates and numbers
Dates and numbers are formatted with the UI language plus the system region (Intl in the UI, the equivalent in Rust for exports). The clock uses 24 hours unless the region uses 12. Units are decimal SI (MB, GB).

| Item | Deutsch | English |
|---|---|---|
| Date | Di., 13.01.2027 | Tue 13 Jan 2027 |
| Date and time | Di., 13.01.2027, 10:15 | Tue 13 Jan 2027, 10:15 |
| Recent | heute 10:15 · gestern · Mo. | today 10:15 · yesterday · Mon |
| Session | VL 9 · Ü 3 · Blatt 5 | Lecture 9 · Tutorial 3 · Sheet 5 |
| Semester | WiSe 2026/27 · SoSe 2027 | Winter 2026/27 · Summer 2027 |
| Numbers | 1,5 GB · 12.345 · 85 % | 1.5 GB · 12,345 · 85% |
| LaTeX session heading | Vorlesung 9 – 13. Januar 2027 | Lecture 9 – 13 January 2027 |

Due dates are typed and parsed tolerantly ("12.11." means the next 12 November; "Do 10" means Thursday 10:00), with the format shown in the label. Detected dates appear as chips and are never applied silently (skill: ui-ux-date).

### 8.4 LaTeX language per course

| Setting | Deutsch | English |
|---|---|---|
| babel | `ngerman` (as in 0.3, `static/js/latex.js:785`) | `english` |
| Quotes | `csquotes`: „…“ | `csquotes`: “…” |
| Decimal comma in maths | `icomma`, so 3,5 gets no extra space (licence unverified) | n/a |
| Environments | Definition, Satz, Lemma, Korollar, Beweis, Beispiel, Bemerkung, Merke | Definition, Theorem, Lemma, Corollary, Proof, Example, Remark, Note |
| Pseudocode keywords | falls, sonst, solange, für, gib zurück | if, else, while, for, return |
| Induction labels | IA, IV, IS | Base case, Hypothesis, Step |

The course language decides all LaTeX settings. English terms in German notes stay as written.

## 9. Settings inventory
0.3 kept language, table style, pixel font, paper and format per notebook (`static/js/app.js:63`), plus theme and finger drawing per device. The rebuild keeps only the settings below. The pixel font (needs LuaLaTeX) is dropped from v1.

| Setting | Default | Lives | Why it remains |
|---|---|---|---|
| Language | System | Device | Some students run an English system but want German, or the reverse |
| Read handwriting | Automatic | Device | The owner's core choice: device or server reads |
| Models | None. Desktops offer the download on first start, with its size (0.8–5.3 GB) | Device | Large downloads need consent |
| Write with finger or mouse | On until a pen is seen | Device | Devices without a pen must still write |
| Keep offline (per course) | Desktop: everything. Phone: courses opened in the last 14 days, with photos and PDFs on demand (2 GB cache) | Device | Phone storage (§1.3) |
| Home server | Not paired | Device | Pairing is per device |
| Appearance | Auto (follows the system's light or dark mode) | Synced per person | Light versus dark is personal |
| Light theme; Dark theme | Paigares Light; Paigares Dark | Synced per person | The owner asked for Catppuccin, Gruvbox and others |
| Saved pens (4; phones show 1–2) | 1: fountain pen, ink colour, medium; 2: yellow highlighter; 3: blue fountain pen; 4: fine red ballpoint | Synced per person | They replace the colour and width buttons |
| Handedness | Right | Synced per person | Mirrors the bars for left-handers |
| Gestures: scribble to erase, hold to snap, two-finger undo | All on | Synced per person | Accidental input is a main reason students leave [research:competitors §1.3] |
| Name and student ID | Empty; asked inline at the first "Hand in" | Synced per person | Submission header |
| New cards per day | 20 | Synced per person | Controls the workload before exams |
| Course name | Typed at creation | Course (shared) | |
| Subject | Guessed from the name | Course | Orders the "+" sheet and steers recognition |
| Notes language | The UI language at creation | Course | LaTeX language settings |
| Paper and format | Grid, A4; the page menu can change single pages | Course | Preferences differ |
| Paper tone | Theme (Light also available) | Course | Light paper suits courses with many slides and avoids glare [research:design, open questions] |
| Lecture times | Learned | Course | Feed the Now card |
| Code language | From the subject | Course | |
| Submission group and file name | Filled at the first hand-in | Course | |
| Reading on the server | Off | Server | Switches between mode (a) and (b) |
| Web access | Edit when server reading is on, View when it is off | Server | §3.2 |
| LaTeX container | Off | Server | TeX Live is GPL, so it runs only as a separate program |
| Accounts and invites | Admin only | Server | |
| Backups | Daily at 03:00; keep 7 daily, 4 weekly, 6 monthly; warn after 7 days without one | Server | [research:sync P1-12] |

**Decided, so not settings:**
- confidence threshold and reading delay;
- toolbar layout (pinnable slots arrive in v1.1);
- table style, which follows the drawing;
- date format, which comes from the locale;
- which model handles which task (the model manifest);
- animation, which follows reduced motion;
- font size, which follows the system;
- notifications, which don't exist in v1.

## 10. Non-goals

| Not in Paigares | Why |
|---|---|
| Native iOS or iPadOS app | The owner's decision. The iPad uses the web UI, where Safari reports pen pressure [research:ink §1] |
| Cloud AI, cloud sync, accounts outside your server, telemetry | Privacy and the open-source-only rule. Crash reports stay on the device or go to your own server [research:quality R5] |
| AI chat, summaries, generated quizzes or cheat sheets | The main "AI bloat" complaint [research:competitors §1.3]. Testing yourself and spacing reviews help more than summaries (Dunlosky et al. 2013, not re-checked) [research:extras F8] |
| Solving equations, computer algebra, running code | Solving would exist only in mode (a), so features would differ by mode [research:extras F9]. Running code is a security risk |
| Audio in v1 | The owner's choice; the consent law is unverified; about 1.8 GB per semester [research:extras F4–F5]. Stroke times keep the option open |
| Editing the whole document as LaTeX | Breaks the link between ink and blocks. Edit one block at a time, or export to Overleaf [research:stem, Avoid] |
| Models that turn a whole sketch into TikZ (DeTikZify) | 8B parameters, slow, and the weight licence is not stated [research:recognition §2] |
| Floating toolbar, or a freely customisable one in v1 | A floating bar covers the page and splits users [research:competitors §1.4]. Placement follows how often a control is used |
| Template store, stickers, sticky notes, planners | Not lecture work |
| Moodle or ILIAS sync, grades, calendar, timers | Out of scope; files arrive by drop or share |
| Exposure to the public internet (Funnel, open share links) in v1 | A home server on the internet needs its own security work [research:sync P2-13] |
| End-to-end encryption in v1 | Reading and search on the server need the data, and a lost key loses everything [research:sync P2-14] |
| Bundled GPL or AGPL code; bundled weights trained on non-commercial data | The licence rule. TeX Live runs only as a separate server container. Uni-MuMER at most as an opt-in download (§11) [critic §3] |
| Changing ink automatically (straightening or beautifying strokes) | The ink is the student's record; a shape snaps only when the pen is held |
| Free-form tags and smart folders in v1 | Types, marks and filters cover the need [critic] |
| Erasing pixels | Breaks recognition, sync and vector export [research:ink, Avoid] |

## 11. Open questions only the owner can answer
1. **Formula model licence.** Uni-MuMER was trained partly on MathWriting, which is CC BY-NC-SA [critic §3]. Should Paigares offer it as an opt-in download with a licence notice (my recommendation), or ship only Apache-2.0 readers and accept more formula fixes?
2. **Classmates on your network.** May classmates reach your home server through Tailscale machine sharing (my recommendation), or should group work stay inside your own tailnet for now?
3. **Reference devices.** Which convertible, phone and (if any) tablet exactly? The latency, memory and battery budgets are measured on them.
4. **Distribution.** GitHub releases with a sideloaded APK only (my recommendation for v1), or also F-Droid or the Play Store? Those need accounts and signing keys that only you can set up.
5. **Your courses.** Which modules are you taking this semester and next? They decide the golden set's content and which v1.1 content types come first.

Process note: the task allowed no file changes, but I wrote one helper script (`/tmp/claude-0/s/148651424614/scratchpad/pr.py`) to the session scratchpad to print the research reports. Nothing else was created or changed.
