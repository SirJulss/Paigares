# STEM/math tools, output formats and correction UX: research for the Paigares rebuild

Scope: mathpix.com and help.myscript.com could not be fetched from this environment. Facts about Mathpix and MyScript therefore come from search excerpts of their own docs and store pages. Items marked "(local)" come from reading `/home/user/kladde` and `/home/user/models`.

## Findings

### A. How the reference tools work

- **Mathpix Snip/Notes** (cloud, proprietary)
  - Output formats: LaTeX, text, MathML, Asciimath, HTML, TSV, SVG and PNG ([UMBC](https://umbc.atlassian.net/wiki/spaces/faq/pages/1856438273/MathPix+Snip)). Notes export to DOCX, LaTeX, PDF and Overleaf ([App Store](https://apps.apple.com/gb/app/mathpix-snip/id1445642260)).
  - Copying: math is copied as inline or block LaTeX by default, and the app remembers the format you copied last ([blog](https://mathpix.com/blog/format-memory-improved-navigation)). The MathML copy button was replaced by an "MS Word optimized" copy ([blog](https://mathpix.com/blog/improved-compatibility-msword)).
  - Correcting: you edit in a text box and "see the changes rendered instantly in the preview above" ([guide](https://mathpix.com/docs/snip/windows-overview)).
  - Confidence: the strokes API returns `confidence_rate` (0–1) ([API](https://docs.mathpix.com/reference/post-v3-strokes)). A separate symbol-level threshold, default 0.75, triggers confidence errors ([mpxpy](https://pypi.org/project/mpxpy/)).
- **MyScript Notes** (Nebo was renamed in September 2025; [FAQ](https://help.myscript.com/notes/faq/))
  - You lasso, then Convert → Math. Pasting the result gives LaTeX, and the solver can be switched off ([help](https://help.myscript.com/nebo/create-content/math)).
  - **MyScript Math** (Android and iOS, subscription) adds a live solver, plotting, scratch-to-erase and LaTeX export ([product](https://www.myscript.com/math)).
  - In the SDK, recognition alternatives are only available through a JIIX export ([docs](https://developer.myscript.com/doc/interactive-ink/4.0/web/advanced/text-recognition-candidates/)).
- **Goodnotes** (24M+ users; [AAP](https://www.aap.com.au/aapreleases/cision20241003ae22927))
  - A converted formula can be shared as LaTeX or as an image, and there is an "edit LaTeX" button ([support](https://support.goodnotes.com/hc/en-us/articles/7443597657231)).
  - Users complain that LaTeX can only be copied line by line ([feedback](https://feedback.goodnotes.com/forums/191274-customer-suggestions-for-goodnotes-apple/suggestions/51138325-convert)).
  - Its math assistant shows a "confirmation card" of how it read the problem, aiming to work "like spellcheck, but for math" ([design blog](https://www.goodnotes.com/blog/how-its-made-ai-math-assistance)).
- **Microsoft and MathBrush**
  - OneNote, Office Ink Equation and the Math Input Panel all work the same way. You circle the misread part, pick from a list of alternatives, and rewrite only that part if none fits ([OneNote](https://support.microsoft.com/en-us/education/create-math-equations-using-ink-or-text-with-math-assistant-in-onenote), [HowToGeek](https://www.howtogeek.com/229745/how-to-use-the-ink-equation-feature-in-office-2016-to-write-equations/), [O'Reilly](https://www.oreilly.com/library/view/windows-8-1-the/9781449371777/ch11s11.html)).
  - The research system MathBrush is built around ranked alternatives for symbols and sub-expressions "instead of re-writing" ([Waterloo](https://www.scg.uwaterloo.ca/mathbrush/), [arXiv 1409.5317](https://arxiv.org/pdf/1409.5317)).
- **SimpleTex**: cloud API with a light and a standard model ([docs](https://doc.simpletex.cn/en/api/api_formula_recognition.html)). Not usable under the no-cloud rule.
- **Pix2Text**: formula detection (MFD) and recognition (MFR) models, version 1.5. The model cards are tagged MIT; the first MFR was TrOCR-based ([HF](https://huggingface.co/breezedeus/pix2text-mfr)).
- **TexTeller**: about 298M parameters, trained on the 80M-sample Tex80M set, handles handwriting. Its HF card says Apache-2.0. The arXiv paper was withdrawn in v4 ([arXiv](https://arxiv.org/abs/2508.09220v4), [HF](https://huggingface.co/OleehyO/TexTeller)).
- **PaddleOCR-VL 1.5/1.6**: 0.9B parameters, Apache-2.0, GGUF files, runs in llama.cpp since March 2026 ([GGUF](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.5-GGUF)). Version 1.6 (28 May 2026) scores 97.49 formula CDM on OmniDocBench. Handwriting is not reported separately ([report](https://arxiv.org/pdf/2606.03264)).
- **Uni-MuMER** (the formula model in use today)
  - NeurIPS 2025, average ExpRate 79.74% on CROHME 14/16/19. That result is for the Qwen2.5-VL-3B version ([arXiv](https://arxiv.org/html/2505.23566v4)).
  - Mirrors report the Qwen3-VL-2B weights as Apache-2.0 ([mixpeek](https://mixpeek.com/model/phxember/Uni-MuMER-Qwen3-VL-2B)).
  - (local) In `/home/user/models` each model is 1.83 GB at Q8_0 plus a 0.82 GB projector, about 5.3 GB for both.
- **Detexify and HandTeX**
  - Detexify: you draw one symbol and get its LaTeX command. The frontend is MIT, and there is a Rust classifier crate ([GitHub](https://github.com/kirel/detexify), [crate](https://lib.rs/crates/detexify)).
  - HandTeX: an offline desktop version covering 3,500+ symbols, v1.0.5 (May 2026) ([PyPI](https://pypi.org/project/handtex/)).

### B. How STEM students actually work

- **Typing LaTeX live in lectures**: Gilles Castel wrote 1,700+ pages this way with Vim snippets ([castel.dev](https://castel.dev/post/lecture-notes-1/)). He later wrote ideas by hand first in Xournal and typeset only the parts worth keeping ([workflow](https://castel.dev/post/research-workflow/)). That is close to the Paigares model: ink is the source, the typeset text is derived from it.
- **Obsidian**
  - Latex Suite has ~716k downloads; its snippets are based on Castel's and include auto-fraction ([listing](https://community.obsidian.md/plugins/obsidian-latex-suite)).
  - The Excalidraw plugin has ~8.9M downloads and an "Insert LaTeX formula" command ([listing](https://community.obsidian.md/plugins/obsidian-excalidraw-plugin)).
  - A "Handwriting to LaTeX" plugin exists ([listing](https://community.obsidian.md/plugins/handwriting-latex)).
  - Obsidian renders MathJax with `$`/`$$`, Mermaid diagrams and callouts ([help](https://obsidian.md/help/advanced-syntax)).
- **Overleaf**: 20M+ users per its About page; the enterprise page says 25M, undated ([about](https://overleaf.com/about), [enterprise](https://www.overleaf.com/for/enterprises)). Used at 6,800+ universities in 2022 ([press](https://www.digital-science.com/press-releases/overleaf-reaches-10-million-users/)). It compiles with pdfLaTeX by default and imports a .tex or .zip ([devs](https://da.overleaf.com/devs)).
- **Pen versus keyboard**: novices entered equations about 3× faster by handwriting than with an equation editor. That study had no recognizer in the loop ([Anthony et al.](https://www.cs.cmu.edu/~lanthony/research/multimodal/index.html)).
- **Reviewing notes** is part of the measured benefit of note-taking (Kobayashi 2006 meta-analysis). I could not retrieve its effect sizes ([DOI](https://doi.org/10.1080/01443410500342070)).
- **Exam cheat sheets**
  - German CS exams often allow only a sheet written by hand, explicitly "NICHT: ausgedruckt; kopiert" (not printed, not copied) ([TU Dresden](https://tu-dresden.de/ing/informatik/sya/professur-fuer-betriebssysteme/studium/vorlesungen/bs/klausurhinweise-1)).
  - Research is mixed: relying heavily on a cheat sheet correlated with lower exam scores ([UNC 2024](https://our.unc.edu/abstract/harper-how-exam-cheat-sheets-shape-student-success), [VT](https://people.cs.vt.edu/~shaffer/Papers/Crib_Sheets2016.pdf), [arXiv 2607.24736](https://arxiv.org/pdf/2607.24736)).

### C. What output students need, most frequent first (my synthesis of the evidence above)

1. A clean typeset PDF to study from, every day.
2. Copying a single formula, or a whole multi-line derivation, into homework. Goodnotes' line-by-line limit is a known pain point.
3. A LaTeX project that compiles on Overleaf.
4. Markdown for Obsidian-style note collections.
5. Flashcards for definitions and theorems.
6. A summary sheet the student curates, as a study aid. It often cannot be used as the exam sheet.
7. Typst source, for a small group.

### D. Typst
- **Releases**: 0.15.0 came out on 15 June 2026 and 0.15.1 on 17 July 2026; I found no 0.16 ([changelog](https://typst.app/docs/changelog/0.15.0/), [Wikipedia](https://en.wikipedia.org/wiki/Typst)). 0.15 has "a few minor breaking changes" ([forum](https://forum.typst.app/t/typst-0-15-now-available/9094)).
- **Features**: 0.14 added tagged PDFs and PDF/UA-1 ([blog](https://typst.app/blog/2025/typst-0.14)). 0.15 added MathML equations in HTML export, which still has open bugs ([blog](https://typst.app/blog/2026/typst-0.15), [bug](https://forum.typst.app/t/can-i-avoid-special-unicode-characters-such-as-instead-of-the-regular-c-x-x-in-mathml-when-exporting-to-html/9735)).
- **Size and licence**: Apache-2.0. The command-line tool is a 15.9 MB download ([mirror](https://sourceforge.net/projects/typst.mirror/files/v0.14.2)). Full TeX Live Docker images are about 2–5.5 GB ([Docker Hub](https://hub.docker.com/r/minidocks/texlive)). In the browser, typst.ts needs a 351 KB (gzipped) renderer, or about 12 MB to compile ([typst.ts](https://myriad-dreamin.github.io/typst.ts/)).
- **LaTeX conversion**: MiTeX converts LaTeX math to Typst. A third-party index lists it as Apache-2.0, and the project claims 32.5k equations in 2.28 s ([repo](https://github.com/mitex-rs/mitex), [index](https://awesome.ecosyste.ms/projects/github.com%2Fmitex-rs%2Fmitex)). tylax converts LaTeX↔Typst in both directions, with experimental TikZ↔CeTZ; its licence is unverified ([docs.rs](https://docs.rs/crate/tylax/0.3.0)).
- **Packages**
  - fletcher, for flowcharts and state machines, is MIT per a third-party index ([universe](https://typst.app/universe/package/fletcher), [index](https://awesome.ecosyste.ms/projects/github.com%2FJollywatt%2Ftypst-fletcher)).
  - finite draws automata and is MIT ([universe](https://typst.app/universe/package/finite)).
  - lilaq draws plots and is MIT ([universe](https://typst.app/universe/package/lilaq)).
  - fletcher and finite are both built on CeTZ, which is **LGPL-3.0** ([index](https://awesome.ecosyste.ms/projects/github.com%2Fcetz-package%2Fcetz)).
- **Adoption**: Typst says 3,500+ labs and universities use it. That number is self-reported ([blog](https://typst.app/blog/2025/future)).
- (local) Today `crates/paigares-server/src/export.rs` starts latexmk, pdflatex, lualatex or tectonic as an external process. Without TeX installed there is no typeset PDF, so Android has none locally.

### E. Markdown and Anki details
- **Markdown math**: Pandoc's `$` rules are that the opening `$` has no space after it, the closing `$` has no space before it, and no digit may follow the closing `$` ([pandoc](https://pandoc.org/chunkedhtml-demo/8.13-math.html)). KaTeX has no `\multicolumn` or `\cline` in arrays ([wiki](https://www.github.com/KaTeX/KaTeX/wiki/Things-that-KaTeX-does-not-(yet)-support)).
- **Mermaid** (MIT) supports `flowchart`, `classDiagram` and `stateDiagram-v2` diagrams, and GitHub and Obsidian both render it ([GitHub docs](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/creating-diagrams)).
- **Anki**
  - Math delimiters are `\(…\)` for inline and `\[…\]` for display. Don't change them, because cloze handling depends on them. A `}}` inside cloze math breaks the cloze; insert a space or `<!-- -->` ([manual](https://docs.ankiweb.net/math.html)).
  - Text-import headers have existed since 2.1.54, but users report `#notetype` being ignored ([manual](https://docs.ankiweb.net/importing/text-files.html), [forum](https://forums.ankiweb.net/t/anki-txt-import-with-notetype-getting-ignored/42689.md)).
  - A stable note GUID makes a re-import update the old note instead of adding a duplicate ([forum, quoting genanki](https://forums.ankiweb.net/t/changed-notes-do-not-get-updated-after-changing-note-type/3191)).
  - The Rust crate genanki-rs is MIT, but its last release was 0.4.0 in July 2023 ([lib.rs](https://lib.rs/crates/genanki-rs)).
  - **AnkiConnect listens on 127.0.0.1:8765 by default** ([commit](https://git.foosoft.net/alex/anki-connect/commit/6731b266ae186dbd8c2c7bea41d9e1894d4b4fb1)). (local) Paigares uses the same port 8765 (`/home/user/kladde/compose.yaml`, `Dockerfile`).

### F. Building blocks for correcting misread math
- **Confidence from llama.cpp**: llama-server returns probabilities per token (`n_probs`, then `completion_probabilities` with `top_logprobs`) ([README](https://sources.debian.org/src/llama.cpp/7965%2Bdfsg-1/tools/server/README.md)). I could not confirm this works with image input.
- **Editors and renderers**
  - MathLive: MIT, touch-friendly math editor with an on-screen keyboard ([GitHub](https://github.com/arnog/mathlive)).
  - Temml: MIT, 154 KB versus 280 KB for KaTeX ([GitHub](https://www.github.com/ronkok/Temml)).
  - math-core: Rust, MIT, converts LaTeX to MathML Core ([docs.rs](https://docs.rs/crate/math-core/0.6.1)).
  - Chromium renders MathML Core since Chrome 109 ([Igalia](https://igalia.com/2023/01/10/Igalia-Brings-MathML-Back-to-Chromium.html)).
  - (local) KaTeX is already bundled in `/home/user/kladde/static/vendor/katex`.
- **Tauri clipboard limit**: on Android only plain text works; `writeHtml` and `writeImage` are not supported ([Tauri](https://v2.tauri.app/reference/javascript/clipboard-manager)).
- **Adapting to one person's handwriting**
  - A 2026 study improved 4 of 5 test subsets by adapting the model to one writer, which shows it is feasible but not yet proven ([arXiv 2609.32513](https://arxiv.org/pdf/2609.32513)).
  - A low-cost fine-tune (LoRA) of Qwen3-VL-4B reached 43.74% exact match on CROHME 2019 ([arXiv 2611.27208](https://arxiv.org/pdf/2611.27208)).
  - The largest handwriting dataset, MathWriting, is **CC BY-NC-SA 4.0** (non-commercial, share-alike) ([arXiv](https://arxiv.org/html/2404.10690v2)).

## Recommendations for the rebuild

**P0: Foundation**

1. **One document model; every output is derived from it.**
   - Each block stores: a stable id, its kind (heading, text, inline/display math, derivation, definition, theorem, proof, list, table, code, pseudocode, diagram {automaton, flowchart, class, tree, graph, plot}, sketch), its stroke ids and bounding box, and the reading.
   - Math readings are normalised LaTeX limited to what KaTeX accepts. Also store confidence ranges, alternatives, the user's correction, and validation flags (`katex_ok`, `typst_ok`).
   - Write one exporter per format, each covered by fixed reference-output ("golden") tests. Ink plus corrections stays the source of truth.
2. **Two rendering paths.**
   - On screen: HTML, KaTeX and the app's own SVG diagrams, themed through CSS variables (Catppuccin, Gruvbox). This reflows on phones and every block can be tapped.
   - PDF: embed the `typst` crate (Apache-2.0) and pin 0.15.x. Bundle the fonts and use no Typst Universe packages at runtime, so it works offline.
   - Convert each formula from LaTeX to Typst once, when it is recognised (MiTeX or tylax), and cache the result in the block. If conversion fails, print the LaTeX in monospace and add the block to the review queue.
   - Make TeX Live optional ("also compile the .tex with the local LaTeX"). The typeset PDF then works on Android and in the web view, no external process is started, and the Docker image shrinks by gigabytes.
3. **Copying.**
   - Every formula and derivation gets one Copy action that remembers its format, as in Mathpix. Formats: LaTeX inline / display / raw, Typst, and an image rendered by Typst as PNG or SVG.
   - Chains of lines that start with `=`, `≤`, `⇒` or `⇔` are copied as one `aligned` block.
   - On Android, image copy needs the share sheet or a custom plugin, because the Tauri clipboard only takes text there.
4. **Exports, in this order.**
   1. **Study PDF**. Options:
      - typeset only, or ink side by side;
      - light for printing, or the current theme for reading on screen;
      - A4, Letter, or "phone" (device width, unlimited height).
      Make it a tagged PDF so it is searchable and accessible.
   2. **Overleaf-ready `.zip`**. It must compile unchanged with pdfLaTeX and with LuaLaTeX, so no `fontspec`. Use these packages:
      - math and theorems: amsmath, amsthm, mathtools;
      - tables: booktabs;
      - diagrams: TikZ (automata, positioning), pgfplots;
      - code: `listings` (not `minted`, which needs shell-escape);
      - pseudocode: algpseudocode.
      Sketches go in as PDF figures.
   3. **Markdown in Obsidian style**:
      - front matter: course, date, tags;
      - math as `$`/`$$`, following Pandoc's rules;
      - flowcharts, class diagrams, state diagrams, trees and graphs as Mermaid;
      - plots, sketches and ink as SVG;
      - definitions and theorems as callouts;
      - tables as GFM, or HTML tables when cells are merged.
   4. **Anki `.apkg`** (genanki-rs, or a small writer of our own):
      - note types: Basic for definitions (term → definition) and theorems (name → statement), Cloze for starred formulas;
      - GUID = hash(notebook, block), so a second export updates the old cards;
      - math delimiters `\(…\)` and `\[…\]`, with `}}` escaped inside clozes;
      - the student's own handwriting crop on the back of the card.
      Fallback: a TSV file with `#separator:tab`, `#html:true` and `#guid column` headers. Add an optional "Send to Anki" through AnkiConnect, which means **moving Paigares off port 8765**.
   5. **Typst `.typ`**: this is generated anyway. Use only built-in Typst so it compiles anywhere.
   6. **Summary sheet**:
      - the student pins blocks: definitions, theorems, boxed formulas;
      - the app may suggest pins but never fills the sheet itself;
      - layout: dense A4 in 2–3 columns, labelled as a study sheet;
      - add an A4 template at true size for planning an exam sheet that has to be written by hand.
   7. **Handwriting PDF**: keep as today.
5. **Correction UX.**
   - **Mark uncertain spots.** Ask llama-server for the top 5 alternatives per token (`n_probs: 5`). Give tokens below the threshold a subtle dotted underline in the theme's warning colour. Start at 0.75, Mathpix's default, then calibrate. Formulas that KaTeX or the Typst conversion rejects get a solid marker and go into the review queue. Never render broken output silently.
   - **Tap a formula, in the preview or on the ink.** On tablet and desktop open an anchored popover; on phones a bottom sheet. It shows:
     - the ink crop;
     - the rendered reading, where each uncertain symbol can be tapped;
     - up to three alternative readings as rendered chips, 44 px or larger;
     - a LaTeX field with instant preview and Latex-Suite-style snippets;
     - Accept / Re-read / Change type / Undo.
   - **Symbol and sub-expression alternatives** (MathBrush/OneNote pattern):
     - Take candidates from the model's top alternatives at that position, plus a table of common confusions (x×χ, 1l|, 0Oo, vν, uμ, ε∈, z2, S5, t+).
     - Rank them by this user's own history.
     - Lassoing a sub-expression re-reads just that crop.
   - **Fix with the pen**: scratch out and rewrite inside a formula, and only that stroke group is re-read. Corrections stay tied to stroke ids and sync.
   - **Rare symbols and non-LaTeX users**: a "draw the symbol" pad (Detexify crate) for rare symbols. MathLive, loaded only when needed, as an optional editor for students who don't know LaTeX.
   - **Review queue after the lecture** ("7 readings to check"):
     - sorted by confidence;
     - keys 1/2/3 and Enter on desktop;
     - "apply to identical readings in this notebook".
   - **Learn locally**: store (crop, final LaTeX) pairs. Use them now to re-rank alternatives; per-user fine-tuning can come later as an option.

**P1**
- Model diagrams semantically and give each kind three exporters: our own SVG (screen and PDF), TikZ (LaTeX), Mermaid (Markdown). This avoids bundling CeTZ (LGPL-3.0) and downloading packages. For function plots: if a function term is recognised, offer "plot exactly"; otherwise keep the sketch.
- Read-only web view: rendered on the server, with math as KaTeX or as MathML via math-core (no JavaScript); benchmark both. Typst's HTML export is not ready yet.
- For on-device AI on phones (mode b), benchmark smaller recognisers against Uni-MuMER-Qwen3-VL-2B (about 2.65 GB at Q8): TexTeller (~298M), Pix2Text MFR 1.5, and PaddleOCR-VL-1.5/1.6 (llama.cpp). Use a test set of about 300 of the owner's own handwritten formulas and measure exact-match rate (ExpRate), character error rate, latency and RAM.

**P2**: "Copy for Word" via MathML from math-core ([Word paste behaviour](https://learn.microsoft.com/en-us/answers/a/208227)). Export sketches as Excalidraw JSON (MIT, [repo](https://github.com/excalidraw/excalidraw/)). Export raw strokes as [InkML](https://www.w3.org/TR/InkML/).

**Avoid**
- Cloud recognisers, even as an option.
- Editing the whole document as LaTeX. That breaks the link between ink and block; edit one block at a time.
- TeX Live as a hard requirement.
- LuaLaTeX-only constructs in the .tex export.
- Showing raw LaTeX first to students who don't know LaTeX.
- Modal correction prompts during the lecture.
- Auto-generated cheat sheets.
- Distributing weights trained on MathWriting.

## Open questions/risks

- **Confidence signal**: per-token probabilities with image input are unverified in llama-server. If they are missing, use disagreement between Qwen3-VL and Uni-MuMER as the signal, or re-read several times on tap. The model's probabilities may also be poorly calibrated, so the 0.75 threshold needs tuning on the owner's handwriting.
- **LaTeX dialect**: Uni-MuMER writes CROHME-style LaTeX. Test KaTeX parsing and Typst compiling on 5–10k ground-truth formulas; aim for 99% or better.
- **Typst churn**: it is still 0.x and has breaking changes. Pin the version and run golden-PDF tests on every upgrade.
- **Licences I could not verify**: the Uni-MuMER and TexTeller repositories, tylax, the Detexify training data and HandTeX. MiTeX and fletcher are confirmed only by third-party indexes. CeTZ is LGPL-3.0.
- **Android clipboard**: plain text only. genanki-rs is no longer updated, and Anki's text-import headers have quirks.
- **Demand for Typst export**: the adoption figures come from Typst itself. Treat .typ export as a cheap extra, not a pillar.
- **Exam rules differ by course**: printed summary sheets are often banned.
- **Mathpix and MyScript sources**: the details come only from search excerpts; their sites could not be opened here.

Relevant local files:
- `/home/user/kladde/crates/paigares-server/src/export.rs`
- `/home/user/kladde/compose.yaml`
- `/home/user/kladde/Dockerfile`
- `/home/user/kladde/static/vendor/katex`
- `/home/user/models`
