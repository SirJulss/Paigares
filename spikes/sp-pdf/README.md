# SP-PDF: Typst in the apps, LaTeX formulas to Typst

The spike's code and corpus as they ran on 13.12.2026, copied from the build machine. [`RESULTS.md`](RESULTS.md) has every number, the method and the commands; [ADR-0015](../../docs/adr/0015-typesetting.md) has the decision.

Here: `RESULTS.md`, the formula corpus with its sources and licences (`corpus/`), the Rust harnesses and the prototype converter `rust/ownconv` (MIT), the JavaScript helpers (`js/`) and the Typst scope copies of MiTeX 0.2.4 (`typst-root/`, Apache-2.0, see `typst-root/NOTICE.txt`).

Not here, because they are large, generated or under licences this repository does not carry:

- `fonts/`: New Computer Modern from `typst-assets` 0.15.1 (one file under GPL-3.0 with font exception) and Atkinson Hyperlegible Mono 2.001 (OFL-1.1); sources and hashes in `RESULTS.md` section 8;
- `vendor/`: the sparse checkout of `typst/packages` with MiTeX 0.2.4 and `@preview/xarrow:0.2.0` (GPL-3.0-only, only used to measure MiTeX as published);
- `out/` and `contact-sheet/`: results, SVGs, PDFs, logs and the contact sheet for the owner's visual check, which `RESULTS.md` section 11 rebuilds.

The paths in `RESULTS.md` name the folder on the build machine (`/home/user/paigares-spikes/sp-pdf`); the layout below it is the same as here. One change: a font author's name quoted from a font's name table is left out, because this repository records no personal names.
