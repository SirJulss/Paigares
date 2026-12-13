# Changelog

Notable changes to Paigares, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every pull request that users would notice adds a line under Unreleased, here and in German in `CHANGELOG.de.md`; CI checks both unless the pull request carries the label `no-changelog`. A release pull request turns Unreleased into the new version in both files, and the release notes show both. Paigares 0.3 keeps its own history on the branch `v0.3`.

## [Unreleased]

### Added

- Scaffold of the rebuild: the Rust workspace, the Svelte workspace, the theme data with its contrast gate, CI lanes, test versions as CI artefacts, the release workflow and the home server's compose file.
