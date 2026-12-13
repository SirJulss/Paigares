#!/usr/bin/env bash
# Release builds for SP-PDF: measurement binaries, then size-probe variants.
# Each size variant is copied to out/size/<profile>/<name> right after its build.
set -euo pipefail
cd "$(dirname "$0")"
OUT=../out/size
log() { echo "[$(date +%H:%M:%S)] $* | $(uptime | sed 's/.*load average/load average/')"; }
log "start release build of formulas docbench fontinfo"
cargo build --release -p formulas -p docbench -p fontinfo 2>&1 | tail -2
log "done measurement binaries"
variant() { # profile name features
  local prof=$1 name=$2 feats=$3
  local dir=release; [ "$prof" = release-s ] && dir=release-s
  log "build $prof $name [$feats]"
  if [ -z "$feats" ]; then cargo build --profile "$prof" -p sizeprobe 2>&1 | tail -1
  else cargo build --profile "$prof" -p sizeprobe --no-default-features --features "$feats" 2>&1 | tail -1; fi
  mkdir -p "$OUT/$prof"; cp "target/$dir/sizeprobe" "$OUT/$prof/$name"
  log "done $prof $name $(stat -c %s "$OUT/$prof/$name") bytes"
}
variant release base ""
variant release typst-nofonts "typst"
variant release typst-fonts "fonts"
variant release typst-fonts-ownconv "fonts,ownconv"
variant release typst-fonts-mitex "fonts,mitex"
variant release typst-fonts-ownconv-svg "fonts,ownconv,svg"
variant release-s base ""
variant release-s typst-fonts-ownconv "fonts,ownconv"
log "all done"
