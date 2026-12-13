# SP-PDF results: Typst 0.15.1 in the apps, LaTeX → Typst conversion

Spike folder `/home/user/paigares-spikes/sp-pdf`, 13.12.2026. Plan reference: Meilensteine, SP-PDF row
("≥ 99 % der Formeln wandeln (MiTeX gegen eigenen Konverter) und kompilieren; 30 Seiten ≤ 3 s Desktop, ≤ 10 s
Handy; Wachstum ≤ 15 MB Desktop, ≤ 12 MB Android; Schriften auf der Liste"; Rückfall: abgelehnte Formel als
KaTeX-SVG plus Prüfliste) and architecture §9 "PDF engine: spike S5".

Machine: this container (4 vCPU, 15 GB RAM), not a reference device. A second workflow compiled a Rust
workspace and ran a 3.6 GB `llama-server` at the same time, so every timing below carries the load average
read from `/proc/loadavg` right before and after the run, and all of them count as taken under load.

## 1. Verdicts

| Exit criterion | Measured | Verdict |
|---|---|---|
| ≥ 99 % of the formulas convert and compile: **MiTeX 0.2.4** | as published: 617 of 656 convert, **0 of 656 compile** on Typst 0.15.1; with two one-line patches of its Typst scope: 592 of 656 = **90.2 %** (0.3 + own formulas 505 of 530 = 95.3 %, KaTeX screenshotter 87 of 126) | **missed** |
| same, **own converter** (step 6) | 655 of 656 = **99.85 %** (0.3 + own 530 of 530 = 100 %, screenshotter 125 of 126; the one miss is KaTeX's `CD` environment) | **passed** |
| ≥ 98 % match KaTeX visually on 200 samples checked by hand (architecture §9) | coarse automatic check only: own converter 200 of 200 non-empty, box width within 0.8–1.25 × KaTeX's for 196 of 200 (the other 4: three numbered environments whose number KaTeX sets at the far right, one boundary case at 1.25) | **open**: owner check in `contact-sheet/index.html` |
| 30 pages ≤ 3 s desktop | fresh process, first compile + PDF: median **237.7 ms** (235.5–246.0), 5 runs, 4 CPUs, load 2.95–3.03; pinned to 1 CPU 293.1 ms (288.9–300.7) | **passed** (this container, not a reference device) |
| one changed page ≤ 500 ms (architecture §9) | new text on one page, recompile + PDF: median **32.3 ms** (31.6–32.7) | **passed** |
| 30 pages ≤ 10 s on the phone (≤ 8 s in architecture §9) | not measured: no Android device, no Android NDK here | **open** |
| binary growth ≤ 15 MB desktop | Typst + typst-pdf + the 9 fonts + own converter, x86_64 Linux, opt-level 3, fat LTO, stripped: **+38.21 MB** uncompressed (Typst alone +33.93 MB); +11.97 MB as xz -9, +16.56 MB as gzip -9; with opt-level "s" +32.50 MB raw, 10.54 MB xz, 14.19 MB gzip (section 7) | **missed** for the binary; inside 15 MB only as a compressed download |
| binary growth ≤ 12 MB Android | not measured: the Android NDK toolchain is not available in this container (rustup has the Android targets, but there is no NDK clang, linker or sysroot); no estimate | **open** |
| PDF fonts on the allowed list | NCM 10 Bold/Italic/BoldItalic and NCM Math: GUST; Atkinson Hyperlegible Mono: OFL-1.1; **NewCM10-Regular.otf: "GPL3+FE … Distribution Exception (DE)"** in its own name table, not GUST | **missed** for one file: owner decision (section 8) |
| theorem environments, booktabs tables, highlighted code, embedded SVG (architecture §9 item 5) | all present in the 30-page document; PDF opened and rendered with poppler 24.02 (`pdfinfo`: 30 pages, A4, tagged) | **passed** |

## 2. Recommendation for ADR-0015

1. **Typst 0.15.1 in-process stays the study-PDF engine** on desktop and server: a 30-page lecture with
   theorems, align chains, booktabs tables, highlighted code and SVG diagrams compiles and exports in about
   0.24 s cold and 0.03 s after a one-page edit on this loaded 4-vCPU container, an order of magnitude inside
   both budgets. Android stays open until SP-PDF runs on a phone (speed) and with the NDK (size).
2. **Do not use MiTeX 0.2.4.** As published it compiles nothing on Typst 0.15.1 (its scope uses the removed
   symbol `kai`); its Typst scope imports `@preview/xarrow:0.2.0`, which is **GPL-3.0-only** and itself fails on
   0.15.1 (`unknown variable: style`); its prebuilt command spec emits Typst names that 0.15 renamed
   (`sect`, `diff`, `plus.circle`, `angle.l/r`); and where it compiles it silently drops array rules and column
   alignment, which hits exactly the owner's augmented matrices, truth tables and K-maps. The last release is
   from June 2024. Even patched it reaches 90.2 %.
3. **Write the converter in `crates/export`** along the lines of the prototype `rust/ownconv` (about 2,300
   lines: tokenizer with a bounded macro expander, recursive-descent parser, Unicode output instead of Typst
   symbol names, 40-line Typst prelude). It reached 99.85 % on this corpus and 100 % on the realistic part,
   needs no `eval`, emits formulas directly into the generated `.typ` (version-robust because symbols are
   Unicode), converts all 434 own formulas in about 2.7 ms, and survived 200,000 mutated inputs without a panic
   or a stray `#`. Keep the plan's fallback (KaTeX SVG plus review list) for the remaining misses.
4. **CI**: run the 656-formula corpus plus the golden set (and CROHME once available) through the converter
   and Typst on every PR, keep the contact sheet as a review artefact, add a `cargo-fuzz` target for the
   converter (the mutation test here is only a smoke test).
5. **Fonts**: the GUST permission does not cover `NewCM10-Regular.otf`; see section 8 for the three ways out.
6. **Size**: Typst costs about 34 MB in the binary; with fonts and converter 38.2 MB (32.5 MB with opt-level
   "s"), 12.0 MB (10.5 MB) after xz. The owner should
   say whether the 15 MB gate means the download (then it passes with xz) or the installed binary (then the
   budget has to move, because Typst 0.15.1 cannot be trimmed with features). For Android, check how the APK
   stores the native library before deciding: packages normally keep native libraries uncompressed so they
   can be loaded in place, and then the raw size counts.


## 3. Corpus

All formulas are in `corpus/corpus.jsonl` (one JSON object per formula with `id`, `part`, `module`,
`source`, `licence`, `latex`, `display`, `katex_ok`, `katex_error`, `katex_warnings`). Sources and licences
are listed in `corpus/LICENSES.txt`.

| Part | Source | Licence | Candidates | KaTeX 0.19.1 accepts | Rejected (reason) |
|---|---|---|---|---|---|
| (a) `ss:` KaTeX screenshotter cases | `test/screenshotter/ss_data.yaml` at KaTeX commit `8000fbd4e29c…` (= npm `katex@0.19.1` gitHead), SHA-256 `a5b1fb7b…` | MIT | 128 | 126 (119 inline, 7 display) | 2: `GroupMacros` needs custom macros, `UnsupportedCmds` is meant to fail |
| (b) `k03:` Paigares 0.3 fixtures and tests | `tests/latex.test.mjs`, `static/js/latex.js`, `crates/paigares-server/src/{cleanup,recognize,export}.rs` in `/home/user/kladde`, extracted by `corpus/scripts/kladde_formulas.py` with file:line per entry (the script checks that each literal is on its line; 4 entries are rebuilt from regex assertions and marked `derived`) | MIT | 99 unique (from 113 entries) | 96 (70 inline, 26 display) | 3: `\frac{a}{b` (unbalanced raw reading), `a\\begin{pmatrix}…` (a 0.3 cleanup artefact), `a & b \\ c & d` (`&` outside an environment) |
| (c) `own:` formulas written for the owner's modules | `corpus/own/formulas.yaml` | CC0-1.0 | 435 | 434 (133 inline, 301 display) | 1: `\permil` is not a KaTeX command |
| **Total** | | | **662** | **656** | 6 |

Part (c) per module (accepted): Theoretische Informatik 80 (sets, logic, DFA/NFA/PDA/TM transition
functions, grammars, derivations, pumping lemma, complexity classes), Digitaltechnik 64 (Boolean algebra,
De Morgan, number systems, two's complement, Σm/ΠM minterm and maxterm lists, a K-map and truth tables as
arrays, flip-flop equations, a binary addition), Lineare Algebra 80 (matrices, determinants incl. Sarrus and
Laplace, inverses, augmented matrices `{ccc|c}`, Gauss steps with `\xrightarrow{II - 2 \cdot I}` and row
operations written beside the rows, eigenvalues, Gram–Schmidt), BWL 53 (cost, break-even, compound interest,
NPV, annuities, ROI, leverage, Andler, depreciation, elasticities, numbers with decimal commas `1{,}08`),
Projektmanagement 34 (PERT, earned value SPI/CPI/EAC, network plan FAZ/FEZ/SAZ/SEZ/GP/FP, COCOMO),
Programmieren 46 (O/Θ/Ω, sums, recurrences, master theorem with `cases`, hashing, Hoare triples),
Webengineering 14, Interkulturelle Kommunikation 3 (Hofstede index formulas), general maths with align
chains and cases 60 (`aligned`, `align`, `align*`, `alignat*`, `gathered`, `cases`, `dcases`, `rcases`,
`\tag`, `\boxed`, `\cancel`, `\overbrace`, `\stackrel`).

KaTeX validation (`node js/build_corpus.mjs /home/user/paigares-spikes/sp-pdf`, output
`out/katex_validation.json`) uses the app's options from the architecture document: `throwOnError: true,
trust: false, maxExpand: 1000, maxSize: 20`, no custom macros, `strict` at its default level (warnings are
recorded, not fatal). Seven accepted formulas raised strict warnings: `€` ("Unrecognized Unicode
character"; inside `\text{}` in own:BWL-005 and own:PM-030, bare in own:BWL-048), an ideographic space
(k03:080), `ä` in math mode (k03:086), `\\` in display mode (k03:076) and `\htmlId` (ss:HTML).

## 4. Method

- **Typst 0.15.1 as a library** (crates `typst`, `typst-layout`, `typst-pdf`, `typst-svg` 0.15.1; `krilla`
  0.8.2, `comemo` 0.5.1, `codex` 0.3.0 resolved in `rust/Cargo.lock`) with a tiny `World`
  (`rust/world/src/lib.rs`): fonts only from files passed on the command line, in-memory sources, vendored
  packages from `vendor/packages/<namespace>/<name>/<version>`, fixed date, no network, no system fonts.
  `typst-assets` is built with its empty `default` feature only (`cargo tree -p sizeprobe -e features -i
  typst-assets` shows no `fonts` feature), so Typst carries no fonts of its own.
- **Fonts** (section 8): New Computer Modern 10 Regular/Bold/Italic/BoldItalic and New Computer Modern Math
  Regular, copied from the `typst-assets` 0.15.1 crate (identical to the GitHub tag `v0.15.1` files; checked
  with SHA-256 for `NewCM10-Regular.otf` and `NewCMMath-Book.otf`), and Atkinson Hyperlegible Mono
  Regular/Bold/Italic/BoldItalic 2.001 from `googlefonts/atkinson-hyperlegible-next-mono` commit
  `154d5036…`.
- **Formula template** (one compile per formula and variant, `rust/formulas/src/main.rs`): page `width:
  auto, height: auto, margin: 1pt`, text 12 pt New Computer Modern with `top-edge/bottom-edge: "bounds"`,
  equations in New Computer Modern Math; display formulas as block equations, inline ones inline; output
  page 1 as SVG via `typst-svg`. `comemo::evict(10)` after each compile, as the Typst CLI does.
- **Variants** of the conversion:
  - `published`: `mitex::convert_math` from the crate **mitex 0.2.4** (crates.io, Apache-2.0; its build
    script used the prebuilt spec because no `typst` CLI is on PATH), evaluated with `eval("$" + code +
    "$", scope: mitex-scope)` against a verbatim copy of `specs/` from the Typst package
    **`@preview/mitex:0.2.4`** (typst/packages commit `357bed0ab008…`, Apache-2.0), exactly as the package's
    own `mimath` does. That scope imports `@preview/xarrow:0.2.0`, vendored from the same commit.
  - `clean`: the same converter, scope with two one-line patches (`typst-root/mitex-scope-clean`, diff in
    `typst-root/NOTICE.txt`): the `xarrow` import points to an own 7-line MIT shim (`typst-root/xarrow-shim.typ`,
    built on `math.stretch`), and `$kai A T E X$` (the `\KaTeX` logo) uses `K` because Typst 0.15's symbol
    table no longer has `kai`.
  - `package` / `package-clean`: the official package call `#mitex(..)` / `#mi(..)` (conversion by the
    package's WASM plugin inside Typst), unpatched and with the same two patches.
  - `own`: the own converter prototype from step 6 (`rust/ownconv`, MIT), whose output is inserted directly
    as `$ … $` (no `eval`), with a 40-line helper prelude (`rust/ownconv/src/prelude.typ`).
- **Visual comparison**: 200 formulas drawn at random from the 656 accepted ones (`node js/sample.mjs`,
  mulberry32, seed 20261213; 142 own, 32 screenshotter, 26 from 0.3) are rendered side by side in
  `contact-sheet/index.html`: KaTeX 0.19.1 HTML (scaled to the same 12 pt), Typst SVG from the own converter,
  Typst SVG from MiTeX (`clean`). I cannot judge visual equality beyond obvious failures; the page computes a
  coarse automatic check in the browser (non-empty output; Typst box width and aspect ratio against the KaTeX
  box) and `js/measure_sheet.mjs` reads it with headless Chromium 1243 (Playwright `playwright-core` 1.63.0).

## 5. Formula conversion: results

Command (release build, load average 4.16 before and after, 1.2 s for all 3,280 compiles):
`rust/run_formulas.sh` (= `rust/target/release/formulas --corpus corpus/corpus.jsonl --root typst-root
--packages vendor/packages --font … --sample out/sample_ids.json --out out/formulas --variants
published,clean,package,package-clean,own`), log `out/formulas-run.log`, one JSON line per formula and
variant in `out/formulas/results.jsonl`; summary by `python3 -I corpus/scripts/analyse.py . out/formulas
out/coarse.json > out/formulas-summary.json`.

### 5.1 Rates (converted without error / compiled without error)

| Variant | (a) screenshotter, 126 | (b) Paigares 0.3, 96 | (c) own, 434 | (b)+(c), 530 | all, 656 |
|---|---|---|---|---|---|
| MiTeX crate + published scope (`published`) | 89 / **0** | 96 / **0** | 432 / **0** | 528 / **0** | 617 / **0 (0.0 %)** |
| official package, WASM plugin (`package`) | – / 0 | – / 0 | – / 0 | – / 0 | – / **0 (0.0 %)** |
| MiTeX crate + patched scope (`clean`) | 89 / 87 | 96 / 96 | 432 / 409 | 528 / 505 | 617 / **592 (90.2 %)** |
| official package, patched the same way (`package-clean`) | – / 87 | – / 96 | – / 409 | – / 505 | – / **592 (90.2 %)** |
| own converter (`own`) | 125 / 125 | 96 / 96 | 434 / 434 | 530 / 530 | 655 / **655 (99.85 %)** |

(For the package variants conversion happens inside the compile, so only compile counts exist.)

### 5.2 Why MiTeX fails

- **As published, nothing compiles** (617 of 617 converted formulas and 656 of 656 package calls fail with
  `unknown variable: kai`). `specs/latex/standard.typ` line 1030 defines the `\KaTeX` logo as
  `$kai A T E X$`; Typst 0.15.1 (symbol table `codex` 0.3.0) has no `kai` any more, so the whole scope module
  fails to evaluate and takes every formula with it.
- **GPL dependency:** line 1 of the same file imports `@preview/xarrow:0.2.0` (`typst.toml`: `license =
  "GPL-3.0-only"`). Evaluating it inside the app would put GPL code into the app's process, which the owner's
  rule ("GPL tools only as separate programs") excludes. It is also broken on 0.15.1: calling `xarrow`
  fails with `unknown variable: style` (`style()` was removed from Typst), checked with `rust/target/fast/tcheck`
  on a copy in the scratch directory.
- **With both lines patched** (`clean`), 64 of 656 still fail:

| Class | Count (screenshotter / realistic) | Examples |
|---|---|---|
| converter: unknown command | 34 (34 / 0) | `\blue`, `\red`, `\rule`, `\verb`, `\mathscr`, `\hdashline`, `\genfrac`, `\htmlId`, `\mathllap`, `\smash`, `\phase`, `\xrightleftarrows`, `\textdollar` |
| Typst: unknown symbol modifier (0.15 renamed variants that the prebuilt MiTeX spec still emits: `plus.circle` → `plus.o`, `angle.l/r` → `chevron.l/r`) | 16 (1 / 15) | own:DT-015 `A \oplus B = …`, own:LA-051 `\langle x, y \rangle = x^T y`, own:TI-056 |
| Typst: unknown variable (renamed symbols: `sect` → `inter` 7×, `diff` → `partial` 2×) | 9 (1 / 8) | own:TI-002 `A \cap B = …`, own:MA-033 `\frac{\partial f}{\partial x}` |
| converter: unknown environment | 4 (2 / 2) | `alignat*` (own:MA-019), `dcases` (own:MA-023), `matrix*`, `CD` |
| converter: other | 1 (1 / 0) | `\'` text accents (ss:AccentsText) |

  The renamed names sit in the converter's prebuilt command spec (`mitex-spec-gen` 0.2.4,
  `assets/artifacts/spec/default.rkyv`), so a fix means regenerating that spec, not only patching the scope.
  Each of these names was checked against Typst 0.15.1 with `tcheck` (`plus.circle`, `angle.l`, `sect`,
  `diff` fail; `plus.o`, `chevron.l`, `inter`, `partial` compile).

