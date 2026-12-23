# Data model as built for Test 1

The plan's "Datenmodell und Speicher" names the documents and their containers. This file lists what the build writes today. Everything else in the plan's model (inbox, tray, cards, items, identity, groups, marks, reviews) comes with its feature and needs no migration: additive fields do not change the schema version.

## Rules

- Every field is a key of a **root map** with a **plain value** (text, number, bytes, or a small map written as a whole). Last writer wins by Lamport clock.
- Keys that are ids are the 26 characters of the id.
- An entry of `courses`, `sections` and `page_index` is written once and later only removed. What changes afterwards has its own key.
- Every document carries `meta {kind, schema, created}` and `peers`: `peers[<peer>] = {user, device}`, written by each replica with its first change. A session that creates a document writes its header under the session's peer too.

## LIBRARY (one per person)

| Map | Key | Value |
| --- | --- | --- |
| `meta` | `kind`, `schema`, `created`, `owner` | `"library"`, 1, ms, user id |
| `courses` | course id | `{created}` |
| `trash` | course id | `{at}` |

## NOTEBOOK (one per course)

| Map | Key | Value |
| --- | --- | --- |
| `meta` | `kind`, `schema`, `created` | `"notebook"`, 1, ms |
| `meta` | `title` | text, trimmed, 1 to 120 characters |
| `meta` | `paper` | `{pattern: grid\|lined\|dotted\|blank, format: a4\|endless}` |
| `sections` | section id | `{kind: lecture, number, created}` |
| `page_index` | page id | `{section, order, created}`; pages sort by `order`, then id |
| `trash` | section or page id | `{at, n?}`; `n` is a page's number when it was trashed |

A section's number is the highest lecture number of the course plus one, lectures in the trash included. A new page gets the highest `order` of its section plus one.

## PAGE

| Map | Key | Value |
| --- | --- | --- |
| `meta` | `kind`, `schema`, `created`, `notebook` | `"page"`, 1, ms, the course (never changes) |
| `ink` | stroke id | stroke format v1, never changed |
| `ink_author` | stroke id | user id (text) |
| `ink_xf` | stroke id | `[1]` and six f32 LE; absent means identity |
| `ink_style` | stroke id | `[1]` and the 8 bytes of the ink batch's style override |
| `readings` | `<region hash, 32 hex>/<model id>` | `ReadingV1` as a map (`docs/api/test3.md` §1); validated, not written by this build yet |
| `corrections` | `<op>:<smallest anchor stroke id>:<correction id>` | `{anchor, payload, by, at}`; validated, not written by this build yet |

A stroke is on the page while `ink` holds its id. `ink_xf` and `ink_style` entries without a stroke can remain when an undo removed a stroke that another window had moved or recoloured; readers ignore them, and they apply again when a redo brings the stroke back. A stroke that is added again or imported starts without them.

Ids: the first page of a section is `first_page_id(section)` (BLAKE3, UUIDv8). Every further page and every stroke gets a UUIDv7 from the session.

## PRIVATE (one per person, never shared)

| Map | Key | Value |
| --- | --- | --- |
| `meta` | `kind`, `schema`, `created`, `user` | `"private"`, 1, ms, user id |
| `prefs` | `appearance`, `theme_light`, `theme_dark`, `handedness` | text |
| `prefs` | `presets` | four `{tool, colour, width}` |
| `prefs` | `eraser`, `gestures` | `{mode, size}`, `{two_finger_undo, barrel_erase}` |
| `positions` | course id | `{page, y, at}` |

Each preference is its own key, so two devices that change different settings both keep theirs.

## Validators (`crates/doc/src/validate.rs`)

`check_doc` runs on every document the core loads. `check_update` applies an update to a fork and checks the result; the home server will run it on every batch. They reject:

- a missing or unknown `meta.kind`, a kind other than expected, a schema that goes back, a page that changes its course;
- an update over the size limit, one that does not decode, one that builds on missing changes;
- a nested container where a plain value belongs;
- `ink`: a key that is no id, a value that is not bytes or does not decode as a stroke v1, a stroke over 512 KiB, a stroke without an author;
- `ink_xf`, `ink_style`, `ink_author`: wrong length, version, flags, a matrix that is not finite or not invertible;
- `readings` and `corrections`: a key of another form, a value that is not a map of the right shape, a reading whose model differs from its key or that breaks its limits, a correction whose key does not name its anchor's smallest stroke or whose payload does not fit its op; a reading of a newer format version and a correction with an unknown op pass while they stay below 256 KiB;
- entries of `sections`, `page_index`, `trash`, `courses`, `positions` that do not parse; a title that is not a valid title;
- private containers (`prefs`, `marks`, `identity` and so on) in a notebook or page (invariant I15).

A document whose schema is newer than the build is not checked beyond its header and opens read-only.

## SQLite (`library.sqlite`, schema version 2)

```sql
docs(id, kind, parent, owner, schema, snap_seq, shallow, bytes, hub_seq, state, updated,
     seq, tail_n, tail_bytes, rev, strokes, ink_bottom, snapshot)   -- WITHOUT ROWID
updates(doc, seq, data, peer, at)                                    -- PRIMARY KEY(doc, seq)
device_kv(k, v), meta(k, v)
```

- `kind`: 1 library, 2 notebook, 3 page, 4 private. `parent`: a page's course.
- `seq` is the last sequence number of the document's updates; `tail_n` and `tail_bytes` count the updates after the snapshot.
- `rev`, `strokes`, `ink_bottom`, `updated` are the page summary. They are written in the same transaction as the update they describe, so lists never load a page.
- `device_kv`: `core.identity` (user, device, library and private ids, created on the first start) and `prefs.device` (language, finger mode, pen helper, pen seen).

Not used yet: `owner`, `schema`, `shallow`, `hub_seq`, `state`.
