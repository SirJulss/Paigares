# ADR-0052: Linux packages up to 50 MB, with the reading program

**Status:** Accepted

**Date:** 2026-12-24

**Deciders:** SirJulss

## Context

Budget row 14 limits an installer to 30 MB as a download. The app reads handwriting with `llama-server` of llama.cpp, a program of its own. Without it in the package a person has to build or install it before the app reads anything, and in the right version. With it a deb or rpm has 43.3 MB, 14.7 MB of it `llama-server` with its 14 CPU variants; without it 28.2 MB.

## Options considered

- **Bring it in the package, limit 50 MB** (chosen): reading works after the model is loaded (1.6 GB once), offline from then on, with the version the app was tested with.
- **Load it with the model:** the package stays at 28 MB, but the app would download and start a program. That needs signatures of our own and a place for the files that the system's package manager does not know.
- **Only one CPU variant:** a smaller package that is either slow on new processors or does not start on old ones.
- **Leave it to the person:** 0.3 did so; the app then runs with whatever version and build options it finds.

## Decision

- The deb, rpm and Arch packages bring `llama-server`, built in CI from the commit in `models/manifest.toml`. They may have up to 50 MB as a download.
- `.github/scripts/llama-server/check.sh` fails a larger package in "Test builds" and in "Release".
- Windows and macOS installers and the APK keep their limits (30 MB, 40 MB): they do not contain the program yet.

## Consequences

- About 15 MB more to download per update, next to a model of 1.6 GB that is loaded once.
- 6.7 MB are left until the limit. What grows the app next has to fit in there.
- When Windows and macOS bring the program, their limits need a decision of their own.

## Links

- Plan, "Entscheidungen beim Bau", 23.12.2026 and 24.12.2026
- [`docs/budgets.md`](../budgets.md), row 14