### 5.3 What MiTeX compiles but changes

`specs/latex/standard.typ` maps `\hline` and `\vline` to ignored symbols and its `array` handler keeps only
`l`/`c`/`r` from the column spec and aligns every column like the first. Counted over the 592 formulas the
`clean` variant compiles (`mitex_silent_loss` in `out/formulas-summary.json`): `\hline`/`\hdashline` in 5,
vertical rules in the column spec (augmented matrices `{ccc|c}`, truth tables `{cc|c}`, K-map `{c|cccc}`) in
10, mixed column alignment in 2, `\tag` (dropped) in 3, decimal comma `{,}` (rendered with punctuation space,
"1, 08") in 20; together **34 formulas, 32 of them in the realistic part**. The contact sheet shows it, e.g.
own:LA-011 and own:LA-065 lose the bar of the augmented matrix. Some unknown constructs come out as visible
garbage instead of an error (ss:TextWithMath prints `mitexsans(`, ss:Units prints `1em` as text). So even
the 505 of 530 realistic formulas MiTeX compiles overstate what it renders correctly; at most 473 of 530
(89.2 %) are free of these known changes.

### 5.4 Rust crate and WASM plugin agree

All 592 formulas that compile in `clean` give byte-identical SVG in `package-clean` (`parity` in
`out/formulas-summary.json`: 592 identical, 0 different, 0 compiled in only one). The `mitex` 0.2.4 crate
therefore behaves exactly like the plugin in `@preview/mitex:0.2.4`, and the numbers above apply to both.

