# ADR-0045: `fs4` for the free space of a file system

**Status:** Accepted

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

A database of an earlier version is switched once to `auto_vacuum=INCREMENTAL` with a `VACUUM`, which needs free space of about twice the database (SP-LORO, ADR-0006). The first version measured the free space by writing a probe file of that size beside the database and syncing it. The review of pull request #32 found that this wrote about 84 MB on a phone for a 10 MB database, ran on the core thread before the next stroke was saved, and left the file behind when the app was killed. The standard library has no call for the free space of a file system. The calls are `statvfs` on Unix and `GetDiskFreeSpaceExW` on Windows, and using them directly needs `unsafe` code, which the workspace forbids outside the app shell and the plugins.

## Decision

`paigares-store` uses `fs4` 1.1 with its default features off and calls only `fs4::available_space`. That function wraps `statvfs` (through `rustix`) and `GetDiskFreeSpaceExW` (through `windows-sys`) in safe code. The switch runs once while the database opens, before the first session, and only when the free space is at least twice the database plus 64 MiB. It runs at open because a phone rarely closes cleanly, so a later moment such as the last window closing may never come. On R1 it costs 0.14 to 0.25 s, once, for a course of 100 pages (6.6 MiB). If the free space is unknown, the switch does not run.

## Options considered

- **`fs4`** (chosen): about 1,100 lines, MIT or Apache-2.0. Its dependencies `rustix`, `linux-raw-sys`, `bitflags`, `errno`, `windows-sys` and `windows-link` are already in the lock file in the same versions, so the licence check does not change.
- **`libc::statvfs` and `windows-sys` in the store:** two `unsafe` FFI calls in a storage crate, a `[lints]` exception for it, and the struct layout per platform to get right ourselves.
- **A probe file:** the cost and the leftover file above.
- **No switch at all:** old databases would never give pages back, and the SP-LORO bar of 6 B per point would hold only for new ones.

## Consequences

- Need: the free space before a one-time rewrite, measured in microseconds and with nothing written.
- Updates: the workspace pins `fs4` once, and Dependabot moves it. A major version that changes `available_space` affects one call.
- Failures: an error or an unknown file system counts as no room. The switch is tried again after 24 hours, and the database stays as it is.
- Compatibility: Linux, Android, macOS and Windows. On wasm32 the store is not built.

## Links

- Pull request #32 review (third recheck), plan "Entscheidungen beim Bau" (Datenbank älterer Versionen)
- [ADR-0006](0006-crdt-and-doc-granularity.md)
