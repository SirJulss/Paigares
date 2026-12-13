# ADR-0024: Board photos

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

Students photograph the board. On 4 GB phones the camera can push the app out of memory, and photos should land at the right lecture without filing.

## Decision

- **Capture** through the Now card or "Foto" in the read bar. Android opens the system camera through `<input capture>`: 4 taps, plus the camera permission the first time. Linux uses the file picker until SP-PEN-LINUX confirms that getUserMedia works.
- **Processing** in Rust: EXIF orientation, corners, perspective warp with `imageproc` 0.27, the filters Original, Whiteboard or Tafel. "Hintergrund entfernen" stores an alpha mask, drawn in the paper's ink tone.
- The processed version (≤ 2,560 px, JPEG 85, without EXIF and GPS) syncs everywhere; the original (≤ 4,096 px) stays on the device and the server for 30 days. The core imports and deletes wry's `JPEG_*` files, also after a crash.
- **Placement:** a 40 dp chip with a 48 dp hit area in the margin beside the page, at the height of the capture time, never on the paper. "Auf Seite legen" places the photo. In the Reinschrift it is the figure "Tafel 10:42". Photos are filed by the learned time window, otherwise into the inbox.

## Consequences

- UX-CAMERA (CameraX in ≤ 3 taps) and UX-CORNERS (≥ 80 % of 50 photos need no corner change) may change capture and corners in M4.
- Background upload belongs to ADR-0023 (SP-BG-UPLOAD); budget row 20 measures it.
- Text search in photos and "Teilen an Paigares" come in v1.1.

## Links

- [Plan: Was die App kann › Tafelfoto](../plan.md)
- [Architecture §4.4, §14](../design/architecture.md)
- [Research: extras](../design/research/extras.md)
- [Review: product and UX (P21)](../design/reviews/product-ux.md)
