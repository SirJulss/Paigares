#!/usr/bin/env bash
# Decides whether a CI lane has work to do and writes `run=true` or `run=false` to $GITHUB_OUTPUT.
#
#   .github/scripts/changed.sh <pr-fast|pr-e2e|image|desktop|android>
#
# Every lane starts on every event and calls this first; with run=false its remaining steps are
# skipped and the lane passes. So the required check `ci-ok` never waits for a lane that was not
# started, which is what workflow-level path filters would cause.
#
# A pull request is compared with its base: the checkout is the merge commit, fetched two commits
# deep, so HEAD^1 is the base branch and `git diff HEAD^1 HEAD` is exactly the pull request.
# Pushes to main, merge queues and manual runs always run every lane.
set -euo pipefail

lane="${1:?usage: changed.sh <lane>}"
out="${GITHUB_OUTPUT:-/dev/stdout}"

# The CI definition matters to every lane.
ci='^\.github/(workflows/ci\.yml|scripts/)'
rust='^(Cargo\.(toml|lock)|rust-toolchain\.toml|\.cargo/|clippy\.toml|rustfmt\.toml|deny\.toml|crates/)'
js='^(package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml|\.npmrc|tsconfig\.base\.json|eslint\.config\.js|packages/)'
# The crates inside the Android app (everything `paigares-app` links).
android_crates='^crates/(app|plugin-android|core|ink|model|geom|doc|store|sync|recognize|export|hypher)/'

skip=''
want=''
case "$lane" in
  # Everything except documentation and files only GitHub reads.
  pr-fast) skip='^(docs/|[^/]+\.md$|LICENSE$|\.github/(ISSUE_TEMPLATE/|PULL_REQUEST_TEMPLATE\.md$|CODEOWNERS$|labels\.yml$|dependabot\.yml$))' ;;
  pr-e2e) want="$ci|$rust|$js|^(e2e/|themes/)" ;;
  # The Linux leg also runs the real-app tests (e2e/app) and the scroll check (e2e/webkit).
  desktop) want="$ci|$rust|$js|^e2e/(app|webkit)/" ;;
  android) want="$ci|^(Cargo\.(toml|lock)|rust-toolchain\.toml|\.cargo/)|$android_crates|$js" ;;
  # The server image (lane server-image), built only when its own files change (the lab builds it nightly).
  image) want="$ci|^deploy/(Dockerfile|Dockerfile\.dockerignore|healthcheck\.sh)$|^models/manifest\.toml$" ;;
  *)
    echo "unknown lane: $lane" >&2
    exit 2
    ;;
esac

if [ "${GITHUB_EVENT_NAME:-}" != "pull_request" ]; then
  echo "$lane: runs on every ${GITHUB_EVENT_NAME:-local} event"
  echo "run=true" >>"$out"
  exit 0
fi

# --no-renames lists both the old and the new path of a moved file.
files="$(git diff --name-only --no-renames HEAD^1 HEAD)"
if [ -n "$skip" ]; then
  matched="$(grep -Ev "$skip" <<<"$files" || true)"
else
  matched="$(grep -E "$want" <<<"$files" || true)"
fi

if [ -n "$matched" ]; then
  echo "$lane: runs, because of"
  head -n 20 <<<"$matched" | awk '{ print "  " $0 }'
  echo "run=true" >>"$out"
else
  echo "$lane: nothing to do, none of its paths changed"
  echo "run=false" >>"$out"
fi
