#!/usr/bin/env bash
# Scrolls the editor in WebKitGTK and compares the screen with what the page has drawn (scroll.c).
#
#   bash e2e/webkit/run.sh           with packages/ui/dist as it is; build the UI first
#
# Needs: Xvfb (xvfb-run), dbus-run-session, a C compiler, pkg-config with webkit2gtk-4.1, Python 3.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
dist="${PAIGARES_DIST:-$root/packages/ui/dist}"
[ -f "$dist/index.html" ] || { echo "no UI at $dist: run pnpm run build" >&2; exit 2; }

work="$(mktemp -d)"
server=
trap '[ -z "$server" ] || kill "$server"; rm -rf "$work"' EXIT

read -ra flags <<<"$(pkg-config --cflags --libs webkit2gtk-4.1 gtk+-3.0)"
"${CC:-cc}" -O1 -Wall -Wextra -o "$work/scroll" "$here/scroll.c" "${flags[@]}"

# Port 0: the system picks a free one, and the server says which.
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$dist" >"$work/server.log" 2>&1 &
server=$!
port=
for _ in $(seq 50); do
  port="$(sed -n 's/.* port \([0-9]*\) .*/\1/p' "$work/server.log" | head -n 1)"
  [ -z "$port" ] || break
  sleep 0.1
done
[ -n "$port" ] || { cat "$work/server.log" >&2; exit 1; }

export PICTURES="$here/test-results"
rm -rf "$PICTURES"
mkdir -p "$PICTURES"
# As the app sets it (crates/app); on a Wayland desktop GTK would open the window on the real screen.
unset WAYLAND_DISPLAY
export GDK_BACKEND=x11 WEBKIT_SKIA_ENABLE_CPU_RENDERING=1
xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- \
  "$work/scroll" "http://127.0.0.1:$port/index.html?mock=demo&locale=de"
