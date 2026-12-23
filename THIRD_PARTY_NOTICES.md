# Third-party notices

Paigares is released under the MIT licence (see `LICENSE`).

**This file is a placeholder.** From milestone M1 on, `cargo xtask licenses` generates it from the Rust dependency graph, the npm lockfile, the bundled fonts and `models/manifest.toml`, with every licence text and copyright line, and CI fails when it is out of date. Until then it lists the notices that ported code must carry, so that no port lands without its notice.

## Notices that ports must carry

| Component | Licence | Ported from | Goes to | Source |
| --- | --- | --- | --- | --- |
| Mathboard board geometry: writing size, expression grouping, fraction bar, scripts, scratch-out and lasso tests | MIT | 0.3 `static/js/vendor/mathboard-geom.js` and the rules in `static/js/analysis.js` | `crates/geom` | https://github.com/mrcal17/mathboard |
| Mathboard cleanup of model output: `clean_latex`, `tidy_spacing` and their helpers | MIT | 0.3 `crates/paigares-server/src/cleanup.rs` (from `server/cleanup.py`) | `crates/recognize/src/cleanup.rs`, licence text in `crates/recognize/LICENSE-mathboard` (ported in Test 3) | https://github.com/mrcal17/mathboard |
| perfect-freehand stroke outline | MIT | the perfect-freehand algorithm (npm `perfect-freehand` 1.2.3, or the Rust port `perfect_freehand` 0.1.1) | `crates/ink` (outline) | https://www.npmjs.com/package/perfect-freehand |
| Hershey fonts in JSON form, for the synthetic handwriting generator | hersheytext: MIT; font data: the Hershey distribution terms below | 0.3 `tools/synth.mjs` and `tests/fixtures/hershey.json` | `crates/geom/tests/synth` and `crates/geom/tests/fixtures` (tests only, never shipped) | https://github.com/techninja/hersheytextjs |
| KaTeX screenshotter formulas, part of the formula corpus | MIT, Copyright (c) 2013-2020 Khan Academy and other contributors | KaTeX `test/screenshotter/ss_data.yaml` at commit 8000fbd4 (through `spikes/sp-pdf/corpus`) | `crates/export/tests/corpus/` with `KATEX-LICENSE` (tests only, never shipped) | https://github.com/KaTeX/KaTeX |
| Fonts of the study PDF: Libertinus Serif (Regular, Italic, Bold, Bold Italic), New Computer Modern Math Book, Atkinson Hyperlegible Mono (Regular, Bold); Libertinus Serif Regular also draws the label of a missing slide in the handwriting PDF and the images | Libertinus and Atkinson: OFL-1.1; NewCM Math: GUST Font License | crate `typst-assets` 0.15.1 (`files/fonts/`) and googlefonts/atkinson-hyperlegible-next-mono at commit 154d5036, unmodified | `crates/export/fonts/` with `LICENSE-*.txt` and `README.md` (sources and SHA-256), embedded in the app | https://github.com/typst/typst-assets |

What a port does:

1. Keep the upstream copyright line and licence text next to the ported files (for example `crates/geom/LICENSE-mathboard`) and in a comment at the top of each ported file.
2. Add the component here until `cargo xtask licenses` takes over.

### Hershey fonts

Only if the synthetic handwriting generator is ported. The distribution terms of the Hershey fonts ask for two acknowledgements: who created the fonts at the U.S. National Bureau of Standards, and who created the format of the font data at Cognition, Inc. They also allow converting the data into any format except the format distributed by the U.S. NTIS. Copy both acknowledgements and that condition word for word from the section "Tests only" of `THIRD_PARTY_NOTICES.md` on the branch `v0.3`, together with `tests/fixtures/hersheytext-LICENSE`.

### Synthetic crops in `crates/recognize/tests/fixtures/crops/` (tests only, never shipped)

