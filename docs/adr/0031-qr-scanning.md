# ADR-0031: QR scanning

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Pairing and invitations use QR codes. Tauri's barcode-scanner plugin pulls Google ML Kit on Android, which is proprietary.

## Decision

- Scan with getUserMedia and `rqrr` 0.11.0 (MIT); generate with `qrcode` 0.15.0.
- No barcode-scanner plugin.
- The 8-character code is always the alternative to scanning.

## Consequences

- Scanning on Linux depends on getUserMedia in WebKitGTK, which SP-PEN-LINUX checks. Without it, Linux pairs by code.

## Links

- [Plan: Architektur (stack table, „Weiteres“); Was die App kann › Zusammenarbeit](../plan.md)
- [Architecture §2, §6.10](../design/architecture.md)
