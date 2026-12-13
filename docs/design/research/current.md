# Lessons from the current Paigares code: read-only audit of `/home/user/kladde`

**Scope.** I read the README, ADR-0001, `docs/home-server.md` and both reviews. I also read all first-party JS (≈5,660 lines; `app.js` alone is 1,668), `app.css` (530 lines), all Rust in `crates/` (≈8,900 lines including tests), the CI workflows, the Dockerfile, compose, `install.sh` and `tools/`. Nothing was built or run.

**Limits.**
- The shared web-search budget for this run was used up before my first query. External behaviour of Android, Tauri, nginx and Tailscale is therefore stated from prior knowledge and marked *unverified*.
- Licences and versions come from the repo's `THIRD_PARTY_NOTICES.md`; sizes come from the files on disk.

---

## 1. Feature inventory (nothing here should be lost)

**Ink and input**
- **Tools:** fountain pen with pressure, ballpoint, pencil and highlighter. Pencil and highlighter never reach the LaTeX; the highlighter draws under the ink with a multiply blend.
- **Eraser:** whole strokes, or precise (splits strokes, 3 sizes).
- **Colours and widths:** 8 ink colours, 6 custom colours, 5 highlighter colours, 3 widths per tool (`static/js/ink.js:17-43`).
- **Stylus:** the eraser end and the side button erase (`sheet.js:684-698`). Scribbling over ink deletes it (`sheet.js:858-872`).
- **Palm rejection:** touch is ignored for 500 ms after pen activity (`sheet.js:667-668`).
- **Gestures:** one finger scrolls, pinch zooms (0.25–6×), a two-finger tap undoes, a three-finger tap redoes. Finger drawing is optional.
- **Lasso:** move; scale by the corners (the stroke width scales too); drag onto another page; recolour; copy, cut, paste, duplicate, delete; and "pencil ↔ pen", which takes strokes out of the LaTeX after the fact.
- **Undo:** 400 steps across pages; it scrolls to a change that is off screen.
- **Pages:** grid, lined (with a margin line), dotted or blank paper; A4 or endless pages in one continuous stack, with page numbers and a "+ Page" button.
- **Appearance and keys:** light, dark or system theme; a full set of keyboard shortcuts.

**Organisation**
- **Home:** notebook cards with cover colour, page count and date. A card menu opens via ⋯, right-click or long-press.
- **Trash:** restore, delete forever, and an undo toast after deleting.
- **Starting points:** new-notebook form, PDF → new notebook, example notebook, help cheat sheet.
- **Page drawer:** thumbnails rendered at idle time, drag to reorder, insert pages or PDF pages.
- **Page menu:** paper, format, "in the LaTeX", duplicate, delete.
- **Notebook settings:** language (en/de), table style, author, defaults for new pages, cover colour, MinecrafTeX pixel font.
- **Search:** per notebook and across all notebooks; tolerates typos and umlauts and finds words inside compounds. It covers recognised text, PDF text and titles, and jumps to the hit with a highlight flash.
- **Saving:** autosave after a 1 s pause, only changed pages; a 409 conflict triggers a merge; the open notebook polls its revision every 4 s.
- **PDF import:** pages rendered as tiles, text extracted for search, files deduplicated by SHA-256, encrypted PDFs work.
- **Export:**
  - `.tex` file and "copy LaTeX".
  - LaTeX PDF via latexmk, pdflatex, tectonic or LuaLaTeX; the hub can compile for devices without TeX.
  - Vector handwriting PDF; endless pages are cut into A4 slices.
  - Open the folder.

**Recognition and document**
- **Units the analysis finds:**
  - *Text:* headings (underlined, larger, or numbered "2.1"), bullets, numbered lists, arrow items, nesting by indent, frames, words hyphenated across lines.
  - *Tables:* ruled grid or "+" style; booktabs or drawn lines; in number columns O reads as 0 and l as 1.
  - *Graphs:* circle, rectangle or diamond nodes; double circle = accepting state; arrow from outside = start; edges with drawn or separate arrowheads, loops, bends, edge labels → TikZ automata.
  - *Sketches:* lines, polylines, curves, ellipses, rectangles, diamonds, arrowheads, labels → TikZ.
  - *Separator rules.*
- **Environments:** keywords in English or German become numbered amsthm environments. Runs of equations with "=" become `align*`.
- **Corrections:** per unit "as formula / code (lstlisting) / freehand drawing"; per line edit or re-read as text or formula; hand-written LaTeX per unit. Margin chips show each unit's type and reading/error state.
- **Pipeline:**
  - The client rasterises each piece and reads it only after the pen has rested 700 ms. Two pieces are in flight at a time, current page first; 502/503 answers are retried.
  - The server reads with Qwen3-VL-2B. If the reading is only a formula, Uni-MuMER reads it again. Readings are cached (LRU of 2,000) with a language hint.