### 5.5 Own converter (step 6, prototype)

MiTeX missed the gate, so I analysed the classes above and wrote the smallest converter I could make pass
for the KaTeX subset (`rust/ownconv`, MIT; `src/lib.rs` 2,088 lines, `src/symbols.rs` 188, `src/prelude.typ`
40):

- **Unicode instead of Typst names** for every symbol (`\cap` → `∩`, `\oplus` → `⊕`, `\langle` → `\⟨`):
  the whole class "renamed in Typst 0.15" cannot occur, and future renames cannot break old notes.
- **Arrays with rules and per-column alignment**: `mat(augment: …)` when all columns share one alignment
  (augmented matrices, truth tables, K-maps), otherwise a `grid`-based `pgarray` helper with solid and dashed
  rules. Matrix and `cases` cells are wrapped in `inline(…)`, because Typst sets them in script style inside
  inline equations while amsmath/KaTeX use text style.
- **Delimiters** are escaped so Typst does not auto-scale them (KaTeX does not), `|` gets an explicit math
  class (Typst spaces a bare `|` depending on the whitespace around it), relation symbols take side scripts
  as in KaTeX, `\xrightarrow` uses `stretch(→)` (the long arrow `⟶` does not stretch in NCM Math).
- **Environments**: matrix family (incl. `matrix*`, `smallmatrix`), `array`/`darray`/`subarray`,
  `cases`/`dcases`/`rcases`, `aligned`/`align(*)`/`alignat(*)`/`alignedat`/`split`/`gather(ed)`/`equation`/
  `multline`; top-level aligned formulas use Typst's own alignment, nested ones a centred box.
