# ADR-0001: Rust server, Tauri app, local-first sync with a home server

**Status:** Accepted
**Date:** 2026-12-12
**Deciders:** SirJulss

The project was called Kladde when this was written; it is Paigares now.

## Context

Paigares today is a Python server (standard library only) and a browser UI, both on one Linux laptop:
- The UI is about 6,000 lines of tested JavaScript: pen input, layout analysis, LaTeX builder, KaTeX preview, pdf.js, handwriting PDF.
- The server stores notebooks as JSON files, runs two llama.cpp models for recognition and compiles LaTeX.

Paigares should become:
- Written in Rust.
- An app on Linux, Windows, macOS and Android. There's no iPhone/iPad version, because building one needs a Mac and none is available.
- Backed by a server the user hosts at home and reaches from every device over the internet.
- Usable without a connection: in a lecture hall with bad Wi-Fi, writing must not stop.

The constraints that shape the decision:
- **The models need a real computer.** They take about 5 GB of RAM, and a page takes around a minute on a CPU. Phones can't run them, so recognition belongs on the home server.
- **Strokes are most of the data.** Strokes are arrays of points with pressure and time, and they dominate the data size. Each edit in the UI is already "remove these strokes, add those" (`{type: 'replace', removed, added}` in `static/js/sheet.js`), and a stroke never changes after it is written.
- **Stroke ids collide across devices.** They come from one counter per notebook (`nextId`), so two devices that write offline would hand out the same ids.
- **The data stays readable and keeps working.** The files under `~/Paigares` are plain JSON on purpose, and existing notebooks have to keep working.

## Decision

### 1. One Cargo workspace, three parts

| Part | What it does |
|---|---|
| `crates/core` | Data model, file store (same format on disk as now, with the existing migrations), search (port of `server/search.py`), sync merge. No network code. |
| `crates/server` | The home server (`axum`). It has the **same HTTP API as today**, so the current UI and `tools/e2e.mjs` run against it unchanged. It adds sync endpoints, device pairing and tokens, `llama-server` supervision and recognition (port of `models.py` and `recognize.py`), and LaTeX compile (port of `export.py`). It also serves the web UI. |
| `app/` | Tauri 2 app around the existing `static/` UI. Its Rust side holds a local replica (`core`) and answers the UI's `/api/...` requests in-process, through a custom URI scheme with the same `axum` router: no TCP port, which also works on Android. A sync client talks to the home server. |

### 2. The UI stays web technology inside the native app

The UI runs in each system's own engine:

| System | Engine |
|---|---|
| Windows | WebView2 |
| macOS | WKWebView |
| Linux | WebKitGTK |
| Android | the system WebView |

All four deliver pointer events with pen pressure. The tested pen, analysis and LaTeX code is kept. Phones need their own layout (see `.claude/agents/schoenheitsbewerter.md` and the baseline review).

### 3. Local-first sync, with the home server as the hub

Every device keeps a full copy of its notebooks and works without the server. The server is the hub that devices sync through; devices never talk to each other.

- **Changes are operations.**
  - A device records what it did: strokes added or removed, a field set.
  - It pushes everything the server hasn't acknowledged, then pulls everything after its last server sequence number.
  - The server numbers operations in the order it receives them.
- **Merge rules, by kind of data:**

  | Data | Rule |
  |---|---|
  | Strokes | One register per stroke id: last writer wins, erasing writes null (a tombstone). Two devices writing on the same page offline both keep their strokes, because their ids differ. Undo puts back the same id, so it works across devices too. |
  | Stroke ids | `sequence × 1024 + device number`. A device takes the sequence after the highest in the notebook, so ids follow drawing order across devices (the sheet draws in id order) and stay far below 2⁵³. Existing ids keep working: new sequences start above them. Device 0 is the home server and any device never paired; removed devices' numbers are not given out again. |
  | Page and notebook fields (paper, format, title, settings) | Last writer wins, per field (settings per key), by a hybrid logical clock. |
  | Corrections and recognition results (`overrides`, `results`) | Last writer wins, per key. |
  | Page order | Last writer wins on the list. Pages missing from the winning list are appended by id (ids start with the creation time), so no page is lost. |
  | Deleted pages | A tombstone. A page whose strokes changed after its deletion comes back, so no ink is lost to a deletion made without seeing it. The page file still goes to `pages/.deleted/`. |

  As built (`crates/paigares-core/src/sync.rs`, `replica.rs`): every register is an op `{at, key, v}`, applied in any order and any number of times with the same result. Each device keeps a doc per notebook in `.sync/books/`, diffs every save against it, and logs the ops: the home server logs all it takes, a device its own until the server has them. Pull since 0 gives every notebook whole. An open window polls the notebook's revision; a save that meets a newer version merges the changes made since the last save onto it (`static/js/merge.js`) instead of asking.

- **Recognition and LaTeX PDFs come from the server.**
  - Offline, requests wait in a queue and the preview shows "being read".
  - The handwriting PDF is made on the device (pdf-lib) and works offline.

### 4. Network: Tailscale, plus device tokens

