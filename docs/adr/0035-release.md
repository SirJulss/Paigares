# ADR-0035: Release

**Status:** Accepted, except the distribution channels: Proposed (the owner confirms them by the end of M0)

**Date:** 2026-12-13 (amended the same day, before the first commit, for the plan's decision "Releases statt großem Wurf")

**Deciders:** SirJulss (owner)

## Context

The rebuild is developed in the existing repository `SirJulss/paigares`. 0.3 stays on the branch `v0.3` and has to stay installable next to every build of the rebuild, because it is the owner's fallback. On 13.12.2026 the owner decided that the rebuild ships in releases instead of one 1.0 at the end: a reliable base 0.4 on 01.01.2027, then an update every one to two weeks until every v1 row of the scope table is met, which is 1.0 at the end of March 2027 (plan, "Releases statt großem Wurf").

## Decision

- **Versions:** SemVer, one version for apps, server and image. Releases `v0.4.0` to `v0.9.0`, then `v1.0.0`; patch releases as needed. Only the owner sets `v*` tags. The suffixes `-alpha.N`, `-beta.N` and `-rc.N` stay available for a candidate of any version. Between releases the workspace carries the next version as `-alpha.0` (now `0.4.0-alpha.0`), which only appears in dry runs.
- **Test versions** are CI artefacts, not tags: `.github/workflows/test-build.yml` builds the Linux deb and rpm, the server image as a Docker archive and, once `crates/app/gen/android` exists, a debug APK on every push to `main` and on demand, kept for 30 days and named with the commit. The owner's tests before 0.4 (Test 1 on 20.12.2026, Test 2 on 27.12., Test 3 on 31.12.) install these.
- **App ids:** 0.x and every pre-release install as "Paigares Next" (`io.github.sirjulss.paigares.dev`, binary `paigares-next`) next to 0.3. `v1.0.0` takes over `io.github.sirjulss.paigares`, so 1.0 replaces 0.3. The release workflow refuses a tag whose app id does not match this rule.
- **Packages:** deb, rpm, PKGBUILD, MSI, NSIS, DMG, APK and a signed image. No AppImage, because it would bundle LGPL libraries.
- **Android `versionCode`** = ((MAJOR × 100 + MINOR) × 100 + PATCH) × 1000 + V, with V = 100 + n for alpha.n, 300 + n for beta.n, 500 + n for rc.n and 900 for the final release; also for 0.x (0.4.0 is 400900, 1.0.0-alpha.1 is 10000101, so every 0.x sorts below 1.0).
- **Signing:** the secrets live only in the environment `release`, with the owner as required reviewer. The 0.3 key is reused if it exists, so that 1.0 installs over 0.3.
- **Images:** `ghcr.io/sirjulss/paigares`. A 0.x release and every pre-release carry only their exact version (`0.4.0`); from 1.0 on a release also gets `X.Y`, `X` and `latest`. 0.3 keeps its `0.3.x` tags, and `latest` does not move to the rebuild before 1.0. `deploy/compose.yaml` has no default version: `PAIGARES_VERSION` in `deploy/.env` names it.
- **Release gates:** besides `ci-ok` on the tagged commit, the release workflow publishes nothing while a licence exception or a theme decision waits for the owner: `cargo deny --config deny.release.toml check licenses` (the release allow list without the pending exceptions), `cargo xtask themes --check --strict` and `cargo xtask licenses --check --strict` (`THIRD_PARTY_NOTICES.md` is up to date, and no component of `licenses/extra.toml` waits for a decision). The licences in `themes/*/LICENSE` must be verbatim. The same workflow runs as a dry run every week and for pull requests that change it, so a broken release workflow shows before the first tag.
- **Notes:** release notes in German and English from the changelog (Keep a Changelog): `CHANGELOG.md` and `CHANGELOG.de.md` have the same version sections, and the draft release shows both.
- **Distribution** (proposed; the owner confirms by the end of M0): GitHub Releases, and the Android APK installed directly. F-Droid, Flathub, AUR and the Play Store at the earliest in 1.x.

## Consequences

- The 1.0 acceptance gates the tag `v1.0.0`: budgets measured within 7 days before the tag, every screen ≥ 9, SUS ≥ 80 and SEQ ≥ 6 of 7 in usability test 2, signed APK and images, a clean licence gate, and the owner's approval.
- 0.4 needs no open P0 or P1 bug and the owner's approval; each later 0.x release needs the acceptance of its block (M4 to M8).
- `.github/workflows/release.yml` builds, waits for the `release` environment, signs and drafts the release; the owner publishes it, which tags the image.
- The owner has to decide the pending licence exceptions (`deny.toml`), the pending theme entries (`themes/gate.toml`) and the theme notices before the first `v0.4.0` tag can produce a release.

## Links

- [Plan: Releases statt großem Wurf; Neues Repo; Meilensteine; Verifikation; Risiken und offene Prüfpunkte](../plan.md)
- [Process §7](../design/process.md)
- [Release workflow](../../.github/workflows/release.yml), [test builds](../../.github/workflows/test-build.yml)
- [Test 1 checklist](../runbooks/test-1.md)