- **Text mode** with nested math, `\textbf`… and old switches, accents (`\'a` → á via NFC), ligatures.
- **KaTeX extras** used by the screenshotter cases, approximated: colours, sizes, `\rule`, phantoms,
  `\llap`…, `\raisebox`, `\boxed`, `\cancel` family, `\not`, `\Set`/`\Braket`, `\mathchoice`, `\verb`,
  `\href`, `\html*`, `\includegraphics` (placeholder box), `\def`/`\newcommand`/`\let`.
- **Safety**: every input character becomes a letter, digit, escaped character or Typst string, so input can
  never reach Typst code mode. Limits like KaTeX's `maxExpand`: 20,000 input characters, 1,000 macro
  expansions, 50,000 tokens, 200 nesting levels, 200 kB output. A first mutation run without the token limit
  was OOM-killed at 6.3 GB, so the limits are needed.
- **Mutation smoke test** (not a coverage-guided fuzzer):
  `ulimit -v 2500000; rust/target/fast/examples/fuzzlite corpus/corpus.jsonl 200000 20261213` →
  `out/fuzzlite.json`: 200,000 mutated inputs (deletes, inserts, duplications, swaps, injected `#import`,
  `$`, `\def` recursion, `\verb|#x|`, control characters), 59,902 converted, 140,098 rejected with an error,
  **0 panics, 0 outputs with a `#` outside the converter's own forms**; slowest single input 92.5 ms, all
  200,000 in 1.4 s (fast profile, load 7.02 → 7.10; log `out/fuzzlite.log`).

Remaining misses and known approximations (`own_known_approximations` in the summary): `CD` (commutative
diagrams, 1 screenshotter case) is not implemented; numbered `align`/`equation`/`gather` are not numbered
(4 formulas; KaTeX numbers them); `\tag` sits 2 em after the formula instead of at the right margin (3);
20 screenshotter cases use approximated extras (colours, `\phase`, `\angl`, `\raisebox`, laps,
`\genfrac`, `\mathchoice`, `\includegraphics`).

