# ADR-0047: What the recognizer depends on: `regex`, hand-written HTTP and SHA-256, `curl` for downloads

**Status:** Accepted

**Date:** 2026-12-20

**Deciders:** SirJulss and the build

## Context

Test 3 builds the reader's runtime in `paigares-recognize` ([ADR-0012](0012-recognition-runtime.md)): the cleanup of model output ported from 0.3, an HTTP client for the llama-server child, a check of downloaded model files against the manifest, and the download itself. The plan asks that a library enters the product only when it meets a concrete need better than our own code would. 0.3 used `regex`, `reqwest`, `sha2`, `base64` and `hex` for the same jobs.

## Decision

- **`regex` becomes a dependency of `paigares-recognize`.** The cleanup (`cleanup.rs`) is a port of 0.3's, which is a string-for-string port of Mathboard's Python cleanup: about 25 patterns with Unicode classes and lazy quantifiers. Matching them by hand would be a rewrite, not a port, and the golden test (465 recorded replies with the Python cleanup's output) only proves the patterns we keep.
- **The HTTP client is written by hand** (`http.rs`, about 300 lines): one request per connection to a unix socket or loopback TCP, a streamed reply, and cancel by closing the socket. It needs no TLS, proxies, redirects, pools or async runtime, which is most of what an HTTP crate brings.
- **SHA-256, hex and base64 are written by hand** (`sha256.rs`, `chat.rs`): sixty lines checked against the FIPS 180-4 vectors, and fifteen checked against RFC 4648. Hashing speed does not matter next to a 1.5 GB download.
- **`serde`, `serde_json`, `toml` and `getrandom`** are used from the workspace: the manifest is TOML, llama-server speaks JSON, and the API key of a TCP server needs randomness.
- **Model downloads run the system's `curl`** (`download::CurlSource`) behind the `Source` trait: HTTPS only, also after redirects. The app's own TLS (ADR-0046) only speaks to a home server whose certificate it has pinned; verifying public hosts is not built. Whatever a source delivers is only used after its size and SHA-256 match the manifest, so `curl` is trusted for transport, not for integrity.

- **The app downloads with the same `curl` (23 December 2026).** Until then `reader.download` named a command to type, with a data folder nobody told the student. Now the core runs the same code as `paigares models fetch`, on a thread of its own: one download at a time, only when the student asks, never by itself.
  - The app gets no TLS stack for public hosts and no new dependency. `curl` brings the system's certificates and proxy settings.
  - Closing the app and turning reading off end the process (`Source::stopper`), so a read that waits for a stalled connection does not hold up the exit. The part on the disk stays and is hashed again before the rest is asked for.
  - The file is written through to the disk every 8 MiB. Measured on ext4 with a file written at 100 MB/s beside a loop of 4 KiB writes with `fsync` every 20 ms: the longest `fsync` took 45 to 165 ms without this and 10 to 13 ms with it. A stroke counts as saved after such an `fsync`.
  - The download needs its missing bytes and 256 MiB of free space at the start, and ends when something else takes half of that reserve.
  - Without `curl`, on phones and on the web, `reader.download` still answers `not_implemented` with the command.

## Options considered

- **`regex`** (chosen): MIT or Apache-2.0, already in the tree through Tauri, linear-time matching (no catastrophic backtracking on model output).
- **Hand-written matchers for the cleanup:** no dependency, but 25 chances for a subtle difference from behaviour that is proven in 0.3.
- **A client inside the app for llama-server and downloads (`ureq`, `reqwest`, or the `hyper` and `rustls` of ADR-0046):** would also download. Public hosts need certificate verification against the system's roots (`rustls-platform-verifier`) in every app, which ADR-0046 leaves out on purpose. Looked at again for the download in the app on 23 December 2026: still not needed, because practically every desktop brings `curl`.
- **`sha2`:** faster and audited, but its only use would be this check.

## Consequences

- Need: the cleanup behaves as in 0.3; the reader talks to its child without a network stack; no file is used before its hash matches.
- Updates: `regex` is pinned once in the workspace and Dependabot moves it; the golden test catches a behaviour change. The hand-written parts have no upstream.
- Failures: a pattern that does not compile fails every cleanup test at start. A malformed reply of llama-server is a `RecError::Backend`, never a panic: every size in the client is capped. A missing `curl` fails `paigares models fetch` with a message and leaves `reader.download` at `not_implemented`; nothing else needs it.
- Compatibility: `curl` ships with Windows 10 and later, macOS and practically every Linux; Android has none, and phones read through the home server (ADR-0012). Another `Source`, such as the home server's mirror, can replace `CurlSource` without changing the check.
- `white space` in the cleanup is Unicode White_Space, not Python's `str.isspace()` (which also counts U+001C to U+001F): no model writes those characters, and the 0.3 helpers that emulated Python are not ported.

## Links

- [Plan: Architektur › Erkennung, Satz und Export; Übernahme aus 0.3](../plan.md)
- [ADR-0012](0012-recognition-runtime.md), [ADR-0013](0013-model-roster-and-licences.md)
- `crates/recognize/LICENSE-mathboard`, `THIRD_PARTY_NOTICES.md`
