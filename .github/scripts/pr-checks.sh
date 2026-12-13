#!/usr/bin/env bash
# Process rules for every pull request (plan: "Qualität"; process §3.5, §5, §7). Run by pr-fast.
#
#   PR_LABELS='["bug","ui"]' .github/scripts/pr-checks.sh
#
# 1. Changelog: a line under "## [Unreleased]" in CHANGELOG.md and in CHANGELOG.de.md (release
#    notes come in English and German), unless the label no-changelog is set.
# 2. Beauty round: a pull request that changes UI files carries the label ui or no-visual-change.
#    With ui, every screen it touches has its spec docs/screens/<id>.md and a new, complete round
#    folder docs/reviews/<id>/<YYYY-MM-DD>/ whose summary.md says "Result: pass" (plan,
#    Schönheits- und Praktikabilitätsrunde, steps 2 and 10). The bar depends on the tier the round
#    records (ADR-0036: 9 for frequent screens, 8 for rare ones); the round applies it, so CI reads
#    only the verdict: the first line of summary.md that starts with "Result:". It passes when that
#    line is "Result: pass", optionally followed by a note such as "(uncalibrated)" or the tier;
#    "Result: fail", "Result: blocked", anything else or no such line fails.
#    A pull request may add several rounds of one screen (a blocked round with the owner's
#    decision.md, then the fresh round after the rework: 2026-12-13 and 2026-12-13-2). Only the
#    newest folder of each screen, by date and then by suffix, must say "Result: pass". An older
#    one must still have every report and say "Result: pass", "Result: fail" or "Result: blocked";
#    a blocked one also needs decision.md.
# 3. Screenshot baselines change only in pull requests labelled ui-baseline.
#
# The checkout is the merge commit, so HEAD^1 is the base and `git diff HEAD^1 HEAD` the change.
set -euo pipefail

labels="${PR_LABELS:-[]}"
has_label() { jq -e --arg l "$1" 'index($l) != null' <<<"$labels" >/dev/null; }

files="$(git diff --name-only --no-renames HEAD^1 HEAD)"
added="$(git diff --name-only --no-renames --diff-filter=A HEAD^1 HEAD)"
changed() { grep -Eq "$1" <<<"$files"; }

# Prints the "## [Unreleased]" section of the changelog read from stdin.
unreleased() { awk '/^## \[/{inside = ($0 ~ /^## \[Unreleased\]/)} inside'; }
# Whether the Unreleased section of $1 differs from the base.
unreleased_changed() {
  local before after
  before="$(git show "HEAD^1:$1" 2>/dev/null | unreleased || true)"
  after="$(unreleased <"$1" 2>/dev/null || true)"
  [ "$before" != "$after" ]
}

# The verdict of a round: the first line of its summary.md that starts with "Result:", without a
# trailing carriage return; empty when there is none.
round_verdict() {
  { grep -m1 -E '^Result:' "$1" 2>/dev/null || true; } | tr -d '\r'
}

errors=0
error() {
  echo "::error${2:+ file=$2}::$1"
  errors=$((errors + 1))
}

# 1. Changelog, English and German
if has_label no-changelog; then
  echo "Changelog: not needed (label no-changelog)"
else
  en=false de=false
  if unreleased_changed CHANGELOG.md; then en=true; fi
  if unreleased_changed CHANGELOG.de.md; then de=true; fi
  if [ "$en" = true ] && [ "$de" = true ]; then
    echo "Changelog: updated in English and German"
  elif [ "$en" = false ] && [ "$de" = false ]; then
    error "Add a line under '## [Unreleased]' in CHANGELOG.md and CHANGELOG.de.md that says what changes for users, or set the label no-changelog when nothing visible changes." CHANGELOG.md
  elif [ "$en" = true ]; then
    error "CHANGELOG.md changed, CHANGELOG.de.md did not: release notes come in English and German, so add the same line in German." CHANGELOG.de.md
  else
    error "CHANGELOG.de.md changed, CHANGELOG.md did not: add the same line in English." CHANGELOG.md
  fi
fi

# 2. Beauty and practicality round
ui_paths='^(packages/ui/src/(screens|components|styles)/|packages/ui/index\.html$|packages/design/)'
reports=(summary.md ux-audit.md walkthrough.md copy-check.md accessibility-review.md ui-review.md anti-slop.md rater-1.md rater-2.md)

