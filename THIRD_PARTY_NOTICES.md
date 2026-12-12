# Third-party notices

Paigares itself is released under the MIT License (see `LICENSE`). The parts below come from other
projects and keep their own licenses. Each license text sits next to the files it covers.

## Bundled

| Component | Version | License | Location | Source |
|---|---|---|---|---|
| KaTeX (including its fonts) | 0.16.22 | MIT | `static/vendor/katex/` | https://github.com/KaTeX/KaTeX |
| pdf.js (pdfjs-dist) | 6.5.438 | Apache-2.0 | `static/vendor/pdfjs/` | https://github.com/mozilla/pdf.js |
| pdf-lib | 1.17.1 | MIT; the bundle contains pako (MIT) and tslib (Apache-2.0, notice in the file header) | `static/vendor/pdf-lib/` | https://github.com/Hopding/pdf-lib |
| Mathboard board geometry | – | MIT | `static/js/vendor/mathboard-geom.js` | https://github.com/mrcal17/mathboard |
| MinecrafTeX | – | code MIT, font SIL OFL 1.1 (derived from Monocraft) | `static/vendor/minecraftex/` | https://github.com/ChattelionLuo/MinecrafTeX |

pdf.js is included unmodified (`build/pdf.min.mjs`, `build/pdf.worker.min.mjs`, `cmaps/`,
`standard_fonts/`, `wasm/`, `iccs/`). The standard fonts and color profiles in it have their own
licenses, which pdf.js lists in its repository.

The MinecrafTeX font is a derived font under the SIL Open Font License 1.1, see
`static/vendor/minecraftex/OFL.txt` and `NOTICE`. "Monocraft" is a Reserved Font Name and is
not used. Neither MinecrafTeX nor Paigares is affiliated with Mojang or Microsoft.

## Fetched by the install script

These are downloaded on your machine during setup and are not part of this repository.

| Component | License | Source |
|---|---|---|
| llama.cpp (`llama-server`), commit `e73bdeb` | MIT | https://github.com/ggml-org/llama.cpp |
| Qwen3-VL-2B-Instruct (GGUF) | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF |
| Uni-MuMER-Qwen3-VL-2B (GGUF conversion by mradermacher of phxember/Uni-MuMER-Qwen3-VL-2B) | Apache-2.0 | https://huggingface.co/mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF |

The terms on each model page apply to the models.

## Tests only

| Component | License | Location | Source |
|---|---|---|---|
| Hershey fonts in JSON form, from hersheytext | MIT (`tests/fixtures/hersheytext-LICENSE`), font data see below | `tests/fixtures/hershey.json` | https://github.com/techninja/hersheytextjs |

The fixture contains three of the original Hershey fonts (script, sans and Greek, single
stroke). Their distribution terms ask for these acknowledgements:

- The Hershey Fonts were originally created by Dr. A. V. Hershey while working at the
  U. S. National Bureau of Standards.
- The format of the font data in this distribution was originally created by James Hurt,
  Cognition, Inc., 900 Technology Park Drive, Billerica, MA 01821.

The font data may be converted into any format except the format distributed by the U.S. NTIS.

The tests and `tools/` also use Playwright and Chromium, which are not included.
