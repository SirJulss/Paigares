# An agent on R1

A coding agent (Claude Code) on the owner's laptop R1 can build and test Paigares where CI and cloud sessions cannot reach: the real WebKitGTK, the real GPU and the niri session. This file is what such an agent needs besides `CLAUDE.md`; it does not need the history of other sessions.

The owner starts it in the repository on the laptop, at `~/paigares-next/repo`: `claude` in a terminal there. To steer it from another computer, run `claude remote-control` there instead, or start `claude` over SSH, ideally in `tmux`. The laptop has to be on, with the owner logged in to niri, for anything that runs on the real screen.

## Rules

- Never read or write the installed app's data, `~/.local/share/io.github.sirjulss.paigares.dev/`: it holds the owner's notes. Every run of the app gets its own `PAIGARES_DATA_DIR` under `~/paigares-next/`. Since 14 December 2026 that directory also holds WebKit's own storage and cache, in `webkit-data` and `webkit-cache`.
- Install system packages only after the owner agrees. Everything else stays under `~/paigares-next/`.
- Work on branches with pull requests, as `CLAUDE.md` says in sections 4 and 5.
- Screenshots of test data are fine. Screenshots of the owner's notes never leave the laptop, and reports and issues contain no note content.
- WebDriver writes with the mouse only. Pressure, tilt, the eraser end, the barrel buttons, palm rejection and how writing feels are the owner's to check (`docs/spikes/sp-pen-linux.md`).

## Setup on CachyOS

1. Packages that are missing, with pacman:
   - base-devel, webkit2gtk-4.1, gtk3, librsvg, xdotool, openssl;
   - rustup, xorg-server-xvfb, grim;
   - webkitgtk-6.0, which ships `WebKitWebDriver` on Arch;
   - nodejs-lts-jod (Node 22, which replaces nodejs), corepack.
2. Rust with rustup. The repository's `rust-toolchain.toml` fetches the pinned version and the wasm32 target.
3. pnpm through corepack, in the version `packageManager` in `package.json` names.
4. tauri-driver with `cargo install --locked tauri-driver --version <v> --root ~/paigares-next`, where `<v>` is `TAURI_DRIVER_VERSION` in `.github/workflows/ci.yml`. Put `~/paigares-next/bin` on the PATH.
5. `pnpm install --frozen-lockfile`.

## Checks

1. **Gates** for what changed, as in `CLAUDE.md`, section 8.
2. **Real-app tests:** `bash e2e/app/run.sh`, 10 tests in about 30 s after the build. The script unsets `WAYLAND_DISPLAY` and sets `GDK_BACKEND=x11`, so the tests run in Xvfb and not on the real screen.
3. **The app on the real screen:**
   - Build as `e2e/app/run.sh` does. The binary is then `target/e2e-app/debug/paigares-app`.
   - Start it with `PAIGARES_DATA_DIR=~/paigares-next/runs/<time>` and no WebKit variables, unless a check compares them. Over SSH, also set `WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` of the owner's niri session.
   - Take screenshots with `grim`. niri runs at scale 1.25.
4. **Driving that app:**
   - Under Wayland, xdotool does not work. Use WebDriver through tauri-driver, as `e2e/app/harness.ts` does.
   - Leave out the harness's Xvfb setting `WEBKIT_DISABLE_DMABUF_RENDERER=1`: on the real screen it changes what you measure.
   - Give each run a fresh data directory, and ask the owner not to click into the window while a script drives it.
5. **Rendering, for the open issues:**
   - Compare `WEBKIT_SKIA_ENABLE_CPU_RENDERING` at its default 1 and at 0, and `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
   - Note what the page shows and the frame interval (median and maximum), and whether the laptop is on battery.

## Report

Per check: what ran, the result, and numbers. If something failed, give the command and an excerpt of its output. Screenshots stay on the laptop; name their paths. Findings that need work become issues, without note content.

## Known on R1

Measured on 14 December 2026:

| What | Value |
| --- | --- |
| Hardware | Intel Raptor Lake-P with Iris Xe graphics (i915), display 1920x1200 at 60 Hz, niri scale 1.25 |
| Software | WebKitGTK 2.54.4, GTK 3.24.52, Mesa 26.3.2, niri 26.04 |

- WebKitGTK's painting on the GPU drew the page in shifted pieces. The app paints on the CPU since #22, and #21 tracks getting back to the GPU.
- A 1 px seam ran through the page when zoomed (#24). It sat on the edges of the ink tiles while the stage scaled them; fixed on 15 December 2026 (pull request #27).
- About 30 instead of 60 frames per second, measured over WebDriver on battery at 26 % (#25). On 15 December 2026 it did not show: rAF median 17 ms idle, writing and scrolling, on mains and on battery at 89 %, in all three WebKit modes.
- The first stroke after a lecture opens has two frames of 40 to 60 ms (#29).

Found on 15 December 2026:

- GTK 3 runs WebKit at device pixel ratio 2 on niri's 1.25 output, and niri scales the window down. WebDriver screenshots are therefore 2x, `grim` shots 1.25x.
- In an agent's Bash, `grep` and `find` are shell functions that fail; use `rg`, `/usr/bin/grep` or `/usr/bin/find`.
- `tauri-driver` and `pnpm` are in `~/paigares-next/bin`; put it on the PATH in every command, or `e2e/app/run.sh` stops with "missing: tauri-driver".
- No Playwright browsers are installed; the bench and the e2e run with `PLAYWRIGHT_CHROMIUM_EXECUTABLE=/usr/bin/google-chrome-stable`.
- The owner may use the screen while a script runs: check that a `grim` shot shows the app before reading it.
