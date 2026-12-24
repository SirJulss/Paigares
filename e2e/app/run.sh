#!/usr/bin/env bash
# The real-app tests: builds the UI, the app and the home server, then runs e2e/app/*.test.ts
# against the app under Xvfb through tauri-driver. docs/runbooks/test-1.md describes what they cover.
#
#   bash e2e/app/run.sh                 build, then all tests
#   bash e2e/app/run.sh --no-build      use the binaries of the last run
#   bash e2e/app/run.sh budgets         build, then measure budget rows 5, 7, 9 and 12 (budgets.ts)
#
# Needs: Xvfb (xvfb-run), WebKitWebDriver (Debian and Ubuntu: webkit2gtk-driver), dbus-daemon and
# tauri-driver (cargo install --locked tauri-driver), next to what `cargo build -p paigares-app` needs.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$root"

build=1
what=tests
for arg in "$@"; do
  case "$arg" in
    --no-build) build=0 ;;
    budgets) what=budgets ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

for tool in xvfb-run WebKitWebDriver dbus-daemon tauri-driver node cargo; do
  command -v "$tool" >/dev/null || { echo "missing: $tool (see the head of this script)" >&2; exit 2; }
done

target="$(cargo metadata --locked --format-version 1 --no-deps | node -e \
  'let s = ""; process.stdin.on("data", (d) => (s += d)).on("end", () => console.log(JSON.parse(s).target_directory))')"
# The tests run a copy: a plain `cargo build -p paigares-app` by someone else writes the same
# target/debug/paigares-app without the embedded UI (it then loads the dev server's address).

profile=debug
flags=()
if [ "$what" = budgets ]; then
  # Budgets are measured on optimised code, as the person runs it.
  profile=release
  flags=(--release)
fi
app="$target/e2e-app/$profile/paigares-app"
server="$target/$profile/paigares"

if [ "$build" = 1 ]; then
  pnpm --filter @paigares/ui build
  # `custom-protocol` makes a plain cargo build embed packages/ui/dist, as `tauri build` does.
  cargo build --locked "${flags[@]}" -p paigares-app --features tauri/custom-protocol
  mkdir -p "$(dirname "$app")"
  cp "$target/$profile/paigares-app" "$app"
  if [ "$what" = tests ]; then
    # The home server of the sync test. A build of its own: together with the app, cargo would
    # give the app the server's crate features too, and the tests would not run the app that ships.
    cargo build --locked -p paigares-server
  fi
fi
[ -x "$app" ] || { echo "no app binary at $app: run without --no-build" >&2; exit 2; }

export PAIGARES_APP="$app"
export PAIGARES_HOME_SERVER="$server"
# On a Wayland desktop GTK would open the app on the real screen instead of Xvfb's display, where
# the window has another size (seen on R1, 14 December 2026).
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11
if [ "$what" = budgets ]; then
  # The synthetic 100-page course, written through the core (it prints the core's own numbers
  # for rows 7 and 9), then the app on that data directory.
  data="$(mktemp -d)"
  trap 'rm -rf "$data"' EXIT
  mkdir -p "$here/test-results"
  PAIGARES_BUDGET_DIR="$data" cargo run --release --locked -p paigares-testkit --example budgets \
    | tee "$here/test-results/core-budgets.txt"
  PAIGARES_BUDGET_DATA="$data" xvfb-run -a -s "-screen 0 1280x800x24" node "$here/budgets.ts"
  exit $?
fi
# One test file, one test at a time: the app is single-instance per desktop session.
exec xvfb-run -a -s "-screen 0 1280x800x24" node --test --test-concurrency=1 "$here/app.test.ts"
