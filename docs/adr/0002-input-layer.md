# ADR-0002: Input layer

**Status:** Proposed (decided after SP-PEN-LINUX, which runs as part of Test 1, and SP-INK-ANDROID and SP-IPAD when a release needs them)

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Pen data arrives differently in each webview. WebKitGTK on Linux reports a pen as a mouse with force 0 and loses the eraser. WebView2 on Windows and the Android System WebView deliver pointer events with pressure, but the S Pen side button arrives on Android as the main button. iPad Safari delivers pressure and coalesced events. R1, the owner's main writing device, runs Linux.

## Decision

- One `InputSource` interface in `@paigares/ink` with a source per platform: DOM pointer events (Windows, Android, browsers, the macOS mouse), the GTK helper `tauri-plugin-paigares-pen` on Linux, and the Android plugin (ADR-0023).
- **Linux helper:** GTK handlers beside the WebView with event compression off. It reads pressure, tilt and the eraser and sends batches every ≤ 8 ms over a Tauri channel. While it reports the pen, JS suppresses `contextmenu` and `auxclick`. If touch reports no contact size, palm rejection works from proximity events only.
- **Low latency:** Windows uses Delegated Ink Trail or `desynchronized`, never both, chosen in SP-INK-ANDROID; Android uses `desynchronized` with prediction; Linux uses its own predictor.
- **Palm and fingers:** after the first pen contact, fingers never draw; they scroll and zoom (0.25 to 6x). While the pen is in range and for 500 ms after, every touch is dropped, except the free hand more than 60 mm from the tip. Contacts over 35 px never count. Without a pen, one finger writes and two scroll. If the screen rotates during a stroke, the stroke ends before the rotation.
- macOS: mouse in v1. iPad Safari: pointer events with pressure, checked by SP-IPAD.

## Spike

| Spike | Exit criterion | Fallback |
| --- | --- | --- |
| SP-PEN-LINUX (5 days) | On niri, GNOME and KDE: ≥ 256 pressure levels; the eraser end is recognised; the barrel button opens no menu; ≥ 95 % of the libinput samples reach JS; helper to JS p95 ≤ 4 ms, also while recognition runs; position error ≤ 0.5 px at scale 1 to 2 and ≤ 1 px in 4 rotations; palm test; camera p50 ≤ 3T + 7 ms, measured against Chromium `--app`. It also checks whether WebKitGTK supports OffscreenCanvas, `desynchronized`, `wasm-unsafe-eval` and getUserMedia | 1. Pressure from the helper, positions from the DOM. 2. Chromium `--app` with a loopback server, a secret per launch and an Origin check, on Linux only and only with the owner's approval. 3. Tauri 3 with CEF later |
| SP-INK-ANDROID (5 days) | An Android tablet and a Windows pen laptop meet budget row 3; app share p95 ≤ 4 ms; with a reading job running the camera median grows by ≤ 1T; the S Pen button erases without losing samples; within the ±100 dp band the back gesture takes no stroke | androidx.ink `InProgressStrokesView` over the WebView |
| SP-IPAD (2 days) | Safari delivers pressure and palm protection, p50 ≤ 50 ms | The iPad reads and corrects by typing |

## Consequences

- The UI never sees platform differences. Only `packages/ink/src/input/` and `packages/api/src/tauri.ts` may import Tauri (eslint rule).
- The Chromium fallback would break the "no HTTP server in the apps" rule (ADR-0017) on Linux. It needs the owner's written approval and its own `/security-review`.
- Every gesture keeps a visible substitute and a switch (ADR-0022).

## Action items

1. [ ] Run the spike in M0 with its timebox; keep the raw data in the lab metrics or the spike PR.
2. [ ] Record the measured values and the chosen path in this ADR, then set the status to Accepted.
3. [ ] If the fallback wins, update the decision above and name what changes in other ADRs.

## Links

- [Plan: Architektur › Eingabe und Darstellung; Was die App kann › Schreiben; Meilensteine (spike table)](../plan.md)
- [Architecture §10, §16 (S1, S2, S11)](../design/architecture.md)
- [Research: ink](../design/research/ink.md)
- [Spike registry](../spikes.md)
