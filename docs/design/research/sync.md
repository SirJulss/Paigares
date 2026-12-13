# Sync, home server and the two server modes: research for the Paigares rebuild

**Method and limits.** I read the current code and checked primary sources on github.com and crates.io (versions and licences as of 2026-12-12). The shared web-search budget was already used up when this brief started. inkandswitch.com and tailscale.com could not be reached from the sandbox; they would have to be allowed in the session's network settings. Claims that rest only on those two sites are marked *(not re-verified)*.

## 1. Findings

### 1.1 What the current code does, and what to learn from it
- **How changes merge.** Every stroke, field and result is its own last-writer-wins value. Ties are settled by a clock built from wall-clock time (`/home/user/kladde/crates/paigares-core/src/sync.rs`). It works, but has three problems:
  - Stroke ids are `seq×1024+device`, so there can be at most 1,023 devices.
  - Page order is one value for the whole list, so when two devices reorder pages at the same time, one reorder is lost.
  - A device whose clock runs fast wins every conflict and pulls every other clock forward (`Clock::observe`).
- **Transport.** Devices push and pull over HTTP. They poll every 30 s, and again 1.5 s after a change (`sync_client.rs`). The server never pushes.
- **Server change log.** The server keeps every change ever made in memory (`Vec<Entry>`) and in `log.jsonl`. Devices trim their log after the server confirms; the server never compacts its own (`replica.rs:383`). Its memory therefore grows with every stroke ever drawn.
- **Replication.** Every device downloads every notebook (`pull?since=0`). There is no way to keep only part of the library on a phone.
- **Files.** Only PDFs sync. They are named by the first 80 bits of their SHA-256 and sent whole. Each sync lists the files of every notebook that changed.
- **Recognition.**
  - It is a synchronous request with a 600 s timeout.
  - One `tokio::Mutex` runs all model calls one at a time, first come first served (`recognize.rs:197`).
  - llama-server is started with `-np 1` (`models.rs:281`).
  - Result: a PDF import from one device delays the page someone else is writing on.
