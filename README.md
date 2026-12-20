# Paigares

[Deutsch](README.de.md)

Paigares is a notebook for computer science lectures and their maths, made for the pen. You write as on paper, and Paigares keeps every stroke with its time. From the handwriting it derives a typeset LaTeX view with formulas, tables, diagrams and code; the ink stays the original. Every app works without a server, on Linux, Windows, macOS and Android. A home server you run yourself syncs your devices over Tailscale or WireGuard and can read the handwriting with open models, never through a cloud service.

## Status

Pre-alpha: the scaffold of a rebuild of Paigares 0.3 from a fixed plan; nothing here is ready for lectures yet. The rebuild ships in releases: a reliable base 0.4 on 1 January 2027, then an update every one to two weeks until 1.0 at the end of March 2027. Until 1.0 it installs as "Paigares Next" next to Paigares 0.3, which stays on the branch `v0.3`. Test versions are CI artefacts of the workflow "Test builds".

## Home server

The server runs in Docker in one of two modes. In mode (a) it does everything: it syncs, serves the web UI for editing and reads handwriting with llama.cpp. In mode (b) it only syncs and serves the web UI for reading, while each device reads its own handwriting.

To set it up, copy `deploy/.env.example` to `deploy/.env` and start `deploy/compose.yaml`.

## Build from source

You need rustup (it installs the Rust version from `rust-toolchain.toml`), Node 22 with pnpm, and for the desktop app the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), on Linux WebKitGTK 4.1.

```sh
git clone https://github.com/SirJulss/paigares.git
cd paigares

cargo test                      # the Rust workspace
cargo xtask themes --check      # theme tokens and the contrast gate
pnpm install
pnpm run build                  # the Svelte UI and its packages
pnpm run test

# the server, on a loopback port instead of its unix socket, with its data in target/
PAIGARES_SERVER_DATA_DIR=target/server-data cargo run -p paigares-server -- serve --listen 127.0.0.1:8795

# the app: the UI dev server, then the Tauri shell in a second terminal
pnpm --filter @paigares/ui dev
cargo run -p paigares-app
```

## Plan and design

- `docs/plan.md`: the plan for 1.0 (German), binding where documents disagree.
- `docs/design/`: the design documents for architecture, interface, process and product, and two reviews of them.
- `docs/adr/`: the architecture decision records.
- `.github/CONTRIBUTING.md` and `CLAUDE.md`: how work on this repository runs.

## Licence

Paigares is under the MIT licence, see [LICENSE](LICENSE). Bundled dependencies use permissive licences, apart from a few named MPL-2.0 exceptions; `deny.toml` lists the allowed licences and every exception. Exceptions that still wait for a decision never reach a release.
