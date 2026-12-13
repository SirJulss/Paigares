# Contributing

The process rules live in two places: `CLAUDE.md` for day-to-day work and `docs/plan.md` (German) for scope, quality gates and budgets. Where they and other documents disagree, the plan wins.

In short:

- Work happens on branches and reaches `main` only through pull requests; the check `ci-ok` must pass.
- A pull request that changes a screen carries the label `ui` and merges only after its beauty and practicality round scored at least 9 of 10; the reports go to a new `docs/reviews/<screen>/<date>/`. UI files changed without a visible change carry `no-visual-change` instead; CI checks both.
- A bug fix starts with a test that fails without the fix (label `bug`); CI runs that test on the base to prove it.
- Performance budgets in `docs/budgets.md` are gates: a pull request that makes a row worse fails.
- A change users notice adds a line under Unreleased in `CHANGELOG.md` and in German in `CHANGELOG.de.md`; anything else carries the label `no-changelog`.
- Code, comments and ADRs are in English. The app speaks German and English; both message catalogs change together.

Security problems are reported privately, see `SECURITY.md`.
