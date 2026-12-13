# Review of the drafts: engineering

Cross-check of the four drafts from the engineering side, written on 2026-12-13 before the plan was integrated. The critique came back as JSON; this file renders it as Markdown. The wording of every requirement, gap, problem, fix and finding is unchanged; only headings, the table and the counts were added.

The critique names the drafts directly: Spec ([product-spec.md](../product-spec.md)), Architecture or Arch ([architecture.md](../architecture.md)), UX ([ux-design-system.md](../ux-design-system.md)) and Process ([process.md](../process.md)). Issue ids start with B for blockers, M for major and m for minor findings.

The plan ([docs/plan.md](../../plan.md)) resolved these findings. Where this review and the plan differ, the plan wins.

## Requirement coverage

26 requirements: 9 covered, 17 partial.

| # | Requirement | Verdict | Gap |
|---|---|---|---|
| 1 | Tauri 2 apps for Linux, Windows, macOS and Android (phone and tablet) | partial | Linux pen input depends on SP-PEN-LINUX. Its fallback (Chromium --app plus a loopback server) is not Tauri and breaks the 'no HTTP server in apps' rule (Arch §12, Process §10). The Android renderer-recovery mechanism is unproven (see M10). AppImage bundles LGPL libraries (M17). macOS is mouse-only, which the owner's devices allow. |
| 2 | Any browser, iPad included, through the home server's web UI | partial | WsBackend keeps no client outbox, so strokes are lost when the WebSocket drops (M7). WireGuard-only setups cannot log in because the __Host- cookie needs HTTPS (M16). The default web mode contradicts the Spec (m4). |
| 3 | Offline first; the home server is optional and reached over Tailscale/WireGuard | partial | A single rejected update leaves a document unsyncable forever (B2). Power loss can lose committed strokes (M12). |
| 4 | Two server modes by configuration; each device chooses where its handwriting is read | covered | Mode (b) has no job lease, so two devices read the same regions (m11). The web default is wrong (m4). |
| 5 | Open-source models only, no cloud; weights trained on non-commercial data never bundled | covered | Uni-MuMER is an opt-in download only. MiniCPM-V 4.6's Apache-2.0 licence is unverified; check it in SP-MODELS. |
| 6 | Phone mainly for reading, search, flashcard review, board photos and small corrections | partial | Phones hold only notebooks used in the last 14 days, so offline review of due cards across all courses is impossible (M8). Uploads stall when the app is in the background (M11). pg:// copies whole files into the Java heap (M9). |
| 7 | Several people work on one document through the home server (at minimum designed in) | partial | Attribution can be spoofed and split pieces get the wrong author (M15). Joining a classmate's server uploads the whole library (M4). Concurrent corrections lose the earlier one, against Spec §6.5 rule 5 (m3). Marks are shared, not private (M1). Presence UI differs in Spec, UX and Process. |
| 8 | Board photo (v1) | partial | No background upload (M11). Original retention conflicts between Spec and Arch; EXIF orientation is not applied; wry's temp JPEGs leak; the CAMERA prompt is not in the tap count (m8). |
| 9 | Flashcards with FSRS (v1) | partial | Spec has 2 rating buttons, UX and Process have 4 (m5). Card suggestions duplicate across devices (B3). Phone holding rule (M8). No rule says who refreshes card text after a correction (M8). |
| 10 | Audio not in v1, but stroke start/end times and per-point times kept | covered | The codec details differ between Arch (0.5 ms dt, 10-bit pressure) and Process (ms dt, 8-bit). Freeze one codec (B1). |
| 11 | German and English from the start, following the system language, switchable | partial | Spec §8.2 and UX §9 are two binding glossaries that contradict each other, and UX uses 'Wiederherstellen' for both Redo and Restore (m6). |
| 12 | Common themes (Catppuccin, Gruvbox, …) plus a house theme | covered | 19 variants with a blocking contrast gate. Only the ink set differs between documents (7 vs 8 inks, B1). |
| 13 | Content: formulas and maths, tables, diagrams, running text and lists | covered | Geometry kernel plus label reading, with TikZ, SVG and Mermaid renderers from one graph JSON. |
| 14 | Owner's examples: flowchart, UML class diagram, function graph, code snippet | partial | Exact plot is v1 in Spec and Process but v1.x in Arch §4.8 and UX §6 (M22). Spec uses tree-sitter (usable in the Rust core); Arch uses Lezer (UI only), so the server cannot check code readings in mode (a). |
| 15 | More organisation: semester, course, lecture time windows, exercise sheets, marks, outline, search | partial | Auto-created sessions and semesters duplicate (B3). The window rules differ (m1). Marks sit in shared documents (M1). Server search lacks PDF slide text (m13). UX has no exercise-sheet or hand-in screen (M22). |
| 16 | Minimal UI usable with pen and fingers only; every control questioned | covered | Action registry with 8/12/12 budgets checked in CI; every gesture has a visible alternative. |
| 17 | Beauty and practicality rounds that only proceed at 9/10 | partial | Process's automatic caps (≤3 font sizes and ≤2 radii per screen, 32 px mouse targets) contradict UX's system (≤5 sizes, ≤2 radii per surface, 40 px), so screens would be blocked for no reason (m7). The owner's time for blocked-screen decisions is not scheduled (M20). |
| 18 | Continuous performance work | partial | No latency budget row for Linux/WebKitGTK (M5). One recognition budget for all block kinds (M6). The real Tauri/WebKitGTK path is never measured (M21). No integrated 4 GB phone memory spike (M24). |
| 19 | Recurring bug hunting and fixing | covered | Weekly hunts, a regression test before every fix, failure-injection days, 14 invariants. Add the rebase invariant I15 (B2). |
| 20 | Installed UI/UX skills used at every gate | covered | Process §6 and UX §11 map the skills to phases. |
| 21 | Licences: MIT app, permissive bundled dependencies, GPL only as separate programs | partial | AppImage bundles LGPL WebKitGTK/GTK (M17). Typst's embedded fonts are GUST and Bitstream Vera (M18). The Tectonic bundle (M19). deny.toml needs exceptions for Tauri's own MPL-2.0 and CDLA dependencies (m9). |
| 22 | Security: no local HTTP, device tokens, pairing, TeX sandbox, strict CSP, several users | partial | Tailscale header trust is on by default and keyed to the listener type (M13). Deep links can start pairing with another server (M14). Peer and attribution spoofing (M15). |
| 23 | Data safety: stroke on disk ≤50 ms, trash, history, backups with verify, export everything | partial | synchronous=NORMAL survives kill -9 but not power loss or an OS crash (M12). |
| 24 | Performance on 4 GB Android phones (≤350 MB, TTFD ≤2 s) | partial | Session plus main replicas double the documents in memory (m10). pg:// copies whole bodies (M9). The on-device AI runtime inflates the APK (m12). |
| 25 | Concrete plan up front; spikes with exit criteria; milestone order | partial | Two incompatible plans (B1). Spike exit criteria disagree and some spikes are missing (M24). Calendar conflicts with holidays and exams; owner time underestimated (M20). |
| 26 | New repository; the owner does repo creation, tags and secrets | covered | The rename sequence is sound. The required-checks setup deadlocks PRs (m15). |