### 5.6 Speed per formula

From the same release run (load 4.16): conversion of one formula, own converter median 10.8 µs (p95 26.6,
max 94.0; 655 formulas in 8.0 ms total), MiTeX crate median 15.9 µs (p95 36.0, max 253.6; 617 formulas in
11.2 ms). Compiling a one-formula document with warm caches: own median 0.15 ms (p95 0.34), MiTeX
`eval` with scope 0.21 ms (p95 0.68), official package with WASM plugin 0.40 ms (p95 2.06).

### 5.7 Contact sheet and coarse automatic check

`contact-sheet/index.html` (self-contained: KaTeX CSS and fonts under `contact-sheet/katex/` with KaTeX's
MIT licence, Typst SVGs under `contact-sheet/svg/own/` and `svg/clean/`) shows the 200 sampled formulas with
their LaTeX, KaTeX 0.19.1, the own converter and MiTeX side by side, a coarse-check column and a "differs"
checkbox per row that the page counts against the 98 % target (at most 4 of 200) and can copy out.
Commands: `node js/contact_sheet.mjs <sp-pdf> out/formulas` and `node js/measure_sheet.mjs <sp-pdf>
out/coarse.json out/sheet-shots 25` (headless Chromium 1243).

| | own converter | MiTeX (`clean`) |
|---|---|---|
| Typst output present and non-empty | 200 of 200 | 182 of 200 |
| median width ratio Typst/KaTeX | 1.00 | 1.00 |
| width within 0.8–1.25 × KaTeX | 196 of 200 | 169 of 200 |
| aspect ratio within a factor of 1.5 | 170 of 200 | 149 of 200 |

The aspect check is noisy by construction: Typst renders with `top-edge/bottom-edge: "bounds"` (tight glyph
box) while KaTeX's box includes its strut, so short inline formulas look "taller" in KaTeX. The four width
outliers of the own converter are ss:Equation, ss:Tag and own:MA-018 (KaTeX sets the equation number at the
far right) and k03:086 (`\cdot ä`, ratio exactly 1.25). I skimmed all 200 rows in screenshots
(`out/sheet-shots/rows-*.png`) and fixed what I saw (cell styles, bar spacing, side scripts, matrix column
gap); I cannot certify visual equality, which is the owner's check.

## 6. Document speed (30 pages)

The document (`rust/docbench`, built in memory per run): an outline page and 29 page files (`main.typ`
`#include`s `pages/p01.typ` … `p29.typ`) with numbered headings, a numbered theorem environment per page
(Definition/Satz/Lemma/Beispiel with a shared counter, `context` numbering), proofs with QED box, align
chains, `cases` and matrices, 2–3 paragraphs of German lecture text with inline formulas, every third page a
booktabs-style table (`table.hline` 0.08/0.05/0.08 em, header), every third page a Java/JS/HTML/CSS code
block in Atkinson Hyperlegible Mono with Typst's highlighting, every third page an embedded SVG figure (DFA,
flowchart, UML class, K-map, text in New Computer Modern). All formulas come from the own corpus through the
own converter (434 converted per run in 2.7 ms). Result: 30 A4 pages, 409,134 bytes, tagged PDF, 0 Typst
warnings, `pdffonts` lists five embedded subsets (NewCM10 Regular, Bold, Italic, NewCMMath Regular,
AtkinsonHyperlegibleMono Regular). Page images rendered by poppler (`pdftoppm -r 70 -f 1 -l 4 -png out/docbench/lecture-files.pdf …`):
`out/docbench/png/p-01.png` … `p-04.png` and `p-15.png`.

Per process: build the World (fonts from disk), **cold** = first `typst::compile` + `typst_pdf::pdf`;
then 5 **warm** iterations (no change) and 5 **changed-page** iterations, each with a new, never compiled
version of page 15 (other pages unchanged), each followed by PDF export, `comemo::evict(10)` after every
compile. Command: `python3 -I rust/run_docbench.py <sp-pdf> 5 5` (release binary, 5 fresh processes per
configuration), raw data `out/docbench/runs.json`, summary `out/docbench/summary.txt`, log
`out/docbench/runs.log`.

| Configuration (5 processes each) | load avg (1 min) | cold compile | cold PDF | **cold total** | warm total | **one page changed** (compile + PDF) |
|---|---|---|---|---|---|---|
| page files, 4 CPUs | 2.95 → 3.03 | 216.7 (215.9–225.4) | 20.5 (18.8–21.8) | **237.7 (235.5–246.0)** | 15.6 (15.5–15.9) | **32.3 (31.6–32.7)** = 15.4 + 17.1 |
| one source file, 4 CPUs | 3.03 | 219.6 (200.2–225.4) | 20.5 (17.7–23.5) | **240.0 (217.8–248.9)** | 16.1 (14.1–16.8) | **33.3 (31.2–37.2)** = 16.9 + 16.9 |
| page files, `taskset -c 0` (1 CPU) | 3.03 → 3.11 | 267.3 (262.8–271.9) | 26.1 (25.8–28.7) | **293.1 (288.9–300.7)** | 15.4 (15.2–15.4) | **33.4 (32.6–35.3)** = 15.7 + 17.4 |

All values in ms, median (min–max) over the 5 processes (for warm and changed: median over each process's 5
iterations; the compile/PDF split is the median over all 25 iterations). World set-up was 2.9 ms. Whole
process wall time including the conversion and 11 compiles: 465–564 ms.

Notes:
- The PDF export (15–17 ms) is not incremental and dominates the warm and changed cases; compile after an
  unchanged run is 0.4 ms.
- A first version of the benchmark alternated between two versions of the changed page; from the third
  iteration on comemo answered from its cache (0.4 ms). That measured caching, not editing, and was replaced;
  the numbers above use a new page text every time.
