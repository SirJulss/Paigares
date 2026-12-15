# ADR-0040: `libc` for opening untrusted files without following links

**Status:** Accepted

**Date:** 2026-12-15

**Deciders:** SirJulss and the build

## Context

The 0.3 importer (`crates/import-v03/src/source.rs`) reads a folder the person points it at. The review of pull request #31 showed that checking a path with `symlink_metadata` and then opening it with `File::open` leaves a window: a link swapped in between is followed, and a named pipe swapped in blocks the open. The standard library has `OpenOptionsExt::custom_flags` on Unix but no constants for `O_NOFOLLOW` and `O_NONBLOCK`.

## Decision

`paigares-import-v03` depends on `libc` on Unix only, for the two open flags and the `ELOOP` error code. It opens each file with `O_NOFOLLOW | O_NONBLOCK`, then checks the open file and requires a regular file. Other platforms keep the check-then-open path.

## Options considered

- **`libc`** (chosen): the usual binding of the C library, MIT or Apache-2.0, already in the tree through Tauri, rusqlite and others, so the build and the licence check do not change.
- **`rustix`:** a safer API, but a second large crate in the import path for two flags.
- **Constants written by hand:** their values differ between Linux, macOS and the BSDs; a wrong value would silently follow links.
- **Check then open** (before): the race above.

## Consequences

- Need: no link and no pipe is followed or waited on while reading an untrusted 0.3 folder.
- Updates: the version is pinned in the workspace's `Cargo.toml` and moves with Dependabot like the other crates; the two flags have been stable for decades.
- Failures: an open that fails with `ELOOP` is reported as "not a regular file"; any other error is reported as unreadable, and the import leaves that notebook out with an error.
- Compatibility: Unix only (`cfg(unix)`); Windows keeps the portable path and its known race.

## Links

- Pull request #31, plan "Entscheidungen beim Bau" (0.3-Importer, Lesen)
- [ADR-0029](0029-importer-v03.md)