## Issues

43 issues. Each has an id, a severity, the documents it concerns, the problem and the proposed fix.

- **Blocker** (3): B1, B2, B3
- **Major** (24): M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11, M12, M13, M14, M15, M16, M17, M18, M19, M20, M21, M22, M23, M24
- **Minor** (16): m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11, m12, m13, m14, m15, m16

### B1 (blocker)

**Documents:** Architecture §2, §3, §4.3, §14, §16; Process §1 (M0 spikes, ADR table), §3.1, M1; UX §8.6, §8.9, §12

**Problem**

Architecture and Process are two incompatible build plans.

(1) Milestone order: Arch §16 builds geom and recognition in M2, server and sync in M3, the importer in M5. Process builds sync, server, web and the importer in M2 and recognition in M3.

(2) Spike IDs collide: 'after spike S5' means the PDF engine in Arch and scratch-out in UX. Arch S4 (Android IPC), S10 (llama on Android) and S11 (iPad) have no Process equivalent.

(3) ADR numbers collide: Arch ADR-0003 is the ink engine, Process ADR-0003 is data/ids/sync; 33 ADRs against 13.

(4) Crates differ: geom/doc/store against layout/api.

(5) Stroke codec v1 differs: Arch §4.3 has 10-bit pressure, dt in 0.5 ms and teal as colour id 6; Process S3 has 8-bit pressure and ms deltas.

(6) Spatial index: uniform grid against rstar 0.14.0.

(7) UI font: Inter (Arch, Process M1) against Atkinson Hyperlegible Next (UX).

(8) Ink set: 8 inks with teal against 7 (UX).

Parallel agents would build two systems, and S3's ≤5 B/point gate cannot hold for both codecs.

**Fix**

Before M0 day 1, publish one docs/plan.md.

- Arch owns crates, formats and the ADR index. Renumber Process ADR-0012/0013 as Arch ADR-0034/0035.
- Process owns milestones and gates; UX owns tokens, fonts and inks.
- Adopt Process's order: sync in M2 before recognition in M3, because readings are synced data and mode (a) needs the server. Rewrite Arch §16 to match.
- Name spikes by topic: SP-PEN-LINUX, SP-INK-ANDROID, SP-LORO, SP-IPC-ANDROID, SP-PDF, SP-MODELS, SP-PHONE-AI, SP-TAILNET, SP-RENDERER, SP-LLAMA-ANDROID, SP-IPAD, UX-CAMERA, UX-TNUM, UX-2FTAP, UX-SNAP, UX-SCRIBBLE, UX-MARKS, UX-GLARE.
- Freeze codec v1 as Arch §4.3, with id 6 reserved as 'teal, 0.3 import only, not offered'.
- Use the uniform grid and Atkinson Hyperlegible Next.

### B2 (blocker)

**Documents:** Architecture §6.3, §6.9, §6.10; Spec §7.3 (removing access); Process §3.2 (I8)

**Problem**

One rejected batch leaves the document unsyncable on that device for good.

- A peer's Loro changes form a causal chain, so every later change from that device depends on the rejected ops. The server's import leaves them pending.
- Want{vv} resends the rejected batch on every reconnect.
- After a restart the new peer still depends on the local frontiers, which include the rejected ops.
- Arch §6.9's 'fixed by an app update' cannot work: the ops are in the history.

Triggers are ordinary: an editor downgraded to viewer while offline (Spec §7.3), the 16 MiB and 500-item caps, or a validator tightened in a newer server image. Meanwhile local edits pile up behind a 'sync blocked' diagnostic.

**Fix**

1. Version validators with `protocol`. A server never rejects anything an accepted client version can produce; it raises min_client first.
2. Add a Rebase{doc} flow:
   - fetch the server snapshot;
   - compute a semantic diff of local-only state (ink keys, ink_xf, ink_style, items, corrections, LoroText as plain text);
   - replace the local replica;
   - re-apply the diff as new ops under a fresh peer.

   Changes the user's role forbids go to a private 'Konfliktkopie' page in the user's own notebook.

3. RoleChanged and Revoked events trigger the rebase at once.
4. Add a proptest scenario with a rejecting server and invariant I15: after a rebase no document is sync-blocked and no local stroke is lost.

### B3 (blocker)

**Documents:** Architecture §4.2, §4.6, §15 (steps 2 and 5); Spec §4.1–4.2, §7.2

**Problem**

Automatically created structure gets duplicated across devices and users.