- **Preview:** built from the same structure as the LaTeX, with placeholders while a piece is being read. A LaTeX tab shows highlighted source; a PDF tab renders through pdf.js.

**Platform, sync and QA**
- **Platforms:** Tauri 2 apps for Linux, Windows, macOS and Android; a Linux command line that opens a Chromium `--app` window; the hub in Docker or under systemd; `install.sh` for Arch, Fedora and Debian, with a Vulkan build of llama.cpp.
- **Sync:**
  - Local-first replica with an op log.
  - Pairing codes: single use, 10 minutes, 20 wrong guesses void all open codes.
  - Device tokens are stored as SHA-256 hashes. Browsers log in with a code and get a cookie. Devices and browsers can be listed and revoked.
  - The hub is either read-only or `--ai`. Each device chooses whether it reads handwriting itself or lets the server do it.
  - Imported PDFs are synced by content hash.
  - Old Kladde folders and German ids are migrated.
- **QA:**
  - Node tests (analysis, LaTeX, merge, handwriting PDF) and Rust tests.
  - A Playwright end-to-end run with synthetic Hershey-font handwriting and the real models, plus a sync end-to-end run.
  - `tools/beauty-shots.mjs` records metrics (controls, targets under 44 px, sideways overflow, text under 12 px) for the `schoenheitsbewerter` agent.

## 2. Algorithms and data formats worth keeping