# Screens whose own code changed: packages/ui/src/screens/<Name>.svelte or screens/<Name>/...,
# with the id <Name> in kebab case (CourseList -> course-list), as docs/screens/<id>.md names it.
touched_screens="$(grep -E '^packages/ui/src/screens/' <<<"$files" |
  sed -E 's#^packages/ui/src/screens/([^/.]+).*#\1#' |
  sed -E 's/([a-z0-9])([A-Z])/\1-\2/g' | tr '[:upper:]' '[:lower:]' | sort -u || true)"
# Rounds this pull request adds: docs/reviews/<id>/<date>/summary.md is new.
new_rounds="$(grep -E '^docs/reviews/[a-z0-9][a-z0-9-]*/[0-9]{4}-[0-9]{2}-[0-9]{2}(-[0-9]+)?/summary\.md$' <<<"$added" |
  grep -Ev '^docs/reviews/(milestone-[^/]+)/' | sed -E 's#/summary\.md$##' | sort -u || true)"

if changed "$ui_paths" || has_label ui; then
  if has_label ui; then
    errors_before=$errors
    # The newest new round per screen: folder names sort by date, then by the suffix -2, -3, ...
    newest_rounds="$(while IFS= read -r round; do
      [ -n "$round" ] || continue
      printf '%s\t%s\n' "$(cut -d/ -f3 <<<"$round")" "$round"
    done <<<"$new_rounds" | sort -t $'\t' -k1,1 -k2,2V | awk -F '\t' '{last[$1] = $2} END {for (id in last) print last[id]}' | sort)"
    while IFS= read -r round; do
      [ -n "$round" ] || continue
      id="$(cut -d/ -f3 <<<"$round")"
      [ -f "docs/screens/$id.md" ] || error "The round $round has no screen spec docs/screens/$id.md." "$round/summary.md"
      for report in "${reports[@]}"; do
        [ -s "$round/$report" ] || error "The round $round lacks $report (docs/reviews/README.md lists the reports)." "$round/summary.md"
      done
      verdict="$(round_verdict "$round/summary.md")"
      if grep -Fxq "$round" <<<"$newest_rounds"; then
        if ! grep -Eq '^Result: pass([[:space:]]|$)' <<<"$verdict"; then
          error "$round/summary.md does not say 'Result: pass' (it says '${verdict:-nothing}'): a screen merges only after a passed round." "$round/summary.md"
        fi
      elif grep -Eq '^Result: blocked([[:space:]]|$)' <<<"$verdict"; then
        [ -s "$round/decision.md" ] ||
          error "The blocked round $round lacks decision.md: a blocked screen goes on only after the owner's decision." "$round/summary.md"
      elif ! grep -Eq '^Result: (pass|fail)([[:space:]]|$)' <<<"$verdict"; then
        error "$round/summary.md says '${verdict:-nothing}', but an earlier round must end in 'Result: pass', 'Result: fail' or 'Result: blocked'." "$round/summary.md"
      fi
    done <<<"$new_rounds"

    while IFS= read -r id; do
      [ -n "$id" ] || continue
      [ -f "docs/screens/$id.md" ] || error "The screen $id changed, but its spec docs/screens/$id.md does not exist; write it first (docs/screens/_template.md)."
      grep -Eq "^docs/reviews/$id/" <<<"$new_rounds" ||
        error "The screen $id changed without a new round: run the skill schoenheit and add docs/reviews/$id/<YYYY-MM-DD>/."
    done <<<"$touched_screens"

    if [ -z "$touched_screens" ] && [ -z "$new_rounds" ]; then
      error "This pull request is labelled ui but adds no round. Shared components and styles change screens too: run the skill schoenheit for the screens they affect and add docs/reviews/<id>/<YYYY-MM-DD>/."
    elif [ "$errors" = "$errors_before" ]; then
      echo "Beauty round: passed rounds for $(tr '\n' ' ' <<<"$newest_rounds")"
    fi
  elif has_label no-visual-change; then
    echo "Beauty round: not needed (label no-visual-change); reviewers check that no screen looks or behaves differently"
  else
    error "UI files changed (screens, components, styles, index.html or packages/design). Set the label ui and add the passed round under docs/reviews/<id>/<YYYY-MM-DD>/, or set no-visual-change if no screen looks or behaves differently."
  fi
fi

# 3. Screenshot baselines
if changed '^e2e/.*-snapshots/' && ! has_label ui-baseline; then
  error "Screenshot baselines changed. Set the label ui-baseline and attach before and after images (process §3.5)."
fi

if [ "$errors" -gt 0 ]; then exit 1; fi