- Loro assigns tree node ids from the creating op: `LoroTree::create(parent) -> LoroResult<TreeID>` (loro main, crates/loro/src/lib.rs:2602). Arch stores semesters, sessions and pages as tree nodes.
- Spec creates sessions automatically ('Opening a course during its slot opens today's session, creating it if needed'), as well as semesters and pages.
- Arch §4.6 stores `suggested` cards with random CardIds on whichever device derives the blocks.

Convertible and tablet offline in the lecture hall, or Lena and Jonas opening the shared course at 10:15, therefore produce two 'VL 9' sections and duplicate card suggestions.

Arch §15 claims that importing 0.3 on two devices 'merges without duplicates'. That is false: each device creates its own library node and its own 'Imported' section pointing at the same documents.

**Fix**

Give every automatically created object a deterministic id and keep it in a Map, not a Tree.

- `sections: Map<SectionId,{kind,date,slot,title,order}>`, with SectionId = BLAKE3(notebook‖date‖slot‖kind)[..16] for slot sessions. Only an explicit 'New lecture' gets a UUIDv7.
- `page_index: Map<PageDocId,{section, order:fractional}>`.
- The semester is derived from dates, as Spec §4.1 already says; it has no node.
- Library entries go in `Map<DocId,{folder,order}>`. Keep LoroTree only for folders the user creates.
- Session numbers are derived (ordinal per kind, by date) unless the user overrides them.
- Card suggestions are derived and never stored. An accepted card's id is hash(notebook, block anchor), so two accepts converge.
- Proptest: 2–5 replicas open the course offline in the same slot and end with exactly one section.

### M1 (major)

**Documents:** Architecture §4.2 (PAGE.marks, NOTEBOOK.meta.export), §4.5, §4.7; Spec §4.4, §7.3 (private/shared table), §9

**Problem**

Data the Spec defines as private is stored in shared documents.

- Marks live in the shared page document. Every member can read them and delete them (LWW delete), and 'others' marks behind a filter' contradicts 'Marks are private to each person'.
- Viewers cannot write page documents, so 'Can view: … set private marks' is impossible.
- `export.author` sits in the shared notebook meta, so the last person to export puts their name on everyone's hand-in header. Spec §9 keeps name and student ID per person.
- 'Hide card for me' (Spec §7.2) has no field anywhere.

**Fix**

Move per-person data into the PRIVATE document:

- `marks: Map<MarkId,{page, anchor, kind, done, at}>`;
- `hidden_cards: Map<CardId, at>`;
- `identity: {name, student_id}`.

Margin symbols drawn by hand become private marks of the stroke's author. The server's search filter joins the user's own private document. The validator rejects a `marks` key in page documents. Group members and their student IDs stay in the sheet section, since the group shares them.

### M2 (major)

**Documents:** Architecture §4.5, §4.9, §7 (capabilities `kernel`); Process M2 (importer) vs M3 (layout)

**Problem**

No rule covers differing kernel versions, although readings are keyed by kernel-derived regions.

- The region hash covers the block's member stroke ids, and blocks come from the device's kernel. A phone, a convertible and a server image on different app versions segment pages differently.
- They then read the same ink twice (duplicate CPU work), readings are orphaned, and corrections re-attach differently on each device, so the typeset view differs per device.
- Process M2 imports 0.3 `results` before the kernel exists (it arrives in M3), so imported readings have no region hash and will be orphaned.

**Fix**

- Make the kernel version part of compatibility. The server announces `kernel`. A client with an older kernel never writes readings and shows 'Update Paigares to read'. Readings carry `kernel`, and a device writes a reading only when its kernel is at least the highest kernel seen in that document.
- Run a CI golden over the doc zoo that reports the share of regions whose membership changes in a kernel bump. Gate: ≤5% per release, otherwise ship the bump with a P3 re-read.
- Import 0.3 results as `hint` entries anchored by area plus stroke ids. A hint seeds the reading of the overlapping region without a model call.
- Move importer acceptance to after M3, keeping only the stroke-count test in M2.

### M3 (major)

**Documents:** Architecture §6.9 (failure table), §5.1; Process §3.2

**Problem**

Several failure modes are missing from Arch §6.9 and from the invariants:

- a restored server backup lacks blobs uploaded after it, while phones have already evicted them;
- a server-side document cache policy;
- live change notifications for documents a client holds but has not joined.

After a restore, only a desktop that holds everything can re-upload. With no such desktop, photos are lost even though the 'no full copy' warning exists.

**Fix**

- Phones evict a blob only after the server confirms it is in a backup newer than the upload (the manifest's hashes), not merely acknowledged.
- Add a server LRU of loaded documents (256 documents or 128 MiB).
- Push DocChanged for every readable document on the user's changes feed while connected.
- Add I16: after a backup restore, every blob referenced by a live document is present again once all devices have reconnected.

### M4 (major)

**Documents:** Architecture §6.10 (offline first, server later), §4.7 (device_kv: one server URL + token), §12; Spec J5

**Problem**

Joining a classmate's server uploads your whole library to it.

- A device pairs with exactly one server.
- On first pairing, Arch copies all of the device's tree entries into that server's library.
- Arch §12 says the admin can read every note.

In J5, Lena joins the owner's server, so all her other courses move there, and away from her own server if she runs one. Adding a second server per device later would mean rewriting the library model.

**Fix**

v1 rule: one server per device, but the pairing screen says 'N courses will be uploaded to <server name>', with a toggle per course.

- Courses switched off are `local_only`: the client never joins their rooms.
- `local_only` courses live in a device-local library section, so their titles never reach the synced library document.
- Reserve `home: ServerId` in every library entry now, so own server plus a friend's server can come later without a migration.

### M5 (major)

**Documents:** Architecture §10, §16 (S1); Process M0 S1, §2 row 3, §10 (Security); Spec §2.3

**Problem**

The main writing device's latency risk has no budget and no criterion.

- R1 runs WebKitGTK. There `desynchronized` has no proven effect [research:ink §1], and pen events reach JS through `eval` on the GTK main thread.
- Process row 3 adds +1T only for 'WebKit shells (macOS, Safari on iPad)', not Linux.
- Arch's S1 exit criterion has no camera latency at all.
- The fallback, Chromium --app, needs a loopback HTTP server. That contradicts Arch §12, ADR-0017 and Process §10 ('no app contains an HTTP server'), and it is not Tauri, which is fixed scope.
- Chromium's `desynchronized` covers ChromeOS and Windows only [research:quality §2], so the fallback may not be faster on Linux.

**Fix**

SP-PEN-LINUX measures camera latency on R1 for both WebKitGTK plus the helper and Chromium --app, on the same rig, 30 strokes each.

- Linux budget: p50 ≤ 3T+7 ms (57 ms at 60 Hz), p95 ≤ 4T+7 ms.
- Pick the faster path.
- If Chromium wins, record an owner decision with two named exceptions:
  - to 'Tauri on Linux';
  - to the no-HTTP rule: the loopback listener binds 127.0.0.1, uses a per-launch 256-bit secret in the URL fragment, checks Origin on every request and WebSocket upgrade, and exists on Linux only.

### M6 (major)

**Documents:** Architecture §7 (Automatic order), §8 (Contention); Spec §6.2; Process M3 exit

**Problem**

Local recognition will compete with the pen on R1, and nothing measures it.

- Automatic prefers 'This device' on desktops.
- llama-server runs with threads = physical cores − 1 at nice 10.
- llama-server's `--poll` defaults to 50, i.e. busy-waiting (/home/user/tools/llama.cpp/tools/server/README.md:44). `--prio` exists (README:43).
- A 2–4 s job started between lines keeps running while the student writes the next one.
- Process M3 only asks for 'no frame over 50 ms while recognition runs', which is far weaker than row 1 (p95 ≤ 4 ms).

**Fix**

- Spawn with `--poll 0 --prio -1`, plus nice 10 (BELOW_NORMAL on Windows).
- Use threads = max(1, physical/2) while a pen session is active (a pen-down within the last 5 s), all threads otherwise.
- Add to SP-PEN-LINUX and SP-INK-ANDROID: rows 1 and 3 hold with a recognition job running (p95 ≤ 4 ms; camera median within +1T of the idle value).
- If R1 misses this, Automatic prefers the home server whenever mode (a) is reachable.

### M7 (major)

**Documents:** Architecture §1, §3 (WsBackend), §6; Process M2 (Web UI)

**Problem**

Browser and iPad writes can be lost.

- In Arch, the browser is a thin WsBackend client and its session replica lives on the server; nothing is buffered in the browser.
- Process M2 says 'Open documents are buffered in IndexedDB', which Arch does not design.
- Lecture-hall Wi-Fi drops are the normal case, and the iPad is a writing target in mode (a).

**Fix**

WsBackend keeps an IndexedDB outbox of commands with idempotency keys (AddStrokes is idempotent because stroke ids are UUIDv7).

- Show 'n strokes waiting' through status.offline.
- Replay the outbox on reconnect; the server deduplicates by stroke id.
- Add a Playwright test that cuts the WebSocket during 200 strokes and expects zero loss.
- Document that closing the tab while offline loses the outbox until the v1.1 offline web app.

### M8 (major)

**Documents:** Architecture §4.2 (NOTEBOOK.cards), §4.6, §6.4; Spec J4, §7.2

**Problem**

The phone cannot review all due cards offline, and the card text has no owner.

- Cards live in notebook documents, but phones hold only notebooks used in the last 14 days (Arch §6.4). Spec J4's '23 cards due' mixes all courses, so the count and the review are incomplete offline.
- A card's back needs an ink crop, which requires the page document or a blob.
- Arch stores front/back strings, yet Spec says 'a corrected reading updates the card' without saying which device rewrites the strings. Viewers cannot.

**Fix**

- Phones always hold every notebook document (structure plus cards, which are small) and the private document. Page documents stay limited to 14 days.
- At accept time, render the ink crop into a blob (`cards.ink`) and pin the crops of due cards in the phone cache.
- Card text is a snapshot taken at accept. Any editor device that holds the page rewrites it when the anchored block's chosen reading changes, and writes only if the value differs.
- Viewers render the text live from the anchor when they hold the page, otherwise from the snapshot.

### M9 (major)

**Documents:** Architecture §1 (pg://), §5.2, §11 (PDF pages), §12 (≤512 MiB PDFs); Spec §3.5 (≤350 MB)

**Problem**

On Android, every pg:// response is copied whole into the Java heap.

- wry builds each request with an empty body (wry-0.58.2/src/android/binding.rs:177) and copies the entire response body into a Java byte[] wrapped in a ByteArrayInputStream (binding.rs:257-261).
- pdf.js begins with a plain GET before it switches to range requests, so a whole PDF is materialised in Rust and then in Java.
- Imports are allowed up to 512 MiB, while the Java heap on a 4 GB phone is roughly 256–512 MB.

**Fix**

- On Android, serve PDFs to pdf.js through `PDFDataRangeTransport`, fed 256 KiB chunks over a Tauri Channel. Raw Rust→UI payloads above 1 KiB already take the fetch path (tauri-2.13.0/src/ipc/channel.rs:36-38).
- Cap pg:// responses at 4 MiB and answer Range requests with 206 (wry already corrects 206 skips, RustWebViewClient.kt:174-202).
- Add to SP-IPC-ANDROID: open a 200 MB PDF on the 4 GB emulator while staying within row 8.

### M10 (major)

**Documents:** Architecture §10 (Android plugin item 3), §16 (S9); Process M0 S2

**Problem**

The renderer-recovery mechanism, as specified, cannot work.

- wry 0.58.2 does lack the override (RustWebViewClient.kt:21-217). But 'then rebuilds the WebView' has no supported path: Rust creates the RustWebView through JNI, WryActivity holds it in `lateinit var mWebView` (WryActivity.kt:36, 60-81), and Tauri keeps its own handle.
- A runtime wrapper around webViewClient also silently drops any override wry adds later.
- wry already supports build-time injection through `WRY_RUSTWEBVIEWCLIENT_CLASS_EXTENSION` (wry build.rs:57-87, placeholder at RustWebViewClient.kt:216). However, tauri-cli strips WRY_*_CLASS_EXTENSION variables from its own environment before `android build` and `android dev` (tauri-cli mobile/android/mod.rs:851-857, build.rs:142).

**Fix**

- Inject `override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean` through the class-extension variable, set in `.cargo/config.toml [env]`. That cargo [env] reaches wry's build script is unverified and is the first SP-RENDERER check. Fallback: a pinned `[patch]` fork of wry.
- Recovery: return true, then restart the process (relaunch intent, then `Process.killProcess`) and restore page and scroll from `positions`.
- Exit criterion: same page within 2 s, 20 of 20 runs, no acknowledged stroke lost.
- Send the change upstream to wry.

### M11 (major)

**Documents:** Architecture §10 (Android plugin), §6.7; Spec J2 (photo on the convertible ≤5 s p95), §7.1

**Problem**

A board photo stops syncing once the phone goes into the pocket.

- The upload runs on Tokio inside the app process.
- Android freezes cached background apps shortly after they leave the foreground (Android 14+; timing unverified).
- No Kotlin component schedules background work.

The ≤5 s photo-to-convertible budget therefore holds only if the student keeps the screen on.

**Fix**

- The Android plugin enqueues WorkManager expedited work (or a short foreground service of type `dataSync`) in `onStop` whenever uploads or outbox updates are pending, and calls into the core to flush them.
- SP-INK-ANDROID exit criterion: with the screen turned off 2 s after the shutter, the photo is on R1 within 5 s p95 over 20 runs.

### M12 (major)

**Documents:** Architecture §5.1 (Durability); Spec §1.5, §3.5; Process §2 row 9, §3.1

**Problem**

Surviving `kill -9` is not the same as surviving power loss.

- With WAL and synchronous=NORMAL, a committed transaction can roll back after power loss or an OS crash.
- Arch issues a FULL commit only on pause, blur and lecture end.
- A convertible whose battery dies mid-lecture is realistic, yet Spec promises 'on disk ≤50 ms after pen-up'.
- The kill harness only tests `kill -9`.

**Fix**

- Use synchronous=FULL together with the existing ≤50 ms group commit, so one fsync covers each batch. SP-LORO measures fsync p95 on R1 and R2; gate ≤20 ms.
- If that misses, keep NORMAL and fsync the WAL every 2 s while writing.
- Add a power-cut test: hard-reset a QEMU VM (`system_reset`) during a writing replay, 50 runs, losing at most one batch.

### M13 (major)

**Documents:** Architecture §7 ([server] trust_tailscale_headers), §6.10 (rate limits), §12; Process M0 S6

**Problem**

Trust in identity headers is tied to the listener type, not to tailscale serve.

- `trust_tailscale_headers = true` is the default and is 'honoured only on a unix: listener'. Any other reverse proxy pointed at that socket (nginx, Caddy) forwards client-supplied Tailscale-User-* headers.
- tailscale serve strips and sets those headers only for its own traffic (tailscale ipn/ipnlocal/serve.go:1183-1214). It also sets X-Forwarded-For (serve.go:1173-1181).
- Behind the unix socket there is no peer IP, so the '20 failures per IP per hour' limit cannot work.

**Fix**

- Default to false; the compose profile `tailscale` sets it to true.
- Put the socket in a volume that only the tailscale sidecar mounts, mode 0660, group 10001.
- The server refuses to start with trust=true if the socket is world-accessible.
- On that listener, key rate limits by X-Forwarded-For; elsewhere by code and device.
- SP-TAILNET adds a test that a header forged through a second proxy is rejected.

### M14 (major)

**Documents:** Architecture §6.10 (QR paigares://pair), §12; Spec §7.3 (invites); Tauri deep-link plugin

**Problem**

Links can start pairing with an arbitrary server.

- Any web page or message can open `paigares://pair?s=<url>&c=<code>&fp=<fp>`.
- First pairing uploads the device's library (Arch §6.10), so a crafted link phishes all notes to an attacker's server.
- The 7-day invite link (Spec §7.3) also reuses the 40-bit, 10-minute device code design.

**Fix**

- A deep link only opens the Pair screen pre-filled.
- Connecting needs an explicit 'Connect to <name from /hello> (<host>)' tap, which shows the certificate fingerprint whenever the host is not *.ts.net, plus the upload summary from M4.
- Reject `s=http://` without `fp`.
- Invites use 128-bit tokens in the link or QR. The 8-character code stays only for 10-minute device pairing.

### M15 (major)

**Documents:** Architecture §4.1 (peers map), §4.8 (precise eraser), §6.3 (validators); Spec §7.3 (author per stroke, undo per person); Process §3.2 I8

**Problem**

Attribution can be forged and is wrong after erasing.

- The `peers` map is written by clients ('once per peer').
- The validators check only sizes, kind/schema, and that ink decodes.
- Peer IDs are visible to every member, so a collaborator can overwrite peers[p] or emit changes under someone else's peer, falsifying author colours, 'Lena wrote on 2 pages' and per-person undo filters.
- A precise erase writes the pieces under new keys from the eraser's peer, so Lena's ink becomes Jonas's, although the Spec says every stroke records its author.

**Fix**

- The server keeps `peers(peer PK, user, device, first_seen)` and binds an unknown peer to the authenticated connection on its first change.
- Reject batches containing changes from a peer bound to another user.
- The validator allows peers[p] to be written only by changes from p whose value.user equals the authenticated user.
- Add `ink_author: Map<StrokeId, UserId>`, written once, with split pieces copying the original author.
- Extend I8 with spoofing cases.

### M16 (major)

**Documents:** Architecture §6.2, §12 (plain HTTP inside WireGuard); Spec J5 (WireGuard peers); [research:sync §1.5]

**Problem**

Browsers cannot work over plain WireGuard.

- Arch allows plain HTTP inside WireGuard, but the `__Host-pg_s` cookie requires Secure (HTTPS).
- Service workers, getUserMedia and similar APIs need a secure context.
- Spec J5 offers classmates a WireGuard peer. Such a friend's browser, or an iPad, cannot sign in at all, and nothing tells them why.

**Fix**

Decide that browsers are supported only over HTTPS: through `tailscale serve`, or an own domain with an ACME DNS-01 certificate (document Caddy).

- WireGuard-only users use the apps, with TLS and the fingerprint from the QR pinned (the `fp` field), never plain HTTP.
- On http, the server answers browser logins with a clear page explaining the HTTPS requirement.

### M17 (major)

**Documents:** Process §7 (Artifacts), §2 row 14, M1 (Builds); owner licence rule

**Problem**

The AppImage would bundle LGPL libraries.

- Tauri's AppImage bundler copies WebKitWebProcess, WebKitNetworkProcess and the webkit2gtk injected bundle, and runs linuxdeploy's gtk plugin (tauri dev, crates/tauri-bundler/src/bundle/linux/appimage/linuxdeploy.rs:155-161, 203-204).
- WebKitGTK and GTK are LGPL-2.1+, which is not on the owner's permissive list.
- Such AppImages are typically 70–100 MB (unverified), against the 'desktop installer ≤30 MB' budget.

**Fix**

Owner decision in M0. Recommended: drop the AppImage and ship deb, rpm and an AUR PKGBUILD for CachyOS, with Flathub later; all of them use the system WebKitGTK, so nothing LGPL is bundled.

Alternative: allow 'LGPL-2.1+ system libraries, dynamically linked, unmodified' as a named exception and give the AppImage its own budget (≤110 MB).

### M18 (major)

**Documents:** Architecture §2 (Fonts, Typesetting), §9; UX §8.9 ('TeX view = what the PDF will look like'), decision 8; Process S5

**Problem**

The PDF fonts have licence problems, and screen and PDF will not look alike.

- typst-assets' `fonts` feature (pulled in by typst-kit's embedded fonts) embeds NewCM10 and NewCMMath (GUST font licence, from memory) and DejaVuSansMono (Bitstream Vera licence) next to Libertinus Serif (typst-assets src/lib.rs, fonts()).
- It contains no Libertinus Math.
- Typst maths needs an OpenType MATH font, so KaTeX's fonts (covered by KaTeX's MIT LICENSE, katex-0.19.1 package/LICENSE) cannot be used in the PDF.
- UX promises a Computer Modern typeset view identical to the PDF, while Arch picks Libertinus or STIX Two for the PDF.

**Fix**

- Build Typst without embedded fonts (default-features off), vendor Libertinus Serif and Math (OFL), and add an xtask that scans the licence (name table IDs 13/14) of every embedded font file. cargo-deny does not see `include_bytes!`.
- Ask the owner to allow GUST-licensed fonts, unmodified, for NewCM. Recommended: the PDF then matches the KaTeX Computer Modern look students expect.
- Otherwise, change the UX copy to 'same content and layout', not the same fonts.

### M19 (major)

**Documents:** Architecture §9 (S5 fallback), §2 (Typesetting); Process M0 S5 (fallback in-process); Spec §2.3

**Problem**

Tectonic is not a viable fallback for the apps.

- It runs XeTeX only [research:stack §6].
- It needs a self-hosted TeX Live 2024 bundle with LPPL, GPL and GUST content, which Paigares would then redistribute. That collides with 'GPL only as separate programs' and with the font decision in M18.
- It needs harfbuzz, ICU, graphite2 and freetype cross-built for 3 desktops.
- A third TeX engine must pass the `.tex` goldens.
- No size budget exists for it.
- MiTeX 0.2.4 was last released 2024-06-17 (crates.io), so the conversion itself is the real risk.

**Fix**

Decide now: the apps embed Typst only.

- SP-PDF decides only the LaTeX-to-Typst maths path: MiTeX against an own converter limited to the KaTeX subset.
- If fewer than 99% of formulas convert, use a per-formula fallback: a formula Typst rejects is embedded as an SVG (KaTeX to SVG on devices) and enters the check list.
- The LaTeX PDF comes only from the server's latexd.
- Typst has no cancellation API, so compile on a worker thread with a 30 s deadline.

### M20 (major)

**Documents:** Process §0 (owner ~3 h per milestone), §1 dates, M8, §10; Spec §1.2 (exams Feb/Mar, Jul/Aug)

**Problem**

The owner's time and the calendar do not fit the plan.

- S1 needs repeated builds tested on R1 and on Fedora live USBs; Process budgets 1 h + 1 h.
- S2 needs a 240-fps camera rig that nobody is assigned to build.
- S4 needs 2 h of writing plus a second writer.
- Monthly blind ratings and hands-on checklists at every milestone come on top.
- M0 runs over Christmas (2026-12-14 to 2027-01-10).
- The M1 and M2 exits fall into the Feb/Mar exam period.
- M8 ends 2027-07-25 and needs 'one lecture week' with an rc and 5 students, but summer-semester lectures end around mid-July (varies by university).

**Fix**

- Add an owner calendar to docs/devices.md: about 8–10 owner hours in M0, including building the rig as owner step 14.
- `tools/devicecheck <spike>` runs with one command and uploads logs to R7.
- Plan no owner-dependent exit between 2027-02-08 and 2027-03-07, only asynchronous log runs.
- Move rc1 to 2027-06-28, and require the lecture week and usability test 2 before 2027-07-10.

### M21 (major)

**Documents:** Process §2 (rows 1, 2, 7, 9 gated in Playwright), §3.1, §3.7; Architecture §13

**Problem**

The path that actually ships is never measured.

- The PR budgets run in Playwright Chromium and WebKit against the web build (WsBackend, the server's store).
- The Linux app runs the distribution's WebKitGTK 4.1 behind Tauri custom-protocol IPC and the device store. Playwright's WebKit is not that build.
- tauri-driver is used only for a smoke test.

**Fix**

- Add a nightly lane on R7: the real Tauri app on Fedora and Arch VMs under tauri-driver (WebKitWebDriver), with the latency route, recording rows 1, 2, 7, 9 and 12.
- Add an Android emulator lane with Playwright attached to the app's webview.
- Keep the PR rows as proxies labelled 'web'.

### M22 (major)

**Documents:** Spec §1.4, §2.1, §5.6; Architecture §4.8, §9; UX §6 (Insert details), §9 glossary (Übung v1.x), §2 screen inventory; Process M4, M6

**Problem**

Tiers drift away from the Spec.

- Exact function plot: v1 in Spec and Process, 'v1.x' in Arch §4.8 and UX §6. It is one of the owner's four named examples.
- Process M6 adds an Anki TSV export and a summary sheet; Arch and Process add Markdown/Mermaid. The Spec tiers all three as v1.1.
- UX defers 'Übung' to v1.x, while the Spec has tutorials in v1.
- UX has no exercise-sheet header, no 'Abgeben' action and no hand-in flow, although Spec J3 makes them v1.

**Fix**

Spec §2.1 becomes the only tier source.

- Exact plot in v1 both ways: + → Plot with f(x) typed or written into the field, and the 'Plot exactly' chip on a recognised f(x)=. Both use the same Rust plotter and LaTeX-subset parser.
- Move Anki TSV, the summary sheet and Markdown to v1.1.
- UX adds a Blatt header with Abgeben (≤2 taps), the `sheet.handin` registry action, and tutorials as a session kind in v1.

### M23 (major)

**Documents:** Architecture §6.8 (undo), §4.2; Spec §2.1 (200 steps); [research:current §1] (0.3: 400 steps across pages)

**Problem**

Undo across documents is not designed.

- Loro's UndoManager works per document; Arch sets '200 steps per page'.
- Several actions span documents: lasso 'Move to page', deleting a page, moving a page to another notebook (copy plus trash), and 'Same fix for 4 identical readings'.
- 0.3 had one 400-step stack across pages that scrolled to off-screen changes.
- Loro's default is 100 steps (lib.rs:3316-3317).

**Fix**

Add an app-level undo journal per window.

- Each entry lists (doc, group) pairs, recorded with `group_start`/`group_end`.
- Undo pops one entry, calls undo on every listed document, and scrolls to the affected page.
- Call `set_max_undo_steps(200)` on each document's manager; the journal holds 200 entries.
- Extend I10 to actions that span several documents.

### M24 (major)

**Documents:** Spec §2.3; Architecture §16; Process M0 (S1–S6); UX §12

**Problem**

The spikes' exit criteria disagree, and some spikes are missing.

Disagreements:

- confidence: Spec wants ≥90% of wrong readings flagged with ≤20% of correct ones flagged; Arch S6 wants precision ≥0.5 and recall ≥0.8;
- reader formula exact match: −1 point (Arch gates) against −3 points (Process S4);
- Typst on the phone: ≤8 s and ≤12 MB (Arch) against ≤10 s and ≤15 MB (Process);
- Loro memory: ≤350 MB (Spec) against ≤150 MB (Arch) against ≤60 MB (Process).

Missing:

- an integrated 4 GB phone memory run (WebView, pdf.js, KaTeX, tiles, core);
- ink latency under a recognition load;
- background upload on Android;
- server validation throughput;
- the Spec's reading-delay and board-corner spikes.

**Fix**

One registry in docs/spikes.md with single numbers:

- confidence: recall ≥0.9 at a false-flag rate ≤0.2 (Spec);
- formula exact match −1 point;
- Typst: phone ≤10 s, APK growth ≤12 MB;
- core ≤150 MB inside app plus renderer ≤350 MB.

Add SP-PHONE-MEM (open a 100-page course with 3 PDFs and KaTeX, then a camera round trip; PSS within row 8), SP-INK-UNDER-LOAD, SP-BG-UPLOAD and SP-HUB-VALIDATE (validate 100 batches/s on a 1 MB page document at ≤10% CPU on R7). Keep the Spec's delay and corner spikes.

### m1 (minor)

**Documents:** Spec §4.2; Architecture §4.6, §6.7; Process M5 exit

**Problem**

The lecture-window rules disagree.

- Spec: from 10 min before the start to 15 min after the end.
- Arch: ±2 min, and `end` is set after 20 min of idle.
- Process: tests ±10 min of clock skew.

The 20-minute idle rule ends a real lecture whenever the student listens without writing, so later photos are misfiled.

**Fix**

One rule in `model`: window = [slot start − 10 min, max(slot end, last ink) + 15 min], never closed before the slot ends. ±10 min applies only while flag b4 = 0 (no clock offset yet). Arch §4.6 and Process M5 cite this rule.

### m2 (minor)

**Documents:** Spec §7.3; Process §3.2 I4; Architecture §6.8

**Problem**

The rule for a trashed page that someone writes on is undecided.

- Spec and Process I4: the page comes back.
- Arch: it stays in the trash and the writer sees 'Restore'.
- The trash flag lives in the notebook document and the ink in the page document, so no causal order exists between them. Only the wall clock could decide, and clock skew breaks it.

**Fix**

Adopt Arch's rule: the page stays trashed, keeps the ink, and shows 'Moved to trash by A · Restore' to whoever writes on it. Update Spec §7.3 and invariant I4.

### m3 (minor)

**Documents:** Architecture §4.5 (corrections key), §6.8; Spec §6.5 rule 5

**Problem**

Concurrent corrections lose one of the two.

- Corrections are keyed `<op>:<smallest anchor stroke id>` and resolved by LWW, so the earlier of two concurrent corrections is gone.
- Spec rule 5 says it becomes the first alternative for both people.
- After re-segmentation, two keys can also attach to the same block with no tie rule.

**Fix**

Key corrections as `<op>:<anchor>:<CorrectionId>` (multiple values) and resolve them when read: the highest Lamport timestamp wins, the others become alternatives. Make the order deterministic with the peer id as tie-break.

### m4 (minor)

**Documents:** Spec §3.2, §9; Architecture §7 ([web] mode = "edit" with recognition off); Process M2

**Problem**

The web-mode default contradicts the Spec. Spec: View when server reading is off, Edit when it is on. Arch's example and Process M2 make Edit the default even in mode (b).

**Fix**

Add `web.mode = auto`: edit when `recognition.mode = on`, view otherwise. Make it the default and keep off, view and edit as overrides.

### m5 (minor)

**Documents:** Spec §7.2; UX §4 (card.rate), §8.13 RatingBar, §9; Process M6

**Problem**

The review buttons disagree: two (Again / Got it) in the Spec, four (Again, Hard, Good, Easy) in UX and Process.

**Fix**

Ship two buttons in v1, Nochmal and Gewusst, recorded as FSRS grades 1 and 3, because the owner wants fewer decisions. The usability test may add Hard and Easy behind a setting in v1.1. Update UX and Process M6.

### m6 (minor)

**Documents:** Spec §8.2; UX §9 glossary

**Problem**

Two binding glossaries contradict each other:

- Redo: 'Wiederholen' (Spec) against 'Wiederherstellen' (UX). UX also uses 'Wiederherstellen' for restoring from the trash, a collision inside UX itself.
- Views: 'Handschrift · Nebeneinander · Reinschrift' against 'Tinte / Beides / TeX'.
- Insert: 'Einfügen' against 'Hinzufügen', with 'Einfügen' meaning paste.

copy-check in CI cannot enforce two glossaries.

**Fix**

One file, packages/i18n/glossary.json, enforced by copy-check:

- Redo = Wiederholen, Restore = Wiederherstellen;
- views = Handschrift · Nebeneinander · Reinschrift ('TeX' is jargon for the secondary persona);
- Insert = Hinzufügen, Paste = Einfügen.

### m7 (minor)

**Documents:** Process §5 (automatic checks), §8 (.ux-profile.md); UX P4, §8.9, §8.10

**Problem**

Process's automatic beauty caps contradict the UX system:

- 'at most 3 font sizes per screen' against UX's ≤5 (a list shows H1, body, secondary and meta = 4);
- '≤2 corner radii per screen' against UX's ≤2 per surface (a sheet, buttons and a menu give 3);
- 32 px mouse targets against UX's 40 px.

Compliant screens would be capped at 7 and blocked.

**Fix**

Process §5 and .ux-profile.md adopt UX's numbers: ≤5 sizes per screen and ≤2 per bar, ≤2 radii per surface, 48 dp touch and 40 px mouse.

### m8 (minor)

**Documents:** Spec §7.1; Architecture §4.4 (items.photo), §6.5; Process M2 S2, M5

**Problem**

Several board-photo details are wrong or missing:

- Spec keeps the original 30 days; Arch's `blob` is the original (≤4096 px), referenced and synced forever, about 0.8 GB per semester instead of 340 MB.
- Removing EXIF without first applying its Orientation tag stores portrait photos rotated.
- wry writes each capture to getExternalFilesDir(Pictures)/JPEG_*.jpg and never deletes it (RustWebChromeClient.kt:366-386, 502-509).
- Because CAMERA is declared for QR scanning, wry asks for the CAMERA permission before the first capture (RustWebChromeClient.kt:339-344): one more step than the 4 in J2.

**Fix**

- Make `processed` the item's main reference and `original` optional with `expires` (30 days); purge originals deterministically.
- Apply the orientation with `image`'s apply_orientation before encoding.
- The core imports and then deletes JPEG_* files. At start-up it imports orphans with more than 0 bytes (recovery after process death) and deletes empty ones.
- Count the one-time permission prompt in J2 and UX S1.

### m9 (minor)

**Documents:** Architecture §2 (Licence gate); Process §3.7 (cargo-deny)

**Problem**

The licence gate as specified fails on day 1 because of Tauri's own dependencies:

- option-ext 0.2.0 is MPL-2.0, reached through dirs 7 (tauri-2.13.0/Cargo.toml:157-158);
- cssparser, selectors and dtoa-short are MPL-2.0, reached through tauri-utils `html-manipulation-2 = ["dep:dom_query"]` (tauri-utils-2.11.0/Cargo.toml:62);
- webpki-roots 1.0.12 is CDLA-Permissive-2.0 if rustls uses it.

Fonts embedded with include_bytes! are invisible to cargo-deny.

**Fix**

- Write the named MPL-2.0 exceptions (unmodified) into deny.toml in M0.
- Use rustls-platform-verifier instead of webpki-roots, or ask the owner to allow CDLA-Permissive-2.0.
- Add the font-licence xtask from M18 and a model-manifest licence check to the same gate.

### m10 (minor)

**Documents:** Architecture §1, §4.1 (session replicas), §5.1 (single instance); Spec §2.1 (several windows later)

**Problem**

Every open document is held twice on devices (session replica plus main replica) to give each window its own undo, yet v1 has a single window (single-instance plugin; several windows come later).

Loro already offers per-origin undo on one document: `UndoManager::add_exclude_origin_prefix` (loro lib.rs:3313-3315).

**Fix**

Let SP-LORO compare memory and complexity.

- Devices: one replica per document, commits tagged with `set_next_commit_origin("win:<id>")`, and each window's UndoManager excludes the other origins.
- Server: keep session replicas, one per browser tab and user, for attribution.

### m11 (minor)

**Documents:** Architecture §7 (How jobs route), §8; Spec §3.2 mode (b)

**Problem**

In mode (b), Arch only promises 'Duplicate work is bounded'. Two desktops, or Lena and Jonas each set to This device, read the same new regions at the same time and spend battery on identical jobs; the duplicates are removed only afterwards.

**Fix**

The server keeps a lease table in both modes: Claim{input, model} returns granted or held with a 60 s TTL, renewed while streaming. A device reads only regions whose claim it was granted. Without a server, devices read without claims.

### m12 (minor)

**Documents:** Architecture §16 (S10), ADR-0012; Process M7, §2 row 14 (APK ≤40 MB)

**Problem**

On-device AI is planned two different ways: a llama-server binary from nativeLibraryDir (Arch S10) against llama-cpp-2 in a `:ai` process (Process M7).

Either way the runtime must ship inside the APK, because Android 10+ blocks executing code from app-writable storage (unverified). That adds an estimated 15–30 MB to every APK for an opt-in feature.

**Fix**

One design: a llama-server child process.

If SP-LLAMA-ANDROID measures more than 12 MB of APK growth, ship a companion APK, 'Paigares KI', signed with the same key. It exposes a bound service guarded by a signature-level permission, and models are downloaded into the companion's storage. The main APK stays at or below 40 MB.

### m13 (minor)

**Documents:** Architecture §5.3 (PDF text extracted in the UI), §6.4; Spec J4, §7.5

**Problem**

The server's index has no PDF text. pdf.js extracts slide text in the UI and sends it only to the local core, and the server has no extractor. So the online 'search everything' for phones misses slide content, for example 'pumping' on a slide.

**Fix**

The importing device uploads the extracted text as a content-addressed sidecar blob, text(pdf b3), with a JSON page-to-text map. The server indexes it. Other devices fetch it instead of extracting again.

### m14 (minor)

**Documents:** Architecture §4.2 (PAGE.readings), §8 (P3 re-reads), §5.5

**Problem**

Page documents grow without bound.

- Readings are keyed by (input hash, model), and nothing ever removes old ones: every ink edit and every model upgrade adds entries.
- A P3 re-read of a semester adds about 1,300 pages × 30 regions × 300 B ≈ 12 MB of new synced data, which every device downloads and keeps in history.

**Fix**

Garbage-collect deterministically: after 30 days, delete readings that do not match any current region under the highest kernel. Per region keep the best-ranked and the newest reading. Any device or the server may delete (LWW deletes converge). Gate on doc-zoo growth ≤ 1.2× per model upgrade.

### m15 (minor)

**Documents:** Process §3.7 (desktop lane path filter), §8 step 6 (required checks); Architecture §13 (TeX goldens every PR)

**Problem**

The CI setup will block merges and overrun its time.

- `desktop` runs only on PRs that touch Rust or ui/, yet it is a required check. GitHub leaves skipped required checks pending, which blocks merging documentation-only PRs.
- Arch compiles the TeX goldens with pdfLaTeX and LuaLaTeX on every PR; Process does so nightly.
- pr-fast (12 min) packs clippy, nextest, wasm32 builds, Gungraun and Typst goldens onto a 4-vCPU runner.

**Fix**

- Make a summary job `ci-ok` the only required check; every lane always starts and exits early when its paths did not change.
- Run the TeX compiles nightly and on PRs that touch crates/export.
- Move Gungraun to its own job that is not required and only posts a comment.
- Use sccache plus rust-cache, measure the lane times in M0, and split pr-fast if it exceeds 12 min.

### m16 (minor)

**Documents:** Architecture §10 (Android plugin, finger mode); Process M0 S2

**Problem**

Three input details are open:

- S Pen: Arch rewrites the tool type to ERASER, Process sends a barrel flag. A MotionEvent rewrite drops historical samples unless every batch is copied, which lowers the sample rate.
- Android caps gesture exclusion at about 200 dp per edge (unverified), so Process S2's 'never taken by the back gesture' cannot hold along the whole edge.
- WebKitGTK touch contacts probably carry no size (unverified), so the '>35 px' palm rule has nothing to measure on Linux.

**Fix**

- Use the tool-type rewrite with `MotionEvent.obtain` plus `addBatch` for every historical sample. The SP-INK-ANDROID exit criterion requires an equal coalesced-sample count with and without the rewrite.
- Exclusion: a ±100 dp band that follows the pen; the criterion becomes 'inside the band'.
- On Linux, palm rejection relies on the helper's proximity events, and SP-PEN-LINUX checks it with the palm resting on the screen.

## What is solid

- One Rust core behind a typed Backend; app (≤1,000 lines) and server hold no business logic; the core's wasm32 build in CI keeps the later offline web app open without re-architecture.
- No HTTP server in the apps: Tauri IPC plus a GET-only pg:// scheme, with chunked base64 calls from UI to Rust on Android. This matches tauri-2.13.0/scripts/ipc-protocol.js:19-20 (no request body on Android) and channel.rs:36-38 (cheap Rust→UI).
- Each stroke is one immutable binary value keyed by UUIDv7 in a Loro map. Transforms and styles live in separate LWW maps, and item x/y/w/h are separate keys, so a move and a recolour or resize both survive [research:stack §5].
- A random Loro peer per session that is never persisted; LWW by Lamport clock, not wall clock; the measured clock offset is used only for windows and display.
- Readings are synced data keyed by (region hash, model), so switching server modes moves no data and any participant can do the reading.
- Access control is held by the server in SQLite, never in the CRDT. A page belongs to one notebook for life, updates are validated before import, and blob reads require a reference from a readable document.
- llama-server runs as a child process on a unix socket (README:194). One scheduler per machine, with one CPU job across all models, which rests on the measured p90 of 6–15 s under contention [research:quality §6]. Model and runtime files are pinned by Hugging Face revision and SHA-256.
- Uni-MuMER is an opt-in download only, never bundled or publicly mirrored. HunyuanOCR (licence excludes the EU) and LFM3-VL are excluded.
- .tex export is first-class (no fontspec, no minted, no shell-escape). TeX Live runs only in a sandboxed server container (openin_any=p, openout_any=p, no network, 1 CPU, 60 s, process-group kill) that compiles only generated documents, which keeps GPL code out of the apps.
- QR codes are scanned with getUserMedia plus rqrr instead of tauri-plugin-barcode-scanner, which pulls in the proprietary ML Kit.
- Board photos use wry's existing `<input capture>` path (ACTION_IMAGE_CAPTURE with EXTRA_OUTPUT, RustWebChromeClient.kt:366-386), so v1 needs no camera plugin.
- Pen latency budgets are set per refresh rate and measured with a 240-fps camera (WALT cannot sense active pens), with a 4 ms budget for the app's share.
- Sync is tested by property tests over invariants I1–I14 with turmoil, starting with 'two windows, one device' and 'two browsers, one hub'. The fuzz-target list and the rule 'regression test before every fix' complete it.
- The lab pulls main on R7 instead of acting as a self-hosted runner for a public repository (following GitHub's warning).
- The repository rename is sequenced so that every 0.3 clone is re-pointed before the new repository takes the name. Pre-releases use the `.dev` app id, the 0.3 signing key is reused so 1.0 installs over 0.3, and the Android versionCode formula is explicit.
- One action registry builds every control, with the 8/12/12 budgets and the 'no rare action visible' rule checked in CI. Every gesture has a visible alternative and an off switch.
- Themes are data turned into tokens at build time, behind a contrast gate that blocks the build. Inks are stored by id and resolved per paper tone, with a colour-blindness analysis behind the default inks.
- fsrs 7.0.0 (BSD-3-Clause, no burn dependency, checked on crates.io) with reviews as append-only, union-merged events in the private document.
- Backups use VACUUM INTO plus hard-linked blobs and a manifest, together with `verify`. Uploads are resumable with a BLAKE3 check per chunk, and reads are content-addressed with Range support.
- No end-to-end encryption in v1, with the explicit disclosure that the server admin can read every note.
