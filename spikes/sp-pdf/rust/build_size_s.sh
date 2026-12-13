#!/usr/bin/env bash
# opt-level "s" size variants, with a disk watchdog: the disk is shared with another workflow, so the
# build is stopped if less than 3 GB stay free.
set -uo pipefail
cd "$(dirname "$0")"
OUT=../out/size/release-s
log() { echo "[$(date +%H:%M:%S)] $* | $(uptime | sed 's/.*load average/load average/') | free $(df -h / | awk 'NR==2{print $4}')"; }
( while sleep 5; do avail=$(df --output=avail -k / | tail -1); if [ "$avail" -lt 3000000 ]; then echo "[watchdog] only ${avail} kB free, stopping cargo"; pkill -f 'cargo build --profile release-s' ; pkill -f 'rustc.*release-s'; exit 0; fi; done ) &
WD=$!
mkdir -p "$OUT"
log "build release-s base"
cargo build --profile release-s -p sizeprobe 2>&1 | tail -1 && cp target/release-s/sizeprobe "$OUT/base" && log "done base $(stat -c %s "$OUT/base") bytes"
log "build release-s typst-fonts-ownconv"
cargo build --profile release-s -p sizeprobe --no-default-features --features fonts,ownconv 2>&1 | grep -E '^error|Finished' | tail -3 && cp target/release-s/sizeprobe "$OUT/typst-fonts-ownconv" && log "done typst-fonts-ownconv $(stat -c %s "$OUT/typst-fonts-ownconv") bytes"
kill $WD 2>/dev/null
log "all done"
