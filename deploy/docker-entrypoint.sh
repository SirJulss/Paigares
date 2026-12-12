#!/bin/sh
# Start the home server. PAIGARES_AI=1: download the models once (~5 GB, ~3 GB with
# PAIGARES_SIZE=small) and run them. Everything lives in /data: notebooks, models, settings.
set -e
set -- --hub --data /data/notebooks --models /data/models "$@"
if [ "${PAIGARES_AI:-0}" = 1 ]; then
  size=""
  [ -n "${PAIGARES_SIZE:-}" ] && size="--size $PAIGARES_SIZE"
  # shellcheck disable=SC2086
  paigares setup --data /data/notebooks --models /data/models --cpu $size
  # shellcheck disable=SC2086
  set -- "$@" --ai --cpu $size
fi
exec paigares "$@"
