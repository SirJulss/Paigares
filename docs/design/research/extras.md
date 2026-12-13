# Lecture power features beyond writing: research brief for the Paigares rebuild

**Method and limits.** Web search was not available for this brief. The search budget is shared by all agents in this run, and it was already used up when this brief started. Instead I fetched primary GitHub pages directly and read local sources:
- the Paigares checkout, `/home/user/kladde`
- llama.cpp at commit e73bdeb from 2026-12-12, `/home/user/tools/llama.cpp`
- the Tauri 2.13.0 and wry 0.58.2 sources in `/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`

Two sources could not be fetched: `www.gesetze-im-internet.de` (the statute text) and `xournalpp.github.io` (the Xournal++ audio guide). Both hosts have to be allowed in the session's network settings first. Claims marked *(unverified)* come from prior knowledge. A follow-up run with search budget can close those gaps, or the budget can be raised with `CLAUDE_CODE_MAX_WEB_SEARCHES_PER_SESSION`.

## Findings

**1. Paigares already stores the hardest part of audio sync.**
- Every stroke gets a wall-clock time when the pen lifts: `t: Date.now()` in `static/js/sheet.js:860`. Moving a selection keeps it (`sheet.js:957`); pasting gives the strokes a new time (`sheet.js:1020`).
- What exists beyond strokes today: paper patterns, PDF import, search and export. There is no audio, image, text box, outline, template or flashcard support (README plus a grep of `static/js`).
- The LaTeX builder already detects definition, theorem, lemma and similar environments (`static/js/latex.js:15-24, 766-773`) and emits `listings` for code (`latex.js:791`). That puts a definitions index and code blocks within close reach.

