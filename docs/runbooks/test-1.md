# Test 1: writing and saving on R1

The owner's test of the first test version, planned for 20.12.2026 (plan, "Releases statt großem Wurf"). It takes about one hour on R1. Tests 2 and 3 get their own checklists in this folder when their builds exist.

## 1. Get the test build

Test versions are CI artefacts of `.github/workflows/test-build.yml`, built on every push to `main` and kept for 30 days.

1. Open the repository on GitHub: **Actions** → **Test builds** → the newest green run on `main`. Its artefacts carry the full commit id:
   - `paigares-next-linux-<commit>`: `arch/` (PKGBUILD and its tarball), a `.deb`, an `.rpm`, `COMMIT`, `SHA256SUMS`;
   - `paigares-server-<commit>`: the server image as `paigares-server.tar` (needed from Test 2 on);
   - `paigares-next-android-<commit>`: a debug APK, once the Android project exists (Test 2).

   With the GitHub CLI: `gh run download <run id> --repo SirJulss/paigares --name paigares-next-linux-<commit>`.
2. Check the files: `sha256sum --check SHA256SUMS`.
3. Install:
   - R1 under CachyOS: `cd arch && makepkg -si` (makepkg needs the group `base-devel`; the package is `paigares-next-bin`, and `sudo pacman -R paigares-next-bin` removes it again)
   - Fedora (live USB, for GNOME and KDE): `sudo dnf install ./paigares-next-*.rpm`
   - Debian or Ubuntu: `sudo apt install ./paigares-next_*.deb`
4. The app is called **Paigares Next** (`io.github.sirjulss.paigares.dev`). It installs next to Paigares 0.3, which stays your fallback. A newer test build of the same version replaces the older one (`makepkg -si` and `dnf reinstall` ask first).

Test builds are only for your own devices. They can still contain licence exceptions and theme entries that wait for your decision; a release cannot (`.github/scripts/release-gates.sh`).

### Where your notes are

The app keeps everything in one SQLite database, `library.sqlite`, in the platform's data directory of `io.github.sirjulss.paigares.dev`. On Linux that is `~/.local/share/io.github.sirjulss.paigares.dev/` (or under `$XDG_DATA_HOME`). Paigares 0.3 has its own directory and is not touched.

Two environment variables help when something goes wrong; neither is needed for the test:

| Variable | What it does |
| --- | --- |
| `PAIGARES_DATA_DIR=/some/dir paigares-next` | Uses that directory instead of the platform's (it is created if missing); on Linux WebKit's own storage and cache go there too, under `webkit-data` and `webkit-cache`. The automated tests give every run its own. To look at a problem without risk, copy the data directory and start the app on the copy. |
| `PAIGARES_PEN_GTK=0 paigares-next` | Switches the Linux pen helper off for this start, whatever Einstellungen says. Writing then goes through Pointer Events: no pressure, no tilt, the eraser end writes. In the app the same is "Linux-Stifthelfer: Aus" in Einstellungen. |

Only one running app can use a data directory. A second start brings the first window to the front.

On Linux the app has WebKitGTK paint on the CPU, while the GPU still composites (`WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`): on R1's Intel GPU, painting on the GPU drew the page in shifted and doubled pieces (14 December 2026). To try GPU painting again, for example after an update of WebKitGTK, start with `WEBKIT_SKIA_ENABLE_CPU_RENDERING=0 paigares-next`. If the window stays white or empty, or the page breaks into pieces, start once with `WEBKIT_DISABLE_DMABUF_RENDERER=1 paigares-next` (right, but slower), and tell the agent what you see.

## 2. Ready for you when

The agents tick these before they ask you to test.

