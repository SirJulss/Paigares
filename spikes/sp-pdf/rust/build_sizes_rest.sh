#!/usr/bin/env bash
# Remaining size-probe variants (the first run of build_release.sh was stopped after typst-nofonts so
# the timing benchmarks could run without my own builds on the machine).
set -euo pipefail
cd "$(dirname "$0")"
OUT=../out/size
log() { echo "[$(date +%H:%M:%S)] $* | $(uptime | sed 's/.*load average/load average/')"; }
variant() { # profile name features
  local prof=$1 name=$2 feats=$3
  local dir=release; [ "$prof" = release-s ] && dir=release-s
  log "build $prof $name [$feats]"
  if [ -z "$feats" ]; then cargo build --profile "$prof" -p sizeprobe 2>&1 | tail -1
  else cargo build --profile "$prof" -p sizeprobe --no-default-features --features "$feats" 2>&1 | tail -1; fi
  mkdir -p "$OUT/$prof"; cp "target/$dir/sizeprobe" "$OUT/$prof/$name"
  log "done $prof $name $(stat -c %s "$OUT/$prof/$name") bytes"
}
variant release typst-fonts "fonts"
variant release typst-fonts-ownconv "fonts,ownconv"
variant release typst-fonts-mitex "fonts,mitex"
variant release typst-fonts-ownconv-svg "fonts,ownconv,svg"
variant release-s base ""
variant release-s typst-fonts-ownconv "fonts,ownconv"
log "all done"
