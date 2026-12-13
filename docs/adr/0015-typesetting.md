# ADR-0015: Typesetting

**Status:** Accepted on 13.12.2026 after SP-PDF (plan: "SP-PDF ist abgeschlossen"). Three owner decisions remain open; none changes the engine (see "Open")

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The study PDF has to work offline on every device, Android included. TeX Live is too large for the apps and GPL-licensed. The `.tex` export has to compile on Overleaf.

## Decision

- The apps embed only Typst 0.15.1 (worker thread, 30 s deadline), without its default fonts. LaTeX maths reaches Typst through an **own converter in `crates/export`**, built from the spike's prototype `spikes/sp-pdf/rust/ownconv` (MIT): a tokenizer with a bounded macro expander, a recursive-descent parser and Unicode output instead of Typst symbol names, so a later renaming in Typst cannot break old notes. It needs no `eval` and keeps input out of Typst code mode. **Not MiTeX 0.2.4:** as published it compiles none of the 656 test formulas on Typst 0.15.1, its scope imports a GPL-3.0-only package, and patched it reaches 90.2 % while dropping array rules (augmented matrices, truth tables, K-maps).
- New Computer Modern with NCM Math (GUST, approved by the owner) and Atkinson Hyperlegible Mono are embedded on purpose; the regular text weight is an open owner decision (below). Formulas that the converter or Typst rejects go into the PDF as KaTeX SVG and into the check list.
- The LaTeX project is first-class: `main.tex`, one file per lecture, only the packages in use. It compiles on Overleaf with pdfLaTeX and LuaLaTeX, without `fontspec`, `minted` or shell escape.
- The LaTeX PDF comes only from `latexd` (compose profile `latex`, TeX Live 2026): only generated `.tex`, no shell escape, `openin_any=p`, no network, 1 CPU, 60 s.
- Handwriting and submission PDFs use krilla 0.8.2.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-PDF (5 days) | ≥ 99 % of the formulas convert (MiTeX against an own converter) and compile; 30 pages in ≤ 3 s on desktop and ≤ 10 s on a phone; growth ≤ 15 MB on desktop and ≤ 12 MB on Android; fonts on the licence list | A rejected formula becomes KaTeX SVG plus an entry in the check list |

## Spike result

SP-PDF ran on 13.12.2026 on the build machine (a loaded 4-vCPU container, not a reference device). Code and corpus are in [`spikes/sp-pdf/`](../../spikes/sp-pdf/), every number in its `RESULTS.md`.

| Exit criterion | Measured | Verdict |
| --- | --- | --- |
| ≥ 99 % of the formulas convert and compile | own converter 655 of 656 (99.85 %; all 530 from 0.3 and the owner's modules); MiTeX 0 of 656 as published, 592 (90.2 %) patched | passed with the own converter |
| 30 pages ≤ 3 s desktop | 237.7 ms cold, 32.3 ms after a one-page change | passed |
| 30 pages ≤ 10 s phone; growth ≤ 12 MB Android | not measured: no Android device or NDK | open; measured when the Android app exists (budget rows 14 and 15) |
| growth ≤ 15 MB desktop | +38.21 MB raw (Typst alone 33.93 MB), +11.97 MB as xz | missed raw, met as a download |
| fonts on the licence list | all but NewCM10-Regular (GPL-3.0 with font exception) | missed for one file |

The converter also survived 200,000 mutated inputs without a panic or a stray `#`, and converts the 434 own formulas in about 2.7 ms.

## Open

The owner decides (plan, "Entscheidungen beim Bau", SP-PDF):

1. **Text font:** NewCM10-Book (GUST, from CTAN), a named exception for the unmodified NewCM10-Regular, or Libertinus Serif (OFL). The spike recommends NewCM10-Book.
2. **Data inside Typst:** every Typst 0.15.1 build carries W3C-licensed HTML, ARIA and MathML data and CC0-only ICC profiles; neither licence is on the list.
3. **Size:** whether the 15 MB desktop limit means the download (met) or the installed binary (missed; then budget row 14 moves, because Typst cannot be trimmed with features).

Also open: the owner's visual check of 200 formulas against KaTeX on the spike's contact sheet (target ≥ 98 %), and the phone numbers.

## Consequences

- Without a server, every device makes the study PDF (budget row 15).
- About 120 export goldens: Typst on every PR, pdfLaTeX and LuaLaTeX nightly and whenever `crates/export` changes.
- TeX Live stays out of every app.

## Action items

1. [x] Run the spike; keep its code under `spikes/`.
2. [x] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] Port the converter into `crates/export` with a `cargo-fuzz` target, the 656-formula corpus as a golden test on every pull request, numbering for `align` and `equation`, and `\tag` at the right margin (Test 3).
4. [ ] The owner's three decisions above, before Test 3 ships the study PDF.

## Links

- [Plan: Architektur › Erkennung, Satz und Export; Was die App kann › Export; Designsystem (typography)](../plan.md)
- [Architecture §9](../design/architecture.md)
- [Research: stem](../design/research/stem.md)
- [Research: stack](../design/research/stack.md)
- [Spike registry](../spikes.md)
