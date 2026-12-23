#!/usr/bin/env bash
# The nightly lab on R7 (plan: "Tests und CI", "Das Lab"; process §3.7).
#
# A systemd timer starts this at 02:00 as the unprivileged lab user. It fetches main, exports that
# commit into a throwaway directory, runs each suite in a throwaway rootless podman container that
# sees only the snapshot and its caches (never the production data volume), appends the metrics as
# JSON lines and, when a suite fails, files or updates a GitHub issue with a token that exists only
# on R7. The lab is not a GitHub Actions runner: it pulls main, so no pull request runs code here.
#
#   lab/nightly.sh            all suites
#   lab/nightly.sh test audit only these
#
# Settings come from the environment (systemd: EnvironmentFile=%h/.config/paigares-lab/env):
#   LAB_HOME        state: clone, metrics, logs                      (default ~/paigares-lab)
#   LAB_REPO        repository to pull                               (default SirJulss/paigares)
#   LAB_IMAGE       build image from lab/Containerfile               (default localhost/paigares-lab)
#   LAB_CPUS, LAB_MEMORY, LAB_CPUSET   container limits and pinned cores (4, 8g, unset)
#   LAB_REPORT=1    file issues on failure; needs LAB_TOKEN_FILE, a fine-grained token with
#                   Issues: write and Metadata: read, readable only by the lab user
# Needs: git, podman, jq, curl, flock.

# The suites run indirectly, as suite_<name>.
# shellcheck disable=SC2329
set -euo pipefail

LAB_HOME="${LAB_HOME:-$HOME/paigares-lab}"
LAB_REPO="${LAB_REPO:-SirJulss/paigares}"
LAB_IMAGE="${LAB_IMAGE:-localhost/paigares-lab}"
LAB_CPUS="${LAB_CPUS:-4}"
LAB_MEMORY="${LAB_MEMORY:-8g}"
LAB_CPUSET="${LAB_CPUSET:-}"
LAB_REPORT="${LAB_REPORT:-0}"
LAB_TOKEN_FILE="${LAB_TOKEN_FILE:-$HOME/.config/paigares-lab/token}"

all_suites=(test audit image)
# Planned, in this order once their parts exist: golden (handwriting golden set on the models),
# fuzz (rotation, 20 min per target), mutants, android (emulator API 29 and latest), desktop
# (tauri-driver in Fedora and Arch VMs), netem (three-device sync), soak (90 min), screens (full
# beauty matrix), tex (pdfLaTeX and LuaLaTeX goldens).

mkdir -p "$LAB_HOME/metrics" "$LAB_HOME/logs"
exec 9>"$LAB_HOME/.lock"
flock -n 9 || { echo "another lab run is still going" >&2; exit 0; }

run_id="$(date -u +%Y%m%dT%H%M%SZ)"
log="$LAB_HOME/logs/$run_id.log"
metrics="$LAB_HOME/metrics/$(date -u +%Y-%m).jsonl"
exec > >(tee -a "$log") 2>&1

# 1. Fetch main and export it into a throwaway directory.
clone="$LAB_HOME/repo.git"
if [ ! -d "$clone" ]; then
  git clone --bare --filter=blob:none "https://github.com/$LAB_REPO.git" "$clone"
fi
git -C "$clone" fetch --prune origin '+refs/heads/main:refs/heads/main'
commit="$(git -C "$clone" rev-parse main)"
work="$(mktemp -d "${TMPDIR:-/tmp}/paigares-lab.XXXXXX")"
trap 'podman unshare rm -rf "$work" 2>/dev/null || rm -rf "$work"' EXIT
git -C "$clone" archive main | tar -x -C "$work"
mkdir -p "$work/.lab-out"
echo "lab $run_id: main at $commit"

metric() { # suite name value unit
  jq -cn --arg ts "$(date -u +%FT%TZ)" --arg commit "$commit" --arg suite "$1" \
    --arg metric "$2" --argjson value "$3" --arg unit "$4" \
    '{ts: $ts, commit: $commit, suite: $suite, metric: $metric, value: $value, unit: $unit}' >>"$metrics"
}

