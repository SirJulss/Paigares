#!/usr/bin/env bash
# regression-proof: a pull request labelled `bug` brings a test that fails without the fix.
#
# Plan, "Fehlersuche": every fix comes with a test that fails on the merge base and passes on the
# pull request. pr-fast has already run every test on the pull request; this script copies the
# test files the pull request adds or changes into a checkout of the base and runs them there,
# where each of them must fail.
#
# What counts as a regression test:
# - Rust integration tests: crates/<crate>/tests/<name>.rs or crates/<crate>/tests/<name>/main.rs.
#   Unit tests inside src/ cannot be separated from the fix, so a bug's test goes into tests/.
# - Vitest files: packages/<package>/**/*.test.{ts,js,mjs}.
# - A bug that only Playwright reproduces: a link to the failing Actions run in the pull request
#   description (PR_BODY) instead.
#
# Helper files next to the tests (crates/<crate>/tests/**, packages/<package>/test/**) are copied
# too. CARGO_TARGET_DIR is shared with the pull request's build, so only our crates recompile.
set -euo pipefail

files="$(git diff --name-only --no-renames --diff-filter=AM HEAD^1 HEAD)"
rust_tests="$(grep -E '^crates/[^/]+/tests/([^/]+\.rs|[^/]+/main\.rs)$' <<<"$files" || true)"
vitest_files="$(grep -E '^packages/[^/]+/.+\.test\.(ts|js|mjs)$' <<<"$files" || true)"
helpers="$(grep -E '^(crates/[^/]+/tests/|packages/[^/]+/(test|tests|fixtures)/)' <<<"$files" || true)"

if [ -z "$rust_tests$vitest_files" ]; then
  if grep -Eq "https://github\.com/${GITHUB_REPOSITORY:-[^/]+/[^/]+}/actions/runs/[0-9]+" <<<"${PR_BODY:-}"; then
    echo "No Rust or Vitest regression test; the description links the failing run instead."
    exit 0
  fi
  echo "::error::A bug fix needs a test that fails without the fix: a Rust test in crates/<crate>/tests/ or a Vitest file. If only Playwright can show the bug, link the failing Actions run in the description."
  exit 1
fi

root="$(git rev-parse --show-toplevel)"
base="${RUNNER_TEMP:-/tmp}/regression-proof-base"
rm -rf "$base"
git worktree add --detach "$base" HEAD^1 >/dev/null
trap 'git -C "$root" worktree remove --force "$base" >/dev/null 2>&1 || true' EXIT

# The pull request's tests and their helpers, laid over the base.
while IFS= read -r f; do
  [ -n "$f" ] || continue
  mkdir -p "$base/$(dirname "$f")"
  git show "HEAD:$f" >"$base/$f"
done < <(printf '%s\n%s\n%s\n' "$rust_tests" "$vitest_files" "$helpers" | sort -u)

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
still_pass=()

while IFS= read -r f; do
  [ -n "$f" ] || continue
  crate_dir="${f%%/tests/*}"
  name="${f#*/tests/}"
  name="${name%.rs}"
  name="${name%/main}"
  echo "::group::$f on the base"
  if (cd "$base" && cargo test --locked --manifest-path "$crate_dir/Cargo.toml" --test "$name"); then
    still_pass+=("$f")
  fi
  echo "::endgroup::"
done <<<"$rust_tests"

if [ -n "$vitest_files" ]; then
  (cd "$base" && pnpm install --frozen-lockfile --prefer-offline >/dev/null)
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    package="$(cut -d/ -f1-2 <<<"$f")"
    echo "::group::$f on the base"
    if (cd "$base/$package" && pnpm exec vitest run "${f#"$package"/}"); then
      still_pass+=("$f")
    fi
    echo "::endgroup::"
  done <<<"$vitest_files"
fi

if [ "${#still_pass[@]}" -gt 0 ]; then
  for f in "${still_pass[@]}"; do
    echo "::error file=$f::This test also passes without the fix, so it does not show the bug. Make it fail on the base."
  done
  exit 1
fi
echo "Every new or changed test fails on the base and passes here."
