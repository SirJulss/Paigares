#!/usr/bin/env bash
# Tests for pr-checks.sh: each case builds a base commit and a pull request commit in a throwaway
# repository and checks whether the process rules pass or fail.
#
#   bash .github/scripts/pr-checks.test.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/pr-checks.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0

# A repository with both changelogs, one screen and its spec.
base_repo() {
  rm -rf "$work/repo"
  mkdir -p "$work/repo"
  cd "$work/repo"
  git init -q -b main
  git config user.name test
  git config user.email test@example.invalid
  mkdir -p packages/ui/src/screens packages/ui/src/actions docs/screens docs/reviews
  printf '# Changelog\n\n## [Unreleased]\n\n### Added\n\n- one\n' >CHANGELOG.md
  printf '# Änderungen\n\n## [Unreleased]\n\n### Hinzugefügt\n\n- eins\n' >CHANGELOG.de.md
  echo '<main></main>' >packages/ui/src/screens/Library.svelte
  echo 'export {};' >packages/ui/src/actions/budget.ts
  echo '# Screen: Bibliothek' >docs/screens/library.md
  echo '# Reviews' >docs/reviews/README.md
  git add -A
  git commit -qm base
}

changelogs() {
  echo '- two' >>CHANGELOG.md
  echo '- zwei' >>CHANGELOG.de.md
}

round() { # round <id> <result line> [report to leave out]
  round_in "$1" 2026-12-13 "$2" "${3:-}"
}

round_in() { # round_in <id> <folder> <result line> [report to leave out]
  local dir="docs/reviews/$1/$2"
  mkdir -p "$dir"
  for f in summary.md ux-audit.md walkthrough.md copy-check.md accessibility-review.md ui-review.md anti-slop.md rater-1.md rater-2.md; do
    [ "$f" = "${4:-}" ] || echo "# $f" >"$dir/$f"
  done
  [ "${4:-}" = summary.md ] || echo "$3" >>"$dir/summary.md"
}

decision() { # decision <id> <folder>
  echo '# Decision: rework, then a fresh round' >"docs/reviews/$1/$2/decision.md"
}

expect() { # expect <pass|fail> <labels json> <case>
  git add -A
  git commit -qm change --allow-empty
  local status=0
  PR_LABELS="$2" bash "$script" >"$work/out" 2>&1 || status=$?
  local got=pass
  [ "$status" = 0 ] || got=fail
  if [ "$got" != "$1" ]; then
    echo "FAIL $3: expected $1, got $got" >&2
    sed 's/^/    /' "$work/out" >&2
    failures=$((failures + 1))
  fi
  cd "$work"
}

base_repo; changelogs; echo '- logic' >>packages/ui/src/actions/budget.ts
expect pass '[]' 'logic outside the UI paths needs no label'

base_repo; echo '- two' >>CHANGELOG.md
expect fail '[]' 'English changelog without German'

base_repo; echo '<p></p>' >>packages/ui/src/screens/Library.svelte
expect pass '["no-changelog","no-visual-change"]' 'no-changelog and no-visual-change'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte
expect fail '[]' 'a screen change without any label'

base_repo; changelogs; echo 'x' >docs/reviews/README.md; echo '<p></p>' >>packages/ui/src/screens/Library.svelte
expect fail '["ui"]' 'editing docs/reviews/README.md is no round'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: pass (uncalibrated)'
expect pass '["ui"]' 'a complete passed round'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: fail'
expect fail '["ui"]' 'a failed round'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: pass'
expect pass '["ui"]' 'a passed round without a note'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: pass (rare screen, bar 8)'
expect pass '["ui"]' 'a passed round with a note in parentheses (ADR-0036 tier)'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library $'Result: pass\r'
expect pass '["ui"]' 'a passed round written with CRLF line endings'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: blocked'
expect fail '["ui"]' 'a blocked round'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: passive'
expect fail '["ui"]' 'a result word that only starts with pass'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library $'Result: fail\nResult: pass'
expect fail '["ui"]' 'the first result line decides'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Tier: frequent (bar 9)'
expect fail '["ui"]' 'a round without a result line'

