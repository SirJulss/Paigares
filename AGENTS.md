# AGENTS.md

Instructions for coding agents other than the one this repository's `CLAUDE.md` was written for (for example Codex). They work under the same rules.

## Read first

`CLAUDE.md` is binding for you too: the plan decides (`docs/plan.md`), the crate layering, the UI rules, the licence list, the commit rules and the privacy rules. Read it completely before you change anything, and the sections of `docs/plan.md` that concern your task.

## Which work is yours

Take only issues with the label `codex`. Other agents work on the open pull requests and on the branches `test3-*`; do not change their files. Before you push, rebase onto `main` and look at the open pull requests (`gh pr list`) for overlapping files.

## How to work on an issue

1. One issue per branch, named `codex/<issue number>-<short-slug>`, from the newest `main`.
2. A bug gets a test that fails without your fix first (`CLAUDE.md` §4, "A regression test before every fix"); label the pull request `bug`.
3. Run the gates of `CLAUDE.md` §8 for what you touched (at least `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test` for the touched crates; the `pnpm` checks when TypeScript or Svelte changed). Push only when they pass.
4. Open a pull request whose description starts with `Fixes #<issue>`, says what changed and how it was tested, and carries the labels `bug` or `no-changelog` as `CLAUDE.md` asks. A change users notice adds a line to `CHANGELOG.md` and `CHANGELOG.de.md`.
5. Do not merge. The maintainer's agent reviews every pull request once and merges it when `ci-ok` is green.

## Commits

- Author: `SirJulss <88189829+SirJulss@users.noreply.github.com>`.
- No `Co-Authored-By` or other trailers, and no name of any coding assistant or model in commits, code or comments.
- Never push to `main`, never force-push `main`, never touch `v*` tags or repository settings.
- Never commit secrets, note content, handwriting samples or anyone's personal data.
