# ADR-0051: PDF files travel over HTTP in pieces, beside the sync connection

**Status:** Accepted

**Date:** 2026-12-24

**Deciders:** SirJulss and the build

## Context

Until now a PDF stayed on the device that imported it (plan, 15 December 2026, "Hub im Kern": blobs do not run over sync in Test 2). A walk through the real app with two devices showed what that means: the server and the second device hold no PDF, the second device shows blank pages and says nothing, its exports have no slides, and `paigares verify` on a backup of the server fails with `blob_missing`.

The plan sets the frame ("Sync, Server und Zusammenarbeit", "Blobs"): range downloads; uploads up to 4 MiB in one piece and resumable above; only who may read a document that refers to a blob may read it. ADR-0009 keeps blobs out of the frames of the WebSocket, whose messages are capped at 256 KiB. A PDF may be 256 MiB.

## Decision

Blobs travel over HTTP with the device token, on the transport that exists (ADR-0046: the checked address, the pinned certificate), in pieces of at most 4 MiB. `paigares_sync::blob` names the routes and limits; `docs/api/home-server.md` lists them.

- **Download:** `GET /api/v1/blobs/<hash>` with `Range: bytes=<from>-` answers `206` with at most one piece and `Content-Range`. The device asks piece after piece.
- **Upload:** `PUT /api/v1/blobs/<hash>` with `Content-Range: bytes <from>-<to>/<size>` appends one piece. A file of up to 4 MiB is one request. `GET /api/v1/blobs/<hash>/upload` says whether the server has the blob and where this device's upload stands.
- **A transfer is a partial file.** Its length is where to go on, on the server per device and hash (`blobs/.part/<device>/<hash>`), on a device for its downloads (`blobs/.part/download/<hash>`). So a transfer goes on after a broken connection and after a restart of either side, and nothing else has to be remembered. The piece that completes the file is hashed with BLAKE3; only bytes that hash to the name are moved into the blob store, others are dropped.
- **What is needed comes from the documents:** the blobs the `backgrounds` of a device's courses name (a copy of each page's `meta.bg`, written in the same change, the trash included). A device fetches those it lacks and brings those the server lacks. There is no list of transfers; a document may arrive before its file, and the next round finds the same answer.
- **Reading needs a reference:** the server hands out a blob only when a course on it names the blob. A stored blob that no course names answers `404` like one that is not there, and the upload state calls it "stored" only when a course names it. Bringing a blob needs only the device token.
- **Bounds:** 256 MiB per blob (the limit of the PDF import). A device may leave at most 4 unfinished uploads of together 512 MiB on the server; one nobody added to for 24 hours is dropped. The server checks the token before it reads a piece, and a piece has 180 s to arrive.
- **Room for the ink:** no piece is written, on a device or on the server, that would leave less than 256 MiB free on the disk (`paigares_store::DISK_RESERVE`, the rule of the model download): the ink that is written next must always fit. The device pauses and asks again; the server answers `507`. Finishing a file needs no room: the partial file is hashed where it lies and moved into the blob store.
- **One piece at a time per store:** measuring a partial file, the caps and the write are one step, so the same piece sent twice at once is appended once.
- **What is finished is finished once:** a partial file that holds every byte (the server or the app stopped between the last piece and the check) is finished without sending or fetching a byte again: an empty piece with `Content-Range: bytes */<size>` on the way up, an empty answer from the blob's end on the way down.
- **Wrong bytes:** when an upload ends in `422`, the device brings the file once more from the start, then leaves it until the next connection. When a download does not hash to its name and some of its bytes were on the device before, it is fetched once more from the start; when all of them came from the server in that run, the server is asked to look at its copy (next point).
- **A spoiled copy on the server heals** (added 24 December 2026, issue 153): the device that got wrong bytes, or a `500`, says so with `POST /api/v1/blobs/<hash>/check`. The server reads its copy again; only what it finds counts, not what the device says. A copy with wrong bytes, or one that does not read, counts as missing from then on, so the next connection of a device with a good copy brings it, and it takes the place of the spoiled one. Until then the spoiled file stays where it is: it may be the only copy, and `paigares backup` goes on naming the damage. The server keeps what it found only while it runs; after a restart the next device that gets wrong bytes asks again. It looks at one file at a time and answers others with `429`, because a look costs it the reading of up to 256 MiB. When its copy is good, the bytes went wrong on the way: the device fetches the file once more, then leaves it until the next connection, as it does with a server that does not know the request. The server does not read its files again by itself.
- **Beside the pen:** the transfer runs on a thread of its own. It takes the core for moments (which blobs are needed, an event when one arrived), never while a piece is on the network or the disk. On the server the hub's lock is held to check the token and the reference; files are read and written off it.
- **When it asks:** the worker wakes with every save, and looks the server's address up only for a round that is due: when the connection comes up, when the set of needed blobs changes, and, while something is missing, after a pause that doubles from 2 s to 5 min. While nothing is missing no timer runs.
- **An older server** has no such routes and answers `404`. The device takes that as "not here yet" and asks again later; the document sync does not depend on it. No version check is needed.
- **A file that is not here yet:** `blob.read` answers `not_found` with `error.blob_on_its_way`, `error.blob_not_on_server` or, with no server in reach, `error.blob_not_found`. The editor says it on the page. When a blob arrives, the courses that name it are announced as changed (`course_changed`), and the pages that wait draw it.

No library is added.

## Options considered

- **Pieces over plain requests** (chosen): each request and answer is bounded, so neither end streams a body or holds more than 4 MiB of a file, and the existing request code of the transport serves it with two more headers. The price is one connection per piece: 64 for the largest PDF.
- **One streamed request per file with `Range` to resume:** fewer connections, but a streaming body on both ends (a second way through `hyper` and `axum`), and timeouts that have to tell a slow link from a dead one.
- **Blobs in frames of the WebSocket:** a large file would sit in front of the strokes on the one connection, and the frame cap of 256 KiB would make 1,024 frames of the largest PDF. ADR-0009 keeps them out.
- **A resumable-upload protocol such as tus:** more states and headers than two devices of one person need.
- **A capability in `hello` or `Welcome`:** a field in a type the apps generate code from, for something a `404` already says.

## Consequences

- The server's backup holds the PDFs, and `verify` passes once every device that imported one was connected.
- Stored blobs are never deleted, on the server or on a device (no garbage collection in this change). A blob whose last reference went is no longer fetched, brought or handed out; its file stays on disk.
- A page's `meta.bg` alone, without its entry in the course's `backgrounds`, moves no file. The two are written together; pull request 146 fixed the one place that dropped the copy.
- A spoiled copy is replaced only when a device with a good one connects again: one that is connected already does not ask twice about a file the server said it has.
- A device learns that the server now has a file only by asking again, at most 5 min later, or at once on a reconnect or when its documents change.
- What the server knows of references is read from the courses once per change of a course, under the hub's lock: the first blob request after a start reads every course once.
- Uploads are not encrypted beyond the transport, and a blob can be brought by any paired device of the account; v1.0 has one account.
