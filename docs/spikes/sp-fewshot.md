# SP-FEWSHOT: own corrections as examples for the reader

**Status:** open. The deciding run needs the owner's handwriting (golden set v0). This is a first look with synthetic handwriting.

## First look, 24 December 2026

One synthetic hand, 155 lines and formulas of the synthetic golden set split in two halves: the first half gives the examples, the second is read. Model: Qwen3.5-2B Q4_K_M, the default, with the prompts of version 5. An example is the picture of a line and its right text, put before the line to read. Examples are of the same kind; those of the same module come first, and among them the ones the reader had got wrong, as corrections are.

| Examples | Text, exact | Text, CER | Formulas, exact | Formulas, CER |
| --- | --- | --- | --- | --- |
| none | 31 of 37 | 0.54 % | 16 of 40 | 25.7 % |
| 1 | 31 of 37 | 0.54 % | 19 of 40 | 21.9 % |
| 3 | 31 of 37 | 0.48 % | 22 of 40 | 19.9 % |

- With three examples 6 of 77 lines became right and none became wrong; with one example 4 and 1.
- No answer was nearer to one of its examples than to its own line: the model does not copy them.
- An answer counts as exact when only spaces and equal ways to write the same LaTeX differ.
- Times say nothing: other builds ran on the same machine. The run on an idle machine has to show that three examples stay inside budget row 10.

## What it means

The exit criterion (at least 3 points more exact formulas, CER at least 1 point lower) would hold with a wide margin. It decides nothing yet: a synthetic hand repeats the same shapes far more evenly than a person, so its examples help more than real ones may.