| Asset | Where | Why / how to port |
|---|---|---|
| Layout analysis with every threshold in units of S, the writing size (median glyph height). Strokes are cut into bands at blank gaps; each band's result is cached by stroke ids + rounded positions | `analysis.js:133-141, 522-563` | Works for any hand size and is incremental. Port to Rust/WASM in a worker; keep `tests/analysis.test.mjs`. |
| Shape fitting (ellipse, rectangle, diamond), RDP simplification, arrowheads as hooks or separate V strokes | `analysis.js:145-226` | Cheap and deterministic. |
| Table builder: union-find over crossing or stacked rules; columns from drawn lines plus gaps ≥1.2 S | `analysis.js:229-365` | Needs no model. |
| Graph → TikZ: concentric circles = accepting state, loop direction, bend angle snapped to 15° | `analysis.js:386-455, 753-799`; `latex.js:533-672` | |
| Fraction bar, underline, bracket and script joining (Mathboard, MIT, https://github.com/mrcal17/mathboard) | `analysis.js:620-690`; `static/js/vendor/mathboard-geom.js` | |
| One structure → both the LaTeX and the HTML preview (no LaTeX parsing) | `latex.js:140-171` | The preview always equals the export. |
| Raster targets per model: text 64 px symbols, ≤1.5 MP; math 80 px, 65,536–262,144 px²; text size = line height / 2.6 | `raster.js:7-39` | Matches each model's training images. |
| Prompts: rules in the system message (llama.cpp prefix cache); Uni-MuMER's verbatim training prompt, image first; `loose()` comparison of the two readings | `recognize.rs:22-60, 216-296` | |
| LWW-register op CRDT: `{"at":"ms.n.dev","t":"stroke","p":…,"id":…,"v":…}`, null as tombstone, page comes back if inked after a delete, order = LWW list + append unlisted pages | `crates/paigares-core/src/sync.rs:40-406`, tests at 539-658 | Applying ops is order- and repeat-independent. Port it with its tests. |
| Stroke format `{id, pts:[[x,y,p]], t, tool?, color?, width?}`; page 1000 units wide, A4 1414.2; positions rounded to 0.1 unit, pressure to 0.01 | `ink.js:4-15`, `sheet.js:709, 750` | Measured on `static/example.json`: 260 strokes, 6,953 points, 19.9 bytes per point. |
| `unitTypes` remembered by area (≥50 % overlap), not by stroke ids | `app.js:126-133, 396-403` | Survives re-analysis. Use the same idea for overrides. |
| Vector handwriting PDF with vector → image → ink-only fallback | `inkpdf.js` (tests: 496 lines) | |
| Fuzzy search: three forms per word (casefold, no accents, ae/oe/ue); banded Damerau-Levenshtein | `search.rs:98-164` | Port into a real index. |
| Atomic writes, files named by content hash, trash instead of delete, re-diff after a crash | `store.rs:144-154, 556-624`; `replica.rs:165-183` | |
| Tile renderer: 512 px tiles, LRU of 110, pool of 24 canvases; new strokes painted into existing tiles | `sheet.js:14-18, 324-458` | |
| `desynchronized` live canvas, coalesced and predicted pointer events | `sheet.js:71, 769-799` | |

## 3. Weaknesses, tech debt, bugs

**Critical**
1. **Silent ink loss with two writers on one device number** (found by reading, not reproduced).
   - Every window gets the same `nextId` (`replica.rs:226-234`) and counts on its own (`app.js:372`).
   - `rebase()` does not refresh `nextId` (`app.js:503-544`).
   - `mergePage` lets "mine" overwrite any stroke with the same id (`merge.js:46-51`).
   - Result: two windows on one computer overwrite each other's strokes. So do all browsers on an `--ai` hub, because they share device 0. That is exactly mode (a) of the rebuild.
2. **The local API has no authentication.**
   - The app serves axum on `127.0.0.1:8765` (`launch.rs:294-306`). "This computer" means any loopback peer with Host 127.0.0.1 or localhost; Origin is checked only when present, and native clients send none (`app.rs:380-418`).
   - On Android, any app with network permission could read and write all notebooks, since apps share the loopback interface (*unverified*). On desktops, other OS users could too.
   - Also `"csp": null` (`tauri.conf.json`) and IPC granted to `http://127.0.0.1:*/*` (`capabilities/default.json`).
3. **Reverse proxies.** A proxy on the same host that rewrites Host to 127.0.0.1 would make every proxied request "local", including pairing-code creation. nginx's default `proxy_set_header Host $proxy_host` does this (*unverified*); Tailscale's behaviour is unknown.
4. **TeX compile endpoint.**
   - Only `-no-shell-escape` is set (`export.rs:140`). There is no `openin_any=p` and no limit on concurrent compiles.
   - Logged-in browsers may POST arbitrary TeX even to a read-only hub (`app.rs:363-369, 702-742`). `\input` of server files would be possible.

**High**
5. **Write amplification.**
   - After every ≥1 s pause and after every recognition result, a save rewrites the whole page JSON with fsync (`store.rs:520-535`). It also rewrites the replica's per-page register file and head (`replica.rs:616-624`), `me.json`, and appends to the log.
   - Each save also uploads and writes the whole notebook's `.tex` (`app.js:325`; `app.rs:667-669`).
   - That is 6–7 fsyncs per save.
6. **The hub log grows without limit.** It is never compacted, is held in RAM in full and is read completely at start (`replica.rs:86-92, 141-148`). A pull with `since=0` builds every notebook's ops into one JSON response (`sync_api.rs:433-438`).
7. **Settings can silently reset.** If port 8765 is taken, the server falls back to a random port (`launch.rs:300-304`). The page origin changes and `localStorage` preferences (`app.js:66-76`) start from scratch.

**Medium (debt)**
- **`app.js` monolith:** global `S` and `prefs`, HTML built as strings with `innerHTML`; routing, editor, sync UI, trash and thumbnails all in one file; 4 native `confirm()` calls (`app.js:588, 1403, 1410, 1500`).
- **Themes:** only light and dark CSS variables (`app.css:7-64`). Canvas code hard-codes its colours (`ink.js:14-21, 151-172`; `sheet.js:19-21, 429, 514`; `app.js:1001`). Catppuccin or Gruvbox need a single token source first.
- **Analysis limits:**
  - A shape counts only if it is one closed stroke. A box drawn as 4 strokes becomes a table.
  - Only ellipse, rectangle and diamond: no flowchart, UML or class-diagram shapes; axes stay a "sketch" with no function plot; trees exist only as circle graphs.
  - Code is recognised only after a manual switch.
  - Quadratic or worse loops (`analysis.js:235-247, 352, 499-517`).
  - `docs/ANALYSIS.md` is referenced (`analysis.js:12`) but does not exist.
- **Unit identity:** keys are a 32-bit FNV hash of the stroke ids plus their count (`analysis.js:104-117`). A hand-written override is lost when any stroke of the unit changes. Overrides are merged across pages by key (`app.js:149`).
- **Leftovers of the Python port:** `py_repr`, `py_str`, `py_bytes_repr`, a Python-compatible base64 decoder, `splitlines` (`models.rs:566-598`, `recognize.rs:86-136`, `store.rs:233-240`, `export.rs:207-226`). The ignored smoke test still imports the removed `server/recognize.py` (`recognize.rs:586-597`).
- **Polling everywhere:** revision every 4 s, status every 2 or 15 s, sync every 30 s (`app.js:547-557, 1274`; `sync_client.rs:27`). Nothing is pushed.
- **No caching of static files:** everything is served `no-store` (`app.rs:432`). Vendored JS is pdf.worker 1.27 MB + pdf.js 474 KB + pdf-lib 525 KB + KaTeX 277 KB; the worker and KaTeX load on every visit, pdf-lib when a handwriting PDF is made.
- **Search** reads every page file for every query, even on a cache hit (`store.rs:183-189, 737`).
- **Model downloads** come from `resolve/main` and are checked by size only (`main.rs:100-136`, `models.rs:133`).
- **Pairing codes** are cut from UUIDv4 bytes, so one character has only 16 possible values (≈39 bits) (`sync_api.rs:90-96, 131-141`). The global failure counter lets anyone void all open codes.
- **Recognition requests** always carry both PNGs as base64 (`reader.js:71-77`). The server runs one model call at a time (`recognize.rs:197-199`), cannot read a stored page by itself, and its cache key is the PNG bytes, so it is per device.
- **Model download size:** two separate F16 image encoders of 819 MB each. The standard set is 5,307,646,496 bytes, the small set 3,104,928,288 bytes (`models.rs:70-105`).
- **Docker image** ships TeX Live and a CPU-only llama.cpp even for sync-only use.
- **Accessibility:** `user-scalable=no` (`index.html:5`); text under 12 px remains (latest review).

## 4. Pitfalls already hit and solved

| Pitfall | Fix | Where |
|---|---|---|
| WebKitGTK and Android WebView show no PDF in an iframe | Draw PDFs with pdf.js into canvases | `app.js:798-830` |
| Android WebView gives custom URI schemes no request bodies | axum served on 127.0.0.1 instead; `open_external` is the only native call | ADR, "Changes while building" |
| Anyone can set the Host header; DNS rebinding | "Local" = loopback peer **and** Host 127.0.0.1/localhost; Origin checked on writes; remote browsers log in for an HttpOnly, SameSite=Strict cookie | `app.rs:380-454` |
| Poppler and TeX needed for the PDF tests; WebKitGTK dev packages for app clippy | Installed in CI | `tests.yml:28-29, 41-42` |
| Encrypted or broken PDFs cannot be embedded as vectors | Each page falls back to a ~200 dpi image, then to ink only | `app.js:866-873`, `inkpdf.js:16-52` |
| Huge `pushOperators` calls overflow the stack | Chunks of 8,192 operators | `inkpdf.js:34` |
| pdf.js 6 documents have no `destroy()` | Destroy through the loading task | `pdf.js:19-22` |
| Two llama-servers on the same cores slow each other down | `--poll 0` and one model at a time | `models.rs:140-148`, `recognize.rs:197-199` |
| Uni-MuMER is sensitive to prompt and image size | Verbatim training prompt, no system message, 64–256 image tokens | `recognize.rs:57-59`, `models.rs:146` |
| In joined-up writing one stroke is a whole word, so S comes out too big | Scale text by line height / 2.6 | `raster.js:34-39` |
| Ctrl+C reached llama-server; latexmk left orphan processes | `setsid` for llama-server; kill the process group on TeX timeout | `models.rs:373-383`, `export.rs:164-205` |
| Android updates only install over the same signing key | Key from GitHub secrets, else a per-build key with a warning | `apps.yml`, "Signing key" step |
| Chromium on Ubuntu is a snap, so apt fails | Retry without it | `install.sh:132-135` |
| On Wayland the stylus can act like a mouse | `--ozone-platform=x11` via `PAIGARES_BROWSER_ARGS` | README, "Stylus on Linux" |
| Strokes from before ids existed | Negative content-hash ids, the same on every device | `sync.rs:425-438` |
| A page deleted on one device while another device drew on it | The page comes back if it was inked after the delete | `sync.rs:211-215` |
| Docker container name length | Not found in the docs or code comments; CI uses `--name ptest`. *Unverified* | – |

## 5. Performance observations

**Good, keep:**
- Tile cache, with new strokes painted into existing tiles.
- `desynchronized` live layer.
- Band cache in the analysis.
- KaTeX output cache of 4,000 entries (`app.js:94-109`).
- Thumbnails drawn in 12 ms idle slices (`app.js:981-990`).
- Search cache keyed by inode, mtime and size.
- Recognition LRU plus llama.cpp prompt cache.
- Only changed pages are saved; identical page files are not rewritten (`store.rs:850-858`).

**Hot spots:**
- Every change runs `refresh()` → `build()` over every page. It rebuilds id maps for all strokes and the whole document's LaTeX and HTML (`app.js:136-189`), so each stroke or result costs time proportional to the whole notebook. Analysis runs on the main thread, including at open.
- `paint()` draws every visible page with `shadowBlur = 12·dpr` on every frame (`sheet.js:428-434`).
- `placeMarks()` rebuilds the margin chips via `innerHTML` on every frame while scrolling (`sheet.js:551-579`).
- The live stroke is redrawn in full on every pointer move, which is quadratic per stroke. Pressure strokes cost one `stroke()` call per segment (`ink.js:130-140`).
- The eraser re-sorts the page's strokes on every move (`sheet.js:911`) and has no spatial index.
- `serializePage` deep-clones the page via JSON on each save. The merge compares strokes as canonical JSON strings (`merge.js:17-22, 48-49`).
- `/api/sync/state` clones the whole outbox just to count it (`sync_client.rs:172`).
- Throughput: each client has 2 pieces in flight, each server runs 1 model call at a time. The README says reading a full page for the first time takes about two minutes on a CPU.

---

## Recommendations for the rebuild (prioritised)

**P0: correctness and security by design**
1. Give ids a per-window or per-session space: a 64-bit client id plus a counter, or ULID/UUIDv7. Keep drawing order as a separate sort key. Make "two windows on one device" and "two browsers on the hub" the first sync tests (extend `tools/sync-e2e.mjs`).
2. Talk between UI and core over Tauri IPC, with no open TCP port on Android. If HTTP stays on desktop, require a random per-launch token. Set a strict CSP and scope the capability to the exact origin.
3. Authenticate every client with a token and never trust the Host header. Bind compose to the Tailscale IP by default. Document how proxies must be configured.
4. Sandbox TeX: `openin_any=p` and `openout_any=p` in the environment, a queue of 1–2 jobs, and compile only server-generated documents.
5. Pin model files by Hugging Face revision and SHA-256.

**P1: data and sync**
6. Store a library in SQLite (public domain; licence from memory) with WAL. Keep strokes as compact delta + varint blobs; my unverified estimate is 4–6× smaller than 19.9 bytes per point. Append instead of rewriting pages. Keep a readable JSON export, which the ADR requires.
7. Port the LWW ops from `sync.rs` with their tests. Add per-notebook sequences, log compaction and snapshots, paged initial transfer, push over SSE or WebSocket, and a bound on clock skew.
8. Treat search index, LaTeX and results as derived data and stop syncing `index`. Use 64-bit content keys. Anchor overrides by area, like `unitTypes`.

**P2: recognition and analysis**
9. Run the analysis in one Rust core compiled to WASM for a client worker and natively on the server. Send strokes instead of PNGs, so the server can re-read and re-analyse stored pages.
10. Add new units: merge multi-stroke rectangles before table detection; flowchart shapes; UML class boxes with compartments; axes plus a curve → pgfplots; trees; matrices; code detection. Write the missing `ANALYSIS.md` as a spec with fixtures from real handwriting.
11. Keep the current stack with its recorded licences and sizes:
    - llama.cpp at `e73bdeb` (MIT).
    - Qwen3-VL-2B Q8 2.65 GB / Q4 1.55 GB (Apache-2.0).
    - Uni-MuMER 2.65 GB / 1.55 GB (Apache-2.0).
    - KaTeX 0.16.22 (MIT), pdf.js 6.5.438 (Apache-2.0), pdf-lib 1.17.1 (MIT), MinecrafTeX (MIT code, OFL font).

    Check whether one shared image encoder or a priority queue across devices removes the duplicated 819 MB encoder.

**P3: UI**
12. Build from components with design tokens that both CSS and canvas consume (one theme file → CSS variables + canvas palette), so popular themes become a data change. Replace `confirm()` with in-app dialogs and undo.
13. Render strokes as outline polygons (perfect-freehand style, MIT; *unverified*). Draw the live stroke incrementally, cache page chrome, and move persistent margin chips with transforms.
14. Serve static files with hashed names and `immutable` caching.
15. Keep beauty-shots and the rater as the gate for 9/10 rounds. Add the missing states: empty, loading, error, offline, pairing.

## Open questions and risks
- Is bug 3.1 reproducible? It should be the first test of the rebuild, and it decides the id scheme.
- Are Tauri 2 IPC payloads on Android large enough for page saves? *Unverified* here.
- What Host header does `tailscale serve` send to the backend? *Unverified*; it decides 3.3.
- Can phones run local AI at all? Today's models need 3–5 GB of RAM, and the ADR already ruled phones out, so mode (b) on phones needs smaller models.
- Every existing `~/Paigares` notebook, and its `.sync` state, must import without loss: strokes, results, overrides, `unitTypes`, `bg` and `bgIndex`.
- Web verification was not possible in this run. Every statement marked *unverified* needs a follow-up check.
