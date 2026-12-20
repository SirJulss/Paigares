# Fixtures of `paigares-recognize`

Synthetic handwriting only. None of this is anyone's handwriting, and none of it ships.

| File | What | From |
| --- | --- | --- |
| `cleanup-goldens.jsonl` | 465 raw replies of Qwen3-VL-2B Q8_0, Qwen3.5-2B Q8_0 and Uni-MuMER Q8_0, each with the reading the Python cleanup of Paigares 0.3 (`server/cleanup.py`) made of it. `tests/goldens.rs` holds the Rust port to them. | SP-MODELS run `v0-synthetic-t2` of 13 December 2026 |
| `recordings.jsonl` | 24 replies of the default reader of `models/manifest.toml` with the top five tokens per position: 8 lines (4 German, 4 English), 8 formulas, 4 lines of code, 4 labels; half of each kind has a token below 75 %. `ReplayRecognizer::golden()` answers from them. | the comparison run of 20 December 2026 (ADR-0013) |
| `crops/<id>.png` | The 24 crops the recordings belong to, keyed in `recordings.jsonl` by the SHA-256 of the file. `examples/recognition_smoke.rs` reads them with the real model. | SP-MODELS golden set `v0-synthetic` |
| `hersheytext-LICENSE` | Licence of the font package the crops were drawn with. | https://github.com/techninja/hersheytextjs |

The crops were drawn by the spike's generator (a port of 0.3 `tools/synth.mjs`) with Hershey single-stroke fonts and a per-item writing style (slant, jitter, drift), then rendered black on white with the crop policy of architecture §8: text and code at an x-height of 32 to 40 px, formulas at 64 to 256 image tokens, labels at 64. The texts are sentences, formulas and code lines written for the spike. See `THIRD_PARTY_NOTICES.md` for the acknowledgements the Hershey fonts ask for.

Fields of a recording: `id`, `kind` (`text`, `formula`, `code`, `label`), `lang`, `gt` (what was written), `png_sha256`, `raw` (the model's reply), `want` (the Python cleanup's reading of it), `truncated`, `ms` (llama-server's prompt plus generation time on the build machine with 2 threads) and `probs` (`[token, logprob, [[token, logprob], ...]]`, a token that is half a UTF-8 character shows as U+FFFD).
