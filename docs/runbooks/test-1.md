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
   - R1 under CachyOS: `cd arch && makepkg -si`
   - Fedora (live USB, for GNOME and KDE): `sudo dnf install ./paigares-next-*.rpm`
   - Debian or Ubuntu: `sudo apt install ./paigares-next_*.deb`
4. The app is called **Paigares Next** (`io.github.sirjulss.paigares.dev`). It installs next to Paigares 0.3, which stays your fallback. A newer test build of the same version replaces the older one (`makepkg -si` and `dnf reinstall` ask first).

Test builds are only for your own devices. They can still contain licence exceptions and theme entries that wait for your decision; a release cannot (`.github/scripts/release-gates.sh`).

## 2. Ready for you when

The agents tick these before they ask you to test.

- [ ] Every screen of Test 1 passed its beauty round (≥ 9, "zu viel?" Nein) with reports in `docs/reviews/<id>/<date>/`: Bibliothek, Kurs, Editor, Seitenübersicht, Papierkorb, Einstellungen.
- [ ] Budget rows 1, 2, 5, 9 and 12 (`docs/budgets.md`) are measured and inside their budget.
- [ ] 100 runs of `kill -9` while writing lose at most the last stroke.
- [ ] `ci-ok` is green on the tested commit.
- [ ] The test build's commit is named in the request to you.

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
| 13 | Linux pen helper: pressure, eraser end and barrel button work under niri; if the helper is off, writing still works through Pointer Events | |
| 14 | Close the app while writing (or kill it); after the restart at most the last stroke is missing | |
| 15 | Palm on the screen while writing leaves no marks | |

## 4. Afterwards

Tell the agent pass or fail per row. It records your answers in `docs/reviews/milestone-test-1/<YYYY-MM-DD>/hand-checklist.md` and opens an issue for every fail (P0 for data loss or a crash on the pen path). Test 1 passes when every row passes and the acceptance of the plan holds: 100 `kill -9` lose at most the last stroke, every screen ≥ 9, budget rows 1, 2, 5, 9 and 12, and your test on R1.
