# ADR-0049: "Datei wählen": the PDF file dialog from Rust

**Status:** Accepted

**Date:** 2026-12-20

**Deciders:** SirJulss and the build

## Context

ADR-0041 brought PDF slides in by drop only and left "Datei wählen" for later: a file dialog opened from Rust needs a dialog plugin and a command beyond the four IPC commands of ADR-0039. Since the owner's decision of 19 December 2026 the editor's "+" offers PDF…, and Kurs keeps "PDF importieren…" in ⋮ (`docs/screens/editor.md`, `docs/screens/pdf-import.md`). Both need a dialog. On touch there is no drag and drop, so the dialog is the only way in there. The page must still never name a path (ADR-0017). A drop hint while files are dragged over the window needs the drag's start and end, which the webview does not see while the app takes drops natively.

## Options considered

- **(a) The dialog plugin's JavaScript API.** The page opens the dialog and gets the path back. That gives the page a path, against ADR-0017, and needs a dialog permission for the page in the capabilities.
- **(b) An `<input type="file">` in the page.** The webview reads the file and the page sends the bytes to the core. The page then holds a whole PDF of up to 256 MiB in memory and copies it over IPC, and the core cannot check the file the way it checks a drop (regular file, no link, no pipe).
- **(c) The core asks the app's native side** (chosen). A new command `pdf.choose` runs beside the core's queue. It calls an `OpenDialog` the app hands to the core at start. The app implements it with `tauri-plugin-dialog`, already a dependency, from Rust only. The chosen path goes to the core, which opens the file once as for a drop (`open_dropped`: regular file, no link, `O_NOFOLLOW | O_NONBLOCK`, at most 256 MiB, `%PDF-`) and grants it to the calling window. The answer carries the single-use token and the file name.

## Decision

Option (c):

- `pdf.choose {}` answers `{chosen: "file", token, name}` or `{chosen: "cancelled"}`. The token is a grant like a drop's (ADR-0041): only the calling window can use it in `pdf.file`, `pdf.read` and `pdf.import`, it is used up by the import, and it goes with the window. No `file_dropped` follows, so the window does not import the file twice.
- The dialog is filtered to PDF and opens over the window that asked. The core calls it on a thread of its own, never under the engine lock, so other calls and windows go on while it is open. One dialog is open at a time; another `pdf.choose` meanwhile gets `error.dialog_open` (`conflict`) at once.
- Where there is no dialog (a browser, a test, the web build), `pdf.choose` answers `error.not_implemented`. A call with no window has nothing to hold a grant and gets the same.
- No page permission is added: the page reaches the dialog only through `call`, and the capabilities stay as ADR-0039 has them.
- The app's `WindowEvent::DragDrop` also reports the drag: `Enter` and `Leave` become `file_hover {window, over, dropped: 0}` (topic `files`, told only to that window), and a drop first ends the drag with `dropped` set to the number of files. A drop of more than one file grants none, one file at a time (`pdf-import.md`, `drop.rejected`); the page shows the message from `dropped`.
- `error.pdf_too_large` carries the file's size beside the limit, so the error card can show both numbers.

## Consequences

- Need: the PDF entry of "+", Kurs's "PDF importieren…", and an import on touch devices, without a path in the page.
- The trust boundary is unchanged: the page sees a token and a file name, as for a drop. The chosen file is checked the same way and read through the same handle, never its path again.
- `tauri-plugin-dialog` is already in the app for the export's save dialog; this adds no dependency. Its updates and failures are the app's: a dialog that fails to open answers `cancelled`.
- Android: the plugin opens the system picker. Its content URIs are a follow-up; until the Android build (after Test 3) the dialog is tested on the desktop.
- A security review covers `pdf.choose`, the grant and the hover events (CLAUDE.md, IPC).

## Links

- [ADR-0017](0017-no-local-http.md), [ADR-0039](0039-ipc-surface-test1.md), [ADR-0041](0041-pdf-slides-import.md)
- [`docs/api/test1.md` §6.11](../api/test1.md), [`docs/screens/pdf-import.md`](../screens/pdf-import.md)