base_repo; changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; round library 'Result: pass' rater-2.md
expect fail '["ui"]' 'a round without the second rater'

base_repo; changelogs; mkdir -p packages/ui/src/screens; echo '<main></main>' >packages/ui/src/screens/CourseList.svelte; round course-list 'Result: pass'
expect fail '["ui"]' 'a new screen without its spec'

base_repo; changelogs; echo '<main></main>' >packages/ui/src/screens/CourseList.svelte; echo '# Screen' >docs/screens/course-list.md; round course-list 'Result: pass'
expect pass '["ui"]' 'a new screen with spec and round'

base_repo; changelogs; mkdir -p packages/ui/src/styles; echo 'a{}' >packages/ui/src/styles/base.css
expect fail '["ui"]' 'a shared style change without any round'

base_repo; changelogs; mkdir -p packages/design; echo ':root{}' >packages/design/tokens.css; round library 'Result: pass'
expect pass '["ui"]' 'a token change with a round for an affected screen'

# Two rounds of one screen in one pull request: only the newest must pass.
screen_change() { changelogs; echo '<p></p>' >>packages/ui/src/screens/Library.svelte; }

base_repo; screen_change; round_in library 2026-12-13 'Result: blocked'; decision library 2026-12-13; round_in library 2026-12-13-2 'Result: pass'
expect pass '["ui"]' 'a blocked round with decision.md, then a passed fresh round'

base_repo; screen_change; round_in library 2026-12-13 'Result: blocked'; round_in library 2026-12-13-2 'Result: pass'
expect fail '["ui"]' 'a blocked earlier round without decision.md'

base_repo; screen_change; round_in library 2026-12-13 'Result: fail'; round_in library 2026-12-13-2 'Result: pass'
expect pass '["ui"]' 'a failed earlier round, then a passed one'

base_repo; screen_change; round_in library 2026-12-13 'Result: pass'; round_in library 2026-12-13-2 'Result: fail'
expect fail '["ui"]' 'the newest round decides, not an earlier pass'

base_repo; screen_change; round_in library 2026-12-13 'Result: blocked' ui-review.md; decision library 2026-12-13; round_in library 2026-12-13-2 'Result: pass'
expect fail '["ui"]' 'an earlier round still needs all its reports'

base_repo; screen_change; round_in library 2026-12-13 'Tier: frequent (bar 9)'; round_in library 2026-12-13-2 'Result: pass'
expect fail '["ui"]' 'an earlier round without a result line'

base_repo; screen_change; round_in library 2026-12-13-2 'Result: fail'; round_in library 2026-12-13-10 'Result: pass'
expect pass '["ui"]' 'suffixes count as numbers: -10 is newer than -2'

base_repo; screen_change; round_in library 2026-12-13-10 'Result: fail'; round_in library 2026-12-13-2 'Result: pass'
expect fail '["ui"]' 'a failed -10 round is the newest, not the passed -2'

base_repo; screen_change; round_in library 2026-12-13-2 'Result: fail'; round_in library 2026-12-14 'Result: pass'
expect pass '["ui"]' 'a later date is newer than a suffix of an earlier one'

base_repo; screen_change; echo '# Screen: Kurs' >docs/screens/course.md
round_in library 2026-12-13 'Result: blocked'; decision library 2026-12-13; round_in library 2026-12-13-2 'Result: pass'
round_in course 2026-12-13 'Result: pass'; round_in course 2026-12-13-2 'Result: blocked'; decision course 2026-12-13-2
expect fail '["ui"]' 'each screen has its own newest round'

if [ "$failures" -gt 0 ]; then
  echo "pr-checks: $failures cases failed" >&2
  exit 1
fi
echo "pr-checks: all cases pass"
