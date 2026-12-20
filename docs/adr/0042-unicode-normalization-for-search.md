# ADR-0042: `unicode-normalization` for search

**Status:** Accepted

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

Search in Test 2 ports the matching rules of 0.3's `crates/paigares-core/src/search.rs` onto SQLite FTS5 (plan "Suche", "Übernahme aus 0.3"; architecture §5.3). Those rules spell every word three ways: composed and case-folded (NFKC, so `ß` becomes `ss` and `ﬁ` becomes `fi`), without accents (NFKD with the combining marks dropped) and with the umlauts spelled out. A query typed as `Ubergange`, `uebergaenge` or with a decomposed `U+0308` finds `Übergänge` only if both sides are normalised the same way. The standard library has no Unicode normalisation, and FTS5's own `remove_diacritics` neither composes nor spells umlauts out.

## Decision

`paigares-store` depends on `unicode-normalization` for NFC, NFKC and NFKD and the canonical combining class, as 0.3 did. The port keeps 0.3's tests, so both versions spell, match and rank the same.

## Options considered

- **`unicode-normalization`** (chosen): what 0.3 used, MIT or Apache-2.0, pure Rust, one small dependency (`tinyvec`, Zlib, Apache-2.0 or MIT). The ported tests pass unchanged.
- **`icu_normalizer`:** already in the tree through `url`, but its data crate is under Unicode-3.0, which the owner allowed only for the crates `url` brings in; a direct use would need a new decision, and its API differs from what the 0.3 code and tests use.
- **Own tables:** composing and decomposing all of Unicode by hand is the kind of code a library does better; a partial table (German umlauts only) would miss decomposed input from other sources and the compatibility forms (`ﬁ`, `²`, `½`) the 0.3 tests cover.

## Consequences

- Need: umlauts, `ß` and decomposed input are found the same way on every device, and as in 0.3.
- Updates: version 0.1.26 declares `(MIT OR Apache-2.0) AND Unicode-3.0` because its tables come from the Unicode data files. The workspace pinned `=0.1.25` until the owner approved Unicode-3.0 for this crate as a named exception in `deny.toml` on 20 December 2026; since then it follows `0.1.26` and later. A new Unicode version in an update may change what a word normalises to; the index then needs new entries, so a change of the rules raises `INDEX_VERSION` in `crates/store/src/search/mod.rs` and the next open derives every entry again.
- Failures: normalisation cannot fail; a text with no letters or digits simply adds nothing to the index.
- Compatibility: `paigares-store` is native only, so the wasm32 builds do not change. The licence gate passes without a new exception.

## Links

- Plan "Suche", "Übernahme aus 0.3", "Entscheidungen beim Bau" (Suche in Test 2)
- [Architecture §5.3](../design/architecture.md)