**2. Audio synced to ink is the flagship feature of the commercial leaders.**
- Notability's replay animates notes along with the recording, and you tap ink to jump to that moment. OneNote, GoodNotes 6 and Samsung Notes also link audio to ink *(unverified)*.
- In open source, Xournal++ (GPL-2.0) lists "Audio recording and playback alongside with handwritten notes" ([github.com/xournalpp/xournalpp](https://github.com/xournalpp/xournalpp)). Saber (GPL-3.0) lists no audio ([github.com/saber-notes/saber](https://github.com/saber-notes/saber)).
- Both are GPL, so they can serve only as UX references for an MIT app, not as code sources.

**3. Recording inside the WebView is possible but fragile.**
- Tauri 2.13's `on_permission_request` covers microphone and camera on Windows, macOS, Linux and Android (`tauri-2.13.0/src/webview/mod.rs:802-823`). On Android, wry asks for the `RECORD_AUDIO` runtime permission when the page wants the microphone (`wry-0.58.2/src/android/kotlin/RustWebChromeClient.kt:105-113`).
- On Linux, wry sets WebGL, WebAudio and a few other WebKitGTK options, but not the media-stream setting (`src/webkitgtk/mod.rs:445-467`). Whether microphone capture and MediaRecorder work there out of the box is unverified.
- An Android WebView pauses when the app leaves the foreground. Android 14 and later also need a foreground service of type `microphone` to record in the background *(unverified)*.
- Native capture avoids all three problems:
  - cpal (Apache-2.0) records on Linux (ALSA, PipeWire, PulseAudio), Windows (WASAPI), macOS (CoreAudio) and Android (AAudio) ([github.com/RustAudio/cpal](https://github.com/RustAudio/cpal)).
  - The `opus` crate (MIT/Apache-2.0) wraps libopus, which is BSD-licensed ([github.com/SpaceManiac/opus-rs](https://github.com/SpaceManiac/opus-rs)).

**4. Audio breaks "every device keeps everything".** Opus at 24 kbit/s mono is about 10.8 MB per hour, so 16 MB per 90-minute lecture. Four courses × two lectures × 14 weeks is 112 lectures, about 1.8 GB per semester (my arithmetic).

**5. Recording a lecture legally needs the lecturer's consent in Germany** *(from memory; the statute text could not be fetched; not legal advice)*:
- If the lecture is non-public, §201(1) Nr. 1 StGB makes recording someone's non-public spoken word without consent a criminal offence.
- If the lecture is public, §53(7) UrhG allows recording public lectures only with the rights holder's consent.

**6. Transcription can reuse the runtime Paigares already ships.**
- The local llama.cpp supports Qwen3-ASR-0.6B, Qwen3-ASR-1.7B and Voxtral-Mini-3B as GGUF (`docs/multimodal.md:105-122`).
- It offers them through an OpenAI-compatible `POST /v1/audio/transcriptions` (`tools/server/server.cpp:213`) and a `/v1/realtime` WebSocket for live transcription (`tools/server/README.md:1612-1620`). The transcription endpoint returns text only, without timestamps.
- Qwen3-ASR ([github.com/QwenLM/Qwen3-ASR](https://github.com/QwenLM/Qwen3-ASR)):
  - Apache-2.0, released 2026-01-29, 52 languages and dialects including German.
  - Its authors report it beating Whisper-large-v3 on several test sets.
  - A separate Qwen3-ForcedAligner-0.6B gives word-level timestamps for up to 5 minutes of audio in 11 languages, German included.
- Fallback: whisper.cpp (MIT), which has segment timestamps built in ([github.com/ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp)):
  - Model sizes: tiny 75 MiB (about 273 MB RAM), small 466 MiB (about 852 MB), large 2.9 GiB (about 3.9 GB).
  - It runs on Vulkan and on Android.

**7. Blackboard photos need no camera plugin.**
- wry's Android client answers `<input type="file" accept="image/*" capture>` by opening the system camera (`RustWebChromeClient.kt:310-385`).
- jscanify (MIT) detects and straightens documents, but it depends on OpenCV.js and mentions no manual corner editing ([github.com/puffinsoft/jscanify](https://github.com/puffinsoft/jscanify)).
- The Rust crate `imageproc` has `Projection::from_control_points` (four point pairs) and `warp` ([source file](https://github.com/image-rs/imageproc/blob/master/src/geometric_transformations.rs)). That is enough for a four-corner perspective fix in the Rust core.
- Qwen3-VL, which Paigares already ships, claims OCR in 32 languages that is "robust in low light, blur, and tilt" ([github.com/QwenLM/Qwen3-VL](https://github.com/QwenLM/Qwen3-VL)). Board photos can become searchable without a new model.

**8. For exam prep, testing yourself beats summaries.**
- Dunlosky et al. (2013) rate practice testing and spaced practice as "high utility", and summarizing, highlighting and rereading as "low utility" ([doi.org/10.1177/1529100612453266](https://doi.org/10.1177/1529100612453266); not re-fetched).
- Building blocks:
  - Spaced-repetition scheduling (FSRS): fsrs-rs (BSD-3-Clause, scheduler plus optimizer, [github.com/open-spaced-repetition/fsrs-rs](https://github.com/open-spaced-repetition/fsrs-rs)) and ts-fsrs (MIT, defaults to FSRS-7, [github.com/open-spaced-repetition/ts-fsrs](https://github.com/open-spaced-repetition/ts-fsrs)).
  - Anki export: genanki-rs (MIT, v0.4, writes `.apkg` decks with media, [github.com/yannickfunk/genanki-rs](https://github.com/yannickfunk/genanki-rs)).
- Anki shows MathJax with `\(…\)` and `\[…\]` out of the box in Anki 2.1+, AnkiMobile and AnkiDroid 2.9+ ([anki-manual math.md](https://github.com/ankitects/anki-manual/blob/main/src/math.md)). Recognized LaTeX can therefore go straight onto cards.
- Anki itself is AGPL *(unverified)*, so export to it; don't embed it.

**9. Math and code helpers.**
- math.js (Apache-2.0) has an expression parser and symbolic `derivative`, but it bundles a CSparse port under LGPL-2.1+ ([github.com/josdejong/mathjs](https://github.com/josdejong/mathjs)).
- function-plot (MIT, built on D3) has a copyright line that ends in 2023 ([github.com/mauriciopoppe/function-plot](https://github.com/mauriciopoppe/function-plot)).
- A real computer algebra system (SymPy, Python) would only exist in server mode (a), so the two server modes would offer different features.
- For code in LaTeX, `minted` needs `-shell-escape` on the LaTeX server, which is a security risk; `listings`, already in use, does not.

## Verdicts

V = value, C = cost (H high, M medium, L low).

| Feature | V | C | Verdict | How it stays minimal |
|---|---|---|---|---|
| Audio recording with ink-synced replay | H | M | **v1** | A switch inside the Lecture control; tap ink to play from about 3 s earlier |
| Ink replay without audio | M | L | **v1** | Same scrubber |
| Transcript and transcript search | H | M | v1.x | Background job on server or desktop |
| Live captions | L | H | later | Via llama.cpp `/v1/realtime` |
| Board photo with 4-corner fix and cleanup | H | M | **v1** | Three filters |
| Photo text recognition for search (LaTeX opt-in) | M | L | v1.x | Uses Qwen3-VL, already shipped |
| Images and screenshots: paste, drop, file | H | L | **v1** | Paste needs no menu |
| Android "Share → Paigares" | M | M | v1.x | |
| Built-in screen capture | L | M | never | OS tools plus paste |
| PDF slides with annotation | H | exists | **v1** | Keep |
| Slide with writing margin, per-slide notes in LaTeX | H | M | v1.x | Chosen as a layout at import |
| Split view (slides beside notes) | M | M | v1.x | Wide screens only |
| Typed text box (simple Markdown plus `$math$`) | H | L | **v1** | One item type |
| Code block (typed, language, highlighting) | H | L | **v1** | A variant of the text box, exported via `listings` |
| Sticky notes | L | L | never | The pencil is already "just for you" |
| Paper patterns, A4 or endless pages | H | exists | **v1** | |
| Lecture header (course, number, date, topic) | H | L | **v1** | Filled in automatically |
| Cornell template | M | M | v1.x | Cue column becomes the card front |
| Exercise template (sheet, task, solution) | M | M | v1.x | Becomes LaTeX environments |
| Music staff, isometric paper, template store | L | M | never | |
| Outline / table of contents from headings | H | L | **v1** | Plus PDF bookmarks |
| Bookmarks | M | L | **v1, as a ★ flag** | Not a separate feature |
| "?" flag for unclear points, listed for the tutorial | M | L | **v1** | Same mechanism as ★ |
| Links between pages | M | M | v1.x | Lasso, then "Link to…" |
| Tags | L | M | later | Course, lecture and flags cover most cases |
| Smart collections | L | M | never | |
| Index of definitions and theorems | H | L | v1.x | Built from existing environment detection |
| Flashcards with spaced repetition (FSRS) | H | M | v1.x | Study view |
| Anki export | M | L | v1.x | |
| Summary / cheat sheet PDF | M | L | v1.x | |
| AI summaries, chat | L | H | never | |
| Course suggestion from the weekly rhythm | M | L | v1.x | No calendar screen |
| Timetable import (.ics) | L | M | later | |
| Timers, Pomodoro, calendar | L | M | never | |
| Share PDF or .tex via the system share sheet | H | L | **v1** | |
| Read-only share link | M | H | later | Puts the server on the internet |
| Live collaboration, accounts | M | very H | never | |
| Presentation mode with laser pointer | L | L–M | later | |
| Multiple windows | L | M | later | Desktop |
| One search over everything | H | M | **v1** for ink, PDF and typed text; v1.x for photos and transcripts | |
| Plot a recognized function | M | M | v1.x | Preview plus `pgfplots` |
| Algebra solving | L | H | never | |
| Algebra equality check | L | M | later | Server only |
| Running code | L | H | never | |

## Recommendations for the rebuild

**P0: data model, designed in from day one**
1. **Make the lecture a time window.**
   - A lecture is `{id, course, number, start, end, title}`, and every item has a creation time. Items fall into lectures by time, with no manual filing.
   - This one concept drives the header, the dated outline, audio sync, phone photos landing in the right lecture, cards per lecture, and the learned timetable.
   - Store each stroke's start time `t0` as well as the end time `t` stored today.
   - Measure each device's clock offset to the server at every sync. Without that, a photo from the phone lands in the wrong lecture.
2. **Page items beyond strokes, on the same operation sync** (last writer wins per item id):
   - `image {blob, rect, quad, filter}`
   - `text {kind: text|code, lang, body}`
   - `link {target}`
   - `flag {★|?}`
   - Blobs are stored by content hash, as `files/<hash>.pdf` already is.
3. **Sync large files in tiers.**
   - Ink, text and metadata go everywhere.
   - PDFs and images go everywhere, thumbnail first.
   - Audio stays on the recording device and the server. Other devices stream it with HTTP range requests, with an optional "keep offline" per lecture.

**P1: v1**

4. **Audio recording.**
   - Capture natively with cpal, encode Opus mono at 24 kbit/s, and write 60-second Ogg chunks as recording goes. A crash then loses at most one chunk, and sync can resume.
   - On Android, add a Kotlin foreground service of type `microphone` as a Tauri plugin. Use the browser's MediaRecorder only in the home server's web UI.
   - Interface: a "Record" switch inside the "Lecture" control, and a red pill with elapsed time while recording. Show a consent notice once.
   - Playback: a bottom bar in thumb reach with play/pause, back 10 s, and speeds 1×/1.5×/2×, all at least 44 px.
   - Tapping ink plays from about 3 s before the stroke started, because people write after they hear. Strokes not yet written are dimmed during replay, and the preview margin shows ▶ per paragraph.
   - Seeking uses a sorted list of stroke start times per page.
5. **One Insert "+" button with four entries: Photo, File, Text, Code.**
   - Photo flow: camera, then four corner handles (at least 44 px) on a guessed outline, then Original / Whiteboard / Blackboard.
   - Cleanup runs in Rust: divide the photo by a heavily blurred copy of itself to even out the background, then stretch the contrast. Blackboard inverts first.
   - An option turns the background transparent, so board writing sits on any theme's paper (Catppuccin, Gruvbox) like ink.
   - Shrink photos to at most 2560 px on the long side and save them as JPEG or WebP at about quality 80.
   - Photos taken on the phone during a lecture appear in that lecture's tray on every device.
6. **Text and code.** One item type. KaTeX is already bundled. Code goes to LaTeX `listings`, never `minted`. No heavy editor component in v1.
7. **Outline and flags.**
   - An outline sheet built from the recognized headings, plus `\tableofcontents` and PDF bookmarks via `hyperref`.
   - ★ and ? are set by long-pressing the existing paragraph margin mark, not by toolbar buttons.
   - Each course gets an "Open questions" list of all ? flags.
8. **Keep the four paper patterns, add the lecture header, and build no template gallery.**

**P2: v1.x**

9. **A Study view per course, with Outline, Definitions, Cards and Export tabs.**
   - Card sources: definition/theorem environments, Cornell cues, and lasso → "Make card", which saves an ink snapshot and can hide part of it. Suggested cards wait in an inbox until accepted.
   - Scheduling uses fsrs-rs in the Rust core. Reviews are stored as append-only events (card, time, rating, device). Merging is a union, and each card's state is recomputed from its events, which fits the existing sync.
   - Exports: Anki `.apkg` via genanki-rs, with MathJax fields and ink images; a summary sheet as a 3-column LaTeX document of ★ items and definitions/theorems.
10. **Transcription.**
    - Run Qwen3-ASR through the existing llama-server in 30-second chunks with known offsets, which gives segment times. Use whisper.cpp as the fallback.
    - It runs on the server in mode (a) and on desktops in mode (b); phones only queue jobs.
    - Transcripts feed search only, not the LaTeX.
11. **Slides.**
    - Import layouts: annotate (as today), slide plus margin, and two slides plus lines.
    - Ink in the margin becomes "Notes on slide n" in the LaTeX, with `\includegraphics[page=n]`.
    - Split view on wide screens.
12. **Plotting.** An action on a recognized `f(x)=…`. Preview it with a small canvas plotter built on the math.js parser, leaving out the LGPL sparse-matrix part. Output LaTeX `pgfplots` `\addplot` in theme colours.
13. **Also in v1.x:** Cornell and exercise templates with defined regions, the learned timetable, page links, Android share target, and photo text recognition.

**Interface budget.** The notebook toolbar gains at most two controls: "+" and the Lecture/record pill. Everything else is contextual (margin marks, long-press, lasso menu) or lives in the Study view. Each new feature must pass the 9/10 beauty and practicality round before the next one starts.

**Avoid:** everything marked "never" in the table, and copying code from Xournal++, Saber or Anki (copyleft licences).

## Open questions and risks

1. **Consent for recording (Germany).** The statute text is unverified; get it checked. Show a consent reminder, never share audio by default, and keep in mind that classmates' voices are personal data under the GDPR.
2. **Android background recording** needs the native service. Test on real tablets, because Samsung's battery management is aggressive.
3. **WebKitGTK capture is unverified,** which is a further reason to use native capture on Linux.
4. **Speech recognition quality** on audio from a lecture hall, mixing German and English terms, is unknown. Qwen3-ASR's GGUF quality in llama.cpp is also unknown. Benchmark 3–5 real lectures for error rate and speed before promising transcript search.
5. **Clock skew** between devices: without the offset measurement, audio and photos end up in the wrong place.
6. **Storage:** 1–2 GB of audio per semester, on the server's disk, on phones and in backups.
7. **Features built on recognition** (cards, outline, plotting) inherit its errors. They must always be editable and must never change things silently.
8. **genanki-rs maintenance** (v0.4) is unclear. Fallback: a small own `.apkg` writer or Anki's TSV text import.
9. **Licence check:** the LGPL part of math.js. Qwen3-ASR (Apache-2.0) and whisper.cpp (MIT) are fine.
10. **Still unverified:** competitor features, the statute text, the Android service rules, and Tailscale Funnel details.
