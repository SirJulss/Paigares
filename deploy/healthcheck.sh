#!/bin/sh
# Container health check: GET /livez on the server's listener. /livez only says the process
# answers; /readyz (database writable, disk free) arrives with the store.
#
# The listener comes from PAIGARES_SERVER_LISTEN, as for the server, so in Docker set it there
# rather than in paigares.toml. Default: the server's default socket.
set -eu

listen="${PAIGARES_SERVER_LISTEN:-unix:/run/paigares/paigares.sock}"
case "$listen" in
  unix:*) exec curl -fsS --max-time 3 --unix-socket "${listen#unix:}" http://localhost/livez ;;
  *) exec curl -fsS --max-time 3 "http://$listen/livez" ;;
esac
