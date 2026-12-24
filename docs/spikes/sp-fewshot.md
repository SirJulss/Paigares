# SP-FEWSHOT: own corrections as examples for the reader

**Status:** measured on the owner's handwriting on 24 December 2026. Not passed: formulas gain 2.5 points, the criterion asks for 3. Text gains more, but the criterion does not ask about text. The fallback applies until the owner decides otherwise.

## The deciding run, 24 December 2026

The owner wrote the eight sheets of `docs/research/handwriting/`: 236 lines and formulas, 157 of text and 79 formulas, 10 of them matrices. Each sheet counts as one course. The lines of each course and kind were split in two halves by turns; the examples for a line come from the other half of its course, lines the reader had got wrong first. Model and prompts as in the first look below. The writing and its transcription stay out of this repository; only totals are here.

| Examples | Text, exact | Text, CER | Formulas, exact | Formulas, CER |
| --- | --- | --- | --- | --- |
| none | 54 of 157 (34 %) | 13.0 % | 26 of 79 (33 %) | 29.4 % |
| 1 | 63 of 157 (40 %) | 10.2 % | 28 of 79 (35 %) | 24.6 % |
| 3 | 68 of 157 (43 %) | 10.7 % | 28 of 79 (35 %) | 56.0 % |

- **Formulas:** with one example 5 became right and 3 wrong, with three 7 and 5. That is no more than chance would give (sign test, p = 0.7 and 0.8).
- **Text:** with one example 13 lines became right and 4 wrong (p = 0.05), with three 18 and 4 (p = 0.004).
- Of the errors behind the 56.0 %, 61 % come from one answer that never ended, 35 times as long as its line. With errors per line counted up to the length of the line, the CER of formulas is 24.7 %, 23.1 % and 22.3 % for none, one and three examples. The run allowed 300 tokens per answer; the app stops at 96 for text and 128 for formulas.

What this run cannot say:

- **One hand, one transcriber.** The transcription was made by the assistant from the pictures and the sheets, not checked line by line by the writer.
- **Time and golden gates:** not judged. The median rose from 4.6 to 6.0 s for text and from 7.8 to 10.3 s for formulas, on a build machine with other work on it. The golden gates of ADR-0013 were not run with examples.
- **How examples would arrive in use:** here half of a course was there from the start. In a lecture the first corrections come one by one.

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

With the synthetic hand the criterion (at least 3 points more exact formulas, CER at least 1 point lower) held with a wide margin; with a real hand it did not. A synthetic hand repeats the same shapes far more evenly than a person, so its examples help more.

For formulas the fallback stays: the same fix in the course, and later alternatives ranked by own corrections. Whether examples are built for text lines alone is a new question, and the owner's: the gain is there, the time and the golden gates still have to be measured first.
