# Architecture decision records

ADR-0001 to ADR-0033 follow the ADR list in [architecture §14](../design/architecture.md); ADR-0034, ADR-0035 and ADR-0036 come from the plan (section "Architektur": "ADR-Index"; ADR-0036 from the decisions of 13 December 2026). ADR-0037 to ADR-0039 record decisions of the Test 1 build that differ from Accepted or Proposed ADRs; ADR-0040, ADR-0042, ADR-0043, ADR-0044, ADR-0045 and ADR-0046 record dependencies of the Test 2 build. Each record uses the ADR format of the `engineering:architecture` skill, kept short: status, date, deciders, context, decision, spike, options, consequences, action items and links. ADR-0047 and ADR-0048 record the dependencies of the reader and of its crops in Test 3; ADR-0049 adds the PDF file dialog to the IPC surface and ADR-0050 records pdf.js for the PDF import and the slides.

## Status

- **Accepted:** decided. A change needs a new ADR that supersedes this one; both link to each other.
- **Proposed (decided after SP-...):** the decision written down is the default. The named spikes either confirm it or switch to their fallback. The spike's pull request records the measured values in the ADR and sets the status. Since the release plan of 13.12.2026 (plan, "Releases statt großem Wurf") a spike runs only where a release needs it, otherwise its fallback applies; the M0 dates no longer hold.

## Index

| ADR | Title | Status | Waits for |
| --- | --- | --- | --- |
| [0001](0001-app-shell-and-ui.md) | App shell and UI | Accepted | |
| [0002](0002-input-layer.md) | Input layer | Proposed | SP-PEN-LINUX, SP-INK-ANDROID, SP-IPAD |
| [0003](0003-ink-engine.md) | Ink engine | Accepted; partly superseded by ADR-0037 (live layer, tiles) | |
| [0004](0004-stroke-format.md) | Stroke format | Accepted | |
| [0005](0005-ids-and-peers.md) | Ids and peers | Accepted | |
| [0006](0006-crdt-and-doc-granularity.md) | CRDT and doc granularity | Accepted (SP-LORO passed on 15 December 2026); undo bullet partly superseded by ADR-0038 | |
| [0007](0007-one-core-per-runtime.md) | One core per runtime | Accepted; session model answered by ADR-0038 | |
| [0008](0008-storage.md) | Storage | Accepted | |
| [0009](0009-sync-protocol.md) | Sync protocol | Proposed | SP-TAILNET |
| [0010](0010-server-modes.md) | Server modes | Accepted | |
| [0011](0011-readings-as-data.md) | Readings as data | Accepted | |
| [0012](0012-recognition-runtime.md) | Recognition runtime | Proposed | SP-LLAMA-ANDROID, SP-PHONE-AI |
| [0013](0013-model-roster-and-licences.md) | Model roster and licences | Proposed | SP-MODELS (paused until after 0.4) |
| [0014](0014-segmentation.md) | Segmentation | Accepted | |
| [0015](0015-typesetting.md) | Typesetting | Accepted (SP-PDF passed; text font, Typst data licences and the size limit wait for the owner) | |
| [0016](0016-preview.md) | Preview | Accepted | |
| [0017](0017-no-local-http.md) | No local HTTP | Proposed; command list partly superseded by ADR-0039 | SP-IPC-ANDROID |
| [0018](0018-auth.md) | Auth | Proposed | SP-TAILNET |
| [0019](0019-access-control.md) | Access control | Accepted | |
| [0020](0020-themes.md) | Themes | Accepted | |
| [0021](0021-i18n.md) | i18n | Accepted | |
| [0022](0022-action-registry.md) | Action registry | Accepted | |
| [0023](0023-android-plugin.md) | Android plugin | Proposed | SP-RENDERER, SP-BG-UPLOAD |
| [0024](0024-board-photos.md) | Board photos | Accepted | |
| [0025](0025-flashcards.md) | Flashcards | Accepted | |
| [0026](0026-anki-export.md) | Anki export | Accepted (ships in v1.1) | |
| [0027](0027-observability.md) | Observability | Accepted | |
| [0028](0028-deployment.md) | Deployment | Accepted | |
| [0029](0029-importer-v03.md) | 0.3 importer | Accepted | |
| [0030](0030-audio-readiness.md) | Audio readiness | Accepted | |
| [0031](0031-qr-scanning.md) | QR scanning | Accepted | |
| [0032](0032-text-co-editing.md) | Text co-editing | Accepted (LoroText; the OT session test comes with text boxes) | |
| [0033](0033-offline-web.md) | Offline web (later) | Accepted (built in v1.1) | |
| [0034](0034-quality-process.md) | Quality process | Accepted; partly superseded by ADR-0036 (pass rule) | |
| [0035](0035-release.md) | Release (0.4 to 0.9, then 1.0; test builds as CI artefacts) | Accepted; distribution channels Proposed | the owner, by the end of M0 |
| [0036](0036-tiered-beauty-gate.md) | Tiered beauty gate | Accepted | |
| [0037](0037-ink-live-layer-and-tiles.md) | Ink live layer, tiles and the wasm interface | Accepted | |
| [0038](0038-undo-journal-and-session-replicas.md) | Undo as a key journal over session replicas | Accepted | |
| [0039](0039-ipc-surface-test1.md) | The IPC surface of Test 1 | Accepted for desktop | |
| [0040](0040-libc-for-safe-opens.md) | `libc` for opening untrusted files without following links | Accepted | |
| [0041](0041-pdf-slides-import.md) | PDF slides import without a PDF parser in the core | Accepted | |
| [0042](0042-unicode-normalization-for-search.md) | `unicode-normalization` for search | Accepted | |
| [0043](0043-websocket-through-axum.md) | The sync WebSocket through axum's `ws` feature | Accepted | |
| [0044](0044-libc-in-store-for-backup-files.md) | `libc` in `paigares-store` for opening backup files | Accepted; extends ADR-0040 | |
| [0045](0045-fs4-for-free-space.md) | `fs4` for the free space of a file system | Accepted | |
| [0046](0046-app-sync-transport.md) | The app's sync transport: `tokio-tungstenite`, `hyper` and `rustls` with a pinned certificate | Accepted; completes ADR-0043 | |
| [0047](0047-recognizer-dependencies.md) | What the recognizer depends on: `regex`, hand-written HTTP and SHA-256, `curl` for downloads | Accepted | |
| [0048](0048-tiny-skia-for-crops-and-png.md) | `tiny-skia` for the reader's crops and the PNG export | Accepted | |
| [0049](0049-pdf-file-dialog.md) | "Datei wählen": the PDF file dialog from Rust | Accepted | |
| [0050](0050-pdfjs-in-the-ui.md) | pdf.js in the UI for PDF slides | Accepted | |
| [0051](0051-blobs-over-http-in-pieces.md) | PDF files travel over HTTP in pieces, beside the sync connection | Accepted | |
| [0052](0052-linux-packages-with-the-reader.md) | Linux packages up to 50 MB, with the reading program | Accepted | |
| [0053](0053-tiles-ahead-of-the-view.md) | Tiles ahead of the view, and a coarse picture under them | Accepted | |

