# Paigares 1.0 architecture

**Date:** 2026-12-13
**Status:** Draft. The spikes in §16 settle every decision marked "after spike Sx".

**Sources.** Research reports are cited as [research:x] and the critique as [critic]. Files are cited as path:line. I checked versions and licences against crates.io and npm on 2026-12-13, and confirmed by reading source:
- The Tauri/wry Android facts: `tauri-2.13.0/scripts/ipc-protocol.js:19`, `src/ipc/channel.rs:36-38`, and wry `RustWebViewClient.kt`/`RustWebChromeClient.kt`.
- The llama-server flags: `/home/user/tools/llama.cpp/tools/server/README.md:194,235-254,599,2141-2236`.
- The Loro API on the main branch: `crates/loro/src/lib.rs`, and `loro-internal/src/undo.rs:2826`. That these also exist in the 1.20.0 tag is (unverified).

Anything else I could not check is marked (unverified).

**The design in six sentences.**
1. One Rust core (`paigares-core`) holds all data, logic and derived state. It runs inside every Tauri app, inside the home server, and later in a browser worker. The Svelte UI is only a view; it reaches the core through one typed `Backend` interface.
2. Data lives in Loro documents (library, notebook, page, private), stored in SQLite, with files stored under their BLAKE3 hash. Every editing session (an app window or a browser tab) is its own Loro peer. That prevents the 0.3 bug where two windows reused stroke ids, and it keeps undo per session.
3. Ink is the source of truth. A stroke is an immutable binary value. Segmentation is a deterministic Rust kernel. Readings and corrections are synced data keyed by region content, so any machine can read handwriting and switching server modes never moves data.
4. The home server is the same core in "hub" role plus axum. It relays sync over one WebSocket per client, enforces access control, serves the same UI to browsers, and can optionally read handwriting and typeset.
5. Pen input goes through one TypeScript ink engine on top of per-platform input sources (DOM, a GTK helper on Linux, an Android plugin). A Rust ink core compiled to WASM draws the ink, so the screen, the PDF and the model crops share one geometry.
6. Every question that only a measurement can answer is a time-boxed spike with an exit criterion and a fallback (§16).

---

## 1. Overview

```mermaid
flowchart LR
  subgraph DEV["Device: Tauri 2 app (Linux, Windows, macOS, Android)"]
    direction TB
    IN["InputSource<br/>DOM pointer / GTK helper / Android plugin"] --> INK["InkEngine (TS)<br/>live canvas + tile worker<br/>paigares-ink WASM"]
    INK -->|"pen-up: AddStrokes"| SES
    UI["Svelte 5 UI<br/>action registry, KaTeX + SVG preview,<br/>pdf.js worker, CodeMirror (lazy)"] <-->|"Tauri IPC call/events<br/>pg:// GET blobs, thumbs"| SES
    subgraph CORE["paigares-core (device role)"]
      SES["session replicas<br/>one Loro peer per window"] <--> MAIN["main replicas<br/>library / notebook / page / private"]
      MAIN <--> DB[("SQLite WAL + FTS5<br/>BLAKE3 blob store")]
      MAIN --> DER["derive: geom kernel to blocks to AST<br/>search index, thumbnails"]
      DER --> SCH["recognition scheduler"]
      DER --> EXP["export: LaTeX, Typst PDF,<br/>Markdown, Anki, ink PDF"]
    end
    SCH <-->|"HTTP over unix socket"| LS["llama-server child process<br/>only if models installed"]
  end
  subgraph SRV["Home server: Docker, one binary 'paigares serve'"]
    direction TB
    AX["axum: REST /api/v1, WS /sync, WS /rpc,<br/>static UI, /livez /readyz"] --> HUB["paigares-core (hub role)<br/>ACL, rooms, presence, hub_seq,<br/>session replicas for browsers"]
    HUB <--> SDB[("SQLite + FTS5 + blobs")]
    HUB --> HS["recognition scheduler"]
    HS <--> LLM["llm container: llama-server router<br/>CPU or GPU, optional"]
    HUB --> TYP["Typst in-process"]
    HUB -.->|"optional"| TEX["latex container<br/>TeX Live, sandboxed"]
  end
  MAIN <-->|"one WSS: rooms per doc, Loro updates, presence<br/>HTTPS: blobs with Range, resumable upload"| AX
  BR["Browser incl. iPad Safari<br/>same UI build, WsBackend"] <-->|"WSS /rpc + HTTPS"| AX
  TSN["tailscale serve: HTTPS + identity headers"] --- AX
```

**Writing.** Budgets: the app's own share of each input event is p95 ≤ 4 ms. Pen to screen is p50 ≤ 40 ms at 60 Hz and ≤ 25 ms at 120 Hz [research:ink], measured with a camera [critic].
1. The InputSource delivers coalesced samples (plus at most one frame of predicted samples). The InkEngine redraws only the last 32 points on a `desynchronized` live canvas. No IPC and no DOM writes happen while the pen is down.
2. At pen-up, `paigares-ink` (WASM) quantizes and encodes the stroke (§4.3) and gives it a UUIDv7. The tile worker paints it into the cached tiles.
3. `call(AddStrokes)` sends about 0.2–2 KB (base64 on Android, because UI→Rust carries no request body: `ipc-protocol.js:19`). The session replica commits it as one undo step, and the main replica imports it. SQLite group-commits within 50 ms, and other windows get an event.
4. The geom kernel re-segments only the affected band (≤ 5 ms). The UI receives a preview delta. The search index updates after 2 s of quiet.

**Sync.**
5. A local update on a main replica goes to the outbox. Updates are coalesced for 100 ms, or sent at once when a collaborator is in the room. They travel as WSS frames to the server room. The server validates the update on a fork, imports it, persists it, raises `hub_seq` and fans it out. Files travel separately over HTTPS.

**Recognition.**
6. A region becomes ready to read when the pen starts a stroke outside its band, or after 1.5 s idle. The core computes its input hash. If no acceptable reading exists, it queues a job on this machine (routing = device), or leaves the region for the server, which reads the synced strokes (routing = server). The core renders the crop with tiny-skia from the same outline and sends it to llama-server. After cleanup, the reading (text, confidence, alternatives) is written into the page document and syncs.
   - Budget: p50 ≤ 2 s from the moment the region is ready, on an 8-thread CPU server; ≤ 1 s with a GPU. This settles the critic's conflict between the wait time and the 2 s budget.

**Export.**
7. The core assembles an AST from blocks, readings and corrections, then writes LaTeX, Typst, Markdown or Anki. Typst produces the PDF in-process. An optional `latex` container compiles `.tex` on the server. Files go out through the save dialog, the share sheet, or a download.

**Workers.**

| Where | Workers |
|---|---|
| UI | tile worker (OffscreenCanvas), pdf.js worker |
| Core | doc actors (one per open document), derive pool, scheduler, export jobs |
| Server | the same, plus WebSocket rooms |

---

## 2. Stack

| Component | Choice | Version | Licence | Why |
|---|---|---|---|---|
| App shell | Tauri 2 (wry) | 2.13.1 (wry 0.58.2) | MIT/Apache-2.0 | Fixed by the owner. Rust core in-process, small installers, Kotlin plugins on Android [research:stack] |
| UI | Svelte 5 + TypeScript + Vite (+ vite-plugin-svelte) | 5.60.2 · **6.0.3 pinned** · 8.4.2 (7.3.3) | MIT · Apache-2.0 · MIT | Compiled fine-grained reactivity and a tiny runtime. TS stays on 6.0: typescript-eslint 8.75 allows `<6.1`, and svelte-check 4.8 supports TS 7 only from 7.1, which is still a release candidate (checked on npm) |
| Router and state | Own history router; runes in `.svelte.ts` | – | – | Plain single-page app; no SvelteKit or server-side rendering needed |
| Ink engine | Framework-free TS + `paigares-ink` (Rust → WASM) | wasm-bindgen; wasm-pack 0.15.1 | MIT | One pipeline (1€ filter → pressure curve → perfect-freehand outline) for live ink, tiles, PDF, thumbnails and crops [research:ink] |
| Spatial index | Uniform grid inside `paigares-ink` | – | – | O(1) updates for erasing and lasso; no extra dependency |
| CRDT | Loro, pinned `=1.20.0` + loro-protocol | 1.20.0 · 0.3.0 | MIT | Movable tree and list, text, LWW map, shallow snapshots, UndoManager, ephemeral store, `revert_to` [research:sync] |
| Storage | rusqlite, `bundled` (SQLite 3.55.0) · blake3 · zstd | 0.44.0 · 1.8.9 · 0.14.5 | MIT/public domain · CC0/Apache-2.0 · BSD-3 | One transactional file per replica. Blobs addressed by content. zstd only for cold snapshots |
| Search | SQLite FTS5 trigram plus a typo-tolerant vocabulary (port of 0.3 `search.rs`) | built-in | public domain | Substring search, umlaut folding, no second index to keep consistent [research:stack] |
| Serialisation | serde · ciborium (readings) · ts-rs (TS types) | – · 0.2.2 · 12.0.1 | MIT/Apache · Apache-2.0 · MIT | Typed contracts from Rust; tauri-specta is still a release candidate |
| Server | axum (+ ws) · tokio · tower-http | 0.8.9 · 1.54.2 · 0.7.1 | MIT | Same async stack as the core's transports |
| Recognition runtime | llama.cpp `llama-server` as a child process, built from a pinned commit (`e73bdeb`, 2026-12-12) | – | MIT | Isolates crashes and memory. Listens on a unix socket (`--host *.sock`, README:194). Router mode with presets on the server (README:235-240, 2141). llama-cpp-2 0.1.161 is only the Android fallback (S10) |
| Raster | tiny-skia · image · imageproc | 0.12.0 · 0.25.10 · 0.27.0 | BSD-3 · MIT/Apache · MIT | Crops and thumbnails in Rust; four-corner warp for board photos [research:extras] |
| PDF display | pdfjs-dist (UI) · hayro (Rust: thumbnails, server) | 6.5.438 · 0.10.0 | Apache-2.0 · MIT/Apache | pdf.js works in every webview; hayro is pure Rust |
| PDF writing | krilla | 0.8.2 | MIT/Apache-2.0 | Handwriting and submission PDFs; embeds PDF pages as vector XObjects |
| Typesetting | Typst in-process + MiTeX (LaTeX math → Typst) | 0.15.1 · 0.2.4 | Apache-2.0 | Decided after S5. Fallback: Tectonic 0.17.0 (MIT). TeX Live runs only in an optional server container (separate GPL program) |
| Math preview | KaTeX (+ fonts) · MathLive (lazy, touch editing) | 0.19.1 · 0.111.4 | MIT | Pixel-identical in every engine; its accepted LaTeX subset is the canonical reading dialect [research:stem] |
| Code editor | CodeMirror 6 (`@codemirror/view` 6.44.3) + Lezer grammars, lazy-loaded | 6.x | MIT | Typed code boxes; Lezer error nodes mark syntax errors (no tree-sitter WASM) |
| i18n | Paraglide JS (`@inlang/paraglide-js`) | 3.5.1 | MIT | Compiled, typed, tree-shaken message functions for de and en. Rust returns error codes plus parameters, never UI text |
| Icons | Lucide (`lucide-static`) → build-time sprite of about 60 icons | 1.91.0 | ISC | One family, 24 px grid [research:design] |
| Fonts | Inter 4.1 variable, Latin (`@fontsource-variable/inter` 5.3.2) · JetBrains Mono · KaTeX fonts · PDF: Libertinus Serif+Math or STIX Two (S5) | – | OFL-1.1 · OFL-1.1 · MIT · OFL-1.1 | New Computer Modern and Latin Modern use the GUST licence, which is not on the allowed list, so they are not bundled |
| UI helpers | @floating-ui/dom · @leeoniya/ufuzzy | 1.8.0 · 1.0.19 | MIT | Selection toolbar placement; command-palette matching [research:ux] |
| Themes build | `palette` (Rust, in xtask) | 0.7.7 | MIT/Apache | The contrast gate runs in cargo and blocks the build [research:design] |
| Flashcards | `fsrs` (fsrs-rs) | 7.0.0 | BSD-3-Clause | 7.0 no longer depends on burn (dependencies: ndarray, rayon, wide); checked on crates.io |
| QR codes | qrcode (generate) · rqrr (decode, WASM) | 0.15.0 · 0.11.0 | MIT/Apache (+ISC) | **Not** tauri-plugin-barcode-scanner: on Android it pulls `play-services-mlkit-barcode-scanning` (plugins-workspace `android/build.gradle.kts:40`), which is proprietary |
| Tauri plugins | dialog, fs, clipboard-manager, single-instance, deep-link, opener | 2.9.0, 2.8.0, 2.5.0, 2.5.5, 2.6.3, 2.7.3 | MIT/Apache | No shell plugin and no localhost plugin |
| Crashes and tracing | crash-handler + minidumper · tracing + tracing-chrome | 0.8.1 + 0.11.0 · 0.1.44 + 0.7.2 | MIT/Apache · MIT | No cloud service [research:quality] |
| Testing | cargo-nextest, proptest 1.12.0, insta 1.49.0, cargo-fuzz, cargo-mutants, Gungraun 0.20.1, Vitest 5.1.2, Playwright 1.66.0, @wdio/tauri-service 1.5.1, axe-core 4.14.1, cargo-deny | – | MIT/Apache; axe-core MPL-2.0 (tests only, never shipped) | Test pyramid and budgets from [research:quality] |
| Toolchain | Rust pinned in `rust-toolchain.toml` (dev box has 1.97); MSRV 1.92 (Tauri 2.13, Typst 0.15) · Node 22 · pnpm | – | – | – |

