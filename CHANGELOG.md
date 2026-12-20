# Changelog

Notable changes to Paigares, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every pull request that users would notice adds a line under Unreleased, here and in German in `CHANGELOG.de.md`; CI checks both unless the pull request carries the label `no-changelog`. A release pull request turns Unreleased into the new version in both files, and the release notes show both. Paigares 0.3 keeps its own history on the branch `v0.3`.

## [Unreleased]

### Added

- Scaffold of the rebuild: the Rust workspace, the Svelte workspace, the theme data with its contrast gate, CI lanes, test versions as CI artefacts, the release workflow and the home server's compose file.
- Test 1 (writing and saving): Courses (library), course, editor, settings and trash, in German and English, in the house theme light and dark.
- Courses with lectures: create a course, get Lecture 1 with its first page, add and rename lectures, switch the paper between grid 5 mm, lined, dotted or blank, A4 or endless, and see all pages of a lecture in a page overview.
- Writing with a pen that follows pressure: fountain pen, ballpoint, pencil and highlighter in seven inks and five highlighter colours; the first dot shows within one frame, and a stroke keeps its look when the pen lifts.
- Two erasers (whole stroke and precise) and a lasso to select, move, scale, recolour and delete strokes, or to move them to another page.
- Undo and redo over all pages and courses of a window (200 steps), with Ctrl+Z, Ctrl+Shift+Z and a two-finger tap; undo never reverts what another window of the same app wrote last.
- Every stroke is saved on the device before the app reports it as written; 100 `kill -9` runs during writing lost no saved stroke and damaged no document.
- Trash for courses, lectures and pages with 30 days to restore, an undo toast after trashing, and a confirmation before deleting for good.
- Palm rejection: while the pen is in use, touches near the writing hand are ignored; one finger scrolls, and two or three finger taps undo and redo.
- The app reopens the last page when you return within 2 hours.
- Linux: a helper for the pen reads pressure, tilt, the eraser end and the barrel buttons from GTK, with Pointer Events as the fallback; Settings can switch it off.
- The course shows its lectures as tiles with page previews: the newest lecture as a row of its last pages, every older one as a tile with its first page and a stack for more pages. A tile opens the page you read last, else the last page with ink. Arrow keys, Home and End move between tiles.
- If the Linux pen helper does not respond three times, or stops answering in the middle of a stroke, the app switches it off (in the second case when the pen lifts) and shows a hint: the rest of that stroke is kept, and you write on without pressure and tilt until you restart the app.
- The editor shows an error state with a heading and "Try again" when a lecture cannot be opened.
- Your data folder and its database are readable only by your account on Linux, including the files SQLite keeps beside it.
- The editor centres the page when it fits the window; zoomed in past the window's width, the page scrolls sideways. The page indicator sits inside the page's top corner, and ink you write while a page is still loading stays on the screen.
- A lecture you wrote in without scrolling reopens when you start the app again.
- Switching the language waits until every stroke is saved: while Paigares retries a save, the window keeps its language, and no waiting stroke is lost.
- Linux: the page no longer breaks into shifted pieces where WebKitGTK's painting on the GPU fails, as it did on an Intel Iris Xe. On every Linux machine the app now has WebKitGTK paint on the CPU while the GPU still composites; `WEBKIT_SKIA_ENABLE_CPU_RENDERING=0` brings back painting on the GPU.
- A pen contact whose end is lost does not freeze the editor: the next press closes it, its ink is kept, and a window that loses focus ends the stroke and saves it.
- Dates in English read "6 Dec 2026"; German keeps "06.12.2026". Pen summaries in English read "Highlighter, yellow".
- Courses and Trash fit phones: messages sit right under the title, and in Trash "Restore" and the row menu get their own line under the name. Settings shows its title and back button while the data loads, and Courses its title, menu and a placeholder.
- Clear icons for Lasso, the two trash entries, moving to a page and the pencil; the pen popover shows its seven colours in one row. Highlighter dots show the bright colour on dark paper, and the bands on the page stay dark and saturated so every ink keeps its contrast.
- In the editor, zoom and the page overview are in the menu ⋮ at every window size; the bar has no View button until the typeset views arrive.
- Notices (toasts) sit at the bottom centre on every screen and window size, above the bottom bar on phones, so the undo notice after moving a page to the trash no longer covers the top of the page. In the editor's menu ⋮, "Move lecture to trash" now comes last behind its own separator, away from "Move page to trash", and Fit width shows its shortcut.
- Ctrl+Z in the paper popover undoes the paper change, and Esc in the rename field of a course keeps the old name.
- Undo pressed while the pen is on the page takes back the stroke being written, never the step before it. A page that comes back from the trash shows its ink at once, the notice that saving fails comes back while you keep writing, and a change that could not be saved says so instead of calling the notes safe.
- A stroke you write right after the undo of a page's first stroke is kept and gets its page again.
- Linux pen helper: a tap with the pen on the bar, a menu or a dialog draws and erases nothing, and once the pen has left the screen your fingers scroll again.
- A page with more than 10,000 strokes opens again.
- "Undo" in the notice after you move something to the trash restores that item, even if you did something else in between; before, it took back the newest step.
- After an undo that leads into another course, the course screen shows that course, with its name, lectures and actions.
- Zoomed in or out, the page shows no thin line of paper through strokes and the grid any more. It ran along the edges of the ink tiles under WebKitGTK on Linux; the tiles now sit 1:1 on whole screen pixels at every zoom and display scale.
- The row of the newest lecture follows the newest lecture when it changes, and a stroke that was still waiting to be saved appears on the page when you open the lecture again, once it is saved.
- Import of Paigares 0.3 notes: `paigares import-v03 <folder> --data <data folder> --report <file>` brings every notebook over as a course with its pages, strokes, PDF backgrounds and trash, without changing 0.3, and checks the result stroke by stroke and page by page. Each notebook is imported once: running it again brings only new notebooks and never brings back what you deleted; the report names every difference by notebook, page and stroke number, never with note content.
- Backups: `paigares backup <data folder> <target>` copies the database, every PDF and image and a manifest with their BLAKE3 hashes while the app or server keeps running, and the backup only appears under its name once it is complete. `paigares verify <backup>` checks every hash, the database and that every page finds its PDF (exit 0 when all is good, 1 on a defect, 2 when it cannot run). `paigares restore <backup> <data folder>` checks first, refuses a folder in use or not empty, and with `--replace` moves an old data folder aside instead of deleting it (any other folder is refused). A backup on a share others can write to cannot write outside the data folder or plant database triggers; a restore that stops half way is finished at the next start.
- Home server: `paigares user add` makes the owner account, `paigares pair` shows a pairing code (10 minutes, once) that a device exchanges for its own token, `paigares device list` and `device revoke` manage devices, and paired devices sync over `/api/v1/sync`. The server listens only on loopback or a unix socket.
- Reading handwriting, first part: `paigares models fetch --data <data folder>` downloads the model that reads your handwriting (Qwen3-VL-2B, 1.55 GB) into the data folder, continues an interrupted download and uses a file only when it matches its pinned SHA-256; `paigares models list` shows the models with size and licence. The reading itself arrives with the Reinschrift.
<<<<<<< HEAD
- Sync between your devices: under Settings › Home server a device connects to the home server with an address and a pairing code, or with a pairing link pasted into the address field, and from then on everything you write appears on your other devices, also what you wrote while one of them was offline. A connected device shows a code and a pairing link for the next one, lists the paired devices and can unpair any of them. Paigares connects without encryption only to a home server on the same device; the device's access token is kept in a file only you can read.
=======
- Export a lecture as a study PDF (the typeset notes with formulas, unchecked readings and unread ink as your handwriting) or as a LaTeX project in a zip (`main.tex` and one file per lecture, compiles with pdfLaTeX and LuaLaTeX); readings you correct or confirm stay as you left them.
>>>>>>> 1e05105 (Study PDF with Typst and the LaTeX project, as export jobs)
