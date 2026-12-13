# Third-party notices

Paigares is released under the MIT licence (see `LICENSE`).

**This file is a placeholder.** From milestone M1 on, `cargo xtask licenses` generates it from the Rust dependency graph, the npm lockfile, the bundled fonts and `models/manifest.toml`, with every licence text and copyright line, and CI fails when it is out of date. Until then it lists the notices that ported code must carry, so that no port lands without its notice.

## Notices that ports must carry

| Component | Licence | Ported from | Goes to | Source |
| --- | --- | --- | --- | --- |
| Mathboard board geometry: writing size, expression grouping, fraction bar, scripts, scratch-out and lasso tests | MIT | 0.3 `static/js/vendor/mathboard-geom.js` and the rules in `static/js/analysis.js` | `crates/geom` | https://github.com/mrcal17/mathboard |
| perfect-freehand stroke outline | MIT | the perfect-freehand algorithm (npm `perfect-freehand` 1.2.3, or the Rust port `perfect_freehand` 0.1.1) | `crates/ink` (outline) | https://www.npmjs.com/package/perfect-freehand |
| Hershey fonts in JSON form, for the synthetic handwriting generator | hersheytext: MIT; font data: the Hershey distribution terms below | 0.3 `tools/synth.mjs` and `tests/fixtures/hershey.json` | `crates/testkit` and `tools/synth/` (tests only, never shipped) | https://github.com/techninja/hersheytextjs |

What a port does:

1. Keep the upstream copyright line and licence text next to the ported files (for example `crates/geom/LICENSE-mathboard`) and in a comment at the top of each ported file.
2. Add the component here until `cargo xtask licenses` takes over.

### Hershey fonts

Only if the synthetic handwriting generator is ported. The distribution terms of the Hershey fonts ask for two acknowledgements: who created the fonts at the U.S. National Bureau of Standards, and who created the format of the font data at Cognition, Inc. They also allow converting the data into any format except the format distributed by the U.S. NTIS. Copy both acknowledgements and that condition word for word from the section "Tests only" of `THIRD_PARTY_NOTICES.md` on the branch `v0.3`, together with `tests/fixtures/hersheytext-LICENSE`.

## Not carried over from 0.3

- **pdf-lib** is not used in 1.0.
- **KaTeX and pdf.js** were vendored copies in 0.3; 1.0 takes them from npm (KaTeX 0.19.1, pdfjs-dist 6.5.438), and the generated file covers them.
- **MinecrafTeX** (code MIT, font OFL-1.1) survives only as an export option of the optional `latex` server container. If that image ships it, the image carries its notice.

## What the generated file will cover

- Rust crates and npm packages in the apps, the web UI and the server image.
- Bundled fonts: Atkinson Hyperlegible Next and Mono (OFL-1.1), the KaTeX fonts (MIT), New Computer Modern with NCM Math (GUST Font License, unmodified, approved by the owner on 13.12.2026).
- Icons: Lucide (ISC).
- Downloaded at runtime and not bundled, listed with their licences: the llama.cpp server runtime (MIT) and the models from `models/manifest.toml`.
- Used only in tests and never shipped: axe-core (MPL-2.0, unmodified), Playwright and the browsers it downloads.