Every spike of the plan settles at least one ADR; [`docs/spikes.md`](../spikes.md) has the exit criteria, fallbacks and what each spike needs from the owner.

## Where these records differ from the architecture's list

- **Spike ids** follow the plan. The architecture's S-numbers map as follows: S1 SP-PEN-LINUX, S2 SP-INK-ANDROID, S3 SP-LORO, S4 SP-IPC-ANDROID, S5 SP-PDF, S6 SP-MODELS, S7 SP-PHONE-AI, S8 SP-TAILNET, S9 SP-RENDERER, S10 SP-LLAMA-ANDROID, S11 SP-IPAD. SP-BG-UPLOAD is new in the plan.
- **Four spikes had no ADR in the architecture's list.** Each now belongs to the ADR whose decision its fallback would change: SP-IPAD to ADR-0002, SP-PHONE-AI to ADR-0012, SP-IPC-ANDROID to ADR-0017 and SP-BG-UPLOAD to ADR-0023. ADR-0017 is therefore Proposed, although the architecture lists it as decided; its rule (no HTTP server in the apps) is not in question, only how data crosses the Android IPC boundary.
- **Where the plan changed a draft decision, the ADR follows the plan.** Examples: SQLite runs with `synchronous=FULL`, not `NORMAL` (ADR-0008); undo works per origin on one replica, with replicas per window as SP-LORO's fallback (ADR-0006, ADR-0007); SP-PDF falls back per formula to KaTeX SVG, not to Tectonic, and PDFs use New Computer Modern (ADR-0015); invitations use 128-bit tokens valid for 7 days (ADR-0018).
- **ADR-0034 and ADR-0035** replace the process draft's own ADR-0012 (quality process) and ADR-0013 (release). The process draft's other eleven ADR numbers are not used.

## Writing a new ADR

- Take the next free number (ADR-0054), name the file `NNNN-short-title.md`, use the format of the existing records and add it to the index above.
- Label the pull request `adr`.
- A spike result is recorded in the existing ADR, not in a new one.
- Raising a performance ceiling in [`docs/budgets.md`](../budgets.md) needs an ADR (process §2).