- `pdfinfo` (poppler 24.02) prints one line "Syntax Error: Suspects object is wrong type (boolean)" for
  Typst's `/MarkInfo<</Marked true/Suspects false>>`, which is a boolean as the PDF specification defines it;
  `pdftoppm` renders all 30 pages without a message.
- These are timings on a shared, loaded container. They say Typst is not the bottleneck by a wide margin;
  they do not replace the nightly budget row 15 on the reference devices, and nothing here measures a phone.

## 7. Binary size

Minimal release binaries for x86_64 Linux from one crate (`rust/sizeprobe`): without features it only
reads a text file and writes it back (an app without a PDF engine); with features it typesets the input into a
PDF through the same World, so the linker keeps the whole PDF path. Profile `release`: opt-level 3,
`lto = "fat"`, `codegen-units = 1`, `strip = true`. Built by `rust/build_release.sh` and
`rust/build_sizes_rest.sh` and, for opt-level "s", `rust/build_size_s.sh` (logs `out/build-release.log`,
`out/build-sizes-rest.log`, `out/build-size-s.log`; the first `release-s` attempt failed because the shared
disk ran full, the second ran with a watchdog that would stop it below 3 GB free); measured by
`python3 -I rust/size_report.py . ~/.cargo/registry/src/*/typst-assets-0.15.1 > out/size/report.json`
(file size, Python `gzip` level 9 and `lzma` preset 9 as a stand-in for an installer that compresses, growth
against the baseline, and a byte search for embedded assets).

| Binary | Bytes | Growth, raw | Growth, xz -9 | Growth, gzip -9 |
|---|---|---|---|---|
| baseline: reads a text file and writes it back (no PDF engine) | 320,960 | 0.00 MB | 0.00 MB | 0.00 MB |
| + Typst 0.15.1 compiler + typst-pdf, fonts read from disk | 34,249,008 | 33.93 MB | 10.02 MB | 13.89 MB |
| + the 9 font files embedded (`include_bytes!`) | 38,330,768 | 38.01 MB | 11.90 MB | 16.46 MB |
| + own converter (**the configuration the apps would ship**) | 38,530,416 | 38.21 MB | 11.97 MB | 16.56 MB |
| + MiTeX 0.2.4 instead (crate + patched scope files) | 38,637,440 | 38.32 MB | 11.99 MB | 16.58 MB |
| + own converter + typst-svg ("copy formula as SVG") | 38,719,520 | 38.40 MB | 12.03 MB | 16.64 MB |
| profile `release-s` (opt-level "s", otherwise the same): baseline | 301,320 | 0.00 MB | 0.00 MB | 0.00 MB |
| `release-s`: Typst + fonts + own converter | 32,799,584 | **32.50 MB** | 10.54 MB | 14.19 MB |

- **Typst itself is 33.93 MB** of the growth. The nine fonts add 4,081,760 bytes (the files total 4,097,096),
  the own converter 199,648 bytes, MiTeX would add 306,672 bytes, `typst-svg` 189,104 bytes.
- **Gate (≤ 15 MB desktop): missed** for the uncompressed binary (38.21 MB with opt-level 3, 32.50 MB with
  opt-level "s"). Compressed, the growth is 11.97 MB (xz) / 16.56 MB (gzip) with opt-level 3 and 10.54 MB
  (xz) / 14.19 MB (gzip) with opt-level "s". Which number the gate means is an owner decision.
- Typst 0.15.1 has no cargo features: HTML export (`typst-html`), the bibliography engine (`hayagriva` with
  its CSL data), the syntax definitions (`syntect`/`two-face`), the plugin runtime (`wasmi`) and the image
  codecs always come along. Levers that remain: opt-level "s" (measured: 38.21 → 32.50 MB raw, 10.54 MB
  xz, 14.19 MB gzip; "z" not measured), `panic = "abort"`, font subsetting
  or fewer font files. In the real app part of the tree (`krilla` for the handwriting PDF, `image`, `flate2`,
  `serde`) is linked anyway, so the marginal growth there is smaller than against this 0.3 MB baseline; the
  scaffold's size gate (budget row 14) should measure it on the real app.
- **Android: not measured.** The Android NDK toolchain is not in this container (rustup has
  `aarch64-linux-android` and the other Android targets, but no NDK clang, linker or sysroot; the only "ndk"
  directory found is an empty placeholder another workflow created in the shared scratch directory), so no
  Android binary could be linked and no estimate is given.



## 8. Fonts and licences

### 8.1 Font files of the PDF path

Name tables read with `rust/target/release/fontinfo fonts/typst-assets-0.15.1/*.otf
fonts/atkinson-hyperlegible-mono/*.otf > out/fontinfo.json` (ttf-parser 0.25.1). The New Computer Modern
files have no licence fields (name IDs 13/14 are empty); their licence is stated in the copyright string
(name ID 0), quoted here. SHA-256 with `sha256sum`.

| File (source) | SHA-256 | Bytes | Licence statement in the font | Licence | On the owner's list | In the 30-page PDF |
|---|---|---|---|---|---|---|
| NewCM10-Regular.otf (typst-assets 0.15.1), version 8.1.1 | `328698d7…bf3d1` | 717,588 | ID 0: "(Copyleft) 2019-2026 [name of the font author]. This work is released under the GPL3+FE -- see https://www.gnu.org/licenses/gpl-faq.html#FontException Distribution Exception (DE) is added in Section 7 of GNU-GPL3." | GPL-3.0-or-later with Font Exception and Distribution Exception | **no** | yes (subset) |
| NewCM10-Bold.otf, 8.1.1 | `40b0b32b…5152e` | 629,288 | ID 0: "(C) 2019-2026 [name of the font author]. This work is released under the GUST Font License" | GUST Font License 1.0 (LPPL-1.3c) | yes, if unmodified | yes |
| NewCM10-Italic.otf, 8.1.1 | `a55d0760…4a9d6` | 721,176 | same GUST statement | GUST | yes, if unmodified | yes |
| NewCM10-BoldItalic.otf, 8.1.1 | `fb53f435…99fdf` | 609,000 | same GUST statement | GUST | yes, if unmodified | no (not used) |
| NewCMMath-Regular.otf, version string "4.0" | `d66ac1cc…3df7` | 1,306,268 | same GUST statement | GUST | yes, if unmodified | yes |
| AtkinsonHyperlegibleMono-Regular.otf (googlefonts/atkinson-hyperlegible-next-mono `154d5036`), 2.001 | `ccc9c3d7…998d` | 27,556 | ID 13: "This Font Software is licensed under the SIL Open Font License, Version 1.1. …", ID 14: https://openfontlicense.org | OFL-1.1 | yes | yes |
| AtkinsonHyperlegibleMono-Bold/Italic/BoldItalic.otf, 2.001 | `d0894a3a…`, `eded5f50…`, `b1ff75de…` | 27,772 / 29,068 / 29,380 | same OFL statement | OFL-1.1 | yes | no |

