# ADR-0041: PDF slides import without a PDF parser in the core

**Status:** Accepted

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

Test 2 brings PDF slides: a PDF dropped on the window becomes pages of a lecture, each with one PDF page as its background (`meta.bg {blob, page, rect}`). The import needs the page count and each page's size, and the PDF is untrusted input.

The first version (pull request 34) parsed the file in the core with `hayro-syntax` 0.10.0. Its review found:

- **A decompression bomb aborts the app.** hayro-syntax inflates a flate stream with no limit on the output. A 6.8 MB file with an object stream that inflates to 1 GiB, without an xref table so the parser repairs and decodes it, makes the core allocate gigabytes. A larger one aborts the process when allocation fails. Rust aborts on allocation failure; `catch_unwind` does not help.
- **A hostile file blocks the core for minutes.** Nested dictionaries (`<</A <</A ...`) took about 1.3 s per MB. The parse ran under the engine lock on the core's queue, so every window stood still.
- **The path came from JavaScript.** `pdf.import` took a path, so the page could make the core read any file it named. ADR-0017 says Rust reads picked files itself.

The requirement is that no PDF can abort the app or use more than a fixed memory budget, on every platform the core runs on (desktop, Android, the server, later wasm32).

## Options considered

- **(a) Keep hayro-syntax and cap the memory it can use.** Patch or wrap its inflate with an output limit and run it under a time budget. hayro-syntax has no hook for a decoder limit. A fork must be kept up to date and still has other ways to allocate (object and page lists, repair). A global allocator with a budget would count every thread of the app, not one parse. Refusing an allocation still aborts the process. Holds nowhere for sure.
- **(b) Parse in a child process with OS limits** (`setrlimit`, cgroups, a job object). A child that runs out of memory dies alone, and the core times it out. It works on Linux and Windows desktops. Android cannot spawn a helper process from a library this way: the app would need a separate service, and iOS (later) forbids it. The server is fine, wasm32 has no processes. It does not hold everywhere.
- **(c) Parse in a wasm sandbox inside the core** (wasmtime or wasmi with a memory cap and fuel). The memory and the time are bounded on every platform with a JIT or an interpreter. It brings a large runtime (wasmtime: many crates, Cranelift; wasmi: slow on 256 MiB). A second build target for the parser is needed, and a wasm build of the core would run wasm inside wasm. The cost is high for two numbers per page.
- **(d) The core never parses the PDF** (chosen). pdf.js in the UI must load the file anyway to render it. While it does, it reports each page's size (`getViewport`, crop box and rotation as shown). The core checks those sizes against fixed caps and stores the file's bytes as a blob, streamed with a fixed buffer. Nothing in the core decodes the PDF, so there is nothing to bomb. pdf.js runs in the webview's renderer, a separate process on every platform: Chromium and WebKit on desktop, Android System WebView, Safari later. A page that runs out of memory there crashes the renderer, not the core. Tauri reloads the window (Android: `onRenderProcessGone`), and the notes are safe in the core. pdf.js also bounds its own work: it decodes streams lazily, per page, in a worker.

## Decision

Option (d), because it is the only one that holds on every platform without a new runtime:

- **No PDF parser in the core.** `hayro-syntax` is removed. The core has no PDF dependency.
- **Files come only from Rust (ADR-0017).** The app's `WindowEvent::DragDrop` hands each dropped path to the core (`CoreHandle::grant_file`). A thread of its own opens the file once, so a hung mount holds neither the window's event loop nor the core. The file must be a regular file and not a link (`O_NOFOLLOW` and `O_NONBLOCK` on Unix, the reparse point itself on Windows; a directory, a link or a device gives `error.pdf_invalid` on every platform, a missing or unreadable file `error.pdf_unreadable`), of at most 256 MiB, with `%PDF-` in its first KiB. The core keeps the open handle as a single-use grant of that window: a random 128-bit token, at most 16 grants, the oldest idle one dropped, all of a window dropped when it closes or reloads. Only that window hears `file_dropped {token, name, window}` on the topic `files`, and only its calls can use the token. The page sees only the token and the file name. `pdf.file` (name and size), `pdf.read` (byte ranges up to 4 MiB, for pdf.js) and `pdf.import` take a token and use the handle, never the path again, so the file pdf.js measured is the file stored. An unknown or used token, or one of another window, gives `error.file_token`, which says nothing about any path.
- **libc in the core.** ADR-0040 brought `libc` to the 0.3 importer for the open flags `O_NOFOLLOW` and `O_NONBLOCK`. The core needs the same two flags for the same reason, on Unix only, so this ADR extends that use to `paigares-core`. Updates, failures and licence are as in ADR-0040.
- **Caps on what pdf.js reports.** 1 to 2,000 pages. Each side is 1 pt to 14,400 pt, the largest page PDF allows (ISO 32000, user unit 1). The height-to-width ratio is between 1/8 and 8, so a background's height is 125 to 8,000 units of the 1,000-unit page width. Sizes that are not finite or out of range give `error.pdf_page_size`, no pages `error.pdf_empty` (`bad_request`), more than 2,000 `error.pdf_pages` (`payload_too_large`). Wrong sizes from a buggy or hostile page can only make slides look wrong. They cannot harm the notes: the pages hold strokes in page units whatever the background's size.
- **The import never holds the core.** `pdf.import` runs in three parts (`Core::pdf_import`):
  1. Under the engine lock it checks the session, the lecture or course, the sizes and the token, and marks the grant busy. A refused import stores nothing.
  2. It streams the file into the blob store without the engine, with a fixed 64 KiB buffer, refusing a file that grew past 256 MiB.
  3. Under the lock again it writes the pages in one step: one undo entry and one transaction, the new lecture included. A failed import frees the grant again.

  One import runs at a time. Another one meanwhile gets `error.pdf_import_running`, and one with a busy grant gets `error.file_busy` (both `conflict`). Both errors come at once, before any copy, and no thread is started for them. `pdf.read` also reads without the engine, on one reader thread. Both keep their place in the call order: they start after every call queued before them. Calls queued after them may answer before a copy ends. That is safe, because the commit checks session, lecture and grant again under the lock.

  `CoreHandle` runs `pdf.import` on a thread of its own, so the queue and every other window go on. The copy of a 256 MiB file takes about as long as the disk needs; there is no parse to time out.
- **Backgrounds in the course.** The page keeps its background in `meta.bg`. The course document keeps a copy in the map `backgrounds` (page id to background), written in the same step. `page.list` reads only the course, and loads no page documents.
- **Bytes to the UI.** `blob.read` gives a stored PDF in ranges of up to 4 MiB over IPC. `pg://` stays as ADR-0017 has it.
- **Text** stays with pdf.js (architecture §5.3). The search pull request builds the command for it.

## Consequences

- No PDF can make the core allocate more than its fixed buffers. The bomb test (`crates/core/tests/pdf_memory.rs`) imports a file that inflates to 1 GiB, and the resident size grows by kilobytes. The core never spends time on a PDF's structure: a 64 MiB file of nested dictionaries imports in the time the copy takes, while other calls answer (`an_import_never_holds_the_queue`).
- The UI must load the file with pdf.js before the import. That costs nothing extra, since it renders the slides anyway, and the import screen can show the page count before it commits.
- Per-page progress and cancel are not needed: the core part is a copy and one write. A "has text" flag per page would come from pdf.js too, and is left to the search.
- **"Datei wählen" is not built.** A file dialog opened from Rust needs a dialog plugin, a new dependency with its own ADR, and a command beyond the four IPC commands of ADR-0039. It comes with its own ADR when the import screen is built. Until then, dropping is the only way in.
- A crash between the copy and the commit leaves a blob no page names, and so does a lecture that went to the trash meanwhile. The blob GC of architecture §5.2 collects them; it is not built yet (plan line of 19 December 2026).
- The server and a later command-line import have no PDF parser. When the server renders thumbnails (architecture §4, hayro), it runs the parser in its own process with OS limits (option (b)), which holds there.
- The wasm32 build of the core has no PDF dependency.
- Every change to `pdf.import`, `pdf.read`, `pdf.file`, the grants and `blob.read` gets `/security-review` (IPC, importers). The fuzz target `fuzz/fuzz_targets/pdf_import.rs` runs any bytes with any sizes through the import.

## Links

- [Plan: Architektur (Raster, PDF), "PDF und Suche in Test 2"](../plan.md)
- [Architecture §4, §5.2, §5.3, §8](../design/architecture.md)
- [ADR-0017](0017-no-local-http.md), [ADR-0039](0039-ipc-surface-test1.md), [ADR-0040](0040-libc-for-safe-opens.md)
- [`docs/api/test1.md` §6.11](../api/test1.md)