- **Authentication basics are sound.** Pairing codes are 8 characters from a 32-symbol alphabet (40 bits), valid 10 minutes, single use, and 20 wrong guesses void all codes. Tokens are stored only as SHA-256 hashes (`sync_api.rs`).
- **Security hole.** `/home/user/kladde/crates/paigares-server/src/app.rs:386-418` gives full rights to any request that comes from a loopback address with Host `127.0.0.1` or `localhost`, and accepts writes that carry no Origin header. The app's built-in server listens on `127.0.0.1:8765`. This means:
  - On Android, any app with internet permission can read and write all notebooks.
  - On a desktop, any local process can.
  - Behind a reverse proxy that rewrites Host to its upstream (nginx's default `proxy_set_header Host $proxy_host`), every proxied request would count as "this computer".
- **Modes.** `PAIGARES_AI=0|1`. Without AI the web view is read-only. A single Docker image contains the Rust binary, a llama.cpp build and TeX Live.
- **Sizes.**
  - `static/example.json` is 141 KB for 260 strokes with 6,953 points, about 20 bytes per point as JSON.
  - The models take 2 × (1.83 GB Q8_0 + 0.82 GB mmproj), about 5.3 GB on disk.

### 1.2 Local-first principles
Ink & Switch name seven ideals (https://www.inkandswitch.com/local-first/, Kleppmann et al. 2019, *not re-verified*): no spinners, multiple devices, the network is optional, collaboration, longevity ("the Long Now"), security by default, and user ownership.

For Paigares this means:
- Writing never waits for the server.
- The server is one more participant that adds availability and computing power. It is not the source of truth.
- Data must outlive the app, so a plain export is needed.
- Being offline is the normal case in a lecture hall.

### 1.3 Sync engines compared
In this table, "move" means moving a page or notebook to a new place. A "movable list/tree" handles two devices moving items at the same time without duplicates.

| Option | Licence | Verified status | Fit |
|---|---|---|---|
| Keep the own LWW design | MIT | in use today | Compact, but no typed-text merging, no moves, no history, no partial sync. We carry all correctness risk. |
| **Loro** `loro` 1.20.0 (2026-12-04, 1.55 M downloads) https://github.com/loro-dev/loro | MIT | stable 1.x; Rust core, JS via WASM, Swift | Last-writer-wins map, movable list, movable tree, text merging, shallow snapshots ("like git shallow clone"), sending only the changes since a given version, time travel through history. The same Rust code runs on the server, in Tauri and in the browser. |
| **Loro Protocol** https://github.com/loro-dev/protocol: `loro-protocol` 0.3.0 (126 k downloads), `loro-websocket-server` 0.1.0 (737 downloads) | MIT | young | Details below. |
| Automerge crate 0.12.0 + **samod** 0.16.0 (Rust version of automerge-repo) | MIT | Automerge 3: "around a 10x reduction in memory". samod README: "very much a work in progress", not for "anywhere serious yet" (https://github.com/alexjg/samod) | Good repository and sync design, but the Rust layer is immature. To my knowledge it cannot move list items *(not re-verified)*. |
| Yrs 0.28.2 + y-sweet https://github.com/jamsocket/y-sweet | MIT | mature; y-sweet stores to a directory or S3 | Strong for text, but the ecosystem is JavaScript-first. |
| Electric https://github.com/electric-sql/electric | Apache-2.0 | needs Postgres with logical replication; only syncs data out to clients | Wrong shape for an app where devices write offline. |
| Jazz 2.0 https://github.com/garden-co/jazz | MIT | beta; TypeScript on a Rust engine | Built around TypeScript and still beta. |

Loro Protocol in detail:
- One WebSocket carries many rooms (one room per document).
- A client joins a room by sending its document version plus login data the app defines. The server answers `read` or `write`, or refuses.
- Every update carries an 8-byte batch id and is acknowledged.
- Messages are capped at 256 KB; larger updates are split, with a 10 s timeout for reassembly.
- It supports short-lived presence messages (for example "I am looking at page X").
- Optional end-to-end encryption (`%ELO`) uses AES-GCM, and the server never decrypts.
- The Rust server is a "skeleton" with optional SQLite snapshots.

Ink & Switch's Keyhive (Apache-2.0) is "pre-alpha" and says "DO NOT use this release in production". Its successor to Beelay for encrypted sync is called Subduction (https://github.com/inkandswitch/keyhive).

### 1.4 Files (PDFs, images, audio)
- iroh-blobs (MIT/Apache-2.0) streams files addressed by their BLAKE3 hash and supports range requests. It calls itself "not yet considered production quality" (https://github.com/n0-computer/iroh-blobs).
- The `blake3` crate (1.8.9) is CC0 or Apache-2.0.
- Plain HTTP with byte ranges and chunked uploads is enough for PDFs, images and lecture audio. For scale: 90 minutes of Opus at 32 kbit/s is about 21.6 MB.

### 1.5 Network, HTTPS and login
- **Plain `http://` is not enough for the web UI.** On a LAN or Tailscale IP it is not a secure context; only https, wss, file and loopback are (https://github.com/mdn/content/blob/main/files/en-us/web/security/defenses/secure_contexts/index.md). Service workers, which make a web app work offline, need HTTPS (https://github.com/mdn/content/blob/main/files/en-us/web/api/service_worker_api/index.md). A passkey's relying-party id "needs to equal the origin's effective domain, or a domain suffix thereof" (MDN). So an installable offline web UI and passkeys need a real HTTPS name such as `paigares.<tailnet>.ts.net`.
- **Tailscale serve** *(not re-verified; https://tailscale.com/kb/1312/serve, https://tailscale.com/kb/1223/funnel, https://tailscale.com/kb/1153/enabling-https)*:
  - It gives HTTPS for `*.ts.net` names.
  - It adds `Tailscale-User-Login`, `-Name` and `-Profile-Pic` headers that identify the tailnet user.
  - Funnel, which exposes a service to the public internet, only allows ports 443, 8443 and 10000.
  - Issuing certificates publishes the machine and tailnet names in public Certificate Transparency logs.
  - The source code confirms that Funnel traffic "never get[s] an identity" (https://github.com/tailscale/tailscale/blob/main/ipn/ipnlocal/serve.go).
- **Caddy** gets `*.ts.net` certificates from the local Tailscale daemon. Otherwise its own certificate authority must be installed on every client ("clients without the root installed will show security errors") (https://github.com/caddyserver/website/blob/master/src/docs/markdown/automatic-https.md).
- **Embedding Tailscale in Rust is not ready.**
  - `tailscale-rs` 0.7.1 (BSD-3) is work in progress. It has no MagicDNS, no HTTPS certificates and no Serve, and does not support Android (https://github.com/tailscale/tailscale-rs).
  - libtailscale (BSD-3) has C, Python, Ruby and Swift bindings. A community Rust binding, `libtailscale` 0.2.2, exists (MIT).
  - Headscale (BSD-3) can replace Tailscale's control server for a single tailnet (https://github.com/juanfont/headscale).
- **Passkey libraries.** `webauthn-rs` 0.6.3 is MPL-2.0, which is weak copyleft rather than permissive. `passkey` 0.6.0 from 1Password (MIT/Apache-2.0) covers the client and authenticator side, not server verification.

### 1.6 Running the models and deploying
- **llama.cpp server** (https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md):
  - `--parallel N` sets the number of slots; continuous batching is on by default.
  - A router mode loads and unloads several models on demand: `--models-dir`, `--models-max`, and `--models-memory-margin`, which unloads the least recently used models.
  - `--sleep-idle-seconds` frees memory when idle; `--api-key(-file)` adds a key; `/slots` and `--metrics` show load.
  - Multimodal input "is currently an experimental feature".
- **Official llama.cpp images** (`docs/docker.md`): `ghcr.io/ggml-org/llama.cpp:server` (amd64/arm64), `:server-cuda`, `:server-vulkan` (amd64/arm64), `:server-rocm`, `:server-intel`.
- **Immich does the same split.** Its machine-learning service runs as its own container, possibly on another machine. Several URLs are tried in order with a local fallback, and the ML API has "no security measures whatsoever" (https://github.com/immich-app/immich/blob/main/docs/docs/guides/remote-machine-learning.md).
- **Tailscale container** settings: `TS_AUTHKEY`, `TS_STATE_DIR`, `TS_SERVE_CONFIG`, `TS_USERSPACE` (on by default), `TS_ENABLE_HEALTH_CHECK` (https://github.com/tailscale/tailscale/blob/main/cmd/containerboot/main.go).
- **Watchtower** (automatic container updates) was archived on 2025-12-17 (https://github.com/containrrr/watchtower).
- **Litestream** (Apache-2.0, marked "beta") streams SQLite changes to a replica (https://github.com/benbjohnson/litestream).
- **apalis** 1.4.0 (MIT/Apache-2.0) is the main Rust background-job crate.

### 1.7 Prior art for encryption
- **Actual Budget** offers optional end-to-end encryption. The server just passes changes around, but a lost password means you "will not be able to recover your data", and encryption cannot be turned off again (https://github.com/actualbudget/actual/blob/master/packages/docs/docs/getting-started/sync.md).
- **Saber** (GPL-3.0), a handwriting app, syncs through Nextcloud and protects notes with a "dual-password system" (https://github.com/saber-notes/saber).

## 2. Recommendations for the rebuild

### P0: decide before writing code
1. **Data model: Loro documents at three levels.**
   - **Library** document, one per user, on every device: a movable tree of semesters, courses, folders and notebooks, plus tags and metadata.
   - **Notebook** document: a movable list of page ids, the settings, and per-page metadata (paper, template, PDF background as file hash plus page number).
   - **Page** document:
     - a map from stroke id to one immutable stroke in compact binary (delta-encoded coordinates, one byte of pressure, style);
     - text and code boxes as Loro text, and diagram nodes and edges;
     - images as file references;
     - a `results` map per block with `{inputHash, model@version, latex, producedBy, at}`;
     - an `overrides` map for the user's corrections.

   Further rules:
   - Store one entry per stroke, never per point. I estimate binary strokes take about 3–5 bytes per point instead of about 20.
   - Use UUIDv7 ids, which removes the 1,023-device limit.
   - Order changes by logical time (Loro's Lamport clocks), not wall-clock time.
2. **Protocol: Loro Protocol messages over one WebSocket per client.**
   - Implement the server side ourselves in axum, using the `loro-protocol` encoder/decoder rather than the 0.1 skeleton server.
   - One room per document. The join check maps the user and device to `read`, `write` or refuse.
   - The server pushes changes, so no more polling.
   - Add `GET /changes?since=<serverSeq>` so a reconnecting client only joins documents that changed.
   - Send strokes at pen-up, grouped over 200–500 ms.
   - On the server, store documents in SQLite (rusqlite) as snapshots plus an append-only update log. Compact it into a new snapshot after roughly 500 updates or 1 MB.
3. **File store.**
   - Store files at `/data/blobs/<b3[0..2]>/<b3>`, addressed by their full BLAKE3 hash.
   - Support `HEAD`, `GET` with Range, and resumable `PUT` in 4 MiB chunks, each chunk verified.
   - Fetch files lazily and garbage-collect unreferenced ones after 30 days.
   - Keep generated files (thumbnails, crops, LaTeX PDFs) in a separate cache that is not backed up.
4. **Recognition reacts to synced strokes instead of being a request.**
   - Move layout analysis and rasterising into the Rust core, compiled to WASM for the browser.
   - Whichever participant runs the model writes the results into the page document, and they sync like any other change.
   - Switching modes then never migrates data.
5. **Fix the trust model.**
   - The app gets no unauthenticated HTTP API: use Tauri IPC, or at least a random secret per launch.
   - On the server, admin actions require an owner session, or the command line over a Unix socket.
   - Never grant rights based on the peer IP plus the Host header.

### P1: configuring and switching the two modes
6. **Server settings** (one binary; environment variables plus a settings page):
   - `RECOGNITION=off|on`, with `LLM_URLS` tried in order, as Immich does.
   - `WEB=off|view|edit`, default `edit`. The browser is just another participant, so editing in the browser does not need AI on the server; new blocks wait for the next participant that can read them.
   - `LATEX=auto`.
   - `/hello` reports the protocol version, the minimum client version, the capabilities and the queue depth.

   **Device setting:** "Read handwriting: Automatic / This device / Home server / Off". Automatic means: this device if it has the models and is a desktop or plugged in; otherwise the server, if it offers recognition; otherwise wait.

   The two modes:
   - **(a) The server does everything:** recognition, editing in the web UI, LaTeX, thumbnails and search. Phones and browsers can stay thin.
   - **(b) The server only syncs:** devices recognize. The server stores, relays, serves the web UI and makes thumbnails.

   Switching between them is just a setting change.
7. **Recognition queue on the server.**
   - Keep pending blocks in a SQLite table `pending(block, inputHash UNIQUE, prio)` that can be rebuilt from the documents.
   - Each block is identified by a hash of its strokes. If two devices send the same block, it runs once; a job for a block that has changed since is dropped and replaced.
   - Wait about 2 s after the pen stops before starting a block.
   - Priorities:
     - P0: pages some client is showing right now (from presence messages);
     - P1: pages edited in the last 10 minutes;
     - P2: imports and catching up;
     - P3: re-reading after a model upgrade, at idle times.
   - Low priorities age upwards so they never wait forever. Turns rotate across users.
   - Workers equal llama.cpp slots: 1 on a CPU, 2–4 on a GPU. Text and formulas get separate queues.
   - Use router mode with `--sleep-idle-seconds 600` so the 5.3 GB of models leave memory when idle.
   - Tell the user their place in the queue, for example "3 blocks before yours".
   - A custom scheduler of about 300 lines fits better than apalis.
8. **Partial copies on phones.**
   - Desktops keep everything.
   - Phones, tablets and browsers keep the library, pinned notebooks and notebooks used in the last 14 days. Pages and files load when opened, and files sit in a 2 GB least-recently-used cache.
   - Each course or notebook gets a "Keep offline" switch.
   - Phones keep shallow snapshots without history; the server keeps the full history.
   - Search runs on the server when the phone is online.

### P1: login, network, deployment, backups
9. **Pairing and login.**
   - Keep the codes and add a QR code, for example `paigares://pair?u=…&c=…&fp=…`. The fingerprint lets the app check the server's key in LAN-only setups.
   - Each device gets a revocable token, stored as a hash, with a last-seen time, and belongs to a user.
   - Browser login, in order of preference:
     1. Tailscale identity headers, trusted only when the backend listens on 127.0.0.1 behind the local tailscaled;
     2. a passkey (decide whether the MPL-2.0 licence of webauthn-rs is acceptable);
     3. a pairing code.
   - The first owner is set up with a one-time code printed in the server log.
10. **HTTPS by default through `tailscale serve`.** Plain HTTP is only for native apps over WireGuard. Do not embed Tailscale in the program.
11. **Docker Compose with profiles.**
    - `paigares`: a slim amd64+arm64 image without TeX or llama, running as non-root, with a `/data` volume and a `/healthz` check, listening on 127.0.0.1 inside the network of a Tailscale sidecar (or Tailscale on the host plus `tailscale serve --bg`).
    - `llm` (profile `ai`): the official llama.cpp image with `--api-key-file`. It can run on a separate GPU machine in the tailnet.
    - `latex` (profile): TeX Live, kept out of the base image.
    - Pin versions, and show a "new version available" notice in the app instead of using Watchtower.
12. **Backups.**
    - Back up SQLite and the file store only.
    - `paigares backup` makes a consistent copy with `VACUUM INTO`, plus hard-linked files and a manifest. Keep 7 daily, 4 weekly and 6 monthly copies.
    - Provide `paigares restore` and `paigares verify`. Document restic or Kopia for a second disk; Litestream is optional.
    - Warn when no device holds a full copy or no backup has run for 7 days.
    - Offer a "Download everything" ZIP with handwriting PDF, `.tex` and JSON.

### P2: sharing, encryption, conflicts
13. **Users and sharing.**
    - Separate libraries per user (owner, family, classmates).
    - Per notebook, an owner/editor/viewer list, checked when a client joins a room.
    - Read-only links `/s/<128-bit token>`: live or snapshot, with optional expiry, revocable. They are served by a separate listener that serves nothing else, which Funnel can expose on port 8443. Otherwise share an exported PDF.
14. **End-to-end encryption: not in version 1.**
    - Design for it per notebook in mode (b): `%ELO` messages, a random key per file, and keys passed between devices by QR code.
    - Such notebooks lose AI on the server, search, the web UI and share links, and a lost key means lost data.
15. **Conflicts never show a dialog.**
    - Ink merges by construction, text merges per character, moves use the movable list and tree, settings use last-writer-wins.
    - Deleting puts a page in the trash for 30 days. If ink arrives later for a trashed page, a quiet toast offers to restore it.
    - Each page has a history with "restore as new version".
    - One sync indicator: synced, N changes waiting offline, or error.

**Avoid:** polling, Postgres-based engines, CRDT entries per point, trust based on loopback or Host, a web UI over plain HTTP only, one big image, recognition first-come-first-served, automatic updaters, and encryption by default.

## 3. Open questions and risks
- **Young Loro Protocol tooling.** The Rust server crate is at 0.1.0, so we own the server side. Keep the transport layer replaceable, with Automerge/samod as the fallback.
- **Loro format stability** across major versions is not verified. Pin versions and test upgrades on sample documents.
- **Readable files go away.** Today's notebooks are plain JSON; Loro documents are binary. An export mirror is needed.
- **Moving existing data.** The current `~/Paigares` JSON and change logs need a one-time importer that keeps the stroke ids.
- **Tailscale dependence.**
  - It needs an account, or Headscale.
  - Android allows only one VPN at a time, which clashes with university VPNs.
  - Campus networks that block UDP fall back to slower relays.
  - Tailnet names end up in public certificate logs.
  - WebSockets through `tailscale serve` have not been tested.
- **Passkeys** inside the Android WebView used by Tauri are not verified.
- **CPU-only servers.** A first full page takes about 2 minutes on a CPU (README), so queues get long, and multimodal support in llama.cpp is still experimental.
- **Exposure and multi-user.** Funnel and share links put a home box on the internet. Classmates' data on a private server raises quota and admin questions.
- **To re-check** once inkandswitch.com and tailscale.com are allowed: everything marked *(not re-verified)*.
