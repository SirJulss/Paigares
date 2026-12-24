# ADR-0050: pdf.js in the UI for PDF slides

**Status:** Accepted

**Date:** 2026-12-20

**Deciders:** SirJulss and the build

## Context

ADR-0041 decided that the core never parses a PDF: the UI loads the file with pdf.js, reports each page's size, and the core only checks the sizes and stores the bytes. The plan lists `pdfjs-dist` 6.5.438 (Apache-2.0) in its library table and says that pdf.js draws PDF pages in idle time ("PDF-Seiten rendert pdf.js im Leerlauf"). Test 3 brings the PDF import's screen and the slides under the ink, so the dependency enters the product now. CLAUDE.md asks for the need and for how updates, failures and compatibility are handled.

## Options considered

- **pdf.js** (chosen): Mozilla's PDF reader in JavaScript, the one Firefox ships. It parses in a worker of its own, can draw in a second worker with OffscreenCanvas, and reads a file in ranges (`PDFDataRangeTransport`), so a large deck is never held whole.
- **A Rust parser compiled to wasm in the page** (hayro, pdfium): the review of PR 34 showed hayro-syntax unsafe against hostile files without limits, and pdfium is a large C++ library with its own build. Neither renders text and vector slides as completely as pdf.js.
- **Our own renderer:** a PDF renderer is years of work.

## Decision

- `pdfjs-dist` 6.5.438, pinned exactly in `packages/ink`, used only through `packages/ink/src/pdf/pdf.ts` (`PdfDocument`): open from a `PdfSource` (the core's `pdf.read` for a granted file, `blob.read` for a stored PDF, in 256 KiB ranges), page sizes and text for the import, and `render` and `renderPagePicture` for the editor's slides and the export's slide pictures. Nothing else imports pdf.js.
- pdf.js is loaded when the first PDF opens, so it stays out of the app's start. It parses in its own module worker and, where the webview has OffscreenCanvas, draws in its renderer worker; otherwise on the main thread. The editor asks for a slide only while the pen is up and the window is idle, and aborts what it no longer needs.
- Within the app's CSP: no fetch from the page (`connect-src` has no `'self'`), so pdf.js gets no URL for standard fonts, CMaps or its wasm image decoders. It asks the page for them instead (`BinaryDataFactory`), and `packages/ink/src/pdf/data.ts` answers from generated scripts, one lazy chunk per file, the way the ink engine loads its wasm: the decoders for JPEG 2000 (OpenJPEG) and for JBIG2 and CCITT fax (PDFium), and the fonts Foxit Symbol and Foxit Dingbats. Other fonts a PDF does not embed come from the system (`useSystemFonts`). No `eval`. Until 24 December 2026 none of these files were in the app, and such pictures were missing on their slides (issue 88).
- Not in the app: Liberation Sans, which stands in for Helvetica and Arial where the system has no such font (the package's copy is under the GPL), the CMaps for Asian text without its own (168 files, 1.7 MB; issue 88), and ICC colour profiles (pdf.js loads its qcms only by a request of the worker, which the CSP refuses), so colours with a profile are drawn as plain RGB, grey or CMYK.
- Limits against hostile files (24 December 2026): an image of more than 72 million pixels by the PDF's own word is left out, any larger than 4096 × 4096 pixels is made smaller while or after it is decoded (an A4 page keeps 416 dpi, 300 dpi as JPEG 2000), and a decoder gets at most 512 MiB, set in its wasm at build time. A picture that breaks a limit or its decoder is missing; the rest of the slide shows.
- The optional `@napi-rs/canvas` of the npm package is for Node only and never bundled.

## Consequences

- Need: page sizes and text for `pdf.import` and the search, and the slides under the ink, from untrusted PDFs, without a PDF parser in the core.
- Failures: a PDF pdf.js cannot read is "unreadable", one with a password "encrypted" (error cards of `pdf-import.md`). A slide that cannot be drawn leaves the page's light paper and is not asked for again in that editor. A crash of the webview's renderer process takes the window, not the core; the notes are safe there (ADR-0041).
- Updates: Dependabot moves the pin. A new major version is taken only with the e2e of the import and the slides passing in Chromium and WebKit.
- Compatibility: Chromium and WebKit (WebKitGTK on Linux), the browsers of the e2e. Android's System WebView supports the same APIs; the Android build follows after Test 3.
- Size: the parser worker is about 1.2 MB and the API about 0.5 MB of JavaScript, loaded lazily. The decoders and fonts add 490 KB in four chunks, each loaded when a PDF asks for it (gzipped: JPEG 2000 76 KB, JBIG2 and fax 44 KB, Symbol 18 KB, Dingbats 32 KB). Licence: Apache-2.0, allowed (CLAUDE.md §6); the notice is in `THIRD_PARTY_NOTICES.md`.

## Links

- [ADR-0041](0041-pdf-slides-import.md), [ADR-0049](0049-pdf-file-dialog.md)
- [`docs/screens/pdf-import.md`](../screens/pdf-import.md), plan "Architektur" (library table, "Darstellung")
