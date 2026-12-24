#!/usr/bin/env bash
# Starts the installed Paigares Next, as a person does after installing the package, and looks
# whether it comes up: nothing here comes from the build directory.
#
#   bash .github/scripts/installed-app.sh
#
# On a display of its own (Xvfb) and with an empty data directory it checks that
# - the app and the process that shows its page run, and still do after a few seconds;
# - the library was created, so the core works;
# - the page draws something: a blank window has hardly any colours;
# - llama-server of the package runs.
#
# Needs xvfb-run, dbus-run-session, ImageMagick and an installed package. Not as root.
set -euo pipefail

if [ "${1:-}" != inside ]; then
  export work
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  export PAIGARES_DATA_DIR="$work/data" GDK_BACKEND=x11
  mkdir -m 700 "$PAIGARES_DATA_DIR"
  unset WAYLAND_DISPLAY
  xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- bash "$0" inside
  exit
fi

app=
die() {
  echo "::error::installed app: $*" >&2
  sed 's/^/  app: /' "$work/log" >&2 || true
  [ -z "$app" ] || kill "$app" 2>/dev/null || true
  exit 1
}

"/usr/lib/Paigares Next/llama/llama-server" --version >"$work/log" 2>&1 || die "llama-server does not run"

paigares-next >"$work/log" 2>&1 &
app=$!

colours=0
for _ in $(seq 1 60); do
  sleep 0.5
  kill -0 "$app" 2>/dev/null || die "it ended while it started"
  colours="$(import -window root png:- | identify -format %k -)"
  [ "$colours" -lt 20 ] || break
done
[ "$colours" -ge 20 ] || die "the window stays blank ($colours colours after 30 s)"
[ -s "$PAIGARES_DATA_DIR/library.sqlite" ] || die "there is no library in the data directory"

sleep 5
kill -0 "$app" 2>/dev/null || die "it ended after it had started"
pgrep -P "$app" -f WebKitWebProcess >/dev/null || die "nothing shows the page"
! grep -q "page's process has ended" "$work/log" || die "the page crashed"
version="$(dpkg-query -W -f '${Version}' paigares-next 2>/dev/null || pacman -Q paigares-next-bin 2>/dev/null || true)"
echo "::notice::installed ${version:-app}: starts and draws its page ($colours colours)"
kill "$app"
wait "$app" || true
