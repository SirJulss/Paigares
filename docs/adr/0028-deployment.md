# ADR-0028: Deployment

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The home server runs in Docker. 0.3 shipped one image with TeX Live and llama.cpp inside.

## Decision

- `deploy/compose.yaml` with profiles: `paigares` (amd64 and arm64, non-root, a `/data` volume), `ai` (the llama.cpp image pinned by digest, without network access to the outside), `latex` (TeX Live 2026 in `latexd`) and `tailscale` (a sidecar running `tailscale serve`).
- The server's socket lives in a volume that only the tailscale sidecar shares (mode 0660).
- Image `ghcr.io/sirjulss/paigares`: the releases 0.4 to 0.9 carry only their exact version (`0.4.0`), 1.0 adds the tags `1.x`, `1` and `latest`, and 0.3 keeps `0.3.x` (ADR-0035). `deploy/.env` names the version; the compose file has no default. Until M8 the rebuild's tailnet name is `paigares-next`.
- No automatic updater: the app and `/hello` say when a new version exists.

## Consequences

- The image stays ≤ 120 MB (budget row 14).
- The 0.3 and 1.0 servers run side by side until M8.

## Links

- [Plan: Architektur › Sync, Server und Zusammenarbeit; Neues Repo](../plan.md)
- [Architecture §7](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
