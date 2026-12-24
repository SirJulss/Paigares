# The home server's HTTP API (Test 2)

What `paigares serve` answers over HTTP. The apps reach it through `paigares_sync::transport` (ADR-0046); the operations the UI calls are in [`test1.md` §6.13](test1.md). Types: `crates/model/src/api.rs` and `crates/model/src/hub.rs`; routes: `crates/server/src/lib.rs`.

## Rules for every request

- The server listens on a loopback address or a Unix socket only (plan, "Heimserver, Adresse").
- `Host` must name the server on loopback (an address in 127.0.0.0/8, `[::1]` or `localhost`, with or without a port), else `403 error.host_refused`. An `Origin`, when present, must be the server itself, else `403 error.origin_refused`. Apps send no `Origin`.
- A device signs in with `Authorization: Bearer <token>`: `pgd_` and 43 characters of base64url, answered once by `POST /api/v1/pair`. The server keeps only its BLAKE3 hash. Without it: `401 error.token_missing`; unknown: `401 error.token_invalid`; of a removed device: `401 error.device_revoked`.
- Errors are `{"error": {code, msg_key, params?, retryable}}` with the HTTP status of the code; a `429` carries `Retry-After`.

## Routes

| Route | Sign-in | Request → answer | Errors |
| --- | --- | --- | --- |
| `GET /api/v1/hello` | none | → `ServerHello {server: "paigares", version, protocol, min_client, instance, name, kernel, auth, time}` | – |
| `POST /api/v1/pair` | none (the code) | `PairExchange {code, name, platform}` (at most 4 KiB) → `Paired {device, token, account}` | `400 error.pair_code_malformed`, `error.name_*`; `401 error.pair_code_invalid` (`tries_left` below 5), `error.pair_code_expired`, `error.pair_code_used`; `409 error.no_account`, `error.devices_full`; `429 error.pair_rate_limited` |
| `POST /api/v1/pair/code` | device token | → `PairCode {code, expires}`: a code to show; a device paired with it is recorded as paired by this one | `409 error.no_account` |
| `GET /api/v1/devices` | device token | → `Devices {this, devices: [DeviceInfo {id, name, platform, created, revoked?, paired_by}]}`: every device of the account, removed ones included, oldest first; `this` is the device that asks | – |
| `POST /api/v1/devices/revoke` | device token | `DeviceRevoke {device}` (at most 4 KiB) → the `DeviceInfo` of every device removed: the one named and every device paired through it, recursively. Their tokens are refused from then on, their sync connections get `Revoked` and close, and codes they made stop working | `404 error.device_unknown` |
| `GET /api/v1/sync` | device token | upgrades to the WebSocket of `paigares-sync` (binary frames of at most 256 KiB; ADR-0009, ADR-0043) | `429 error.too_many_connections` with `Retry-After` when the device holds 4 connections; after the upgrade a removed device gets `Revoked` and close code 1008, one over its cap close code 1013 |
| `GET /api/v1/blobs/<hash>` | device token | `Range: bytes=<from>-[<to>]` (none: from 0) → `206` with at most 4 MiB of the blob and `Content-Range: bytes <from>-<to>/<size>`; from the blob's end on (`<from>` = `<size>`, and an empty blob) the answer is `200`, empty, with `bytes */<size>`. Only a blob that a course on the server names as a page's background | `404 not_found` for a blob that is not stored, one no course names, and a name that is no hash, all alike; `400 error.blob_range` |
| `GET /api/v1/blobs/<hash>/upload` | device token | → `BlobUpload {stored, offset}`: whether the server has the blob (said only when a course names it), else how many bytes of it this device has brought | – |
| `POST /api/v1/blobs/<hash>/check` | device token | no body → `BlobUpload`: the server reads its copy again; when the bytes do not hash to `<hash>` or do not read, the copy counts as missing until a good one replaces it, and the answer says `stored: false`. A device asks this after a download whose bytes, all of them from the server, were wrong, and after a `500` | `404 not_found` for a blob no course names; `429` with `Retry-After` while the server looks at another file |
| `PUT /api/v1/blobs/<hash>` | device token | one piece of at most 4 MiB with `Content-Range: bytes <from>-<to>/<size>` (without the header the body is the whole blob) → `BlobUpload`; the piece that completes the file is hashed, and only bytes whose BLAKE3 is `<hash>` become the blob. An empty body with `Content-Range: bytes */<size>` brings nothing and finishes an upload whose bytes are all there. The token is checked before the body is read; the body has 180 s to arrive | `409` with `BlobUpload` when `<from>` is not where the device's upload ends; `422 error.blob_hash` (nothing is kept); `413 error.blob_too_large` above 256 MiB, `413 error.blob_piece_too_large` for a body above 4 MiB; `400 error.blob_piece_slow` when the body takes longer than 180 s; `429 error.blob_uploads_full` with `Retry-After` when the device has 4 unfinished uploads or 512 MiB of them; `507 error.blob_no_room` when the piece would leave less than 256 MiB free on the server's disk (nothing is written; the device asks again later) |
| `GET /livez` | none | `ok` | – |

Blobs (ADR-0051) are the PDF files of slide pages. A device brings the ones its courses name and fetches the ones it lacks; an upload goes on where `offset` says, also after a restart of the server, and an unfinished one nobody added to for 24 hours is dropped. A server from before these routes answers `404` to them, which a device takes as "not here yet".

Any paired device may remove any device of its account, itself included: v1.0 has one account, and all its devices are the owner's (plan, "Heimserver, Geräteliste für die App"). The command line (`paigares device revoke`) does the same over the administration socket.
