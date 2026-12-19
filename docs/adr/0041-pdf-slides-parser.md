# ADR-0041: hayro-syntax reads imported PDFs in the core

**Status:** Accepted

**Date:** 2026-12-19

**Deciders:** SirJulss and the build

## Context

Test 2 brings PDF slides: a PDF the person picks or drops becomes pages of a lecture, each with one PDF page as its background (`meta.bg {blob, page, rect}`). The core has to know the page count and each page's size to write those pages, and the PDF is untrusted input. The plan's library table lists pdfjs-dist (UI), hayro (Rust) and krilla (writing); architecture §4 gives hayro "thumbnails, server" and pdf.js the display, and §5.3 has pdf.js extract the text in the UI. Neither says where an import reads the page sizes. By CLAUDE.md §1, `architecture.md` decides crates and formats: the facts that pages are written from belong in the core, which runs the same in the apps, the server and later the browser, rather than trusting sizes the UI sends.

## Decision

- `paigares-core` depends on `hayro-syntax` 0.10.0, the parser layer of hayro (the plan's version), with `default-features = false, features = ["std"]`: no image decoders, no `unsafe` feature. It reads only the page tree: count, crop box and rotation (`render_dimensions`), the size pdf.js shows.
- The core reads the picked file itself (ADR-0017): a regular file, opened with `O_NONBLOCK` on Unix so a pipe cannot block it (the `libc` flag of ADR-0040), at most 256 MiB (the 0.3 importer's limit per PDF). It needs `%PDF-` in the first KiB, at most 2,000 pages (architecture §8, `pdf_pages_max`) and at least one, and a page size that gives a valid background. The parse runs under `catch_unwind`; a panic refuses the file like a broken one.
- Only a PDF that passed is stored as a blob, before any page names it.
- The UI gets the PDF through `blob.read` (a `query_bin` of ranges up to 4 MiB) and renders it with pdf.js. The `pg://` scheme stays as ADR-0017 has it and is built when a screen needs it.
- Text extraction stays in pdf.js (architecture §5.3); hayro-syntax would need the fonts' encodings, which is hayro-interpret's work and not cheap.

## Options considered

- **hayro-syntax in the core** (chosen): pure Rust, MIT or Apache-2.0, no_std-capable and builds for wasm32, fuzzed upstream, and the plan's own choice for Rust-side PDF work. With images off it brings only miniz_oxide, smallvec and rustc-hash.
- **Page sizes from pdf.js in the UI:** no new crate, but the core would write pages from sizes it cannot check, and the server and a later import from the command line would need their own parser anyway.
- **Full hayro (rasteriser):** renders thumbnails, but brings image decoders and a rasteriser that the import does not need; it comes when the server renders.
- **lopdf:** a heavier object model aimed at writing, not in the plan's table.

## Consequences

- Need: the core knows the page count and sizes of an untrusted PDF without trusting the UI, on every platform the core runs on.
- Updates: the version is pinned in the workspace `Cargo.toml` and moves with Dependabot; hayro-syntax 0.x may change its API between minor versions, and `crates/core/src/engine/pdf.rs` is the only caller.
- Failures: anything the parser rejects, an encrypted PDF that needs a password, and a parser panic are refused with `bad_request`; size and page limits with `payload_too_large`. Nothing is stored then. The parser repairs broken cross-reference tables as pdf.js does, so a cut PDF may import with the pages it still has.
- Compatibility: licences MIT or Apache-2.0 (miniz_oxide also Zlib, adler2 0BSD), all on the allowed list; `cargo deny check` passes without an exception. The wasm32 build of the core includes it.
- A hostile PDF of 256 MiB can make the parser build a large page list before the page limit applies; the byte limit bounds it. A fuzz target `pdf_import` (architecture §2) is still open.
- Every change to `pdf.import` and `blob.read` gets `/security-review` (IPC, importers).

## Links

- [Plan: Architektur (Raster, PDF), "PDF und Suche in Test 2"](../plan.md)
- [Architecture §4, §5.2, §5.3, §8](../design/architecture.md)
- [ADR-0017](0017-no-local-http.md), [ADR-0040](0040-libc-for-safe-opens.md)
- [`docs/api/test1.md` §6.11](../api/test1.md)
