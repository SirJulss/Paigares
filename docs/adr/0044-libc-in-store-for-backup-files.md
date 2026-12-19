# ADR-0044: `libc` in `paigares-store` for opening backup files

**Status:** Accepted; extends [ADR-0040](0040-libc-for-safe-opens.md) to `paigares-store`

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

`paigares verify` and `paigares restore` read a backup directory that may sit on a share or a stick someone else can write to (review of pull request #35, finding S4). The store checked a path with `symlink_metadata` and then opened it, so a named pipe swapped in between blocked the open forever, and a link swapped in was followed. [ADR-0040](0040-libc-for-safe-opens.md) solved the same race in `paigares-import-v03`, but the crate graph does not let the store depend on the importer.

## Decision

`paigares-store` also depends on `libc` on Unix only, for `O_NOFOLLOW`, `O_NONBLOCK` and `ELOOP`. `paigares_store::backup::open_regular` opens every backup file and every blob it copies that way, then checks the open file and requires a regular file; it is the same code as `paigares_import_v03::source::open_regular`. Other platforms keep the check-then-open path.

## Options considered

- **`libc` in the store** (chosen): already in the tree and allowed for the importer by ADR-0040; the licence check and the build do not change.
- **A shared crate for safe opens:** one more crate for twenty lines; worth it if a third user appears.
- **Constants written by hand:** their values differ between Linux, macOS and the BSDs (ADR-0040).
- **Check then open:** the race above.

## Consequences

- Need: no pipe is waited on and no link is followed while reading a backup or copying blobs.
- Updates: the workspace pins `libc` once; Dependabot moves it for both crates.
- Failures: a link or anything that is not a regular file is `InvalidInput` ("not a regular file"); `verify` reports it as a missing file.
- Compatibility: Unix only (`cfg(unix)`); Windows keeps the portable path and its known race.

## Links

- Pull request #35, plan "Entscheidungen beim Bau" (Backups)
- [ADR-0040](0040-libc-for-safe-opens.md), which this record extends to `paigares-store`
