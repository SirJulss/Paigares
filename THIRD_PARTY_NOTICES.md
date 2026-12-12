# Fremdkomponenten

Kladde selbst steht unter der MIT-Lizenz (siehe `LICENSE`). Diese Teile stammen aus anderen
Projekten und behalten ihre eigenen Lizenzen. Die Lizenztexte liegen jeweils neben den Dateien.

## Mitgeliefert

| Komponente | Version | Lizenz | Ort | Quelle |
|---|---|---|---|---|
| KaTeX | 0.16.22 | MIT | `static/vendor/katex/` | https://github.com/KaTeX/KaTeX |
| pdf.js (pdfjs-dist) | 6.5.438 | Apache-2.0 | `static/vendor/pdfjs/` | https://github.com/mozilla/pdf.js |
| pdf-lib | 1.17.1 | MIT; das Bündel enthält pako (MIT) und tslib (Apache-2.0, Hinweis im Dateikopf) | `static/vendor/pdf-lib/` | https://github.com/Hopding/pdf-lib |
| Mathboard, Brettgeometrie | – | MIT | `static/js/vendor/mathboard-geom.js` | https://github.com/mrcal17/mathboard |
| MinecrafTeX | – | Code MIT, Schrift SIL OFL 1.1 (abgeleitet von Monocraft) | `static/vendor/minecraftex/` | https://github.com/ChattelionLuo/MinecrafTeX |

pdf.js ist unverändert übernommen (`build/pdf.min.mjs`, `build/pdf.worker.min.mjs`, `cmaps/`,
`standard_fonts/`, `wasm/`, `iccs/`). Die Standardschriften und Farbprofile darin haben eigene
Lizenzen, die pdf.js in seinem Repository aufführt.

Die MinecrafTeX-Schrift ist eine abgeleitete Schrift nach der SIL Open Font License 1.1, siehe
`static/vendor/minecraftex/OFL.txt` und `NOTICE`. „Monocraft“ ist ein reservierter Schriftname
und wird nicht verwendet. Das Projekt steht in keiner Verbindung zu Mojang oder Microsoft.

## Vom Installationsskript geholt

| Komponente | Lizenz | Quelle |
|---|---|---|
| llama.cpp (`llama-server`), Stand `e73bdeb` | MIT | https://github.com/ggml-org/llama.cpp |
| Qwen3-VL-2B-Instruct (GGUF) | Apache-2.0 | https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF |
| Uni-MuMER-Qwen3-VL-2B (GGUF-Umwandlung von mradermacher) | Apache-2.0 | https://huggingface.co/mradermacher/Uni-MuMER-Qwen3-VL-2B-GGUF |

Die Modelle werden beim Einrichten von Hugging Face geladen und liegen nicht in diesem
Repository. Für sie gelten die Bedingungen auf den jeweiligen Modellseiten.

## Nur für Tests

| Komponente | Lizenz | Ort | Quelle |
|---|---|---|---|
| Hershey-Schriften im JSON-Format von hersheytext | MIT; die Hershey-Daten selbst sind frei | `tests/fixtures/hershey.json` | https://github.com/techninja/hersheytext |

Die Tests und `tools/` benutzen außerdem Playwright und Chromium, die nicht mitgeliefert werden.
