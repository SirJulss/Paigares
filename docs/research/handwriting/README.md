# Handwriting samples

Eight short sheets to copy and to solve, from the owner's modules, for measuring the reader on real handwriting (`docs/spikes.md`, SP-FEWSHOT and SP-MODELS). This folder holds only the sheets. What someone writes from them never comes here; it belongs to the private repository for the golden set.

- `sheets.json`: per sheet the lines in their order. `text`, `formula` and `code` are copied, and the entry is the ground truth; `solve` is a small task whose ground truth is the corrected reading.
- `sheets.mjs`: writes the sheets as LaTeX, with the instructions on the first page. Needs `lmodern`, `amsmath` and `amssymb`. The pages are landscape, so each one, brought into a lecture as a PDF, leaves room to write below it.
- `schriftproben.pdf`: the result.

```sh
node docs/research/handwriting/sheets.mjs > schriftproben.tex && pdflatex schriftproben.tex
```

The person creates a course of their own, brings the PDF into its first lecture with **+**, writes below the tasks, corrects the solved ones and exports the course with Paigares closed:

```sh
paigares-next --samples ~/schriftproben.zip --course Schriftproben
```

The zip is in the format of the test sets (`crates/recognize/examples/record_replies.rs`): the crops as the model sees them, the strokes, the readings and the corrections, without times, pressure or titles. Page 1 of the lecture is the instructions, pages 2 to 4 are sheet 1 (lines 1 to 6, 7 to 12, 13 to 15), and so on; within a page the lines go by their order.
