#!/usr/bin/env bash
# Turns a release tag into the version numbers each package format needs.
#
#   .github/scripts/release-version.sh v0.4.0            prints key=value lines (for $GITHUB_OUTPUT)
#   .github/scripts/release-version.sh --self-test       checks the examples from the plan
#
# Tags are vMAJOR.MINOR.PATCH with an optional -alpha.N, -beta.N or -rc.N (plan, "Neues Repo" and
# "Releases statt großem Wurf": the owner tags v0.4.0 to v0.9.0, then v1.0.0). N = 0 only appears
# in dry runs of the unreleased workspace version (0.4.0-alpha.0).
#
# Android versionCode (plan): ((MAJOR*100 + MINOR)*100 + PATCH)*1000 + V, with V = 100+n for
# alpha.n, 300+n for beta.n, 500+n for rc.n and 900 for the release; the formula holds for 0.x
# too. 0.4.0 -> 400900, 1.0.0-alpha.1 -> 10000101.
# MSI versions are numeric only (major.minor.patch.build), so V becomes the build field and keeps
# alpha < beta < rc < release in order. macOS CFBundleVersion takes the versionCode.
set -euo pipefail

compute() {
  local tag="$1"
  local re='^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-(alpha|beta|rc)\.(0|[1-9][0-9]*))?$'
  if ! [[ "$tag" =~ $re ]]; then
    echo "error: '$tag' is not vMAJOR.MINOR.PATCH or vMAJOR.MINOR.PATCH-{alpha|beta|rc}.N" >&2
    return 1
  fi
  local major="${BASH_REMATCH[1]}" minor="${BASH_REMATCH[2]}" patch="${BASH_REMATCH[3]}"
  local channel="${BASH_REMATCH[5]:-release}" n="${BASH_REMATCH[6]:-0}"
  local v max
  case "$channel" in
    alpha) v=$((100 + n)) max=199 ;;
    beta) v=$((300 + n)) max=199 ;;
    rc) v=$((500 + n)) max=399 ;;
    release) v=900 max=0 ;;
  esac
  if [ "$minor" -gt 99 ] || [ "$patch" -gt 99 ] || [ "$major" -gt 209 ] || [ "$n" -gt "$max" ]; then
    echo "error: '$tag' does not fit the versionCode formula (MINOR and PATCH <= 99, MAJOR <= 209, alpha/beta N <= 199, rc N <= 399)" >&2
    return 1
  fi
  local code=$((((major * 100 + minor) * 100 + patch) * 1000 + v))
  echo "version=${tag#v}"
  echo "channel=$channel"
  if [ "$channel" = release ]; then echo "prerelease=false"; else echo "prerelease=true"; fi
  echo "version_code=$code"
  echo "msi_version=$major.$minor.$patch.$v"
}

self_test() {
  local failures=0 tag want got
  while read -r tag want; do
    got="$(compute "$tag" | sed -n 's/^version_code=//p')"
    if [ "$got" != "$want" ]; then
      echo "FAIL $tag: versionCode $got, expected $want" >&2
      failures=$((failures + 1))
    fi
  done <<'EOF'
v0.4.0-alpha.0 400100
v0.4.0 400900
v0.4.1 401900
v0.5.0-rc.1 500501
v0.9.0 900900
v1.0.0-alpha.0 10000100
v1.0.0-alpha.1 10000101
v1.0.0-alpha.4 10000104
v1.0.0-beta.2 10000302
v1.0.0-rc.1 10000501
v1.0.0 10000900
v1.0.1 10001900
v1.2.3 10203900
v2.0.0-alpha.1 20000101
EOF
  [ "$(compute v1.0.0-alpha.1 | sed -n 's/^msi_version=//p')" = "1.0.0.101" ] || {
    echo "FAIL msi_version of v1.0.0-alpha.1" >&2
    failures=$((failures + 1))
  }
  [ "$(compute v0.4.0 | sed -n 's/^msi_version=//p')" = "0.4.0.900" ] || {
    echo "FAIL msi_version of v0.4.0" >&2
    failures=$((failures + 1))
  }
  # Every 0.x release sorts below every 1.0 pre-release, so 1.0 installs over 0.9 on Android.
  if [ "$(compute v0.9.99 | sed -n 's/^version_code=//p')" -ge "$(compute v1.0.0-alpha.0 | sed -n 's/^version_code=//p')" ]; then
    echo "FAIL v0.9.99 does not sort below v1.0.0-alpha.0" >&2
    failures=$((failures + 1))
  fi
  for tag in 1.0.0 v1.0 v1.0.0-dev.1 v1.0.0-alpha v1.0.0-alpha.01 v01.0.0 v1.100.0 v1.0.0-alpha.200; do
    if compute "$tag" >/dev/null 2>&1; then
      echo "FAIL $tag was accepted" >&2
      failures=$((failures + 1))
    fi
  done
  if [ "$failures" -gt 0 ]; then return 1; fi
  echo "release-version: all examples pass"
}

case "${1:-}" in
  --self-test) self_test ;;
  "") echo "usage: release-version.sh <tag> | --self-test" >&2; exit 2 ;;
  *) compute "$1" ;;
esac
