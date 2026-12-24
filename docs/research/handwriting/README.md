# Handwriting samples

Eight short sheets to copy and to solve, from the owner's modules, for measuring the reader on real handwriting (`docs/spikes.md`, SP-FEWSHOT and SP-MODELS). This folder holds only the sheets. What someone writes from them never comes here; it belongs to the private repository for the golden set.

- `sheets.json`: per sheet the lines in their order. `text`, `formula` and `code` are copied, and the entry is the ground truth; `solve` is a small task whose ground truth is the corrected reading.
- `sheets.mjs`: writes the sheets as LaTeX, with the instructions on the first page. Needs `lmodern`, `amsmath` and `amssymb`.

```sh
node docs/research/handwriting/sheets.mjs > sheets.tex && pdflatex sheets.tex
```

The person writes the sheets into a course of their own, corrects the solved ones and exports the course with Paigares closed:

```sh
paigares-next --samples ~/schriftproben.zip --course Schriftproben
```

The zip is in the format of the test sets (`crates/recognize/examples/record_replies.rs`): the crops as the model sees them, the strokes, the readings and the corrections, without times, pressure or titles. Lines are matched to `sheets.json` by lecture and order.