The home server is reached over Tailscale (WireGuard), so no port is opened on the router.
- HTTPS comes from `tailscale serve`.
- On top of that, each device pairs once with a code the server shows and then holds its own token. A lost phone can be revoked without changing the tailnet.

### 5. Builds and server setup

**App builds**

| Platform | Built by | Package and signing |
|---|---|---|
| Linux | this repository's CI or locally | .deb, .rpm, AppImage |
| Windows | GitHub Actions | MSI |
| macOS | GitHub Actions | .dmg, unsigned: no Apple developer account, so the first start needs "Open" from the context menu |
| Android | GitHub Actions | APK, signed with the user's own keystore, which is kept as a GitHub secret |

**Home server**

The home server consists of:
- one binary
- `llama-server`
- the models
- TeX Live

It ships as a Docker Compose file (recommended) and as a systemd unit, with an install script for both.

### 6. Moving over

The Python server stays until the Rust server passes:
- the existing end-to-end test
- the Python unit tests, ported to Rust

After that it is removed.

## Changes while building (2026-12-12)

- **The app serves its pages over 127.0.0.1, not through a custom URI scheme.**
  - Android's WebView does not hand request bodies to a custom scheme, and saving a notebook needs them.
  - The app now starts the same axum router on a local port and the window loads `http://127.0.0.1:<port>/`. Every platform takes the same path as the `paigares` command.
  - The only native call is `open_external`, which opens a PDF or a link in the system's viewer. The pages may call it because the app's capability lists that origin.
- **The home server only syncs by default.** At the user's request:
  - Without `--ai` it keeps the notebooks of all devices and shows them, read only. No models run on it.
  - With `--ai` it reads handwriting for the devices, and its pages can be written on in a browser.
  - Each device chooses whether it reads handwriting itself or lets the server do it.
- **Browsers log in with a pairing code**, the same kind of code as for devices, and get an HttpOnly cookie. Only requests from a loopback address count as "this computer": a Host header alone can be set by anyone.
- **Android signing.** CI signs with a key from the repository secrets when they are set (`tools/android-key.sh` makes one). Without them, it uses a key made for that build only.

## Options considered

### UI: Tauri 2 with the existing web UI (chosen)
| Dimension | Assessment |
|---|---|
| Complexity | Medium: new shell, existing UI |
| Platforms | Linux, Windows, macOS, Android from one code base (iOS possible later with a Mac) |
| Risk | Low: pen, analysis and LaTeX code are tested; WebViews support pen pressure |

### UI: everything in Rust (Dioxus or Slint)
| Dimension | Assessment |
|---|---|
| Complexity | High: drawing, formula preview (no KaTeX equivalent) and PDF display rebuilt |
| Platforms | Mobile support less mature |
| Risk | High: months before parity |

Rejected: it delays everything the user needs for a language preference in the UI layer, while all logic that touches files, sync, models and the network is Rust either way.

### Sync: purpose-built operation merge (chosen) vs. Automerge or Yrs vs. online-only
- **Automerge or Yrs** keep metadata and history per element. With point arrays that multiplies the data, and the JSON files would stop being readable. They fit text editing; the edits here are already add or remove of immutable strokes, which a set with tombstones handles completely.
- **Online-only** is simpler but fails the lecture-hall requirement.

### Network: Tailscale (chosen) vs. public HTTPS with a domain
- **Public HTTPS** needs an open port or a tunnel, certificate handling and a login exposed to the internet. Everything else in the server would have to be hardened for it.
- **Tailscale** keeps the server private and costs one small app per device.

## Consequences

**Easier**
- Writing on any device, online or not.
- Notebooks from every device show up everywhere.
- A lost device can be revoked.
- Server and app share one Rust core, so search and storage behave the same on both.

**Harder**
- The UI must work on a 6-inch phone. Today it scrolls sideways there.
- Recognition is only as available as the home server: a server that is off means "being read" until it is back.
- Each device needs Tailscale installed and signed in.
- Releases depend on GitHub Actions for Windows, macOS and Android. The macOS build can't be tested by hand.

**To revisit**
- iOS and iPadOS, if a Mac becomes available: Tauri supports it, the UI already handles Apple Pencil pointer events.
- Running recognition on a strong desktop app when no server is reachable: the server crate is a library and can be embedded.
- Partial replicas (only recent notebooks on the phone), if storage on phones becomes a problem.

## Action items

1. [x] Workspace, `core`: data model, store compatible with `~/Paigares`, search; tests ported from `tests/test_server.py` (removed with the Python server).
2. [x] `server`: today's API in `axum`, model supervision, recognition, LaTeX compile; `tools/e2e.mjs` passes against it.
3. [x] Stroke ids per device, operation log, merge, sync endpoints, pairing and tokens; merge tests for two devices writing the same page offline.
4. [x] Tauri app with the router on 127.0.0.1 (see above), sync client, settings for server address and pairing; Linux build here.
5. [x] Phone layout for the UI, checked with the beauty review on phone, tablet and desktop.
6. [x] GitHub Actions: app builds for Windows, macOS and Android, plus the server image.
7. [x] Server setup: Docker Compose, systemd, Tailscale guide (`docs/home-server.md`).
8. [x] Remove the Python server.