**Licence gate.** cargo-deny and an npm licence script allow only MIT, Apache-2.0, BSD-2/3, ISC, Zlib, CC0, Unicode-3.0 and OFL-1.1 (fonts). MPL-2.0 needs a named, unmodified exception. Model weights flagged as trained on non-commercial data are never put in a bundle or a public mirror.

---

## 3. Repository layout and seams

```
paigares/  (new repo, created by the owner)
├─ Cargo.toml · rust-toolchain.toml · deny.toml · package.json · pnpm-workspace.yaml
├─ crates/
│  ├─ ink/        paigares-ink        stroke codec v1, quantize, 1€, pressure curve, outline (perfect-freehand port, MIT notice kept), grid index, hit-test, lasso, exact partial-erase split   [no_std+alloc, libm, wasm]
│  ├─ geom/       paigares-geom       writing size S, bands, lines, tables, shapes/arrows, graph assembly (automaton, flowchart, UML class, tree, plot axes), $P mark symbols, block typing      [libm-only maths, wasm]
│  ├─ model/      paigares-model      Id/Hash types, enums (tools, ink ids, block types, templates), AST, API Command/Query/Event/Error, Capabilities; #[derive(TS)]                            [wasm]
│  ├─ doc/        paigares-doc        typed Loro documents (library, notebook, page, private), schema versions, migrations, validators, anchors                                                [wasm]
│  ├─ store/      paigares-store      Store trait + SQLite impl: docs, updates, blobs, FTS5, derived cache, jobs, device_kv, backup/verify                                                      [native; wasm via sqlite-wasm-rs later]
│  ├─ sync/       paigares-sync       frames (loro-protocol + extensions), sans-IO client and hub state machines, SyncTransport, BlobTransfer, clock offset                                   [native; wasm-ready]
│  ├─ recognize/  paigares-recognize  scheduler, crop renderer, prompts + cleanup, Recognizer trait, llama-server backend, model manifest + downloader                                       [native]
│  ├─ export/     paigares-export     AST assembly, LaTeX/Typst/Markdown/Anki/preview model, diagram SVG + TikZ, ink PDF (krilla), Typesetter + Exporter impls                              [native]
│  ├─ core/       paigares-core       Core facade: doc actors (main + session replicas), commands/queries/events, derive pipeline, routing, roles device|hub                                  [native; `web` feature compiles to wasm32]
│  ├─ server/     paigares-server     `paigares` binary: axum, auth, rooms, RPC for browsers, static UI, admin CLI (serve/user/pair/backup/restore/verify/models/import-v03)
│  ├─ app/        paigares-app        Tauri shell, ≤ 1,000 lines: `call`, `subscribe`, `pg://` GET scheme, plugin wiring
│  ├─ plugin-pen-gtk/   tauri-plugin-paigares-pen      Linux GTK3 pen helper (§10)
│  ├─ plugin-android/   tauri-plugin-paigares-android  Kotlin: S Pen button, gesture exclusion, renderer recovery, share sheet, llama-server spawn
│  ├─ import-v03/ paigares-import-v03 0.3 → 1.0 importer (§15)
│  ├─ testkit/    paigares-testkit    fixtures, synthetic handwriting (Hershey), multi-device simulator, golden harness
│  └─ xtask/      codegen (ts-rs + ApiMap), themes + contrast gate, icon sprite, licence report, model-preset INI
├─ fuzz/          stroke_decode, reading_decode, frame_decode, apply_updates_converge, latex_escape, pdf_import, image_import
├─ packages/
│  ├─ ui/         @paigares/ui        views (Library, Notebook: Ink|Split|TeX, Study, Settings, Pair), components, ActionRegistry, stores
│  ├─ ink/        @paigares/ink       InputSources, live layer, tile worker, gestures, selection; wraps ink-wasm
│  ├─ api/        @paigares/api       generated types + Backend (TauriBackend, WsBackend; WorkerBackend later)
│  ├─ design/     @paigares/design    tokens, generated themes.css/themes.json, sprite, fonts
│  ├─ i18n/       @paigares/i18n      messages/{de,en}.json → Paraglide output; key-parity check
│  └─ preview/    @paigares/preview   KaTeX rendering of the preview model, SVG diagram mount, lazy CodeMirror and MathLive
├─ e2e/           Playwright flows, beauty screenshot matrix + metrics, budgets, latency test page
├─ models/manifest.toml   models + llama-server runtimes (SHA-256, sizes, licences), compiled into recognize
├─ deploy/        Dockerfiles, compose.yaml (profiles ai, latex), tailscale serve config, systemd unit
└─ docs/          adr/, spikes/, runbooks/, ANALYSIS.md (the kernel spec that 0.3 referenced but never wrote)
```

**Dependency rules** (CI checks them with `cargo deny` bans, a crate-graph test and eslint `no-restricted-imports`):
- **Crate order:** `ink` → `model` → `geom` → `doc` → {`store`, `sync`, `recognize`, `export`} → `core` → {`server`, `app`}. Nothing may depend upward.
- **Network code:** only `sync` (transport impls behind features), `recognize` (HTTP backend) and `server`.
- **WASM targets:** `ink`, `geom`, `model` and `doc` build for wasm32 in CI. So does `core --no-default-features --features web`, which guarantees the later offline web app needs no re-architecture.
- **Logic:** `app` and `server` contain no business logic. Every feature is a `Command`/`Query` in `model` with a handler in `core`.
- **UI packages:** `ui` → {`api`, `ink`, `design`, `i18n`, `preview`}. `ink` imports no Svelte. Only `api/tauri.ts` and `ink/input/gtk.ts|android.ts` may import `@tauri-apps/api`.
- **Generated types:** `cargo xtask codegen --check` fails the build when the generated TS differs from the Rust types.

**Seams:**

```rust
// paigares-store
pub trait Store: Send + Sync + 'static {
    fn load(&self, doc: DocId) -> Result<Option<Stored>, StoreError>;                 // snapshot + tail updates
    fn append(&self, doc: DocId, update: &[u8], meta: UpdateMeta) -> Result<Seq, StoreError>; // group commit ≤ 50 ms
    fn compact(&self, doc: DocId, snapshot: &[u8], shallow: bool, through: Seq) -> Result<(), StoreError>;
    fn changed_since(&self, user: UserId, cursor: HubSeq, limit: u32) -> Result<PageOf<DocChange>, StoreError>;
    fn blobs(&self) -> &dyn BlobStore;  fn search(&self) -> &dyn SearchIndex;  fn kv(&self) -> &dyn DeviceKv;
}
pub trait BlobStore: Send + Sync {
    fn put(&self, expect: Option<Hash>, src: &mut dyn Read) -> Result<BlobMeta, StoreError>; // hash verified while streaming
    fn open(&self, h: &Hash) -> Result<Option<Box<dyn ReadSeek>>, StoreError>;
    fn state(&self, h: &Hash) -> BlobState;                                                // Present | Partial(off) | Remote | Missing
}
// paigares-sync: sans-IO machines, transport injected
pub trait SyncTransport: Send {
    async fn connect(&mut self, hello: Hello) -> Result<Welcome, SyncError>;
    async fn send(&mut self, f: Frame) -> Result<(), SyncError>;
    async fn recv(&mut self) -> Result<Frame, SyncError>;
}   // impls: WsTransport (tokio-tungstenite), SimTransport (drop/dup/reorder/delay for proptest)
pub trait BlobTransfer: Send + Sync {
    async fn head(&self, h: Hash) -> Result<Option<u64>, SyncError>;
    async fn get(&self, h: Hash, range: Range<u64>) -> Result<Bytes, SyncError>;
    async fn upload(&self, h: Hash, src: BlobSource, progress: &(dyn Fn(u64) + Sync)) -> Result<(), SyncError>;
}
// paigares-recognize
pub trait Recognizer: Send + Sync {
    fn info(&self) -> RecognizerInfo;              // backend, accel (cpu|vulkan|cuda|metal|opencl), slots, loaded models
    async fn read(&self, job: CropJob, cancel: CancelToken) -> Result<Reading, RecError>;
}   // impls: LlamaServer{endpoint: Unix(path)|Tcp(url), api_key}, Replay (golden tests), InProc (feature, Android fallback)
// paigares-export
pub trait Typesetter: Send + Sync {
    fn id(&self) -> EngineId;                      // Typst | Tectonic | TexContainer
    fn render(&self, doc: &TypesetDoc, opt: &PdfOptions, cancel: CancelToken) -> Result<Vec<u8>, TypesetError>;
}
pub trait Exporter: Send + Sync {
    fn format(&self) -> ExportFormat;              // Tex|TexZip|Typst|Markdown|Anki|StudyPdf|InkPdf|SubmissionPdf|Archive
    fn export(&self, src: &ExportSource<'_>, opt: &ExportOptions, sink: &mut dyn ExportSink) -> Result<ExportReport, ExportError>;
}
// paigares-model
pub struct Capabilities { pub protocol: u16, pub role: Role, pub input: Option<InputCaps>, pub recognition: RecCaps,
                          pub typeset: TypesetCaps, pub web: WebMode, pub limits: Limits, pub features: BTreeSet<Feature> }
pub trait CapabilitySource { fn current(&self) -> Capabilities; fn watch(&self) -> watch::Receiver<Capabilities>; }
```

```ts
// @paigares/ink
export interface InputSource { readonly kind: 'dom' | 'gtk' | 'android'; readonly caps: InputCaps;
  attach(el: HTMLElement, sink: InputSink): () => void }
export interface InputSink { pen(b: PenBatch): void; touch(b: TouchBatch): void; proximity(near: boolean, tool: 'pen' | 'eraser'): void }
export interface PenBatch { phase: 'hover' | 'down' | 'move' | 'up' | 'cancel'; id: number; tool: 'pen' | 'eraser' | 'mouse' | 'touch';
  barrel: boolean; s: Float32Array /* x, y, p, tiltX, tiltY, tMs per sample */; predicted?: Float32Array }
export interface InkEngine { mount(host: HTMLElement, o: EngineOptions): void; setLayout(p: PageLayout[]): void;
  apply(d: PageDelta): void; setTool(t: ToolPreset): void; view(): Viewport;
  on<E extends keyof InkEvents>(e: E, cb: (v: InkEvents[E]) => void): () => void; destroy(): void }
// @paigares/api (Api is generated from the Rust `api!` list)
export interface Backend { call<K extends keyof Api>(k: K, a: Api[K]['req']): Promise<Api[K]['res']>;
  events(t: Topic[], cb: (e: ApiEvent) => void): () => void; blobUrl(h: Hash, v?: 'raw' | 'thumb'): string;
  upload(b: Blob, onProgress?: (n: number) => void): Promise<Hash>; capabilities(): Promise<Capabilities> }
// @paigares/ui: every visible control comes from here (bar, sheets, radial menu, context menu, palette, shortcut list)
export interface Action { id: ActionId; label: MsgKey; icon: IconName; keys?: string; scope: 'page' | 'notebook' | 'device';
  freq: 'minute' | 'sometimes' | 'rare'; requires?: (c: Capabilities) => boolean; when?(ctx: Ctx): boolean; run(ctx: Ctx): void | Promise<void> }
```

---

## 4. Data model

### 4.1 Ids, peers, attribution

| Thing | Scheme | Why |
|---|---|---|
| Doc, stroke, item, card, mark, correction, review, user, device ids | UUIDv7 (48-bit ms + 74 random bits), text form = 26-char Crockford base32, which sorts like ULID | No device numbering, no counters, so no 1,023-device limit (`sync.rs:37`) |
| Content hashes | BLAKE3-256 for blobs. Region input hash = BLAKE3 truncated to 128 bits (§4.5) | One hash family |
| Loro peer ids | Random 64-bit, **one per session replica and per main replica per process start; never persisted or reused** | Loro: "Never reuse peer IDs across concurrent sessions. Do not use user IDs as peer IDs." (loro `skills/loro/references/sync-versioning-and-events.md:44-48`). A restored backup can never reuse a counter |
| Attribution | Each doc has a `peers` map: peer → {user, device, kind, at}, written once per peer. "Who wrote this stroke" = `get_last_editor(key)` → `peers` | No per-stroke author bytes. A browser user on the server is a separate peer |

**The 0.3 bug.** Windows shared `nextId` and `mergePage` let "mine" win (`replica.rs:226-234`, `app.js:372`, `merge.js:46-51`) [research:current]. In 1.0 it cannot happen: each window's session replica has its own peer, stroke ids are random UUIDv7, and the strokes map is keyed by id. "Two windows, one device" and "two browsers, one hub" are the first sync property tests.

### 4.2 Documents (Loro container types and fields)

```
LIBRARY   (one per user; id in users.library; merged into the server's copy on first pairing, §6.10)
  meta     Map   kind:"library" · schema:u32 · owner:UserId · created:ms
  tree     Tree  fractional index on
    node   Map   type:"folder"|"semester"|"notebook"|"shared" · title · color:InkId · pinned · archived · trashed:ms|null
                 semester: start/end "YYYY-MM-DD", label "WiSe 2026/27" · notebook|shared: doc:DocId, owner:UserId
  inbox    Map   ItemId → {kind:"photo"|"file", blob:Hash, t:ms, by, filed:{notebook, section}|null}
  peers    Map
NOTEBOOK  (a course or a plain notebook)
  meta     Map   kind:"notebook" · schema · title · color · lang:"de"|"en"|"de+en" · profile:Subject (thi, algo, logic, arch, os, db,
                 se, net, analysis, linalg, stoch, general) · code_lang · paper:{pattern, format, tone:"theme"|"light"|"dark"}
                 export:{author, table_style, minecraftex:bool} · timetable:[{weekday, start, end, kind, room?}] · term:{start, end}
  structure Tree fractional index on
    section Map  type:"section" · kind:"lecture"|"tutorial"|"sheet"|"plain"|"exam" · number:u16? · title · date? · start:ms? · end:ms?
                 trashed? · sheet?:{due:ms, task:Hash?, group:[{name, student_id}], points:{got?, max?}, submitted:ms?}
    page    Map  type:"page" · page:DocId · trashed:ms?
  tray     Map   ItemId → {kind, blob, t:ms, by, placed:PageId|null}     // arrived during a lecture window, not yet on a page
  cards    Map   CardId → Map{kind:"basic"|"cloze"|"ink", front:str, back:str, anchor?:Anchor, ink?:Hash,
                 source:"definition"|"theorem"|"lasso"|"manual", state:"suggested"|"active"|"suspended", guid:u64, by, at}
  peers    Map
PAGE
  meta     Map   kind:"page" · schema · notebook:DocId (immutable for life) · created
                 paper:{pattern:"grid"|"lined"|"dotted"|"blank", format:"a4"|"letter"|"endless"|"slide", height:f32}
                 bg?:{blob:Hash, page:u32, rot:0|90|180|270, crop?:[f32;4]}
  ink      Map   StrokeId → Bytes (stroke v1, immutable)
  ink_xf   Map   StrokeId → Bytes[25] (v=1, a,b,c,d,e,f f32 LE; absent = identity)       // lasso move/scale
  ink_style Map  StrokeId → Bytes (v, flags: color?|tool?|hidden)                        // recolour, pencil↔pen
  items    Map   ItemId → Map (§4.4)
  readings Map   "<inputHash hex32>/<modelId>" → Bytes (CBOR ReadingV1, §4.5)
  corrections Map "<op>:<anchor stroke id>" → Map{anchor, payload, by, at}                // same op on same block → LWW
  marks    Map   MarkId → {kind:"star"|"question"|"todo", anchor, done:bool, by, at}
  peers    Map
PRIVATE   (one per user; never shared)
  meta     Map   kind:"private" · schema · user
  prefs    Map   appearance:"auto"|"light"|"dark" · theme_light · theme_dark · handedness
                 presets: List<{tool, color:InkId|Custom, width:u16}> (6 stored: 2 shown on phone, 4 elsewhere)
                 gestures:{two_finger_undo, scribble_erase, hold_snap, barrel_erase} · review:{new_per_day, retention}
  reviews  Map   ReviewId → Bytes{card, notebook, t:ms, rating:1..4, took_ms}            // append-only, merges as a union
  positions Map  NotebookId → {page, y, at}  ·  pins Map PinId → {notebook, anchor, at}  ·  peers Map
```

A page belongs to exactly one notebook for its whole life. That makes access control unambiguous. "Move to another notebook" copies the page and trashes the original.

### 4.3 Binary stroke format v1, byte by byte

| Off | Size | Field | Encoding |
|---|---|---|---|
| 0 | 1 | version | `0x01` |
| 1 | 1 | flags | b0 pressure · b1 tilt · b2 per-point time · b3 times measured (0 = imported or estimated) · b4 clock corrected · b5–6 input (0 pen, 1 touch, 2 mouse, 3 synthetic) · b7 = 0 |
| 2 | 1 | tool | 0 fountain · 1 ballpoint · 2 pencil · 3 highlighter |
| 3 | 1 | render profile | version of the smoothing/thinning table (1) |
| 4 | 1 | colour | 0–7 ink ids (ink, blue, red, green, orange, violet, teal, grey) · 16–20 highlighter ids (yellow, green, blue, pink, orange) · 255 = custom, followed by 4 bytes r, g, b, tone |
| 5 | 2 | width | u16 LE, in 0.01 page units (page width = 1000 units, as in 0.3 `ink.js:12`) |
| 7 | var | t0 | uLEB128, ms since the Unix epoch at pen-down (wall clock corrected by the server offset) |
| · | var | dur | uLEB128, ms from pen-down to pen-up; end time = t0 + dur |
| · | var | n | uLEB128, number of points, 1–65,535 (longer input is split while writing) |
| · | var | x0, y0 | zigzag LEB128, in quanta: 1 q = 0.05 units ≈ 0.0105 mm on A4 [research:ink] |
| · | var | p0 | uLEB128, pressure 0–1023 (10-bit), if b0 |
| · | var | tx0, ty0 | zigzag LEB128, degrees −90…90, if b1 |
| · | column | dx[n−1], then dy[n−1] | zigzag LEB128 deltas |
| · | column | dp[n−1] | zigzag LEB128, if b0 |
| · | column | dtx[n−1], dty[n−1] | zigzag LEB128, if b1 |
| · | column | dt[n−1] | uLEB128, in 0.5 ms units, if b2 |

- **Decoder rejects:** a wrong version, reserved bits set, n = 0 or > 65,535, an over-long LEB128, coordinates beyond ±2^24 q, Σdt differing from dur by more than 1 ms, and trailing bytes. A fuzz target covers it.
- **Size:** a header of 20–28 B, then 4–6 B per point (dx and dy 1–2 B each, dp 1 B, dt 1 B). 0.3 JSON needed 19.9 B per point [research:current].
- **What is stored:** raw samples after the device pressure calibration. Smoothing and outline happen at render time under the profile in byte 3, so changing the profile later never alters old strokes.
- **Ready for audio later:** t0, dur and per-point dt are enough for an audio feature; nothing else is needed.

### 4.4 Page items (`items` map; common fields `kind, x, y, w, h` as separate LWW keys so a move and a resize both survive, plus `z` (fractional string), `rot`, `by`, `at`, `locked`)

| kind | Extra fields | Notes |
|---|---|---|
| `photo` / `image` | `blob` (original, ≤ 4096 px long side), `processed?` (Hash), `quad` [8 f32, image px], `filter` none\|whiteboard\|blackboard, `transparent` bool, `w_px`, `h_px`, `taken_at` | Re-encoding strips EXIF and GPS. `processed` is synced so phones never recompute it |
| `text` | `text`: LoroText (Markdown subset plus `$…$`) | Typed text box |
| `code` | `text`: LoroText, `lang` | Typed code (CodeMirror); exported with `listings` |
| `shape` | `geom` line\|arrow\|ellipse\|rect\|roundrect\|diamond\|parallelogram\|polygon, `pts` bytes, `style` {color, width, dash, head none\|open\|triangle\|diamond\|filled}, `src` (original stroke bytes), `src_id` | Hold-to-snap result. "Turn back to ink" restores `src` [research:ink] |
| `template` | `tpl` plot\|truth_table\|matrix\|kmap\|timing\|bitfield\|gantt\|cyk\|turing\|uml_class\|table, `params` Map (inputs, labels, rows, cols, axes ranges) | Drawn as rule-coloured guides; a strong typing hint for the kernel |
| `link` | `target` {page, bbox?} \| {notebook} \| {url (https only)}, `label?` | Lasso → "Link to…" |
| (reserved) `audio` | – | Kind name reserved; unknown kinds render as "made with a newer version" and are never deleted |

### 4.5 Blocks, readings, corrections, marks

- **Blocks are derived, never synced.** `geom` computes them deterministically from (strokes, transforms, styles, items, structural corrections, kernel version):
  - Each block has a type (heading, paragraph, list, math, derivation, env {definition, theorem, lemma, proof, example, remark}, table, code, pseudocode, diagram {automaton, flowchart, uml_class, tree, graph, plot}, sketch, rule, label), member stroke ids, a bbox and a UI key (smallest member id + type).
  - Determinism rules: only the `libm` crate for transcendental functions, integer quanta as input, ids decide ties. A CI golden test runs native and wasm32 on the same fixtures and requires identical output.
- **Region input hash** = BLAKE3("pg-region-v1" ‖ kind u8 ‖ lang u8 ‖ crop-policy u16 ‖ for each member sorted by id: id[16] ‖ xf[25 or 0] ‖ tool u8), truncated to 128 bits. Equal regions on any machine give equal keys, so two devices reading the same line deduplicate automatically.
- **ReadingV1 (CBOR):** `{v, text, conf u8 (mean token probability ×100), tok bytes (confidence per token, for underlines), alts [{text, conf}] ≤3, model, prompt u16, kernel u16, kind, lang, by "server"|"device:<id>", at ms, ms u32}`.
  - Which reading is shown: a user correction beats the reading of the highest-ranked model (rank from the manifest), which beats the newest.
- **Corrections** have the key `<op>:<smallest anchor stroke id>`. Ops:
  - `type{block_type}`, `reading{text}`, `split{at}`, `merge{anchor}`, `lang{code}`;
  - `edge{from, to, head, dash}`, `node{start|accept}`, `ink_only`, `lock`.
  - The anchor is {member ids, bbox, input hash at the time of the correction}. On re-segmentation, a correction re-attaches to the block holding ≥ 50 % of its surviving strokes, or else to the block with ≥ 50 % bbox overlap.
  - A `reading` correction whose hash has changed is **kept and marked "check"** (a quiet dot) instead of being dropped. 0.3 lost these: its 32-bit FNV keys changed whenever any stroke changed (`analysis.js:104-117`) [research:current].
- **Marks** use the same anchor. ★ ? ☐ are set from the lasso menu. Margin symbols drawn by hand become derived marks (via $P). The UI shows only your own marks by default; others' marks are behind a filter.

### 4.6 Organisation data

- **Lecture.** A lecture is a section with `start`/`end`. "Start lecture" fills in the number (last + 1), today's date and `start = now`. `end` is set when the user ends it, or after 20 min of idle.
  - A photo from the phone with corrected time t goes to the `tray` of the lecture whose window contains t (±2 min). If no window is known yet, it goes to the library `inbox` and is filed automatically once the lecture syncs.
- **Exercise sheet.** A section of kind `sheet` (due date, task PDF, group, points). Its children are the solution pages. The submission PDF is built from it (§9).
- **Cards** live in the notebook doc, so co-authors share them. **Review logs** live in the private doc. The FSRS state is recomputed from the logs (fsrs 7.0), so merging is a union and never conflicts [research:extras]. Definition and theorem blocks create `suggested` cards in an inbox; nothing becomes active without a tap.

### 4.7 Members, access control, settings

- **Access control is held only by the server**, in SQLite (§5.1) and never in a CRDT, because any writer could edit a CRDT.
  - Roles per notebook: `owner`, `editor`, `viewer`. Server-wide: `admin`.
  - Page docs inherit their notebook's role through `docs.parent`. The private doc belongs to its user only.

| Setting | Where | Why |
|---|---|---|
| Appearance, light/dark theme, pen presets, gestures on/off, handedness, review limits | private doc `prefs` (synced) | Belongs to the person |
| UI language (system/de/en), where handwriting is read (auto/device/server/off), installed models, pressure calibration per digitizer, finger mode, server URL + token, "keep offline" notebooks, cache caps, UI scale | `device_kv` (local only) | Belongs to the device; tokens are secrets |
| Notebook language, subject profile, code language, paper defaults, export settings, timetable | notebook `meta` (synced, shared) | Belongs to the course |

### 4.8 Every fixed-scope feature mapped to its data

| Feature | Data |
|---|---|
| Pen ink with pressure, tilt, time; fountain/ballpoint/pencil/highlighter | page `ink` (stroke v1). Pencil and highlighter never reach LaTeX (tool byte) |
| Precise eraser, lasso move/scale, recolour, pencil↔pen | Delete key + insert pieces with new ids (time interpolated) · `ink_xf` · `ink_style` |
| Hold-to-snap shapes | `items.shape` keeping `src` |
| Formulas, text, lists, tables, theorem environments | Derived blocks + `readings` + `corrections` |
| Flowcharts, UML class, automata, trees, graphs | Diagram blocks (geometry) + label readings + `corrections.edge/node` |
| Function graphs | `template.plot` + sketch/plot block; an exact `\addplot` when a formula is given (v1.x) |
| Code snippets | Handwritten: code block + `corrections.lang`. Typed: `items.code` |
| Truth tables, matrices, other templates | `items.template` |
| PDF slides | page `meta.bg` + blob |
| Board photo | `items.photo` (quad, filter, processed) + `tray`/`inbox` for routing by time |
| Semester → course → lecture, sheets | library `tree` + notebook `structure` |
| Marks ★ ? ☐, open-questions list | page `marks` (+ derived symbol marks) |
| Outline, glossary, "all definitions in course X" | Derived blocks → `derived` cache + FTS columns |
| Search | `search_src` + FTS5 (§5.3) |
| Flashcards | notebook `cards` + private `reviews` |
| Collaboration | Server ACL + `peers` + ephemeral presence (§6) |
| Page history, trash | Loro history (`checkout`/`revert_to`) + `trashed` fields |
| Themes, presets | Build-time theme data + private `prefs`. Ink colour stored by id |
| Where handwriting is read | `device_kv.recognition_where` + `Hello.routing` |
| Audio later | t0/dur/dt per stroke; item kind `audio` reserved |

### 4.9 Schema versioning and migrations

1. **Additive changes are the default.** New optional fields, item kinds and enum values do not bump `meta.schema`. Readers ignore unknown fields and keep unknown items.
2. **A breaking change bumps `schema`.** Migrations are pure, deterministic and idempotent. They only write values computed from the old state (LWW keys or root containers), so two devices migrating at the same time converge. No list inserts in migrations.
3. **Too-new documents.** A client seeing `schema > SCHEMA_MAX[kind]` opens the doc read-only with "Update Paigares". The server raises `min_client` in `/hello` before it runs a migration.
4. **Binary formats carry their own version** (stroke v1, `ReadingV1.v`, xf v1).
5. **Loro is pinned `=1.20.0`.** An upgrade passes the "doc zoo" test: saved documents from every released version, round-trip, and sync against the previous app version (S3).
6. **SQLite** uses `PRAGMA user_version` and embedded forward migrations. Derived tables (FTS, derived, jobs) are dropped and rebuilt instead of migrated.

---

## 5. Storage

### 5.1 SQLite (one file per replica: device `library.sqlite`, server `paigares.sqlite`)

```sql
PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA auto_vacuum=INCREMENTAL;
CREATE TABLE meta(k TEXT PRIMARY KEY, v BLOB);                          -- schema, instance id, device id
CREATE TABLE docs(id BLOB PRIMARY KEY, kind INT, parent BLOB, owner BLOB, schema INT, snapshot BLOB, snap_seq INT,
  shallow INT, bytes INT, hub_seq INT, state INT /*live|trashed|purged*/, updated INT) WITHOUT ROWID;
CREATE TABLE updates(doc BLOB, seq INT, data BLOB, peer INT, at INT, PRIMARY KEY(doc, seq)) WITHOUT ROWID;
CREATE TABLE sync_state(doc BLOB PRIMARY KEY, server_vv BLOB, held INT, keep_offline INT, last_open INT) WITHOUT ROWID; -- device
CREATE TABLE blobs(hash BLOB PRIMARY KEY, size INT, mime TEXT, state INT, pinned INT, created INT, last_access INT) WITHOUT ROWID;
CREATE TABLE blob_refs(hash BLOB, doc BLOB, PRIMARY KEY(hash, doc)) WITHOUT ROWID;    -- rebuilt from docs; GC + blob ACL
CREATE TABLE transfers(hash BLOB PRIMARY KEY, dir INT, offset INT, upload_id TEXT, tries INT, next_at INT) WITHOUT ROWID;
CREATE TABLE search_src(id INTEGER PRIMARY KEY, notebook BLOB, page BLOB, src INT /*reading|typed|pdf|title|card|photo*/,
  block INT, mark INT, bbox BLOB, lang TEXT, text TEXT);
CREATE VIRTUAL TABLE search_fts USING fts5(text, content='search_src', content_rowid='id',
  tokenize="trigram case_sensitive 0 remove_diacritics 1");
CREATE TABLE vocab(word TEXT PRIMARY KEY, n INT) WITHOUT ROWID;
CREATE TABLE derived(page BLOB, kind INT /*blocks|preview|outline*/, key BLOB, data BLOB, at INT, PRIMARY KEY(page, kind)) WITHOUT ROWID;
CREATE TABLE jobs(input BLOB, model TEXT, page BLOB, kind INT, prio INT, user BLOB, state INT, tries INT, not_before INT,
  started INT, err TEXT, PRIMARY KEY(input, model)) WITHOUT ROWID;      -- rebuildable from docs
CREATE TABLE device_kv(k TEXT PRIMARY KEY, v BLOB);
-- server only
CREATE TABLE users(id BLOB PRIMARY KEY, login TEXT UNIQUE, name TEXT, admin INT, ts_login TEXT UNIQUE, quota INT,
  library BLOB, private BLOB, created INT, disabled INT);
CREATE TABLE devices(id BLOB PRIMARY KEY, user BLOB, name TEXT, platform TEXT, token_hash BLOB UNIQUE, created INT, last_seen INT, revoked INT);
CREATE TABLE sessions(id BLOB PRIMARY KEY, user BLOB, token_hash BLOB UNIQUE, ua TEXT, created INT, expires INT);
CREATE TABLE pair_codes(code_hash BLOB PRIMARY KEY, user BLOB, kind INT, expires INT, tries INT);
CREATE TABLE acl(notebook BLOB, user BLOB, role INT, granted_by BLOB, at INT, grant_seq INT, PRIMARY KEY(notebook, user)) WITHOUT ROWID;
CREATE TABLE idem(key TEXT PRIMARY KEY, user BLOB, response BLOB, expires INT);
CREATE TABLE crashes(id INTEGER PRIMARY KEY, stack_hash BLOB, device BLOB, version TEXT, report BLOB, at INT);
CREATE INDEX docs_hub ON docs(hub_seq); CREATE INDEX jobs_q ON jobs(state, prio, not_before); CREATE INDEX src_page ON search_src(page);
```

- **Durability.** WAL with `synchronous=NORMAL` survives `kill -9`. On app pause, window blur and lecture end, a FULL commit and a checkpoint run. Budget: a changed page is on disk ≤ 50 ms p95 after pen-up, and `kill -9` loses at most the last stroke [research:quality row 9].
- **Single instance.** On desktop the single-instance plugin plus a lock file keep one process per data directory.

### 5.2 Blob store
- **Layout:** `blobs/<b3[0..2] hex>/<b3 hex>`, immutable. Writes go to `blobs/.tmp/<id>` with BLAKE3 computed while streaming, then fsync, then rename.
- **References:** blob rows are pointers; the bytes never live in rows (blob-store skill).
- **Garbage collection:** a blob unreferenced by any doc (`blob_refs`) for 30 days is deleted. Phones keep blobs in a 2 GiB LRU and never evict a pinned blob or one not yet uploaded.
- **Pages:** PDF pages are rasterised on demand (pdf.js in the UI, hayro on the server) and never stored as blobs.

### 5.3 FTS5 (German and English)
- **Index side:** NFKC, then `ß→ss`; the trigram tokenizer folds case and diacritics (`ä→a`).
- **Query side:** the same normalisation, plus OR-expansion of `ae/oe/ue → a/o/u` (0.3's three word forms, `search.rs:100-117`).
- **Short queries:** 1–2 characters fall back to `vocab` prefix matching.
- **Typos:** the query word expands to vocabulary words within banded Damerau-Levenshtein ≤ 1 (≤ 2 for words of 8+ characters), ported from `search.rs:130-164`, then matched with OR.
- **Ranking:** BM25 + title bonus + recency (port of `search.rs:334-366`). Filters on course, block type and mark use `search_src` columns.
- **No stemming:** German stemming is poor, and trigrams already find words inside compounds.
- **Indexed:** chosen readings, typed boxes, PDF text (pdf.js extracts it in the UI and sends it per page), titles and cards. Photo OCR comes in v1.x.

### 5.4 Caches (never backed up; LRU by `last_access`; caps: desktop 1 GiB, phone 256 MiB, server 5 GiB)

| Cache | Key | Where |
|---|---|---|
| Blocks, preview model, outline | page frontiers hash + kernel version | `derived` |
| Thumbnails (240 px wide, lossless WebP, per paper tone) | page frontiers hash + tone | `cache/thumbs/` |
| PDF page rasters | blob hash + page + zoom bucket | `cache/pdf/` (desktop/server); memory only on phones |
| Ink tiles | page + tile + bucket | UI memory only (§11) |
| Recognition | No separate cache: readings are synced data. `jobs` rows prevent queueing a region twice | `jobs` |

### 5.5 Compaction and retention
- **Snapshots:** a doc gets a new snapshot after 500 updates or 1 MiB [research:sync]; then the `updates` rows up to that sequence are deleted.
- **History:** desktop and server keep full history. Phones keep shallow snapshots whose root is 30 days back (`ExportMode::ShallowSnapshot`).
- **Purge:** trash is purged after 30 days by the server, or by a device when there is no server. Then `PRAGMA incremental_vacuum`.

### 5.6 Backup, restore, verify (server CLI; devices offer "Export everything")
- `paigares backup`: `VACUUM INTO` + hard-linked blobs + `manifest.json` (doc ids, hashes, sizes, version). Keeps 7 daily, 4 weekly and 6 monthly copies, nightly at 03:17.
- `paigares restore <dir>`: stop, swap, start. Clients then re-upload anything newer by themselves, because version-vector sync re-seeds a server that is behind.
- `paigares verify`: re-hashes every blob, decodes every doc and runs its validators, runs `fts5 integrity-check`, and finds dangling `blob_refs`. Exits non-zero on any problem.
- **Warnings** in the app and on the server: no backup for 7 days, or no full copy on any second machine.

### 5.7 Sizes (rough estimates)
- **Ink:** 70 points × 5 B + header and map overhead ≈ 0.4 KB per stroke. 400 strokes ≈ 170 KB per page, about 1 MB per lecture, about 110 MB per semester (4 courses × 28 lectures × 6 pages), about 0.7 GB per bachelor plus history.
- **PDFs:** about 1 GB per semester.
- **Sync while writing:** about 1.3 KB/s.
- **Server:** 10 users means a few WebSocket messages per second, so one SQLite node is plenty. Do not shard (data-storage skill).

---

## 6. Sync and collaboration

### 6.1 Consistency
- **CAP choice:** AP. Every replica accepts writes offline, and replicas converge through the CRDT.
- **Per document:** causal delivery (Loro dependencies). Every session reads its own writes, because edits go to its session replica first.
- **LWW order:** by Lamport clock and peer id, never by wall clock. A device whose clock runs fast no longer wins every conflict (`Clock::observe` in 0.3).
- **Strongly consistent, server only:** accounts, tokens, access control, pairing.

### 6.2 Transport and handshake

| Who | Endpoint | Auth |
|---|---|---|
| App core | `wss://<host>/api/v1/sync` | `Authorization: Bearer pgd_<43 base64url chars>` (256-bit device token) |
| Browser | `wss://<host>/api/v1/rpc` (Backend calls + events) | `__Host-pg_s` cookie (HttpOnly, Secure, SameSite=Strict) or Tailscale identity. The upgrade's `Origin` must equal `public_url` |
| Both | `https://<host>/api/v1/*` REST: hello, capabilities, pair, changes, blobs, uploads, models, exports, admin | Same credentials |

**Handshake.** The upgrade is authenticated (close 4401 if the token is revoked). Then:
1. The client sends `Hello{protocol:1, app, platform, main_peer, routing, caps_digest}` within 5 s.
2. The server answers `Welcome{protocol, server, min_client, user, device, hub_seq, now_ms}`.
3. The client sends `Changes{since: cursor}`. The server pages `DocChanged{doc, hub_seq}` in batches of 500 (cursor pagination, filtered by access control).
4. The client sends `Join{room: doc, vv}` for every held doc that changed, and always for the library and private docs.
5. The server answers `Joined{role, updates since vv}`, plus `Want{vv}` so the client sends what the server lacks.

After that, `Update{batch_id, bytes}` frames are acknowledged by `Ack{batch_id}`. Frames are capped at 256 KB, and larger updates are fragmented (loro-protocol [research:sync]). Clock frames `Ping{t0}`/`Pong{t_s}` run every 60 s.

**Error envelope (REST and RPC):** `{error:{code, msg_key, params, request_id, retryable}}`.
- `429` responses carry `Retry-After`.
- Admin POSTs need an `Idempotency-Key` (24 h).
- Blob PUTs are idempotent by hash.

### 6.3 Rooms and permission enforcement
- **One room per doc.** Join requires the `read` role. `Update` requires `write`: a viewer gets `Error{forbidden}` and the update is dropped. Private docs are owner-only.
- **Validate on fork.** The server imports each batch into `doc.fork()`, then runs `doc::validate` before importing into the main replica. Checks:
  - size caps;
  - `meta.kind` and `meta.notebook` immutable;
  - schema not decreased;
  - every new `ink` value decodes;
  - items ≤ 500 per page, text ≤ 64 KB per box, page doc ≤ 16 MiB.

  A rejected batch gets `Error{rejected, reason}`; the client marks the doc "sync blocked" with diagnostics and keeps working locally.
- **Rate limits:** 50 updates/s (burst 200) and 1 MiB/s per connection; `SlowDown` frames.
- **Blob access:** a user may read a blob only if some doc readable by that user references it, so guessing a hash reads nothing. Uploading needs `write` on any doc. Unreferenced uploads expire after 30 days.

### 6.4 Partial replicas (phones, tablets, browsers)
- **What a device holds:** desktops hold everything. Phones hold the library, the private doc, pinned notebooks, notebooks used in the last 14 days, and opened pages. Each notebook has a "keep offline" switch.
- **Opening:** a page not held is fetched as a shallow snapshot on open.
- **Eviction:** a doc is evicted only when it is fully acknowledged (`server_vv` ≥ local).
- **Search:** a phone searches locally and, when online, also on the server; the results are merged.

### 6.5 Blob transfer
- **Download:** `GET/HEAD /api/v1/blobs/{b3}` with `Range` (pdf.js loads ranges).
- **Upload:** a single `PUT` up to 4 MiB. Above that: `POST /uploads {hash, size}` → `{id, offset}`, then `PATCH /uploads/{id}` in 4 MiB chunks with `Upload-Offset` and `X-Chunk-B3` (verified per chunk), then the final BLAKE3 check commits it. `HEAD` resumes after a break.
- **From the UI to the core:** chunked `UploadChunk` calls of 256 KB, because Android IPC carries no body. The UI first downscales photos to ≤ 4096 px (JPEG q0.9).

### 6.6 Presence
- Loro ephemeral store per room, relayed by the server and never persisted: `{user, session, page, viewport, color, state: viewing|writing|typing(item)}`. TTL 30 s, heartbeat 10 s.
- The UI shows initials at the page edge, viewport frames in the page overview and "Anna is typing" on a text box.
- Streaming another person's half-written stroke is v1.x; the presence channel needs no change for it.

### 6.7 Offline queue, compaction, clock
- **Offline queue:** pending changes are the difference between the local and the acknowledged version vector, so the queue cannot drift. File uploads queue in `transfers` with exponential backoff (0.5 s × 2^n, capped at 60 s, full jitter).
- **Compaction:** as in §5.5. The server keeps full history, so any client version vector can be served.
- **Clock offset:** offset = t_s − (t_c0 + t_c1)/2, taken as the median of the last 5 samples, keeping only samples with RTT < 500 ms.
  - The wall clock is used only for t0, photo times, lecture windows and display.
  - An offset over 2 min raises a diagnostics warning.
  - Before the first sync, flag b4 is 0 and lecture matching widens to ±10 min.

### 6.8 Two people on one page

| A does | B does at the same time | After sync (both see the same; no dialog) |
|---|---|---|
| Draws strokes | Draws strokes | Both kept (different ids). The other person's strokes appear within p95 ≤ 2 s on a direct link, ≤ 5 s through a relay [research:quality row 11] |
| Erases stroke s | Lasso-moves s | s is deleted; the move's transform for a missing stroke is ignored and cleaned up |
| Partially erases s into s1, s2 | Erases s | s is gone; s1 and s2 stay (new strokes), visible and undoable |
| Moves s (T1) | Moves s (T2) | `ink_xf[s]` LWW: one transform wins |
| Recolours s | Moves s | Both apply (separate maps) |
| Types in a text box | Types in the same box | Character merge (LoroText). Live typing in a box another person is editing goes through a small OT session between UI and session replica (one edit in flight, base revision) |
| Moves an item | Resizes it | x/y and w/h are separate keys, so both survive |
| Trashes the page | Writes on it | The page stays in trash with B's ink inside. B sees a quiet "Moved to trash by A · Restore" |
| Reorders pages | Reorders pages | Tree moves merge with no duplicates; order by fractional index |
| Corrects block → formula | Corrects block → code | Same key `type:<anchor>`: LWW picks one deterministically |
| Server writes a reading | User corrects it | The correction wins when shown |

Undo (Loro UndoManager per session replica, 200 steps per page) only ever undoes your own actions. Per-session replicas exist for exactly this; Loro: "UndoManager is local to one peer".

### 6.9 Failure modes and recovery

| Failure | Behaviour |
|---|---|
| WebSocket drops or server restarts | Reconnect with jittered backoff; rejoin rooms with version vectors; nothing is lost |
| Update rejected | Doc marked "sync blocked"; local edits continue; diagnostics show the reason; fixed by an app update |
| Shallow phone replica cannot import updates based on trimmed history | Drop the replica, refetch a fresh shallow snapshot, replay the local session's pending updates |
| Corrupt local doc (decode failure) | Quarantine the row, refetch from the server, keep the bytes in `crashes/` |
| Server restored from an older backup | Clients send everything the server lacks (version-vector sync). Random peers mean no counter is ever reused |
| Server disk full | `507` / `Error{storage_full}`; devices keep everything locally; status chip "Not synced" |
| Token revoked | 401 → "This device was removed. Pair again"; local data stays |
| Clock wrong | Merge is unaffected; only lecture matching and display shift; warning |
| Recognition backend down | Circuit breaker opens (5 failures in 60 s → 30 s open, half-open probe); regions wait; chip only when the queue is non-empty |

### 6.10 Accounts, roles, pairing
- **First start:** the server prints a one-time admin setup code to its log. The admin creates users (CLI `paigares user add`, or Settings → People) or invite codes.
- **Pairing a device:** Settings → Devices → "Add device" shows a QR code `paigares://pair?s=<url>&c=<code>&fp=<sha256 of the TLS key, for LAN-only setups>` plus the 8-character code. It takes at most 4 steps [research:ux].
  - Codes: 40 bits from the OS CSPRNG (fixes the bias in 0.3, `sync_api.rs:90-96`), 10 min TTL, single use, 5 tries per code, 20 failures per IP per hour. There is no global "void all codes", which was a denial-of-service in 0.3.
  - The QR is scanned with getUserMedia + rqrr. wry grants CAMERA (`RustWebChromeClient.kt:104-110`).
- **Browsers:** Tailscale identity headers only on the unix-socket listener behind `tailscale serve` (`ts_login` links to a user). Otherwise a pairing code gives a 30-day session cookie. No passkeys and no end-to-end encryption in v1 [critic].
- **Offline first, server later:** on first pairing, if the server has no library for the user, the device's library id is registered with compare-and-set. If it has one, the device copies its tree entries into the server's library (notebook docs keep their ids) and drops the local library doc. The private doc works the same way.
- **Sharing:** the owner grants editor or viewer to another user on the same server. The notebook then appears under "Shared with me", and the recipient can pin it into their own tree with a `shared` node.

---

## 7. Server modes and configuration

```toml
# /data/paigares.toml; every key can be overridden by PAIGARES_<SECTION>_<KEY>
[server]
listen = "unix:/run/paigares/paigares.sock"   # or "127.0.0.1:8795"; never 0.0.0.0 without explicit opt-in
public_url = "https://paigares.<tailnet>.ts.net"
data_dir = "/data"
trust_tailscale_headers = true                # honoured only on a unix: listener
[web]
mode = "edit"                                 # off | view | edit
[recognition]
mode = "off"                                  # off = mode (b) "server only syncs"; on = mode (a)
backends = ["unix:/run/llm/llm.sock"]         # tried in order; or "http://gpu-box:8080" with api_key_file
api_key_file = "/run/secrets/llm_key"
models = "standard"                           # manifest tier: small | standard | custom list of ids
accept_device_pages = true                    # read pages of devices set to "Home server"
grace_s = 120                                 # wait before filling gaps left by devices that read themselves
slots = "auto"                                # 1 on CPU, 2-4 on GPU
threads = "auto"                              # physical cores - 1
idle_unload_s = 600                           # llama-server --sleep-idle-seconds
max_queue = 5000 ; job_timeout_s = 30 ; memory_margin_mb = 1024
[typeset]
engine = "typst"                              # set by S5
[latex]
mode = "auto"                                 # off | auto (use the container if reachable) | required
url = "unix:/run/latex/latexd.sock" ; timeout_s = 60 ; max_concurrent = 1
[storage]
quota_gb_per_user = 20 ; trash_days = 30 ; blob_gc_days = 30
[backup]
dir = "/backup" ; at = "03:17" ; keep = "7d,4w,6m"
[limits]
ws_frame = 262144 ; update_batch = 4194304 ; blob_max = 536870912 ; pdf_pages_max = 2000 ; ws_per_user = 20
```

**Capabilities.** `GET /api/v1/hello` (no auth) returns `{server:"paigares", version, protocol:1, min_client, instance, name, auth:["token","pairing","tailscale"], time}`. `GET /api/v1/capabilities` (authenticated; also pushed in `Welcome` when its digest changes):

```json
{ "protocol": 1, "user": {"id": "01JF…", "name": "Anna", "admin": true},
  "web": {"mode": "edit"},
  "recognition": {"mode": "on", "accepts_device_pages": true, "kernel": 3,
    "models": [{"id": "qwen3.5-2b-q8", "role": "reader", "rank": 90},
               {"id": "uni-mumer-qwen3vl-2b-q8", "role": "math", "rank": 95, "nc_trained": true}],
    "backend": {"kind": "llama-server", "accel": "vulkan", "slots": 2},
    "queue": {"depth": 12, "oldest_s": 8, "eta_s": 30}},
  "typeset": {"engines": ["typst"], "latex": {"available": true, "engines": ["pdflatex", "lualatex"]}},
  "storage": {"quota_bytes": 21474836480, "used_bytes": 1830000000},
  "limits": {"ws_frame": 262144, "update_batch": 4194304, "blob_max": 536870912, "upload_chunk": 4194304},
  "models_mirror": true, "features": ["sharing", "presence", "history", "search", "backup"] }
```

**Device setting "Read handwriting: Automatic · This device · Home server · Off".** Automatic resolves in this order:
1. **This device**, if a reader model is installed and the device is a desktop or laptop, or a tablet that is charging.
2. **Home server**, if a paired server is reachable with `recognition.mode=on`. Phones default here [critic].
3. **Wait for another device**, if a desktop has announced "help read other devices' pages" (mode (b)).
4. **Paused.** Regions wait; a chip appears only when the queue is non-empty.

The effective setting travels in `Hello.routing`, per session.

**How jobs route.**
- A device set to *This device* reads its own regions and skips regions that already have a reading from a model of equal or higher rank.
- The server reads, at P1, every region on pages edited in the last 10 min by sessions with routing = server, and browser sessions count as routing = server. It reads at P0 pages someone is looking at. After `grace_s` it reads at P2 any remaining gaps.
- Duplicate work is bounded, and its results deduplicate by key.

| Web UI | `recognition=on` (mode a) | `recognition=off` (mode b) |
|---|---|---|
| `web=edit` | Full editor in the browser, including iPad. New blocks are read by the server | Full editor; new blocks wait for a device that reads (status per paragraph) |
| `web=view` | Read, search, export; no writing tools (the action registry hides `scope: page` writes) | Same |
| `web=off` | Only `/api/v1` for apps | Same |

**Deployment** (`deploy/compose.yaml`; versions pinned by digest; no automatic updater; the app shows "new version available"):
- **Base `paigares`:** amd64 + arm64, non-root uid 10001, `/data` volume, healthcheck `/livez`.
- **Profile `ai` → `llm`:** the official llama.cpp server image at a pinned digest, in router mode (`--models-dir`, `--models-preset /models/presets.ini` generated by `paigares models presets`, `--models-max 2`, `--sleep-idle-seconds 600`, `--api-key-file`). It runs on an internal network with no egress and a read-only models volume. It can also run on a separate GPU box in the tailnet.
- **Profile `latex` → `latexd`:** our TeX Live 2026 image (scheme-medium plus the package list from §9) with a small sandboxed compile daemon.
- **`tailscale` sidecar:** `TS_SERVE_CONFIG` proxies HTTPS to the unix socket.

---

## 8. Recognition pipeline

1. **Segmentation and typing** (`geom`, native in the core). Thresholds scale with S, the writing size (median glyph height); bands are cut at blank gaps and cached per band (`analysis.js:133-141, 522-563`). Steps:
   - lines, then tables (union-find over rules);
   - shapes (rectangles drawn as 4 strokes are merged *before* table detection, fixing 0.3);
   - graphs, then diagram typing by subject profile and templates.
   - Formula or not is decided from the strokes: fraction bars, raised and lowered parts, symbol density. Formulas go straight to the math reader instead of being read twice [research:recognition].
2. **Crops** (port of `raster.js:7-39`), black on white with the same outline as the screen:
   - text: line height / 2.6 → x-height about 32–40 px, ≤ 1.5 MP;
   - math: glyphs about 80 px, 65,536–262,144 px² (64–256 image tokens);
   - labels: 64 tokens. Never 1024 tokens for handwriting (7.4× slower, measured) [research:recognition].
3. **Read.** System prompt rules first, for prefix caching (`recognize.rs:22-57`); Uni-MuMER's verbatim training prompt with the image first (`recognize.rs:58-59`).
   - `n_probs: 5` gives confidence and alternatives (README:599).
   - Non-thinking mode, `stream: true` (dropping the connection cancels the job).
   - Plain output for lines; JSON schema only for diagram second opinions.
   - Code: indentation comes from clustering line starts; the language comes from the notebook default, an allowed-values field and keyword voting.
4. **Clean up** (port of `cleanup.rs:88-470` without the `py_*` helpers). Keep only what KaTeX accepts; a formula KaTeX rejects gets a solid marker and goes into the review queue.
5. **Write** `ReadingV1` into `readings`. It syncs, and the preview updates with no polling.

**Model roster** (manifest entries pinned to the Hugging Face revision + SHA-256 + size + licence; licence policy from [critic]):

| Model | Role | GGUF size | Licence and data | Shipped how |
|---|---|---|---|---|
| Qwen3.5-2B, non-thinking | Reader (lines, cells, labels, code) | Q8_0 2.01 GB or Q4_K_M 1.28 GB, + mmproj 0.67 GB | Apache-2.0 | Default for server and 16 GB desktops **if it passes S6** |
| Qwen3-VL-2B-Instruct | Baseline reader (0.3) | Q8_0 1.83 + 0.82 GB | Apache-2.0 | Fallback if Qwen3.5 fails the gate |
| Qwen3.5-0.8B | Small reader | Q4_K_M 0.53 + 0.21 GB | Apache-2.0 | 8 GB laptops, tablets; phones opt-in after S7 |
| Uni-MuMER-Qwen3-VL-2B | Formula specialist (CROHME14 83.3 %, MathWriting 50.7 %) | Q8 1.83 + 0.82 / Q4_K_M 1.11 + 0.45 GB | Card says Apache-2.0, but trained on MathWriting (CC BY-NC-SA 4.0) and HME100K (licence unverified) [critic] | **Opt-in download straight from Hugging Face behind a licence notice; never bundled, never mirrored publicly.** The home-server mirror serves it to its own users only if the admin enables that |
| PaddleOCR-VL-1.5 · MiniCPM-V 4.6 | Candidates: permissive formula/slide reader; phone reader | 0.9B · Q4_K_M 0.53 + 1.11 GB | Apache-2.0 | Evaluated in S6/S7 |

Excluded: HunyuanOCR (its licence excludes the EU), LFM3-VL (not permissive), DeTikZify (8B, no weight licence) [research:recognition].

**One scheduler per machine** (task-scheduling skill applied):

| Knob | Value |
|---|---|
| Queues | P0 visible pages (presence), P1 pages edited in the last 10 min, P2 imports and gaps, P3 re-reads after a model upgrade (idle only). +1 level per 10 min waiting; round-robin across users within a level |
| Concurrency | CPU: **1 job across all models**. GPU: `slots` (2–4) [critic, research:quality §6] |
| Contention | llama-server at nice 10 (Windows: BELOW_NORMAL); threads = physical cores − 1. No new job starts while the pen is down + 300 ms |
| Idempotency | Job key = (input hash, model). A changed region cancels a pending job; a running obsolete job is cancelled by dropping its stream |
| Timeouts and token caps | line 20 s / 96 tokens · math 20 s / 128 · label 10 s / 24 · code 30 s / 256. Timeout = max(table, 3 × measured p99) |
| Retries | 2, with backoff and jitter; then `failed`, shown as "Couldn't read · Retry". Poison crops never loop |
| Monitoring | Age of the oldest ready job, depth per priority, failure rate (observability skill) |

**Model download.** A resumable HTTP Range download into `models/<id>/.part` with SHA-256 computed while streaming, then rename. The source is the home-server mirror if present, else Hugging Face at the pinned revision. llama-server runtimes (CPU, Vulkan, Metal, OpenCL builds of the pinned commit, built in CI and attached to releases by the owner) are in the same compiled-in manifest, so desktop installers stay small and runtime hashes are pinned.

**Golden set and accuracy gates** [research:recognition]:
- **Owner's set:** ≥ 500 German/English lines, 300 formulas, 60 diagrams, 40 code snippets and 20 tables from ≥ 5 writers, stored as stroke JSON plus gold LaTeX and replayed through the real pipeline.
- **Public sets:** CROHME, DIDI, FA and fhswf are rendered with our own renderer. MathWriting is used for private evaluation only, never committed.
- **Gates:** a model or prompt change merges only if CER rises ≤ 0.5 points, formula exact match falls ≤ 1 point, node/edge F1 falls ≤ 1 point, and p95 latency does not regress by more than 10 % (nightly on the home server).

---

## 9. Typesetting and export

- **One structure.** `export::assemble(blocks, readings, corrections, items) → model::ast::Doc` feeds:
  - the `PreviewModel` (text segments, math as LaTeX for KaTeX, tables, code, diagram SVG plus HTML labels, status per block);
  - the LaTeX, Typst, Markdown and Anki writers.

  The preview therefore always equals the export (the principle of `latex.js:140-171`). The preview never waits for TeX.
- **Diagrams:** every diagram is graph JSON with three renderers: own SVG (screen and PDF; theme colour roles as CSS variables), TikZ (`automata`, `positioning`, `arrows.meta`, `shapes.geometric`, `shapes.multipart`, `forest`, `pgfplots`) and Mermaid (Markdown). No CeTZ (LGPL-3.0) [research:stem].
- **LaTeX export is first-class.**
  - It compiles unchanged on Overleaf with pdfLaTeX and LuaLaTeX: no `fontspec`, `listings` not `minted`, `algpseudocode`, packages only when used. CI compiles every golden `.tex` with both engines.
  - The escaper is fuzzed (`\write18`, `\input`, catcodes, unbalanced braces).
  - The MinecrafTeX preamble survives only as an export option and in the latex container.

**PDF engine: spike S5 (5 days).**
- **Typst becomes the default study-PDF engine on all platforms** (apps including Android, the server, the web) if all of these hold:
  1. ≥ 99.0 % of golden and CROHME formulas convert LaTeX → Typst (MiTeX or our converter) and compile; ≥ 98 % match KaTeX visually on 200 samples checked by hand.
  2. A 30-page notebook renders in ≤ 3 s on desktop and ≤ 8 s on the 4 GB phone; one changed page re-renders in ≤ 500 ms.
  3. Binary growth is ≤ 15 MB on desktop and ≤ 12 MB on Android, fonts included.
  4. The PDF fonts are on the allowed licence list.
  5. Theorem environments, booktabs-style tables, highlighted code and embedded diagram SVG all work.
- **Fallback:** Tectonic 0.17 (XeTeX, pinned TL2024 bundle, `--only-cached`) on desktop and server for the study PDF. Android then gets the study PDF from the server, or a draft PDF in which formulas Typst rejects become SVG via MathJax-SVG in the UI.
- **TeX Live** is never in the apps.

**TeX sandbox (the `latexd` container):**
- Only `.tex` generated by the server's own exporter, never user preambles.
- `-no-shell-escape`, `shell_escape=f`, `openin_any=p`, `openout_any=p`.
- Non-root, read-only root fs, tmpfs work dir, no network, 1 CPU, 1 GiB, 64 pids, 60 s timeout with process-group kill (port of `export.rs:164-205`), queue of 1.

| Export | Engine | Notes |
|---|---|---|
| Study PDF | Typst (S5) | Typeset only, or ink side by side; print palette; A4 / Letter / phone width; tagged PDF |
| `.tex` / Overleaf zip | `export::latex` | Sketches as PDF figures; images included |
| Handwriting PDF | krilla | Vector ink; PDF backgrounds as XObjects; image and ink-only fallbacks from `inkpdf.js:16-52, 303-394`; endless pages cut into A4 slices |
| Submission PDF | Typst or krilla | Sheet header (sheet number, group names, student ids, points); typeset or handwritten |
| Markdown | `export::md` | Obsidian style: front matter, `$…$` following Pandoc rules, Mermaid, SVG sketches, callouts |
| Anki `.apkg` | Own writer (zip + SQLite collection via rusqlite) | Basic + Cloze; GUID = hash(notebook, card); `\(…\)`; `}}` escaped. genanki-rs had its last release in 2023, so it is not used |
| Typst `.typ` · archive ZIP | – | Archive = readable JSON per page (strokes as arrays) + blobs + PDFs. This replaces 0.3's readable files |
| Copy formula | – | LaTeX inline/display/raw or Typst; format remembered. On Android, images go through the share sheet (clipboard is text only) |

---

## 10. Input layer

| Platform | Pen source | Low-latency path | Notes |
|---|---|---|---|
| Windows (WebView2) | DOM pointer events: pressure, tilt, eraser `buttons&32`, barrel `&2` | Delegated Ink Trail *or* `desynchronized` + prediction, never both; chosen per device in S2 [research:ink, critic] | `pointerrawupdate` where available |
| Android (System WebView) | DOM pointer events + plugin | `desynchronized` + `getPredictedEvents` | Plugin below |
| Linux (WebKitGTK 4.1, GTK3) | **GTK helper** (WebKitGTK drops pen type, pressure and eraser; checked in source by [critic]); touch still comes through the DOM | Own linear predictor | S1 |
| macOS (WKWebView) | Mouse and trackpad only in v1; later an `NSEvent` local-monitor helper for Wacom | – | Lowest priority |
| Browsers (iPad Safari) | DOM pointer events (pressure, coalesced/predicted since 18.2) | – | S11 |

**Linux helper** (`tauri-plugin-paigares-pen`):
- `with_webview` → `webkit2gtk::WebView`; connect `motion`/`button`/`proximity` and return `Propagation::Proceed`.
- `gdk_window_set_event_compression(FALSE)` so GTK does not merge samples.
- Read `GDK_AXIS_PRESSURE`, `XTILT`/`YTILT` and the source (`Pen` or `Eraser`).
- Stream batches every ≤ 8 ms through a Tauri `Channel` with (GDK ms time, CLOCK_MONOTONIC µs). JS maps that to `performance.now()` by a ping offset.
- The WebView zoom stays at 1 (our canvas zooms), so GTK logical px = CSS px. JS ignores DOM mouse events while the helper reports the pen nearby.

**Android plugin** (`tauri-plugin-paigares-android`):
1. **S Pen button.** It reaches the WebView as `kLeft` [critic], so 0.3's side-button erase never fired on Android. The plugin rewrites the tool type to `TOOL_TYPE_ERASER` while `BUTTON_STYLUS_PRIMARY` is held, which Chromium then reports as eraser (`buttons&32`).
2. **Edge swipes.** `setSystemGestureExclusionRects` follows the pen: ±100 dp vertically on each edge while a pen tool is active (Android 10+; 200 dp cap per edge, unverified on Samsung).
3. **Renderer crash recovery.** wry's `RustWebViewClient` overrides only `shouldInterceptRequest`, `shouldOverrideUrlLoading`, `onPageStarted`, `doUpdateVisitedHistory`, `onPageFinished` and `onReceivedError` (`RustWebViewClient.kt:47-138`). The plugin wraps `webView.webViewClient` (API 26) with a client that forwards those calls and adds `onRenderProcessGone → true`, then rebuilds the WebView. The core lives in the main process and keeps every acknowledged stroke; the UI restores page and scroll from `positions`. Tested with `chrome://crash` (S9).
4. **Share sheet and file picks.** `content://` URIs are read in Kotlin and streamed to the core.
5. **Spawning llama-server** from `nativeLibraryDir` (S10).

**Finger-only mode and palm rejection** [research:ink, research:ux]:
- **Pen seen:** once a device has reported a pen, fingers never draw. Fingers pan (one finger), pinch-zoom (0.25–6×), undo with a two-finger tap and redo with a three-finger tap (< 250 ms, < 10 px).
- **Ignored touches:** while the pen hovers or touches and for 500 ms after, contacts larger than 35 CSS px, and `pointercancel` (treated as abort).
- **No pen yet:** a writing tool lets one finger write and two fingers pan. The first pen contact switches to pen mode with a one-line notice and Undo. Phones start with the Hand tool, because phones mainly read.
- **Gestures:** every gesture has a visible button and can be switched off.
- **Scribble-erase** works only over existing ink and shows Undo.
- **Hold-to-snap:** after ≥ 10 mm of ink, the pen moving < 1 mm for 500 ms. Fitting is `geom::shapes` in WASM; there is a ghost preview and one-tap undo.

---

## 11. Rendering

- **Live layer:** a small `desynchronized` canvas. Each event redraws only the last ≤ 32 points plus prediction capped at 3 mm, in a dirty rectangle, from a preallocated `Float32Array` ring buffer. That fixes 0.3's quadratic redraw and the stroke that changed look mid-stroke (`sheet.js:590-630`, `ink.js:130-140`). The pen-up outline equals the live outline (same profile).
- **Finished ink:** 512×512 device-px tiles drawn by a worker into OffscreenCanvas with `Path2D` from `paigares-ink` outlines (a WASM instance per worker), handed over as `ImageBitmap`. Pan and zoom are CSS transforms of the tile layer; tiles re-render after 150 ms of quiet.
  - Zoom buckets in √2 steps.
  - LOD: strokes < 0.5 device px are skipped; < 2 px become simplified polylines (RDP, ε 0.25 px).
  - Fallback: main-thread rendering in idle slices (≤ 8 ms) where OffscreenCanvas in workers is missing (capability flag).
- **Memory caps by bytes, not count:** tiles 48 MiB on desktop and 24 MiB on phones (0.3 used about 115 MB [research:ink]). The 4 GB-phone budget is app + renderer ≤ 350 MB while editing [research:quality row 8].
- **Paper and chrome:** paper patterns (grid 31.25, lined 50, dotted 31.25 units, from `ink.js:42`) are drawn per tile in the worker and by Rust for thumbnails and PDF. Page shadows are CSS, never `shadowBlur`. Highlighter goes under the ink: `multiply` on light paper, opaque tints on dark paper [research:design].
- **PDF pages:** pdf.js renders a page per zoom bucket in idle slices, never while the pen is down. The result is cached as an ImageBitmap (and on disk on desktop).
- **Thumbnails:** rendered by the core (tiny-skia + hayro), 240 px lossless WebP, after 10 s of quiet. The server makes them in both modes.
- **No idle loop:** no rAF or timer wake-ups while idle (energy budget row 12).

---

## 12. Security

| Threat | Mitigation |
|---|---|
| Other local apps or users reach the notes through a local port (0.3: `app.rs:380-418` trusted any loopback peer with Host localhost) | **No HTTP server inside the apps.** Tauri IPC only. `pg://` is GET-only and served only to the app's own webview. Data dir 0700 / Android app-private |
| Script injection via readings, PDF text, Markdown or SVG labels | Strict CSP (below). Text through `textContent`. KaTeX `trust:false, maxExpand:1000, maxSize:20`. Own SVG builder escapes. Own Markdown renderer without raw HTML. Trusted Types on Chromium |
| A compromised UI abuses the core | Tauri capabilities: only `call`/`subscribe`, plus `dialog`, `fs` (only paths returned by this session's dialog), `clipboard-manager` (write text), `opener` (https only), `single-instance`, `deep-link`. No shell, no remote origins. Every command validates sizes |
| Network attacker on campus Wi-Fi | Tailscale/WireGuard; HTTPS via `tailscale serve`; plain HTTP only inside WireGuard; QR includes the key fingerprint for LAN-only setups |
| Spoofed identity headers | Trusted only on the unix-socket listener fed by `tailscale serve`, which strips identity headers sent by clients; Funnel traffic carries no identity [critic]. Never trusted on TCP. Never Host- or peer-IP-based trust (0.3 bug) |
| Stolen device or token | 256-bit tokens, SHA-256 at rest, per-device revocation, last-seen, silent rotation every 90 days. Desktop keychain (`keyring` 4.2.0); Android keystore-wrapped |
| Pairing brute force or denial of service | 40-bit codes, 10 min, single use, 5 tries per code, 20 failures per IP per hour |
| CSRF / cross-site WebSocket hijacking | `__Host-` cookie, SameSite=Strict, Origin check on every non-GET request and every WS upgrade, no CORS |
| Malicious editor or bad update | Server-held access control; viewers cannot write; validation on a fork; rate limits; full history and restore; owner revokes |
| Malicious PDF or image | pdf.js in the webview sandbox (`isEvalSupported:false`, no scripting); hayro (no `unsafe`) on the server; image decode ≤ 64 MP / 512 MiB; ≤ 2,000 pages, ≤ 512 MiB; timeouts |
| TeX injection | latexd sandbox (§9); only generated `.tex`; fuzzed escaper |
| Malicious model or runtime file | SHA-256 pinned in the compiled-in manifest; Hugging Face revision pinned; llama-server as a separate low-priority process; on the server its own container (no egress, read-only models) |
| Supply chain | Lockfiles; cargo-deny (licences, advisories, sources); `npm audit`; GitHub Actions pinned by SHA; release artefacts hashed |
| Several users on one server | Access control per notebook, quotas, rate limits. **No end-to-end encryption in v1: the server admin can read every note**, and the sharing UI says so [critic] |
| Exposure to the internet | Tailnet only by default; Funnel off; share links later on a separate listener [research:sync] |

**App CSP:** `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' pg: http://pg.localhost blob: data:; connect-src ipc: http://ipc.localhost pg: http://pg.localhost; worker-src 'self' blob:; font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'`.
- `'unsafe-inline'` covers only styles, which KaTeX needs for style attributes. Use `style-src-attr` where the engine supports it.
- The web UI uses the same policy with `connect-src 'self'`.
- Static assets have hashed names and `Cache-Control: immutable`; `index.html` is `no-cache`.

---

## 13. Observability, crash capture, quality gates

**Instrumentation points** (every Rust stage is a tracing span exported with tracing-chrome; on Android also as ATrace markers):
- **UI:** `ink.event→draw` per event, a rAF histogram, long tasks while the pen is down, `tile.render`, `pdf.render`, `page.open`, `ipc.call{cmd}`, Event Timing for actions.
- **Core:** `store.commit`, `doc.apply`, `derive.segment`, `index.page`, `sync.{join,push,pull}`, `blob.{up,down}`, `recognize.{wait,crop,encode,decode,total}`, `export.*`, `typeset.*`.
- **Server:** RED per endpoint and RPC, open WebSockets, rooms, rejected updates, queue depth, age of the oldest job, model load and unload, llama-server `/metrics` scraped.
- **Endpoints:** `/livez` checks the process only. `/readyz` checks that the DB is writable, ≥ 1 GiB disk is free and migrations are done; it reports a down recognition backend as degraded, not failed. `/metrics` (Prometheus text) is available to the admin only.

**Crash capture without a cloud:**
- A panic hook writes `crashes/crash-<ts>.json`: message, backtrace, version, OS and the last 200 tracing events. It never includes note content.
- crash-handler + minidumper write native minidumps from a separate process.
- JS errors, unhandled rejections, CSP violations and frames over 200 ms go to the core.
- On every Android start, `getHistoricalProcessExitReasons` (low-memory kills, ANRs, tombstones) is read in.
- For llama-server, the exit status and the last 4 KB of stderr are kept.
- Reports go to the user's own home server only if the user opts in. Its Diagnostics page groups them by stack hash [research:quality R5].

**Quality gates tied to the architecture:**

| When | Gate |
|---|---|
| Every PR, Linux, ≤ 15 min | fmt, clippy, nextest + proptest (256 cases: 2–5 simulated devices, drop/dup/reorder, skew ±1 h, "two windows, one device", "two browsers, one hub"); wasm32 builds (`ink`, `geom`, `model`, `doc`, `core --features web`); native-vs-wasm determinism goldens; LaTeX goldens compiled with pdfLaTeX + LuaLaTeX; Vitest; Playwright Chromium + WebKit with budgets 1, 2, 4, 5, 7, 9, 12 [research:quality]; screenshot matrix (themes × 360×800 / 800×1280 / 1280×800 / 1920×1080); contrast gate; i18n key parity; licence allow-list; **action-registry budget** (visible controls ≤ 8 phone / 12 tablet / 12 desktop, no `rare` action permanently visible, no action with two visible routes [critic]); Gungraun fails at > 3 % |
| Every PR, Windows and macOS | Build, unit tests, app smoke (tauri-driver / WebdriverIO) |
| Nightly (home server as runner) | 20 min fuzzing per target, proptest 100k cases, cargo-mutants (≥ 80 %), model golden evaluation, 90 min soak, sync under `tc netem`, Android emulators (startup, FrameTimeline, memory) |
| Release | Device lab: camera latency, one-hour battery run, 48 h of fuzzing with no new crash. Every screen ≥ 9/10 on minimalism, overall impression and practicality, lower of two ratings; after three loops it stays blocked until the owner decides [critic] |
| Weekly | 90 min bug hunt rotating sync, input, recognition/LaTeX, resources; every bug gets a regression test first [research:quality R6] |

**Skills at each step** [critic]:
- Before building a screen: `vectorlab-ux-skills:page-patterns`, `ui-ux-behaves:ui-ux` (+ `-active`, `-passive`, `-dialog`), `ui-design-review:ui-compare`.
- After building it: `schoenheit` (needs `paigares serve --demo`, which loads fixed fixture data), `ui-design-review:ui-review`, `ui-ux-behaves:walkthrough`/`copy-check`, `design:accessibility-review`, `vectorlab-ux-skills:ux-audit`/`anti-slop`; `unslop` for German and English copy.
- Fixing: `ui-design-review:ui-polish`; `ui-ux-behaves:audit` in CI as a ratchet.
- Code: `code-review`, `security-review`, `simplify`. Performance dashboards: `dataviz`.

---

## 14. ADR list

| ADR | Title | Decision | Status |
|---|---|---|---|
| 0001 | App shell and UI | Tauri 2.13 + one Svelte 5/TS 6/Vite 8 UI for apps and web | decided |
| 0002 | Input layer | Per-platform InputSource; GTK helper on Linux; Android plugin | decided after S1, S2 |
| 0003 | Ink engine | TS live layer + tile worker over Rust `paigares-ink` (WASM); one pipeline for screen, PDF, crops | decided |
| 0004 | Stroke format | Binary v1 (§4.3), immutable values, render profile byte | decided |
| 0005 | Ids and peers | UUIDv7 in Crockford base32; random Loro peer per session, never reused; attribution via `peers` | decided |
| 0006 | CRDT and doc granularity | Loro `=1.20.0`; library, notebook, page, private documents | decided after S3 |
| 0007 | One core per runtime | UI is a projection; session replicas per window or tab; core compiles to wasm32 | decided |
| 0008 | Storage | SQLite WAL + BLAKE3 blobs + FTS5 trigram; one file per replica | decided |
| 0009 | Sync protocol | One WSS per client; loro-protocol rooms; `hub_seq` changes feed; blobs over HTTPS Range/resumable | decided after S8 |
| 0010 | Server modes | One binary; `recognition`, `web`, `latex` are config; `/hello` + `/capabilities` | decided |
| 0011 | Readings as data | Results synced, keyed by region hash + model id | decided |
| 0012 | Recognition runtime | llama-server child over a unix socket; one scheduler per machine; CPU runs one job | decided after S10 |
| 0013 | Model roster and licences | Apache-2.0 reader default; weights trained on non-commercial data opt-in, never bundled | decided after S6 |
| 0014 | Segmentation | Deterministic libm kernel; blocks derived; corrections synced and anchored | decided |
| 0015 | Typesetting | Typst in-process for PDFs; `.tex` first-class; TeX Live only in a server container | decided after S5 |
| 0016 | Preview | KaTeX + own SVG from the same AST | decided |
| 0017 | No local HTTP | Tauri IPC + `pg://` GET scheme; chunked uploads; Rust reads picked files | decided |
| 0018 | Auth | Device tokens, pairing code + QR, Tailscale headers on a unix socket only; no passkeys or E2EE in v1 | decided after S8 |
| 0019 | Access control | Server-held; a page belongs to one notebook for life | decided |
| 0020 | Themes | Themes as data, build-time resolver, contrast gate, ink stored by id, 8 families / 19 variants in v1 [research:design] | decided |
| 0021 | i18n | Paraglide de/en; Rust returns codes + parameters | decided |
| 0022 | Action registry | One list with frequency tags builds every control; CI checks the budgets | decided |
| 0023 | Android plugin | S Pen rewrite, gesture exclusion, `onRenderProcessGone` wrapper | decided after S9 |
| 0024 | Board photos | System camera via `<input capture>`; Rust quad detect, warp, cleanup | decided |
| 0025 | Flashcards | Cards in the notebook, reviews in the private doc, fsrs 7.0 | decided |
| 0026 | Anki export | Own `.apkg` writer | decided |
| 0027 | Observability | Local tracing and crash files; opt-in upload to the user's own server only | decided |
| 0028 | Deployment | Compose with base / `ai` / `latex` profiles; tailscale sidecar; no Watchtower | decided |
| 0029 | 0.3 importer | Deterministic ids; idempotent re-import | decided |
| 0030 | Audio readiness | Per-point time and t0/dur kept; `audio` item kind reserved; no audio in v1 | decided |
| 0031 | QR scanning | getUserMedia + rqrr; no ML Kit | decided |
| 0032 | Text co-editing | LoroText in core; OT session (one edit in flight) between UI and session replica | decided after S3 |
| 0033 | Offline web (later) | WorkerBackend running the core in wasm32 with OPFS SQLite; UI unchanged | decided (built in v1.x) |

---

## 15. What to port from 0.3, and the importer

| 0.3 source | Lines | What it does | Destination in 1.0 |
|---|---|---|---|
| `static/js/analysis.js` | 18–141 | Geometry helpers, RDP, resample; stroke features; writing size S | `geom::{util, features}` (`hashIds` replaced by BLAKE3) |
| same | 143–226 | Shape fit (ellipse, rectangle, diamond), straight/closed tests, arrowhead hooks and tips | `geom::shapes` (also used by hold-to-snap) |
| same | 228–365 | Tables: union-find over rules, interval merge, 1-D clustering, cells (≥ 1.2 S gaps) | `geom::table` (fix quadratic loops 235–247) |
| same | 367–520 | Graph assembly (automata, nodes and edges); text line grouping | `geom::{graph, lines}` (+ flowchart, UML, tree, plot) |
| same | 521–751 | `bands`, `analyze`, `analyzeBand` with band cache | `geom::segment` (incremental) |
| same | 752–899 | Finishing: graph, sketch labels, text units (headings, lists, frames, hyphenation) | `geom::finish` → blocks |
| `analysis.js` 620–690 + `static/js/vendor/mathboard-geom.js` | – | Fraction bar, underline, bracket and script joining (Mathboard, MIT) | `geom::math_layout`, notice kept |
| `static/js/latex.js` | 10–100 | Theorem environments in DE/EN, Unicode → LaTeX, segments/balance/cleanMath | `export::latex::text`, `model::lexicon` |
| same | 140–415 | `buildDocument`, heading levels, `classifyLine`, lists, environments, `align*` chains, code units | `export::assemble` + writers |
| same | 416–494 | Ink as figure, tables (booktabs or drawn lines) | `export::latex::{figure, table}` |
| same | 495–747 | Labels, snapping, SVG wrap, graph → TikZ automata + SVG, sketches | `export::diagram::{tikz, svg}` |
| same | 762–805 | Preamble with packages loaded on demand | `export::latex::preamble` |
| `static/js/raster.js` | 7–92 | Crop targets per model; text size = line height / 2.6 | `recognize::crop` |
| `static/js/ink.js` | 12–47 | Page geometry, tools, widths, colours, paper spacing, old paper ids | `model::ink` + importer colour map |
| `static/js/sheet.js` | 651–870 | Pointer routing, 500 ms palm rule, eraser end/barrel, finger drawing, gestures | `@paigares/ink` input + gestures (behaviour kept, code rewritten) |
| same | 874–1027 | Eraser, lasso, scale handles, recolour, pencil↔pen, copy/paste | `paigares-ink::{hit, split}` + `@paigares/ink/selection` |
| same | 1028–1110 | Undo/redo with scroll to an off-screen change | Behaviour kept; UndoManager per session |
| `static/js/inkpdf.js` | 26–444 (tests 496 lines) | Vector handwriting PDF, fallbacks, 8,192-operator chunks, PDF page embedding | `export::inkpdf` on krilla; tests ported |
| `crates/paigares-core/src/search.rs` | 33–164, 263–500 (tests 509–783) | Normalisation, three word forms, banded fuzzy prefix, scoring, snippets | `store::search` on FTS5 + `vocab` |
| `crates/paigares-core/src/store.rs` | 145–157, 558–629 | Atomic writes; trash semantics | `store::blobs`, backup; `trashed` fields |
| `crates/paigares-server/src/recognize.rs` | 22–60, 139–146 | Prompts (system rules, per-kind tasks, Uni-MuMER verbatim); `loose()` comparison | `recognize::prompts` (versioned), `recognize::agree` |
| `crates/paigares-server/src/cleanup.rs` | 88–470 | Model-output cleanup: fences, think tags, matrices, repeats, `$` wrapping | `recognize::cleanup` (without `py_*`) |
| `crates/paigares-server/src/models.rs` | 70–148, 373–383 | Model sets, llama flags; `setsid` process group | `models/manifest.toml`, preset INI generator, `recognize::runtime` |
| `crates/paigares-server/src/export.rs` | 140–205 | TeX run, timeout, process-group kill | `latexd` runner (+ `openin_any=p`) |
| `crates/paigares-server/src/sync_api.rs` | 32–35, 90–176 | Pairing alphabet, TTL, hashed tokens | `server::auth` (bias and global-void fixed) |
| `crates/paigares-core/src/sync.rs` | tests 539–658 | Offline ink on both devices; page deleted vs inked | Property-test scenarios only |
| `tools/{synth,pieces,e2e,sync-e2e,beauty-shots}.mjs`, `tests/*.test.mjs` (870 lines) | – | Hershey handwriting, piece evaluation, E2E, beauty metrics, unit tests | `testkit`, `e2e/`, Rust goldens |

**Left behind:**
- `app.js` (1,668 lines, global state, `innerHTML`, `confirm()`)
- the localhost axum inside the app (`launch.rs:294-306`)
- the LWW op log and `merge.js`
- polling (every 4 s, 15 s and 30 s)
- per-page JSON files and their 6–7 fsyncs per save
- `pdf-lib`
- base64 PNG recognition requests and caches keyed by PNG bytes
- `PAIGARES_AI` modes
- the one Docker image with TeX Live and llama.cpp inside
- the Chromium `--app` launcher (it returns only as the S1 fallback)
- syncing the search `index`
- the `py_*` helpers

**Importer** (`paigares import-v03 <dir>`, also in Settings):
1. Read `~/Paigares/<slug>/` (meta, `pages/*.json`, `files/`, `.trash`, the German folder names `.papierkorb` and `.geloescht`) and `.sync` state.
2. Notebook id = UUIDv8(BLAKE3("v03nb" ‖ slug)); page id = UUIDv8(… ‖ page id); stroke id = UUIDv8(… ‖ old numeric id, including the negative content-hash ids). Importing on two devices therefore gives the **same** docs and merges without duplicates.
3. Strokes: `[x, y, p]` points → v1, with t0 = t1 = `t` (`dur` 0, flag b3 = 0, no per-point time). Hex colours → nearest of the 8 ink ids. `tool`/`width` mapped.
4. `results`/`overrides` → `readings` (model `import-v03`) and `reading` corrections. `unitTypes` → `type` corrections anchored by area. `bg`/`bgIndex` → `meta.bg`. `files/<sha256>` → BLAKE3 blobs.
5. One "Imported" section per notebook. A report lists counts plus anything skipped. Re-import is idempotent.

---

## 16. Risks, spikes, phases

| Spike | Days | Exit criterion | Fallback |
|---|---|---|---|
| S1 Linux pen helper (+ WebKitGTK checks: OffscreenCanvas in workers with Path2D, `desynchronized`, `wasm-unsafe-eval`) | 5 | Pressure, tilt and eraser on the owner's convertible under niri, GNOME and KDE; ≥ 95 % of the samples `libinput debug-events` sees; helper→JS p95 ≤ 4 ms; position error ≤ 1 CSS px at 1×/1.5×/2×; touch still via DOM | (a) Linux-only Chromium `--app` shell talking to `paigares serve --local` over loopback with a per-launch 256-bit secret in the URL fragment (WsBackend); (b) Tauri 3 CEF once stable |
| S2 Ink latency (240-fps camera rig) | 4 | Android tablet and Windows pen laptop: p50 ≤ 40 ms at 60 Hz / ≤ 25 ms at 120 Hz; app share p95 ≤ 4 ms; Delegated Ink Trail vs `desynchronized` picked per platform | Android: androidx.ink `InProgressStrokesView` overlay in the plugin, matched to our brush |
| S3 Loro scale and semantics | 4 | 100-page notebook (40k strokes): core ≤ 150 MB on the phone; first page writable ≤ 300 ms desktop / ≤ 700 ms Android; shallow snapshot round-trip; UndoManager per session replica; `revert_to`; concurrent tree moves; doc-zoo upgrade procedure; OT text session proptest | Ink maps on our own LWW op log (0.3 semantics with its tests), Loro kept for tree and text |
| S4 Android IPC throughput | 2 | 2 KB stroke call p95 ≤ 3 ms; 256 KB chunk ≤ 30 ms; 1 MB Channel snapshot Rust→UI ≤ 50 ms | Batch strokes per 100 ms; Kotlin side channel for files |
| S5 PDF engine | 5 | §9 criteria 1–5 | Tectonic on desktop and server; server PDF or draft PDF on Android |
| S6 Models and golden set | 10 (needs the owner's handwriting) | Default reader beats or equals Qwen3-VL-2B on CER and diagram F1. A permissive formula path within 5 points of Uni-MuMER exact match makes Uni-MuMER optional; else it becomes a recommended opt-in. `n_probs` works with images; low-confidence flags reach precision ≥ 0.5 and recall ≥ 0.8 on wrong blocks | Keep Qwen3-VL-2B + opt-in Uni-MuMER (0.3 stack) |
| S7 On-device AI on the phone | 3 | Qwen3.5-0.8B Q4 for 300 lines: ≤ 10 % battery, p95 ≤ 6 s per line, throttling ≤ 20 % | Phones read only through the server ("server reads, or nothing does" [critic]) |
| S8 `tailscale serve` | 1 | WS upgrade through serve to the unix socket; client-sent identity headers stripped; real ones present; Funnel has none | Caddy with a ts.net certificate + pairing-code login |
| S9 Android renderer recovery | 2 | After `chrome://crash` the app survives, is back on the same page in ≤ 2 s, and no acknowledged stroke is lost | Build-time patch of wry's Kotlin + upstream PR; else relaunch the activity |
| S10 llama-server on Android | 2 | Starts as `libllama_server.so` from `nativeLibraryDir` (extracted native libs, target SDK 35) on Android 14/15; serves on a socket in app files (unverified) | `llama-cpp-2` in-process behind `Recognizer::InProc` |
| S11 iPad Safari web UI | 2 | Pressure and coalesced events, palm rejection, p50 ≤ 50 ms | iPad reads, searches and corrects by typing only; PWA in v1.x |

**Open risks:**
- **Licence purity vs accuracy:** expect a third to a half of real formulas to need correction [research:recognition], so the correction UI gets as much design time as the recognisers.
- **Campus networks:** Android allows one VPN at a time, and UDP blocks push traffic to relays.
- **Scope vs minimalism:** content types ship in tiers filtered by subject profile [research:lecture], and each feature passes the 9/10 gate before the next starts.
- **AI rater drift:** keep reference screenshots rated 9 and 5.
- **Loro is young:** small vendor team; versions pinned, doc zoo kept, transport replaceable.
- **WebView ink vs native apps:** Goodnotes users already complain about lag in its web-based ports [research:competitors]; S2 decides.

**Phases:**

| Phase | Weeks | Content |
|---|---|---|
| M0 | 1–4 | Spikes S1–S5 and S8–S10; ADRs final; repo skeleton, CI gates, codegen, theme gate |
| M1 | 5–10 | `ink`, `model`, `doc`, `store`, `core` device role, ink engine, Library/Notebook screens, themes, i18n, action registry, single-device writing at budget |
| M2 | 11–16 | `geom`, `recognize`, preview, corrections, review queue, `.tex`/PDF exports; S6 finished |
| M3 | 17–22 | Server, sync, pairing, partial replicas, web UI (edit and view), backups |
| M4 | 23–26 | Sharing, roles, presence, collaboration tests, history/restore |
| M5 | 27–32 | Flashcards, board photo, importer, Anki/Markdown, beauty and practicality rounds to 9/10 on every screen, device lab, 1.0 release (the owner pushes the tag and sets the signing secrets) |

---
The 13 research reports were copied to /tmp/claude-0/s/148651424614/scratchpad/*.md for reading; nothing else was written.
