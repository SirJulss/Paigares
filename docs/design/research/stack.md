# Paigares rebuild: app framework, data layer and architecture

**Method.** The shared web-search budget for this run was already used up when this task started, so I made no web searches. I checked facts against primary sources instead:
- crates.io and npm registry data
- published crate sources (Tauri 2.13.0, wry 0.58.2, tauri-runtime-cef 3.0.0-alpha.7, Tectonic 0.17.0, Automerge 0.12.0, Yrs 0.28.2, krilla 0.8.2, libsqlite3-sys 0.41.0), downloaded to the session scratchpad and only read
- Termux's Tectonic build recipe, Saber's pubspec and the androidx.ink release notes
- the current Paigares code

sqlite.org, automerge.org and tectonic-typesetting.github.io are not reachable from this session. Claims I could not check are marked *(unverified)*.

## Findings

### 1. Tauri 2 in December 2026
- **Stable line:** [tauri 2.13.1](https://crates.io/crates/tauri) (12 Dec 2026, MIT/Apache-2.0). Official plugins are current: fs 2.8.0, dialog 2.9.0, sql 2.7.0, barcode-scanner 2.5.3.
- **Tauri 3:** in alpha since 15 Sep 2026, with an official Chromium runtime, [tauri-runtime-cef 3.0.0-alpha.7](https://crates.io/crates/tauri-runtime-cef), on CEF 154 ([changelog](https://docs.rs/crate/tauri-runtime-cef/3.0.0-alpha.7/source/CHANGELOG.md)). It is desktop-only. It is the later fix for WebKitGTK on Linux, not something to build on today.
- **Android IPC works well in one direction only (checked in source).**
  - Tauri's IPC script says "on Android we never use it because Android does not have support to reading the request body" ([ipc-protocol.js](https://docs.rs/crate/tauri/2.13.0/source/scripts/ipc-protocol.js)).
  - wry's Android custom-protocol handler builds every request with an empty body ([binding.rs](https://docs.rs/crate/wry/0.58.2/source/src/android/binding.rs)).
  - So UI→Rust calls go through `window.ipc.postMessage` as one JSON string, and a `Uint8Array` becomes a JSON array of numbers.
  - Rust→UI is cheap: channel payloads over 8 KiB (JSON) or 1 KiB (raw) are fetched over the custom protocol, whose responses do work ([channel.rs](https://docs.rs/crate/tauri/2.13.0/source/src/ipc/channel.rs)).
- **Native views are possible.** Android plugins are built with the `Activity` and receive the `WebView` in `load()` ([Plugin.kt](https://docs.rs/crate/tauri/2.13.0/source/mobile/android/src/main/java/app/tauri/plugin/Plugin.kt)), so a native view can sit above the WebView.
- **Today's in-app localhost server is a security hole.**
  - `access()` in `crates/paigares-server/src/app.rs` (lines 385–422) allows everything to any loopback client that sends Host 127.0.0.1 or localhost.
  - Reads need no token. Writes only check `Origin` when one is sent, and non-browser clients send none.
  - On Android every app shares loopback; on a desktop every local process and user does.
- **Linux:** Tauri uses WebKitGTK, but the full Linux install already opens Chromium `--app` instead. WebKitGTK pen pressure, eraser and canvas speed are *(unverified)*.

### 2. Alternatives

| Option | Pen | Rust core / web UI | Licence, cost | Verdict |
|---|---|---|---|---|
| **Tauri 2 + web UI** | Browser pointer events (pressure, tilt, coalesced and predicted events) | In-process / same bundle | MIT/Apache, small installers | **Choose** |
| Flutter (Saber) | No front-buffered ink path *(unverified)* | flutter_rust_bridge 2.13 (MIT) / Flutter Web is heavy | BSD; Dart rewrite, no KaTeX, pdf.js or CodeMirror | No |
| Compose Multiplatform | Best on Android via androidx.ink, but its JVM builds cover only Linux x86-64/ARM64 and macOS ARM64, **not Windows** | JNI or UniFFI 0.33 (MPL-2.0) / separate web UI | Kotlin, a second UI | No (use androidx.ink inside a Tauri plugin instead) |
| Dioxus 0.7.10 | System WebViews, so same as Tauri | Native / partial | MIT/Apache, young ecosystem | No |
| Slint 1.19.1 | Stylus API *(unverified)* | Native / none | GPL-3 or Slint licences | No |
| Qt 6 + cxx-qt 0.10 | Mature tablet events | C++ bridge / Qt-for-WASM is heavy | LGPL | No |
| Electron + Capacitor | Chromium on desktop; Android uses the same WebView as Tauri | Two bridges (napi-rs, JNI) / same bundle | Chromium-sized installers | No |

Saber is the closest open-source peer. Saber 1.38.0 is a Flutter app (`perfect_freehand`, `pdfrx`, `flutter_quill`, Nextcloud sync, Onyx pen SDK) under **GPL-3.0** ([pubspec](https://raw.githubusercontent.com/saber-notes/saber/main/pubspec.yaml)). Use it for orientation only; its code cannot go into an MIT app.

### 3. Pen latency
- The current UI already uses what the web offers: a `desynchronized` canvas, `getCoalescedEvents()` and `getPredictedEvents()` (`static/js/sheet.js`).
- Whether Android System WebView honours `desynchronized` is *(unverified)*.
- Only front-buffered native ink is faster. [androidx.ink](https://developer.android.com/jetpack/androidx/releases/ink) 1.0.0 has been stable since 17 Dec 2025. It provides `InProgressStrokesView` for "low latency rendering", compact `StrokeInputBatch` serialisation and lasso geometry.
- The 1.1.0 alpha line (alpha13, 2 Dec 2026) adds an experimental partial-stroke eraser and input from several devices at once.

### 4. UI framework
- [Svelte 5.60.2](https://www.npmjs.com/package/svelte) (MIT, runes since October 2024): compiled fine-grained reactivity, a tiny runtime, built-in transitions.
- [solid-js 2.0.5](https://www.npmjs.com/package/solid-js): just as fast, but 2.0.0 only shipped on 17 Nov 2026.
- [React 19.3.1](https://www.npmjs.com/package/react): a much larger runtime, and keeping re-renders in check takes effort.
- [Lit 3.3.3](https://www.npmjs.com/package/lit) (BSD-3): fine for single components, weak for app state.
- Vanilla JS (today's 1,668-line `app.js`) will not scale to a consistent, themed UI.

### 5. Data layer

| | [Loro](https://crates.io/crates/loro) 1.20.0 | [Automerge](https://crates.io/crates/automerge) 0.12.0 (Rust) / 3.5.0 (JS) | [Yrs](https://crates.io/crates/yrs) 0.28.2 | Custom op-log (today) |
|---|---|---|---|---|
| Licence | MIT | MIT | MIT | own |
| Types | LWW map, list, **movable list**, **movable tree**, rich text (Fugue), counter | Map, list, text; **no move, no tree** (checked in source) | Array, map, text, XML; **no move, no tree** (checked in source) | LWW registers, stroke set |
| Extras | UndoManager, time travel, shallow snapshots; Rust, WASM and Swift; [loro-protocol](https://crates.io/crates/loro-protocol) 0.3; loro-codemirror 0.3.3 | [samod](https://crates.io/crates/samod) 0.16 (automerge-repo in Rust) | y-sweet server | Readable JSON |
| Fit | Everything here | Tree moves by hand | Tree moves by hand | Page order is an LWW list plus "append missing"; no tree moves, no text CRDT, no history |

**Strokes should be single values, not lists of CRDT elements.**
- The ADR rejected CRDT libraries because per-element metadata "multiplies" point data. That is only true if each point is an element.
- Store **one immutable binary value per stroke** in a map keyed by stroke id. Erasing deletes the key, a lasso move writes a small transform value, and a partial erase deletes the stroke and inserts its pieces.

**The encoding matters more than the CRDT.**
- Today a point is stored as JSON `[89.8,61.3,0.55]`, about 17–20 bytes.
- Delta plus zigzag varint with 8-bit pressure needs about 3–5 bytes *(estimate)*.
- Today only the stroke's start time `t` is stored. Keeping per-point time deltas (about 1 byte each) would enable replay, audio sync and trajectory-based recognition.
- Plain JSON files keep data readable, but mean one file per page, no transactions across files and the larger ink encoding.

**Storage and search.**
- [rusqlite 0.44](https://crates.io/crates/rusqlite) with the `bundled` feature ships **SQLite 3.55.0** with FTS5 enabled ([libsqlite3-sys 0.41.0](https://crates.io/crates/libsqlite3-sys)).
- Its trigram tokenizer accepts `case_sensitive` and `remove_diacritics` (checked in the SQLite source). That gives substring search and umlaut folding inside the same transactional database.
- Typo tolerance can come from trigram-similarity ranking in Rust, carrying over today's `search.rs` logic.
- [tantivy 0.27](https://crates.io/crates/tantivy) (MIT) adds fuzzy queries and stemming, but also a second index to keep consistent. That is unnecessary for one student's notes.

### 6. PDF, LaTeX, Typst
- **Display:** [pdfjs-dist 6.5.438](https://www.npmjs.com/package/pdfjs-dist) (Apache-2.0) works in every WebView and browser.
- **Rasterising in Rust:** [hayro 0.10.0](https://crates.io/crates/hayro) (MIT/Apache) is pure Rust and forbids `unsafe`. Its regression suite has more than 1,500 PDFs from the pdf.js and PDFBox suites. It lacks isolated and knockout transparency groups.
- [pdfium-render 0.9.7](https://crates.io/crates/pdfium-render) needs a PDFium binary per platform and ABI. [mupdf](https://crates.io/crates/mupdf) is AGPL.
- **Export:** [krilla 0.8.2](https://crates.io/crates/krilla) (MIT/Apache) is the PDF writer typst-pdf 0.15.1 depends on. With its `pdf` feature it embeds existing PDF pages as vector XObjects (`draw_pdf_page`). [pdf-lib](https://www.npmjs.com/package/pdf-lib), used today, has had no release since November 2021.
- **Tectonic:** [Tectonic 0.17.0](https://crates.io/crates/tectonic) (MIT) is maintained again ([changelog](https://docs.rs/crate/tectonic/0.17.0/source/CHANGELOG.md)).
  - 0.16.0 (April 2026) was "the first release of tectonic in several years".
  - It reworked bundles and added a TeX Live 2024 bundle.
  - `TECTONIC_BUNDLE_PREFIX` / `TECTONIC_BUNDLE_LOCKED` support builds without web access, and `-C/--only-cached` works offline.
  - It runs XeTeX only. MinecrafTeX needs LuaLaTeX and won't build. Today's preamble (`inputenc`, `fontenc T1`, `lmodern` in `latex.js`) needs a variant that checks the engine.
  - On Android, Termux builds 0.17.0 against fontconfig, freetype, harfbuzz, graphite, ICU, libpng, openssl and zlib ([recipe](https://raw.githubusercontent.com/termux/termux-packages/master/packages/tectonic/build.sh)). So it is feasible, but an APK would have to cross-compile and ship all of that plus a bundle cache.
  - Binary and cache size were not measured.
- **TeX Live:** the LuaLaTeX option on the server, typically hundreds of MB to several GB.
- **Typst:** [Typst 0.15.1](https://crates.io/crates/typst) (Apache-2.0, needs Rust 1.92) is pure Rust and incremental, and outputs PDF, SVG and PNG. typst-kit has an `embedded-fonts` feature; packages must be vendored to work offline. The weak spot is converting LaTeX math ([mitex](https://crates.io/crates/mitex) was last released in June 2024).

## Recommendations for the rebuild

### Architecture

| Crate | Owns | Never contains |
|---|---|---|
| `model` | Ids, stroke codec v1, semantic document AST, semantic ink colours | I/O |
| `ink` | Smoothing, outline, hit-test, lasso, partial erase (native and WASM) | Storage |
| `core` | Loro docs, SQLite, blobs, FTS5, undo, layout analysis, JSON importer | Network code |
| `sync` | Version vectors, updates, blob have/want, pairing, tokens (client and hub) | UI |
| `recognize` | Leased job queue; backends: in-process llama.cpp or the remote server | Layout decisions |
| `export` | AST → LaTeX, Typst, Markdown, HTML; Tectonic, Typst, krilla | Document changes |
| `api` | Typed commands, queries and events; the single entry point | Transport code |
| `server` | axum HTTP and WebSocket, static UI, hub, AI worker, CLI, Docker | Business logic |
| `app` | Tauri: `invoke` + `Channel`, a GET-only scheme for blobs and tiles, Kotlin plugins | Business logic |
| `ui` | Svelte views, ink capture and rendering, themes; one `Backend` interface with a Tauri and an HTTP implementation | Business logic |

**One core serves all three targets.**
- **Desktop app:** links `api` and everything below it. Models run locally if installed, otherwise remotely. Tectonic runs in-process.
- **Android app:** the same `app` crate. Recognition is remote by default, local is opt-in. Draft PDFs come from Typst offline.
- **Home server:** links the same `api` and the same store; the hub is just another replica. It serves the same UI build over HTTP.
- `GET /api/capabilities` (AI, TeX, write access) switches between mode (a) "server does everything" and mode (b) "server only syncs". The two modes are configuration, not separate code.

### P0: decide before writing code
1. **Keep Rust + Tauri 2.13 + one web UI.**
   - Only native Android ink beats a WebView on pen latency, and every alternative gives up the web UI plus KaTeX, pdf.js and CodeMirror.
   - Keep `app` under about 1,000 lines so a later move to Tauri 3/CEF is cheap.
   - Raise the minimum Rust version to 1.92 (Typst and krilla need it).
2. **No localhost server inside the apps.**
   - On Android, keep UI→Rust payloads small: one stroke at a time, binary data as base64.
   - For imports, Rust reads the file from the path the native file picker returns.
   - Any local HTTP mode that remains needs a secret that is new at every launch.
   - Generate TypeScript types with [ts-rs 12.0.1](https://crates.io/crates/ts-rs) (MIT); tauri-specta is still at 2.0.0-rc.30.
3. **Loro, with documents at three levels:**
   - **Library:** a movable tree of folders, courses and notebooks, plus tags.
   - **Notebook:** a movable list of page ids, plus settings.
   - **Page:** a map from stroke id to bytes, plus objects, typed text, recognition results and corrections.
   - Small documents keep loading, sync and `UndoManager` cheap, and time travel gives page history for free.
   - Hide Loro behind `core` APIs so it can be replaced.
4. **One SQLite database per library (WAL mode).**
   - It holds snapshots, appended updates (compacted, with shallow snapshots for old history), the FTS5 trigram index, jobs and the blob index.
   - Blob files are named by their [BLAKE3](https://crates.io/crates/blake3) hash (CC0/Apache-2.0).
   - Keep today's hub sequence numbers, so a device pulls "everything since seq N".
   - Keep data readable through an export to an open archive (JSON per page, PDFs, .tex) and an importer for today's `~/Paigares`.
5. **All logic in Rust.**
   - Port `analysis.js` and `latex.js`.
   - Use one semantic AST, rendered to LaTeX, Typst, the HTML preview and Markdown.
   - Block types: heading, list, math, table, definition/theorem/proof, code, pseudocode, figure, and diagram blocks for flowcharts, UML class diagrams, automata, graphs, trees and function plots.
6. **One ink geometry crate** for both screen (WASM) and PDF, so the two always match. Start from [perfect_freehand 0.1.1](https://crates.io/crates/perfect_freehand) (MIT).

### P1: build next
7. **UI.**
   - Svelte 5 + TypeScript + Vite as a plain single-page app.
   - The ink engine stays framework-free: Canvas2D, a tile cache, and OffscreenCanvas in a worker where available.
   - Design tokens live in one source file and become CSS custom properties; a theme is a token set. Catppuccin comes from [@catppuccin/palette 1.8.0](https://www.npmjs.com/package/@catppuccin/palette) (MIT). Gruvbox, Nord, Rosé Pine and Solarized are possible too; check each licence.
   - **Store pen colours as semantic ids** resolved per theme, so ink written on Latte stays readable on Mocha. PDF export uses a print palette.
   - KaTeX 0.19.1 for the preview, MathLive 0.111.4 for correcting formulas by touch, CodeMirror 6 + loro-codemirror for code (all MIT).
8. **Export.**
   - Handwriting PDF via krilla.
   - LaTeX→PDF via Tectonic on the server and desktop. Pin it to a self-built TeX Live 2024 bundle with only the packages the templates use (amsmath/amsthm, babel-ngerman, booktabs, TikZ + automata, listings, algorithmicx). Pre-cache it in the Docker image and run with `--only-cached`.
   - On Android: `.tex` export, an offline Typst draft PDF, and the typeset PDF from the server when it is reachable.
9. **Recognition as leased jobs.**
   - Jobs are keyed by (region content hash, model id), and results are ordinary synced data.
   - Any node with models can do the work: the server in mode (a); in mode (b) also a laptop, which reads the phone's pages once both have synced.
   - Backend: [llama-cpp-2 0.1.161](https://crates.io/crates/llama-cpp-2) in-process (features `mtmd`, `vulkan`/`opencl`, `android-shared-stdcxx`).
   - In-process is required on Android, where apps cannot run binaries from writable storage (Android 10+ rule, not re-checked). `llama-server` stays fine on desktop and server.
10. **Sync.**
    - Exchange version vectors and Loro updates over HTTPS/WebSocket, following the loro-protocol framing.
    - Blobs go by hash and download lazily on phones.
    - Keep Tailscale, device tokens and pairing; pair phones by QR code via barcode-scanner.
    - Images: the original as a blob, WebP previews via `image` 0.25, GPS EXIF data removed.

### P2: measure first
11. **Android wet-ink overlay:** a Kotlin plugin that puts androidx.ink `InProgressStrokesView` above the WebView while the pen is down. Adopt it only if a high-speed-camera test shows a clear gain; matching its brush to the web renderer is the hard part.
12. **Linux:** measure WebKitGTK. If it is poor, keep the Chromium `--app` mode (with a secret) until Tauri 3's CEF runtime is stable.
13. **Offline web UI:** loro-crdt 1.20 runs the same documents in WASM, so the server's web UI can become an offline app later without changing the data model.

### Avoid
- Storing points as CRDT elements or JSON arrays.
- Unauthenticated localhost APIs.
- pdf-lib (or use the maintained fork @cantoo/pdf-lib 2.11.1 if JS is needed).
- MuPDF (AGPL), tldraw (custom licence), Saber code (GPL-3) and Slint.
- Solid 2.0 for now.
- tantivy, unless FTS5 measurably falls short.
- Tectonic inside the APK in v1.

## Open questions/risks
- **Loro:** a small vendor team; format stability since 1.0 not re-checked here; memory use of large documents and the compaction policy need tests.
- **Pen:** Android WebView `desynchronized` support and WebKitGTK pen events are unchecked; measure on the owner's devices first.
- **Tauri 3/CEF:** still alpha, no release date found, and it adds a Chromium-sized download.
- **Tectonic:** host the bundle yourself; sizes are unmeasured; no LuaLaTeX.
- **Typst:** how faithfully LaTeX math converts.
- **On-device AI on Android:** today's Q8 files are 1.83 GB plus a 0.82 GB projector per model (about 5.3 GB in total, per `/home/user/models`). RAM, heat and Android's foreground-service rules for long jobs need a small Kotlin plugin.
- **Migration:** an importer and tests for existing notebooks.
