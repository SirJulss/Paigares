# ADR-0010: Server modes

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner wants two modes: (a) the home server does everything, also over the web; (b) each device reads its own handwriting and the server only syncs. Switching between them must not move data.

## Decision

- One binary `paigares` with the commands serve, user, backup, restore, verify and import-v03. The modes are configuration: `[recognition] mode = "off"` is mode (b), `"on"` is mode (a). `[web] mode = "auto"` allows editing when recognition is on and viewing otherwise; the admin can allow editing in mode (b).
- **Listening:** a unix socket for the tailscale sidecar, or 127.0.0.1 on a port other than 8765. `tls_listen` only on a WireGuard address, never 0.0.0.0. The compose profile `tailscale` sets `trust_tailscale_headers`.
- `/api/v1/hello` and `/capabilities` report the version, the kernel, the models and the queue.
- **Device setting "Handschrift lesen: Automatisch, Dieses Gerät, Heimserver, Aus".** Automatisch tries this device, then the home server, then a desktop with models on mains power. If none of them reads, the block waits.
- Server memory ≤ 300 MB without models (budget row 16). Models take 3.5 to 5.3 GB while loaded and unload after 10 minutes without work (`idle_unload_s = 600`).

## Consequences

- Switching modes moves no data, because readings are synced data (ADR-0011).
- In mode (b), LaTeX PDFs exist only as `.tex` projects unless `latexd` runs (ADR-0015).
- Leases (`Claim`, 60 s) prevent double work in both modes (ADR-0012).

## Links

- [Plan: Geräte und Rollen; Architektur › Sync, Server und Zusammenarbeit](../plan.md)
- [Architecture §7](../design/architecture.md)
- [Research: sync](../design/research/sync.md)
