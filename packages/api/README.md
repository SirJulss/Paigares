# @paigares/api

The one seam between the UI and the Rust core (architecture §3). The contract for Test 1 is
`docs/api/test1.md`.

- `src/generated/`: the types and the `Api` map, written by `cargo xtask codegen` from
  `crates/model` (ts-rs and the `api!` list). Never edit by hand; `cargo xtask codegen --check`
  fails while they are stale.
- `src/model.ts`: re-exports the generated types and `PROTOCOL`.
- `src/backend.ts`: `Backend` (`call`, `events`) and `BackendError`.
- `src/wire.ts`: the call frame and the ink batch v1, the byte layouts shared with
  `crates/model/src/wire.rs`.
- `src/id.ts`: UUIDv7 ids in Crockford base32, the session's `IdGenerator`, and `firstPageId`
  (BLAKE3 from `@noble/hashes`, MIT).
- `@paigares/api/tauri` (`src/tauri.ts`): `TauriBackend` over Tauri IPC (`call`, `call_bin` with
  a raw body, `subscribe`, `unsubscribe`). The only file here that may
  import `@tauri-apps/api`; `eslint.config.js` enforces it.
- `@paigares/api/mock` (`src/mock.ts`, `src/demo.ts`): `MockBackend`, the contract in memory for UI
  work and browser e2e, and `demoBackend('de' | 'en')` with courses from the plan's Fachprofil
  table.

Both languages test against `docs/api/test1-vectors.json`.