The 60 PNG files are lines, formulas, code and labels drawn with three of the original Hershey fonts (script, sans and Greek, single stroke) from hersheytext (MIT, `crates/recognize/tests/fixtures/hersheytext-LICENSE`, https://github.com/techninja/hersheytextjs), by the generator of the model spike (a port of 0.3 `tools/synth.mjs`). The font data itself is not in this repository. The distribution terms of the Hershey fonts ask for these acknowledgements:

- The Hershey Fonts were originally created by Dr. A. V. Hershey while working at the
  U. S. National Bureau of Standards.
- The format of the font data in this distribution was originally created by James Hurt,
  Cognition, Inc., 900 Technology Park Drive, Billerica, MA 01821.

The font data may be converted into any format except the format distributed by the U.S. NTIS.

## Notices carried in Test 1

Code ported or bundled in Test 1 that `cargo xtask licenses` does not cover yet. The licence texts are copied word for word from the files named in each heading. When the generator takes over, these entries move into the generated file.

### perfect-freehand 1.2.3 (MIT)

Ported to `crates/ink/src/outline.rs` as a streaming state machine; what differs from the original is listed at the top of that file. Source: https://github.com/steveruizok/perfect-freehand. Licence text from `crates/ink/LICENSE-perfect-freehand`:

```
MIT License

Copyright (c) 2021 Stephen Ruiz Ltd

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Lucide icons 1.91.0 (ISC, with MIT for the icons derived from Feather)

The package `lucide-static` 1.91.0 is a development dependency of `packages/ui`; the icons the screens use are inlined into the bundle at build time. Source: https://lucide.dev. Licence text from `packages/ui/node_modules/lucide-static/LICENSE`:

```
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Atkinson Hyperlegible Next and Atkinson Hyperlegible Mono (OFL-1.1)

The UI and code fonts, bundled as variable woff2 files from the packages `@fontsource-variable/atkinson-hyperlegible-next` and `@fontsource-variable/atkinson-hyperlegible-mono` 5.3.1 (font version Mono 2.001). The files are unmodified. Sources: https://github.com/googlefonts/atkinson-hyperlegible-next and https://github.com/googlefonts/atkinson-hyperlegible-next-mono. Licence text of Atkinson Hyperlegible Next from `@fontsource-variable/atkinson-hyperlegible-next/LICENSE`:

```
Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors (https://github.com/googlefonts/atkinson-hyperlegible-next) AtkinsonHyperlegibleNext-Italic[wght].ttf: Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors (https://github.com/googlefonts/atkinson-hyperlegible-next)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

The licence file of Atkinson Hyperlegible Mono differs from the one above only in its first line, the copyright notice, which reads:

```
Copyright 2020-2024 The Atkinson Hyperlegible Mono Project Authors (https://github.com/googlefonts/atkinson-hyperlegible-next-mono) AtkinsonHyperlegibleMono-Italic[wght].ttf: Copyright 2020-2024 The Atkinson Hyperlegible Mono Project Authors (https://github.com/googlefonts/atkinson-hyperlegible-next-mono)
```

The text from "This Font Software is licensed under the SIL Open Font License, Version 1.1." on is the same in both files.

## Notices carried in Test 3

### Mathboard board geometry (MIT)

Ported to `crates/geom/src/segment/board.rs` (writing size, joining rules, fraction bar, scripts), with the rules of 0.3's `analysis.js` that build on it in `crates/geom/src/segment/analysis.rs`. Source: https://github.com/mrcal17/mathboard, through 0.3 `static/js/vendor/mathboard-geom.js`. Licence text from `crates/geom/LICENSE-mathboard`:

MIT License

Copyright (c) 2026 mrcal17

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

### Hershey fonts in JSON form (tests only, never shipped)

`crates/geom/tests/fixtures/hershey.json` is 0.3's `tests/fixtures/hershey.json` from hersheytext (MIT, `crates/geom/tests/fixtures/hersheytext-LICENSE`, https://github.com/techninja/hersheytextjs). It contains three of the original Hershey fonts (script, sans and Greek, single stroke). Their distribution terms ask for these acknowledgements:

- The Hershey Fonts were originally created by Dr. A. V. Hershey while working at the
  U. S. National Bureau of Standards.
- The format of the font data in this distribution was originally created by James Hurt,
  Cognition, Inc., 900 Technology Park Drive, Billerica, MA 01821.

The font data may be converted into any format except the format distributed by the U.S. NTIS.

### llama-server and its libraries (MIT, with the parts below)

The Linux packages carry `llama-server` of llama.cpp and the libraries it needs in `/usr/lib/Paigares Next/llama/`, unmodified, built by `.github/scripts/llama-server/build.sh` from the commit that `models/manifest.toml` pins. Source: https://github.com/ggml-org/llama.cpp. The script collects the licence texts below word for word from that source into `LICENSES.txt`, which lies next to the binaries, and stops when one is missing or a new library appears in the source tree.

| Part | Licence | Copyright line | From |
| --- | --- | --- | --- |
| llama.cpp and ggml | MIT | Copyright (c) 2023-2026 The ggml authors | `LICENSE` |
| llamafile sgemm (matrix products) | MIT | Copyright 2024 Mozilla Foundation | `ggml/src/ggml-cpu/llamafile/sgemm.cpp` |
| YaRN rope scaling | MIT | Copyright (c) 2023 Jeffrey Quesnelle and Bowen Peng | `ggml/src/ggml-cpu/ops.cpp` |
| cpp-httplib | MIT | Copyright (c) 2017 yhirose | `vendor/cpp-httplib/LICENSE` |
| JSON for Modern C++ | MIT | Copyright (c) 2013-2025 Niels Lohmann, and the authors its header names | `licenses/LICENSE-jsonhpp`, `vendor/nlohmann/json.hpp` |
| Wuffs (image decoding) | MIT or Apache-2.0, used under MIT | Copyright 2023 The Wuffs Authors | `vendor/wuffs/LICENSE` |
| rotate-bits | MIT | the line in the file | `vendor/hash/rotate-bits/LICENSE.md` |
| xxHash | BSD-2-Clause | Copyright (c) 2012-2021 Yann Collet | `vendor/hash/xxhash/LICENSE` |
| miniaudio | Unlicense or MIT-0, used under MIT-0 | the line in the file | `vendor/miniaudio/miniaudio.h` |
| base64.hpp | Unlicense | none, public domain | `common/base64.hpp` |
| SHA-1 (Steve Reid) and SHA-256 (Igor Pavlov) | public domain | none | `vendor/hash/sha1/sha1.c`, `vendor/hash/sha256/LICENSE` |
| Tables made from the Unicode Character Database | Unicode-3.0 (data only) | Copyright © 1991-2023 Unicode, Inc. | `src/unicode-data.cpp`; text from `.github/scripts/llama-server/LICENSE-unicode` |

MIT-0, the Unlicense and the public-domain hashes are not in the list of CLAUDE.md §6 and wait for the owner's decision. The parts for TLS (OpenSSL, BoringSSL, LibreSSL), OpenMP (libgomp), the web UI and `vendor/sheredom` (starting other programs) are not compiled in. The packages take libstdc++ and libgcc from the system.

## Not carried over from 0.3

- **pdf-lib** is not used in 1.0.
- **KaTeX and pdf.js** were vendored copies in 0.3; 1.0 takes them from npm (KaTeX 0.19.1, pdfjs-dist 6.5.438), and the generated file covers them.
- **MinecrafTeX** (code MIT, font OFL-1.1) survives only as an export option of the optional `latex` server container. If that image ships it, the image carries its notice.

## What the generated file will cover

- Rust crates and npm packages in the apps, the web UI and the server image.
- Bundled fonts: Atkinson Hyperlegible Next and Mono (OFL-1.1), the KaTeX fonts (MIT), New Computer Modern with NCM Math (GUST Font License, unmodified, approved by the owner on 13.12.2026).
- Icons: Lucide (ISC).
- The llama.cpp server runtime in the Linux packages (MIT and the parts listed above).
- Downloaded at runtime and not bundled, listed with their licences: the models from `models/manifest.toml`.
- Used only in tests and never shipped: axe-core (MPL-2.0, unmodified), Playwright and the browsers it downloads.
