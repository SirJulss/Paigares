#!/usr/bin/env bash
# The gates a release has to pass on top of ci-ok: nothing the owner still has to decide ships.
#
#   bash .github/scripts/release-gates.sh        from the repository root; needs cargo-deny and
#                                                `pnpm install`
#
# Pull requests pass with pending decisions, so work goes on while the owner decides; a release
# does not (ADR-0035). release.yml runs this before it drafts a release, and its weekly dry run
# shows what is still pending.
#
# 1. Licences: deny.toml without its block "pending owner decision" (deny.release.toml).
# 2. Themes: `cargo xtask themes --check --strict`, which fails on every pending entry in
#    themes/gate.toml (token moves above ΔL 0.08, relaxed highlighter bands).
# 3. Notices: no theme licence with a changed copyright line, and `cargo xtask licenses --check
#    --strict`: THIRD_PARTY_NOTICES.md is up to date, and no component of licenses/extra.toml is
#    `pending`.
set -euo pipefail

failures=0
fail() {
  echo "::error${2:+ file=$2}::$1"
  failures=$((failures + 1))
}

begin='# BEGIN pending owner decision'
end='# END pending owner decision'
if [ "$(grep -cF "$begin" deny.toml)" != 1 ] || [ "$(grep -cF "$end" deny.toml)" != 1 ]; then
  fail "deny.toml needs exactly one line '$begin' and one line '$end' (the block may be empty)." deny.toml
else
  config="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/deny.release.toml"
  sed "/$begin/,/$end/d" deny.toml >"$config"
  pending="$(sed -n "/$begin/,/$end/p" deny.toml | grep -c 'crate = ' || true)"
  echo "Licences without the $pending pending exceptions ($config)"
  if ! cargo deny --locked --config "$config" check licenses; then
    fail "A dependency needs a licence the owner has not decided yet (deny.toml, block 'pending owner decision')." deny.toml
  fi
fi

echo "Themes with every owner decision made"
if ! cargo xtask themes --check --strict; then
  fail "themes/gate.toml has entries with status = \"pending\"; the owner approves or rejects them." themes/gate.toml
fi

echo "Third-party notices"
while IFS= read -r file; do
  fail "$file changes the upstream copyright line; restore it verbatim once the owner exempts licence notices from the identity rule." "$file"
done < <(grep -lF 'reproduces the upstream licence with one change' themes/*/LICENSE || true)
code=0
cargo xtask licenses --check --strict || code=$?
case "$code" in
  0) ;;
  3) fail "THIRD_PARTY_NOTICES.md is out of date; run cargo xtask licenses and commit the result." THIRD_PARTY_NOTICES.md ;;
  *) fail "A component we ship has a licence nobody allowed, or one the owner still has to decide about (licenses/extra.toml, 'pending')." licenses/extra.toml ;;
esac

if [ "$failures" -gt 0 ]; then
  echo "release gates: $failures failed"
  exit 1
fi
echo "release gates: all passed"