# PROPTEST_CASES scales the cheap properties. The slow ones run a fixed count and have their
# own variable (CLAUDE.md, "Property tests"): CORE_CASES for crates/core/tests/properties.rs
# (256 cases of its five properties take about 5 s, so 20,000 about 7 minutes) and SYNC_CASES
# for crates/testkit/tests/sync_properties.rs (2,000 cases took 609 s, so 5,000 about 25
# minutes), both well inside the night's 4 hours.
in_container() { # suite command...
  local limits=(--cpus "$LAB_CPUS" --memory "$LAB_MEMORY")
  [ -n "$LAB_CPUSET" ] && limits+=(--cpuset-cpus "$LAB_CPUSET")
  podman run --rm --name "paigares-lab-$1-$run_id" "${limits[@]}" \
    -v "$work:/src:U,Z" \
    -v paigares-lab-cargo:/home/lab/.cargo/registry:U \
    -v paigares-lab-target:/src/target:U \
    -e PROPTEST_CASES=100000 -e CORE_CASES=20000 -e SYNC_CASES=5000 \
    -e CARGO_TERM_COLOR=never \
    "$LAB_IMAGE" bash -euo pipefail -c "${*:2}"
}

suite_test() {
  in_container test 'cargo nextest run --locked --no-fail-fast &&
    pnpm install --frozen-lockfile && pnpm run build && pnpm run test'
}

suite_audit() {
  in_container audit 'node tools/behave-audit/index.mjs --json > .lab-out/behave-audit.json'
  jq -c '.counts | to_entries[]' "$work/.lab-out/behave-audit.json" | while IFS= read -r e; do
    metric audit "$(jq -r .key <<<"$e")" "$(jq .value <<<"$e")" hits
  done
}

# The server image, built with the host's podman: budget row 14 (image <= 120 MB), and the
# health check over the unix socket.
suite_image() {
  local tag="localhost/paigares:lab-$run_id"
  podman build -q -f "$work/deploy/Dockerfile" -t "$tag" "$work" >/dev/null
  podman run -d --name "paigares-lab-smoke-$run_id" "$tag" >/dev/null
  local ok=1
  for _ in $(seq 1 30); do
    podman exec "paigares-lab-smoke-$run_id" paigares-healthcheck >/dev/null 2>&1 && { ok=0; break; }
    sleep 1
  done
  podman rm -f "paigares-lab-smoke-$run_id" >/dev/null
  metric image size_mb "$(podman image inspect --format '{{.Size}}' "$tag" | awk '{printf "%.1f", $1 / 1048576}')" MB
  podman rmi -f "$tag" >/dev/null
  return "$ok"
}

report() { # suite
  [ "$LAB_REPORT" = 1 ] || return 0
  [ -r "$LAB_TOKEN_FILE" ] || { echo "LAB_REPORT=1 but no token at $LAB_TOKEN_FILE" >&2; return 0; }
  local header title api number
  header="$(mktemp)"
  chmod 600 "$header"
  printf 'Authorization: Bearer %s\n' "$(tr -d '\n' <"$LAB_TOKEN_FILE")" >"$header"
  api="https://api.github.com/repos/$LAB_REPO"
  title="Lab: $1 fails on main"
  number="$(curl -fsS -H @"$header" "$api/issues?state=open&per_page=100" |
    jq -r --arg t "$title" 'map(select(.title == $t and (has("pull_request") | not))) | first | .number // empty')"
  local body
  body="$(jq -n --arg b "The nightly suite $1 failed on $commit (run $run_id). Log: $log on R7." '{body: $b}')"
  if [ -n "$number" ]; then
    curl -fsS -H @"$header" -X POST "$api/issues/$number/comments" -d "$body" >/dev/null
  else
    jq -n --arg t "$title" --argjson b "$body" '{title: $t, body: $b.body}' |
      curl -fsS -H @"$header" -X POST "$api/issues" -d @- >/dev/null
  fi
  rm -f "$header"
}

# 2. Run the suites, measurements first.
suites=("$@")
[ ${#suites[@]} -gt 0 ] || suites=("${all_suites[@]}")
failed=0
for s in "${suites[@]}"; do
  declare -F "suite_$s" >/dev/null || { echo "unknown suite: $s" >&2; failed=1; continue; }
  echo "::: $s"
  start="$(date +%s)"
  if "suite_$s"; then ok=1; else ok=0; failed=1; fi
  metric "$s" duration_s "$(($(date +%s) - start))" s
  metric "$s" ok "$ok" bool
  [ "$ok" = 1 ] || report "$s"
done

echo "lab $run_id done: metrics in $metrics, log in $log"
exit "$failed"
