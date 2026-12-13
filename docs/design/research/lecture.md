# Paigares rebuild: what gets written and drawn in CS lectures, and how a semester needs organising

Scope: a CS bachelor and its maths, as taught at German universities. Facts with a link were checked in this session. Facts marked * come from prior knowledge and were not re-checked: the shared web-search budget ran out partway through, and ctan.org and link.springer.com could not be fetched from this session.

## Findings

1. **Diagrams have to be recognised by their geometry first. A model that turns a whole image into TikZ in one step is not realistic.**
   - **Even dedicated detectors often fail on a whole diagram.** Arrow R-CNN raised the share of fully correct scanned flowcharts from 37.7% to 78.6% ([IJDAR](https://link.springer.com/article/10.1007/s10032-020-00361-1)). DrawnNet then added only 1.7 to 2.4 points on FC_A, FC_B and the automata dataset FA ([Entropy 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC8947756)).
   - **Turning a sketch straight into TikZ needs large models, and they still struggle.**
     - The SkeTikZ benchmark (3,231 pairs of sketch and TikZ code) shows clear limits in current vision-language models. Its own model, ImgTikZ, is a 6.7B code model plus a vision encoder ([project](https://sketikz.github.io), [ICLR 2025](https://proceedings.iclr.cc/paper_files/paper/2025/hash/2567c95fd41459a98a73ba893775d22a-Abstract-Conference.html)).
     - DeTikZify-v2 has 8.47B parameters and is built on Llama 3.1; I found no licence for it ([card](https://huggingface.co/nllg/detikzify-v2-8b)). Its 1.1B TinyLlama variant is Apache-2.0 ([card](https://huggingface.co/nllg/detikzify-tl-1.1b/blob/main/README.md)).
   - **UML:** vision-language models read the labels and the rough structure of hand-drawn class diagrams. As diagrams grow, they drop relations or invent them ([Conrardy & Cabot 2024](https://arxiv.org/abs/2404.11376)). A 2026 preprint reports 44–65% for Qwen-VL models from 7B to 27B on understanding class diagrams, which are not necessarily hand-drawn, and 88% after fine-tuning ([arXiv 2605.11634](https://arxiv.org/pdf/2605.11634); I saw only a search snippet).
   - **Simple shapes are a solved problem.**
     - Recognisers for sketched shapes reach about 96%: 96.6% for single strokes, 89.7% for shapes made of several strokes ([Hammond & Paulson 2011](https://doi.org/10.1145/2030365.2030369)).
     - The $P and $P+ symbol recognisers are New BSD ([ACE lab](https://depts.washington.edu/acelab/proj/dollar/pdollar.html)). $Q is 142× faster than $P; its licence is not confirmed ([page](https://depts.washington.edu/acelab/proj/dollar/qdollar.html)).
   - **Paigares already works this way, and it is the right base.** It finds shapes, turns them into a typed graph, and produces TikZ plus its own SVG preview (`/home/user/kladde/static/js/analysis.js`, `/home/user/kladde/static/js/latex.js`).
   - **The errors cluster** in arrowhead types, dashed versus solid lines, node labels over several lines, hatching, irregular tables and US-style (ANSI) gate shapes. These need one-tap corrections more than bigger models.

2. **Test datasets exist for some content types, but none for CS lecture notes.**
   - FA database: 300 hand-drawn automata by 25 writers, free to download ([CTU](https://cmp.felk.cvut.cz/~breslmar/finite_automata)).
   - CAS2UML: 557 hand-drawn UML diagrams ([arXiv 2608.07036](https://arxiv.org/pdf/2608.07036), snippet only).
   - CGHD: photos of hand-drawn circuits, CC-BY-3.0 ([Hugging Face](https://huggingface.co/datasets/lowercaseonly/cghd)).
   - IAMonDo: about 1,000 handwritten documents mixing text, drawings, diagrams, formulas, tables, lists and markings ([FKI](https://fki.tic.heia-fr.ch/databases/iam-online-document-database)).
   - I found no public dataset of CS lecture notes. The frequency tiers below are therefore my estimate, based on the modules of a typical German CS bachelor.

3. **Students already expect these features from other note apps.**
   - Audio synced to the handwriting, where tapping the ink plays what was said at that moment: Notability calls it "Note Replay" ([App Store](https://apps.apple.com/us/app/id360593530)); GoodNotes 6 has it too.
   - Spaced-repetition flashcards made from notes, and automatic outlines (GoodNotes 6, [App Store](https://apps.apple.com/au/app/goodnotes-6/id1444383602)).
   - Tags on a single key. OneNote's built-in tags include to-do, important, question, definition and remember-for-later ([Microsoft](https://learn.microsoft.com/en-in/graph/onenote-note-tags)).
   - Paigares has an edge here: it already knows which ink is a definition, a theorem, an automaton or code. So the outline, glossary, flashcards and filters can be built without manual tagging.

## Content inventory, most frequent first

How to read the table:
- **Recognition:** E easy, M medium, H hard.
- **Approach:**
  - **A**: fully automatic.
  - **C**: detected automatically, confirmed with one tap on a type chip.
  - **I**: insert a template (a grid or stencil) and write into it.
  - **S**: keep the drawing as a smoothed vector sketch and read only its labels.
- **Rule of thumb for the approach:**
  - A where the structure is topological (nodes and edges, grids, indentation).
  - C where two types look alike (K-map or table, ER diagram or flowchart, proof tree or fractions).
  - I where the meaning sits on a grid (time, bits, gates).
  - S where the meaning is qualitative (function plots, geometry).

| Content (courses) | Drawn by hand as | LaTeX target | Recognition | Approach |
|---|---|---|---|---|
| **P0: every lecture** | | | | |
| Text, headings, lists, framed results | underlined or larger lines, bullets, boxes | article (exists) | E | A (exists) |
| Inline and display maths, set-builder notation, O(·) | 2D maths | amsmath, mathtools | M | A + tap to fix (exists) |
| Def., Satz, Lemma, Beweis, Bsp., induction steps IA/IV/IS | keyword at line start, □ | amsthm | E | A (exists) |
| Notes on slides | highlights, circles, arrows on the PDF | stays as ink (exists) | – | – |
| Simple tables (comparisons, complexity) | grid of lines | booktabs, array | M | A (exists) |
| **P1: weekly in a core course (semesters 1–3)** | | | | |
| Automata: DFA, NFA, ε-NFA, PDA, Turing machine, Mealy/Moore, Markov chains, process states | circles, double circle, start arrow, loops; labels such as "a,X/YX" and "a→b,R" | TikZ automata, arrows.meta | M (labels) | A (exists) |
| Turing tape, configurations | row of cells, arrow for the head | TikZ matrix or chains | M | I |
| Trees: BST, AVL, red-black, heap, trie, parse trees, ASTs, game trees, tableaux, query plans | circled or bare labels, lines, root on top | forest | M | A (new unit; ink colour gives red/black) |
| Probability trees, B-trees, recursion trees with cost per level | left to right with probabilities on edges; boxes with several keys; sums in the margin | forest; TikZ rectangle split | M–H | C |
| Graphs: weighted, directed, Hasse, precedence, resource allocation, BDDs, network topologies | dots or circles, lines, weights, colours, dashed edges | TikZ, keeping the student's layout | M | A; C for BDDs and Hasse diagrams |
| Flowcharts (PAP), activity diagrams, reduction diagrams; Nassi–Shneiderman diagrams | rectangles, diamonds, rounded boxes, arrows; nested boxes with diagonals | TikZ shapes.geometric; struktex* | M; H for Nassi–Shneiderman | A (rectangle and diamond nodes exist); C for Nassi–Shneiderman |
| Pseudocode | indentation, falls/solange/für, ←, line numbers | algpseudocodex | M (text and maths mixed) | C |
| Code: Java, C, Python, Haskell, SQL, assembly | braces, indentation | listings*; piton as an option | M–H | C + language chip |
| Matrices, vectors, systems of equations, Gaussian elimination with row operations | brackets, augmented bar, "II−2·I" on the right | amsmath, array; nicematrix* | M–H | A for small ones; I for elimination chains |
| Function plots: asymptotes, shaded integrals, ε-tubes, Taylor polynomials, Riemann sums | two arrows, curves, hatching, labels | pgfplots for a typed function; TikZ `plot[smooth]` for a sketch | E for the shape, H for which function it is | S (snap the axes, keep the curve, hatching becomes a fill) + I (plot of a typed function) |
| Truth tables | grid, 0/1 or w/f, a bar before the outputs | array, booktabs | E | A + I (inputs prefilled) |
| Arrays, sorting traces, hash tables, linked lists, stack and heap, object diagrams | adjacent boxes, indices, arrows out of cells | TikZ rectangle split, matrix | M | C |
| Venn and Euler diagrams, nested classes (P⊆NP, Chomsky), arrow diagrams of maps | 2–3 overlapping circles, hatching; two ellipses with dots | venndiagram (up to 3 sets), TikZ | M | C |
| **P2: frequent in one course** | | | | |
| Grammars and BNF, derivations, FIRST/FOLLOW, regular expressions, relational algebra | productions with → and \| | amsmath align, array | E–M | A |
| Special tables: CYK triangle, minimisation table, DP tables with arrows, LR tables, schedules, page-replacement and Dijkstra traces | triangular or partial grids, arrows inside cells | tabular, TikZ matrix | M–H | A for full grids; I (triangle) |
| Proof trees (natural deduction, sequent calculus), resolution, Fitch proofs | formulas stacked over bars; boxed subproofs | bussproofs or ebproof; fitch* | H (the bars look like fraction bars) | C |
| K-maps (KV-Diagramme) | 4×4 grid, Gray-code labels or bars along the edges*, loops around the 1s | kvmap | M | I (labels prefilled) |
| Logic gates and circuits | IEC boxes &, ≥1, =1 (usual in Germany*) or US shapes; wires, dots, negation bubbles | circuitikz or TikZ circuits.logic.IEC | M for IEC, H for US shapes | I (gate stencil, wires snap) |
| Timing diagrams | square waves, bus values | tikz-timing | H | I (snaps to a grid) |
| Number systems, two's complement, written arithmetic; IEEE 754, tag/index/offset, packet headers | columns of digits with carries; boxes for bits | array; bytefield | E; M | A; I (bit ruler) |
| Pipelines, Gantt charts, memory, segment and page-table layouts | staircase of boxes; a bar split into parts with times below; vertical stacks with addresses | TikZ (pgfgantt* as an option) | M | C; I (Gantt row) |
| ER diagrams (Chen or crow's foot), schemas with underlined keys | rectangles, diamonds, ellipses, 1/n/m | TikZ er library or plain TikZ; `\underline` | M | A via the graph unit plus ellipse nodes, C for the notation |
| UML class and object diagrams | boxes in three parts, ▷ ◇ ◆, dashed lines, multiplicities | plain TikZ (shapes.multipart, arrows.meta); pgf-umlcd | M for boxes, H for relations | C + tap the end of an edge to change its arrowhead |
| UML sequence diagrams, message sequence charts (TCP handshake with slanted arrows) | lifelines, activation bars, arrows | plain TikZ; pgf-umlsd (GPL) | M–H | C (arrows snap to lifelines) |
| Use-case and component diagrams, layer and encapsulation stacks | stick figures, ellipses, stacked boxes | plain TikZ | M | C or S |
| Distributions, histograms, box plots, CDFs | bars, bell curves, steps | pgfplots (ybar, const plot, statistics) | M | I (enter the data) or S |
| Geometry: vectors, projections, planes, linear maps | arrows from the origin, dashed helper lines | TikZ in 2D; 3D stays a sketch | M | S + snapped axes |
| **P3: rare** (commutative diagrams, Petri nets, BPMN, mind maps, railroad diagrams, 3D surfaces) | varies | tikz-cd*, TikZ petri and mindmap, pgfplots | H | S |

## Organisation needs, by priority

| Need | What happens during a semester | Build as | Priority |
|---|---|---|---|
| Structure | WiSe/SoSe → module → lectures, tutorials, exercise sheets, exam | Semester → Course → Session, at most three levels. A new lecture in one tap, with date and number filled in (timetable from an .ics file*) | P0 |
| Getting material in | slide PDFs from Moodle or ILIAS; lectures held only on the blackboard | PDF import (exists) plus writing space next to each slide; a camera photo of the board | P0 / P2 |
| Search | "Pumping-Lemma" across all semesters | one field over ink, LaTeX and PDF text (exists), plus filter chips for course, block type and mark | P0 |
| Outline | long notebooks | built from headings, definitions and theorems; a course overview listing all lectures | P0 |
| Marks and to-dos | "ask the tutor", "relevant for the exam", "unclear", "redo" | three marks (? ! ☐), set from the lasso menu or by a symbol in the margin; a review inbox per course | P0 |
| Exercise sheets | a sheet each week, a deadline, group submission, points needed to be admitted to the exam | a sheet is the PDF plus solution pages and a due date; a submission PDF (typeset or handwriting) with a header of names and student IDs; an optional points tally | P1 |
| Exam preparation | past exams, cheat sheet, review | one view per course: items marked !, open questions, a deck of definitions and theorems, past exams, the exam date | P1 |
| Flashcards | learning definitions | made automatically from definition and theorem blocks, plus a lasso selection turned into a fill-in-the-gap card; FSRS scheduling; review with a finger on the phone | P1 |
| Cross-links | "siehe Satz 4.7", "→ VL 3" | recognised references become links and backlinks; a glossary of defined terms; `\label`/`\ref` in the export | P1 |
| Audio | record the lecture, replay what was said at a stroke | audio plus the timestamps the strokes already have; tap the ink to play; local transcript optional | P2 |
| Bookmarks | jumping back | star a page; "continue where I left off" per course | P2 |
| Sharing | study group | PDF, LaTeX or a bundle through the system share sheet; a read-only link from the home server later | P2 |
| Grades, LMS sync, live co-editing | | leave out | – |

## Recommendations for the rebuild

1. **Build everything on typed blocks with two renderers (P0).**
   - Each recognised region becomes a block with a type, its stroke IDs, a confidence, a "locked" flag and its content.
   - It renders to TikZ/LaTeX for export and to SVG or KaTeX for the live preview, as the graph unit already does.
   - The preview never waits for TeX, so it stays fast on phones and in the web UI. The ink stays the source of truth.
2. **Recognise geometry on the device and use the vision models only for labels.**
   - Shape and structure recognition runs on every device in JS/WASM: fitting simple shapes in the style of PaleoSketch, and $P/$P+ for symbols (New BSD). Phones then get structure even when the server only syncs.
   - Only cut-outs of labels go to Qwen3-VL-2B and Uni-MuMER. Each is 1.83 GB at Q8_0 plus a 0.82 GB projector, as measured in `/home/user/models`.
   - Don't build on models that turn a whole sketch into TikZ. At most, try DeTikZify 1.1B (Apache-2.0) on the server as a fallback for sketches of type S.
3. **Ship in tiers.**
   - Release 1 has all of P0, plus automata, trees, graphs, flowcharts, pseudocode, code, truth tables, matrices, plots and UML class diagrams. This covers your four examples:
     - flowchart: automatic;
     - class diagram: a type chip plus changing the arrowhead with a tap;
     - function graph in maths: kept as a sketch, plus a plot template;
     - code snippet: a type chip plus a language chip.
   - Release 2 adds proof trees, K-maps, circuits, timing diagrams, bit fields, ER diagrams, sequence diagrams, the box diagrams of operating systems and architecture, and Venn diagrams.
   - P3 stays as sketches.
4. **The type chip is the main control. There is no diagram toolbar.**
   - The type icon in the margin of a block (the existing pattern) opens up to five ranked chips, at least 48 px tall.
   - Blocks with low confidence get a quiet dot.
   - Each course has a subject profile: ThI, algorithms, logic, architecture, operating systems, databases, software engineering, networks, analysis, linear algebra or stochastics. The profile ranks recognisers and templates, which cheaply separates a K-map from a table and an ER diagram from a flowchart.
   - Corrections take one tap:
     - tap the end of an edge to cycle →, ▷, ◇, ◆ and none;
     - tap a node to set start or final state;
     - tap a line to make it dashed.
5. **One "+" button with about nine templates, ordered by the course profile:** truth table (inputs prefilled), plot frame, matrix, K-map (labels prefilled), timing grid, bit field, Gantt row, CYK triangle, Turing tape.
6. **Snap shapes only when the pen pauses.** Pausing at the end of a stroke straightens it into a line, arrow, circle, rectangle or diamond. The LaTeX is cleaned up anyway, so snapping every stroke would only get in the way of fast writing.
7. **LaTeX packages.** The preamble loads only what a document uses.

   | Package | Version | Licence | Use |
   |---|---|---|---|
   | PGF/TikZ ([CTAN](https://ctan.org/ctan-ann/id/aLLWMqu3eoFR4n20@prptp), [release notes](https://mirror.ircam.fr/pub/CTAN/graphics/pgf/base/RELEASE_NOTES.md)) | 3.1.12 | LPPL 1.3c or GPL-2 (checked for 3.1.11) | libraries automata, positioning, arrows.meta, shapes.geometric, shapes.multipart, er, matrix, chains, circuits.logic.IEC, petri |
   | forest ([README](https://tug.ctan.org/graphics/pgf/contrib/forest/README)) | 2.1.5 | LPPL 1.3 or later | trees |
   | pgfplots ([CTAN](https://ctan.org/pkg/pgfplots)) | 1.18.2 | GPL-3.0 or later | function plots, histograms |
   | listings* | – | – | default for code |
   | piton ([CTAN](https://ctan.org/pkg/piton)) | 4.13 | LPPL 1.3 | optional code highlighting; LuaLaTeX only, needs no outside programs |
   | algpseudocodex ([CTAN](https://ctan.org/pkg/algpseudocodex)) | 1.2.0 | LPPL 1.3c | pseudocode |
   | bussproofs ([CTAN](https://ctan.org/pkg/bussproofs)) and ebproof ([CTAN](https://www.ctan.org/pkg/ebproof)) | 1.1 and 2.1.1 | LPPL 1.3 | proof trees |
   | kvmap ([CTAN](https://ctan.org/pkg/kvmap)) | 0.3.5 | LPPL 1.3c | K-maps |
   | circuitikz ([announcement](https://www.ctan.org/ctan-ann/id/mailman.7287.1587390668.2586.ctan-ann%40ctan.org)) | IEEE gates since 1.1 | LPPL or GPL | logic circuits |
   | tikz-timing ([CTAN](https://ctan.org/pkg/tikz-timing)) | 0.7f | LPPL | timing diagrams |
   | bytefield ([CTAN](https://www.ctan.org/pkg/bytefield)) | 2.9 | LPPL 1.3a | bit fields, packet headers |
   | venndiagram ([CTAN](https://ctan.org/pkg/venndiagram)) | 1.2 | LPPL | Venn diagrams |
   | pgf-umlcd ([CTAN](https://ctan.org/pkg/pgf-umlcd)) | 0.3 | LPPL 1.3c or GPL-2 | optional, class diagrams |

8. **Avoid these:**
   - minted on the home server. It needs Python, and it has run without `-shell-escape` only since late 2024 ([TeX Live](https://tug.org/pipermail/tex-live-commits/2024-September/030988.html), [changelog](https://mirrors.ircam.fr/pub/CTAN/macros/latex2e/contrib/minted/CHANGELOG_MINTED_LATEX_PACKAGE.md)).
   - tikz-uml as a hard dependency: its last version is from 2016, it was never on CTAN, and I found no licence ([site](https://perso.ensta-paris.fr/~kielbasi/tikzuml/index.php?id=doc)).
   - TikZ-UMLD as a hard dependency: AGPL-3.0, first released in October 2026 ([CTAN](https://ctan.org/pkg/tikz-umld)).
   - karnaugh-map: CC BY-SA 3.0 ([CTAN](https://ctan.org/tex-archive/graphics/pgf/contrib/karnaugh-map)).
   - Packages based on gnuplot or PSTricks*.
   - Automatic graph layout with TikZ graphdrawing (LuaTeX only), except for trees. It throws away the layout the student copied, which the lecture refers to.
9. **Check recognised code.** Parse it with tree-sitter* grammars (MIT) and underline the tokens near errors so they can be fixed with a tap. Allow typing on a keyboard in code, pseudocode and SQL blocks.
10. **Build organisation on recognition.**
    - The outline, glossary, flashcards and filters all come from block types, so nothing has to be tagged by hand.
    - Flashcards use FSRS from the open-spaced-repetition project ([list](https://github.com/open-spaced-repetition/awesome-fsrs)). Its ports, such as [haskell-fsrs](https://hackage-content.haskell.org/package/haskell-fsrs), are MIT; check the licence of fsrs-rs before bundling it.
    - Offer CSV export for Anki*.
11. **Make exercise sheets the second flagship feature.** A handwritten solution becomes a typeset submission PDF with a header. This is what brings students back every week.
12. **Audio comes in P2.**
    - Record Opus in the WebView and sync it through the stroke timestamps.
    - Transcripts come from whisper.cpp* (MIT; the base model is about 142 MB, small about 466 MB), on the server or a desktop.
    - Recording is opt-in and shows a consent note.
13. **Measure quality** on the FA database (automata), FC_A and FC_B (flowcharts), CAS2UML (UML) and a private set of your own pages. The main figure is the share of blocks of each type that need no correction.

## Open questions and risks

- **The tiers are estimates.** Counting block types per course in your own notes over one semester, on the device, would replace them with real numbers.
- **Not tested yet:**
  - Uni-MuMER on CS symbols (⊢ ⊨ ⋈ ↦, ε versus ∈, ∅ versus 0, ⟨⟩, ⌊⌋) and on large or augmented matrices.
  - The 2B model on handwritten code: upper and lower case, braces, indentation.
- **Arrowheads, dashes, hatching and labels over several lines will remain the main sources of error.** The correction UI needs as much design time as the recognisers.
- **Licences:** GPL, AGPL and CC BY-SA packages are fine as tools used while compiling. But the Docker image redistributes TeX Live, so licence notices and sources have to ship with it. This is not legal advice.
- **LuaLaTeX:** piton and graphdrawing need it, as MinecrafTeX already does. It compiles more slowly*, which is acceptable as long as previews are SVG.
- **Recording:** recording lectures may need the lecturer's consent in Germany (§201 StGB and university rules). I could not verify this.
- **More than 35 content types work against "minimal".** Shipping in tiers and filtering templates by course keeps the interface small.
- **Not verified in this session**, because the search budget ran out and ctan.org and link.springer.com were unreachable:
  - the licences of listings, algorithm2e/algorithmicx, pgfgantt, nicematrix, struktex, fitch, tikz-cd, $Q and fsrs-rs;
  - the sizes of the Whisper models;
  - Arrow R-CNN's results for each dataset;
  - the 2026 UML and CAS2UML figures beyond search snippets.
