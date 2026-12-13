# Changelog

Notable changes to Paigares, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). Every pull request that users would notice adds a line under Unreleased, here and in German in `CHANGELOG.de.md`; CI checks both unless the pull request carries the label `no-changelog`. A release pull request turns Unreleased into the new version in both files, and the release notes show both. Paigares 0.3 keeps its own history on the branch `v0.3`.

## [Unreleased]

### Added

- Scaffold of the rebuild: the Rust workspace, the Svelte workspace, the theme data with its contrast gate, CI lanes, test versions as CI artefacts, the release workflow and the home server's compose file.
- Test 1 (writing and saving): Courses (library), course, editor, settings and trash, in German and English, in the house theme light and dark.
- Courses with lectures: create a course, get Vorlesung 1 with its first page, add and rename lectures, switch the paper between grid 5 mm, lined, dotted or blank, A4 or endless, and see all pages of a lecture in a page overview.
- Writing with a pen that follows pressure: fountain pen, ballpoint, pencil and highlighter in eight inks and five highlighter colours; the first dot shows within one frame, and a stroke keeps its look when the pen lifts.
- Two erasers (whole stroke and precise) and a lasso to select, move, scale, recolour and delete strokes, or to move them to another page.
- Undo and redo over all pages and courses of a window (200 steps), with Ctrl+Z, Ctrl+Shift+Z and a two-finger tap; undo never reverts what another window of the same app wrote last.
- Every stroke is saved on the device before the app reports it as written; 100 `kill -9` runs during writing lost no saved stroke and damaged no document.
- Trash for courses, lectures and pages with 30 days to restore, an undo toast after trashing, and a confirmation before deleting for good.
- Palm rejection: while the pen is in use, touches near the writing hand are ignored; one finger scrolls, and two or three finger taps undo and redo.
- The app reopens the last page when you return within 2 hours.
- Linux: a helper for the pen reads pressure, tilt, the eraser end and the barrel buttons from GTK, with Pointer Events as the fallback; Einstellungen can switch it off.
- Kurs shows its lectures as tiles with page previews: the newest lecture as a row of its last pages, every older one as a tile with its first page and a stack for more pages. A tile opens the page you read last, else the last page with ink. Arrow keys, Home and End move between tiles.
- A hint when the Linux pen helper is not available (it did not respond three times): it says writing goes on without pressure and tilt until you restart the app.
- The editor shows an error state with a heading and "Erneut versuchen" when a lecture cannot be opened.
- Your library folder and its database are readable only by your account on Linux, including the files SQLite keeps beside it.

### Changed

- The page sits centred in the editor with equal margins on both sides, at every zoom and window size, and the page indicator sits inside the page's top corner.
- Dates in English read "6 Dec 2026"; German keeps "06.12.2026".
- Bibliothek and Papierkorb fit phones: messages sit right under the title, and in Papierkorb "Wiederherstellen" and the row menu get their own line under the name.
- Clearer icons for Lasso, Ansicht, the two trash entries, moving to a page and the pencil.
- Highlighter dots and swatches in the bar and in Einstellungen show the bright colour on dark paper too; the bands on the page stay dark so every ink keeps its contrast.
- On dark paper the highlighter bands are more saturated, so yellow, green, blue, pink and orange are easier to tell apart.
- Einstellungen and Bibliothek show their title and back button at once while the data loads, and the pen popover shows its seven colours in one row.

### Fixed

- Ink you write while a page is still loading stays on the screen.
- A lecture you wrote in without scrolling reopens when you start the app again.
- A pen contact whose end is lost no longer freezes the editor: the next press closes it, its ink is kept, and a window that loses focus ends the stroke and saves it.
- Ctrl+Z in the paper popover undoes the paper change, and Esc in the rename field of Kurs keeps the old name.
- Pen summaries in English read "Highlighter, yellow" instead of a capitalised colour.
