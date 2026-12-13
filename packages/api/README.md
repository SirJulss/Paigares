# @paigares/api

The one seam between the UI and the Rust core (architecture §3): the `Backend` interface and the
types both sides share.

- `src/model.ts`: ids, hashes, enums, `Capabilities`, `ServerHello` and the error envelope, written
  by hand from `crates/model` until `cargo xtask codegen` generates them with ts-rs. Field names
  follow serde (`snake_case`); keys the Rust side omits when empty are optional.
- `src/backend.ts`: `Backend` (`call`, `events`, `blobUrl`, `upload`, `capabilities`), the `Api`
  map that codegen fills from the Rust `api!` list, and `BackendError`, which wraps an API error
  the way Tauri rejects it or the way REST and RPC send it.

Implementations come with M1: `src/tauri.ts` (Tauri IPC `call` and `subscribe`, blobs over the
GET-only `pg://` scheme) and a WebSocket backend for browsers. Only `src/tauri.ts` may import
`@tauri-apps/api`; `eslint.config.js` enforces it.
