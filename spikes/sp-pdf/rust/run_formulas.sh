#!/usr/bin/env bash
# Final formula run (release build): all five variants over the KaTeX-accepted corpus.
set -euo pipefail
cd "$(dirname "$0")"
F=../fonts
echo "load before: $(cat /proc/loadavg)"
./target/release/formulas --corpus ../corpus/corpus.jsonl --root ../typst-root --packages ../vendor/packages \
  --font $F/typst-assets-0.15.1/NewCM10-Regular.otf --font $F/typst-assets-0.15.1/NewCM10-Bold.otf \
  --font $F/typst-assets-0.15.1/NewCM10-Italic.otf --font $F/typst-assets-0.15.1/NewCM10-BoldItalic.otf \
  --font $F/typst-assets-0.15.1/NewCMMath-Regular.otf --font $F/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Regular.otf \
  --sample ../out/sample_ids.json --out ../out/formulas \
  --variants published,clean,package,package-clean,own
echo "load after: $(cat /proc/loadavg)"