The `typst-assets` NOTICE says the same: "All fonts are distributed under the GUST license except
NewCM10-Regular, all NewCMUncial, and all NewCM*Devanagari which are distributed with GPL3 or later plus
Font Exception (FE) plus Distribution Exception (DE)". Three ways out, for the owner:
(a) allow the unmodified `NewCM10-Regular.otf` as a named exception (the Font Exception covers PDFs that embed
it; the app would ship the font as a separate, unmodified file); (b) use **NewCM10-Book** for the regular
weight (GUST, same family, slightly darker; together with NewCMMath-Book, which `typst-assets` already has),
which has to be fetched from CTAN because CTAN is not reachable from this container; (c) Libertinus Serif
(OFL-1.1, also in `typst-assets`) for text with NCM Math (GUST) for formulas. I would take (b).
Whether the `typst-assets` copies are *unmodified* upstream files could not be checked here (no CTAN); the
version strings are mixed (text 8.1.1, Math Regular/Book "4.0", Math Bold 5.3.0), so compare SHA-256 against
the CTAN `newcomputermodern` release before shipping.

### 8.2 Rust crates of the PDF path

`cargo deny --manifest-path rust/sizeprobe/Cargo.toml --all-features check licenses` (cargo-deny 0.22.3,
`rust/deny.toml` = the owner's allow-list MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, OFL-1.1, Unicode-3.0,
CC0-1.0, no exceptions; targets Linux x86_64/aarch64, Windows, macOS arm64, Android arm64/armv7/x86_64),
output `out/cargo-deny-licenses.txt`, listing `out/cargo-deny-list-sizeprobe-allfeatures.tsv`: 343 crates
(Typst, typst-pdf, typst-svg, MiTeX, the own converter). **One crate is outside the list: `ar_archive_writer`
0.5.5, `Apache-2.0 WITH LLVM-exception`**, a build-time dependency of `psm` → `stacker` → `typst-eval` (it
writes a static archive in `psm`'s build script and is not linked into the binary; the exception only adds
permissions, and `paigares-next/deny.toml` already allows it). All others pass through an allowed licence;
worth knowing: `roman-numerals-rs` 3.1.0 passes only via `0BSD OR CC0-1.0` (CC0 as the alternative, which the
rule allows), `ryu` 1.0.23 via `Apache-2.0 OR BSL-1.0`, the `Unlicense OR MIT` crates (memchr, csv, …) via MIT.

### 8.3 Data inside the Typst binary (`typst-assets` 0.15.1)

`typst-assets` declares `Apache-2.0`, which is all cargo-deny sees, but its NOTICE lists bundled third-party
data. `rust/size_report.py` searched the release binaries for byte chunks of each asset file and for
distinctive strings of the generated HTML data. Found in every Typst build (also without our fonts):

| Data (typst-assets) | Licence per NOTICE | In the binary | On the owner's list |
|---|---|---|---|
| PDF standard fonts `Foxit*.pfb` (from PDFium; used for PDF images) | BSD-3-Clause | yes | yes |
| ICC profiles `sRGB-v4`, `sGrey-v4`, `CMYK-to-XYZ` | CC0-1.0 | yes | only "as an alternative licence"; here it is the only licence → owner check |
| ICU CJ line-segmentation data (`icu_cj_segment.postcard`, used by line breaking) | no NOTICE entry; the crate says Apache-2.0, the data is generated by `icu4x-datagen` from ICU/CLDR data (upstream Unicode-3.0) | yes | yes (Apache-2.0; Unicode-3.0 for data) |
| HTML element/attribute data from the WHATWG HTML and Fetch standards | CC-BY-4.0, "portions incorporated into source code … BSD 3-Clause" | yes | BSD-3-Clause yes, CC-BY-4.0 no |
| HTML data from W3C WAI-ARIA 1.1 and Referrer Policy; MathML-core operator data | W3C Document License | yes (ARIA and referrer strings found; the MathML table is numeric and was not searched) | **no** |
| fonts (Libertinus, NCM, DejaVu) | OFL / GUST / GPL+FE / Bitstream | **no** (feature `fonts` is off) | – |

The HTML/MathML data comes with `typst-html`, a mandatory dependency of the `typst` crate in 0.15.1 (no
cargo feature turns it off), so it is in every app that embeds Typst. The W3C Document License is permissive
(copy, modify, distribute with the notice) but is not on the list: an owner decision, like the ICC profiles.

### 8.4 Typst packages and JavaScript