- [x] Every screen of Test 1 passed its beauty round with reports in `docs/reviews/<id>/<date>/`. Einstellungen and Papierkorb passed their bar of 8. Bibliothek, Kurs and Editor (with the Seitenübersicht) stayed just below 9 and go into Test 1 with your written exception of 13 December 2026 (`decision.md` in each round, issues #5 to #9).
- [x] Budget rows 1, 2, 5, 9 and 12 (`docs/budgets.md`) are measured and inside their budget, in the container and the browser bench on 14 December 2026 (`docs/status/test-1.md`, "The gates"). On R1 you measure them again.
- [x] 100 runs of `kill -9` while writing lose at most the last stroke: 100 kills, 0 resolved strokes lost, 0 damaged documents (crash harness, 14 December 2026).
- [x] The real-app tests pass on the tested commit (section 5): 9 of 9 in CI on 14 December 2026.
- [x] `ci-ok` is green on the tested commit.
- [x] The test build's commit is named in the request to you: `6e8dc4f`, [run 49220473795](https://github.com/SirJulss/Paigares/actions/runs/49220473795), which has the bug hunt's fix.

## 3. What you check on R1

Write with the pen as in a lecture. For each row: pass or fail, and a note when something felt wrong.

| # | Check | Pass |
| --- | --- | --- |
| 1 | Bibliothek: create a course, rename it, open it | |
| 2 | Kurs: add lectures, open one, go back | |
| 3 | Editor: write with all 4 pens; the line follows the pen without a visible lag | |
| 4 | Radierer: erase strokes, also with the pen's eraser end | |
| 5 | Lasso: select, move and delete strokes | |
| 6 | Rückgängig and Wiederholen across several pages | |
| 7 | Papierarten: Kariert 5 mm (the default), Liniert, Punkte, Blanko; A4 and Endlos | |
| 8 | Seitenübersicht: add, reorder and open pages | |
| 9 | Papierkorb: delete a lecture, restore it | |
| 10 | Einstellungen: change language and theme | |
| 11 | Hausthema hell and dunkel: everything readable, nothing jumps | |
| 12 | Deutsch and English: no missing or cut-off text | |
| 13 | Linux pen helper: pressure, eraser end and barrel button work under niri (the checklist in `docs/spikes/sp-pen-linux.md`); if the helper is off, or it switched itself off and showed its hint, writing still works through Pointer Events | |
| 14 | Close the app while writing (or kill it); after the restart at most the last stroke is missing | |
| 15 | Palm on the screen while writing leaves no marks | |
| 16 | Zoom with Control and the wheel (or two fingers), and with ⋮ › Zoom: the page indicator shows inside the page's edges | |

## 4. Afterwards

Tell the agent pass or fail per row. It records your answers in `docs/reviews/milestone-test-1/<YYYY-MM-DD>/hand-checklist.md` and opens an issue for every fail (P0 for data loss or a crash on the pen path). Test 1 passes when every row passes and the acceptance of the plan holds: 100 `kill -9` lose at most the last stroke, every screen ≥ 9, budget rows 1, 2, 5, 9 and 12, and your test on R1.

## 5. The automated tests of the real app

A coding agent on the laptop itself can run these tests and the app on the real screen; `docs/runbooks/agent-on-r1.md` says how.

These run the app itself, not the UI in a browser: the `paigares-app` binary with the UI it embeds, the core on SQLite and the pen plugin, on a virtual display (Xvfb), driven through `tauri-driver` and WebKitWebDriver by a small WebDriver client of our own (`e2e/app/webdriver.ts`). They are for the agents and for CI; you do not need them for your test on R1.

```sh
bash e2e/app/run.sh               # builds the UI, the app and the home server, then runs e2e/app/app.test.ts
bash e2e/app/run.sh --no-build    # the same with the binaries of the last run
PAIGARES_KILL_ROUNDS=50 bash e2e/app/run.sh --no-build   # more rounds of the kill test
bash e2e/app/run.sh budgets       # release build, then budget rows 5, 7, 9 and 12 in the app (about 1 min after the build)
```

The kill test runs 5 rounds by default and as many as `PAIGARES_KILL_ROUNDS` says. The plan's acceptance of 100 `kill -9` runs while writing is the crash harness (`cargo test -p paigares-testkit --test crash`), which kills the core without the app.

`bash e2e/webkit/run.sh` is a check of its own: it scrolls the built UI in a plain WebKitGTK window and compares the screen with what the page has drawn (`e2e/webkit/README.md`).

**In CI** the tests run in the Linux leg of the lane `desktop` of `.github/workflows/ci.yml`, in the step "Real-app tests on Linux" (limit 10 minutes), so a pull request that breaks saving fails before it reaches `main`. `.github/scripts/changed.sh` starts the lane for Rust, JavaScript and CI changes and for `e2e/app/`; documentation alone does not start it. The step installs `webkit2gtk-driver`, `xvfb` and `xauth` with apt and `tauri-driver` 2.2.0 (`TAURI_DRIVER_VERSION` in the workflow), runs `bash e2e/app/run.sh`, and on a failure keeps the screenshots as the artefact `app-test-results` for 14 days. They first ran on a runner for pull request #10 on 14 December 2026: 9 of 9 in 27 s, after one fix (the app under test gets no session bus, so the single-instance plugin cannot hand a second start to the first app; the two apps of the sync test have one bus each, as on two desktops). The tests of the pen helper in the list below follow its setting and its clock; the helper's failure rules (the watchdog with its switch-off after three missed contacts) are covered by the unit tests and the browser bench, not by a real-app test. The switch-off at the lift of a stroke is covered the same way, and by the simulator's grid test in `packages/ink/src/input/sim/`.

They need `xvfb-run`, `dbus-daemon`, `WebKitWebDriver` (Debian and Ubuntu: the package `webkit2gtk-driver`; other distributions often ship it with WebKitGTK itself) and `tauri-driver` (`cargo install --locked tauri-driver`), next to what `cargo build -p paigares-app` needs. The script builds with `--features tauri/custom-protocol`: a plain `cargo build -p paigares-app` makes the development variant, which loads the UI from `http://localhost:5173` and shows an empty window without the dev server.

Every test starts the app on its own empty data directory (`PAIGARES_DATA_DIR`) and removes it afterwards. Screenshots of each run land in `e2e/app/test-results/` (not committed).

| Test | What it shows |
| --- | --- |
| First start, a course, a stroke, undo and redo, trash and restore | The first start shows the empty Bibliothek. "Create course" opens Vorlesung 1. A stroke drawn with pointer actions is saved by the core. Rückgängig and Wiederholen change the saved ink. The course goes to the Papierkorb and comes back with its ink. |
| A pen contact that never lifts is closed by the next press, and both are saved | WebKitWebDriver's pen goes down and never lifts. The next mouse press closes it and keeps its stroke, the mouse writes, and Rückgängig and a tool pick work again. |
| Quit and start again | Two strokes, a scroll, the window is closed. The next start opens the page it was closed on, with both strokes, and takes a third. |
| Written without scrolling, quit and start again | One stroke and no scroll. Opening the lecture already told the core where the person reads, and the next start opens that lecture. |
| `kill -9` right after an acknowledged stroke | Five rounds on one library (more with `PAIGARES_KILL_ROUNDS`): a stroke, `SIGKILL` as soon as the core has answered for it, a new start. Every acknowledged stroke is there and the library, the page list and the ink read. One more kill while the last stroke's call is still on its way: that stroke is kept or lost whole, nothing else changes. |
| Undoing the stroke that made a page | The first stroke on the empty page after page 1 makes page 2. Rückgängig takes the page away again and the view stays where it is; Wiederholen brings it back with the same id. |
| Core events over the channel | Another session creates a course and the open Bibliothek lists it without a reload. A reloaded window loses its old session. |
| The Linux pen helper follows its setting | The plugin answers the window. "Linux-Stifthelfer: Aus" switches the native helper off through the open editor, "Automatisch" switches it on again. |
| The WebKit web process paints on the CPU and keeps its storage in the data directory | The web process the app starts has `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1` in its environment, which the app sets first in `main` (on R1's Intel GPU, painting on the GPU drew the page in pieces), and its `XDG_DATA_HOME` lies inside the test's data directory. |
| The pen helper measures its clock once | The first editor sends 8 clock pings. Back to the course and into the lecture again within 30 s, the new editor subscribes without pings. |
| Two apps synchronise over a home server | `paigares serve` on 127.0.0.1 and two apps, each with its own data directory and D-Bus session. The first pairs with address and code, the second with the link that "Copy pairing link" put on the clipboard. Strokes appear on the other device, in its core and on its open page. The server stops, both write on the same page and one adds a course; the server comes back and both cores hold the same courses, lectures, pages and stroke ids, none lost and none twice. A course trashed on the one is in the Papierkorb of the other, which restores it for both. What the server logs is in `e2e/app/test-results/home-server.log`. |

What they cannot show: a pen. WebKitWebDriver can name a pointer "pen", but it then sends the contact without its end, so the tests write with the mouse; the virtual display has no tablet either. Pressure, tilt, the eraser end, the barrel button, palm rejection and the helper's own fallback are yours to check in rows 3, 4, 13 and 15 above. A power cut is not `kill -9`: the kill leaves the operating system's cache intact (`docs/core/crash-safety.md`).

`bash e2e/app/run.sh budgets` writes a 100-page course through the core (`crates/testkit/examples/budgets.rs`), opens it in the release build and measures on the page's own clock: row 5 (a click until the paint that shows its effect), row 7 (the click on a lecture until its first page takes ink), row 9 (`ink.add` over IPC until the answer after the commit) and row 12 (timers, animation frames and CPU time from 1 s to 6 s after the last input). The virtual display renders in software and has no GPU, so R1 has to confirm rows 5 and 7; row 9 depends on the SSD's sync time, which is 0.1 ms in the container.