- The own converter needs no Typst package at runtime (its prelude is our own code).
- MiTeX's Typst package and spec files: Apache-2.0; its dependency `@preview/xarrow:0.2.0`: GPL-3.0-only
  (excluded by the owner's rule; only vendored here to measure the published state, never shipped).
- Spike tooling (not shipped): `katex` 0.19.1 (MIT), `yaml` 2.9.1 (ISC), `playwright-core` 1.63.0
  (Apache-2.0), see `js/package-lock.json`.


## 9. Open owner checks and open items

1. **Contact sheet** (owner): open `contact-sheet/index.html` in a browser, skim the 200 rows and tick
   "differs" wherever the own converter's column does not show the same formula as KaTeX; the counter at the
   top shows the result against the 98 % target (at most 4 of 200). The MiTeX column is there for comparison.
2. **Fonts** (owner): decide NewCM10-Regular (GPL-3.0-or-later + FE + DE): named exception, NewCM10-Book from
   CTAN, or Libertinus Serif for text (section 8.1). Before shipping any NCM file, compare its SHA-256 with
   the CTAN `newcomputermodern` release (unmodified = GUST applies).
3. **Licences inside Typst** (owner): the W3C Document License (HTML/ARIA/MathML data) and CC0-only ICC
   profiles are compiled into every Typst build (section 8.3); `ar_archive_writer` (Apache-2.0 WITH
   LLVM-exception) is a build-time dependency (section 8.2).
4. **Size** (owner): the 15 MB desktop growth gate is missed on the raw binary (section 7). Decide whether the
   gate means the uncompressed binary or the installer download, or move the budget.
5. **Android**: speed on the 4 GB phone and APK growth need a device and the Android NDK; neither is
   available here, so nothing is estimated.
6. **CROHME/golden set**: the architecture gate names golden and CROHME formulas; CROHME ground truth was not
   available offline. Run it through the converter once the golden set exists.
7. **Converter hardening**: a `cargo-fuzz` target (the mutation test is only a smoke test), numbering for
   `align`/`equation`, `\tag` at the right margin, and `CD` if wanted.

## 10. Files written

All under `/home/user/paigares-spikes/sp-pdf` (standalone: own Cargo `[workspace]` in `rust/`, own
`package.json` in `js/`; nothing outside the folder was changed).

- `RESULTS.md` (this file)
- `corpus/`: `corpus.jsonl` (662 candidates, 656 KaTeX-accepted), `LICENSES.txt`, `sources/`
  (`katex-ss_data.yaml`, `KATEX-LICENSE`, `kladde-0.3.json`), `own/formulas.yaml`, `scripts/kladde_formulas.py`,
  `scripts/analyse.py`
- `js/`: `package.json`, `package-lock.json`, `build_corpus.mjs`, `sample.mjs`, `contact_sheet.mjs`,
  `measure_sheet.mjs`, `shot.mjs`
- `rust/`: workspace `Cargo.toml`, `Cargo.lock`, `deny.toml`; crates `world` (tiny Typst World), `formulas`
  (formula harness and `tcheck`), `ownconv` (own converter, prelude, examples `conv` and `fuzzlite`),
  `docbench` (30-page benchmark), `fontinfo` (name tables), `sizeprobe` (size variants); scripts
  `run_formulas.sh`, `run_docbench.py`, `build_release.sh`, `build_sizes_rest.sh`, `build_size_s.sh`,
  `size_report.py`; `target/release/` keeps only the final binaries (the build trees were deleted to give the
  shared disk back)
- `typst-root/`: MiTeX scope copies (`mitex-scope-published/`, `mitex-scope-clean/`), `xarrow-shim.typ`,
  `NOTICE.txt`, probe files
- `fonts/`: the font files with `typst-assets` NOTICE and LICENSE, Atkinson's `OFL.txt` and `SOURCE.txt`
- `vendor/`: sparse checkout of typst/packages (mitex 0.2.4, xarrow 0.2.0), `packages/` (with the patched
  copy under the `@patched` namespace), Atkinson Hyperlegible Next Mono clone
- `contact-sheet/`: `index.html`, `katex/` (CSS, fonts, licence), `svg/own/`, `svg/clean/`
- `out/`: `katex_validation.json`, `sample_ids.json`, `formulas/results.jsonl` (+ sample SVGs),
  `formulas-run.log`, `formulas-summary.json`, `coarse.json`, `sheet-shots/rows-*.png`, `fuzzlite.json`,
  `fuzzlite.log`,
  `docbench/` (`runs.json`, `runs.log`, `summary.txt`, `lecture-files.pdf`, `lecture-single.pdf`, `png/`),
  `fontinfo.json`, `cargo-deny-licenses.txt`, `cargo-deny-list-sizeprobe-allfeatures.tsv`, `size/`
  (binaries per profile, `report.json`), `size-input.txt`, build logs (`build-release.log`,
  `build-sizes-rest.log`, `build-size-s.log`)

## 11. Commands to reproduce

```
cd /home/user/paigares-spikes/sp-pdf
python3 -I corpus/scripts/kladde_formulas.py /home/user/kladde corpus/sources/kladde-0.3.json
(cd js && npm ci --ignore-scripts && node build_corpus.mjs .. && node sample.mjs ..)
(cd rust && ./build_release.sh && ./build_size_s.sh)   # measurement binaries and size probes (fat LTO)
rust/run_formulas.sh                        # 5 variants x 656 formulas -> out/formulas
(cd js && node contact_sheet.mjs .. ../out/formulas && node measure_sheet.mjs .. ../out/coarse.json ../out/sheet-shots 25)
python3 -I corpus/scripts/analyse.py . out/formulas out/coarse.json > out/formulas-summary.json
python3 -I rust/run_docbench.py "$PWD" 5 5  # 30-page benchmark -> out/docbench
python3 -I rust/size_report.py . ~/.cargo/registry/src/*/typst-assets-0.15.1 > out/size/report.json
rust/target/release/fontinfo fonts/*/*.otf > out/fontinfo.json
cargo deny --manifest-path rust/sizeprobe/Cargo.toml --all-features check licenses
(cd rust && cargo build --profile fast -p ownconv --example fuzzlite && ulimit -v 2500000 && target/fast/examples/fuzzlite ../corpus/corpus.jsonl 200000 20261213)
```
