# Paigares

A notebook for your stylus that turns your handwriting into LaTeX. You write as you would on
paper. In the background, Paigares picks out headings, lists, formulas, tables and automata and
sets them as a LaTeX document. Your handwriting is always saved next to the LaTeX.

Paigares runs on your own devices: as an app on Linux, Windows, macOS and Android, and syncs them
through a home server of your own (in Docker, for example), reached over Tailscale. There is no
account and no cloud. Every device keeps all notebooks and works offline.

![A page of notes on the left, the LaTeX it became on the right](docs/screenshots/notebook.png)

## What Paigares does

**Writing**
- Fountain pen, ballpoint, pencil and highlighter, each with its own color and width.
  The fountain pen follows the pressure of the stylus.
- An eraser for whole strokes or for exactly what it touches. The eraser end or the side button
  of the stylus erases directly. Scribbling over something deletes it, too.
- Lasso: move a selection, scale it by its corners, recolor, copy, cut, duplicate, or drag it
  onto another page.
- One finger scrolls, two fingers zoom. Tap with two fingers to undo, with three to redo.
  Your hand can rest on the screen.
- Grid, lined, dotted and blank paper. A4 pages, or endless pages that grow to the right and
  downwards while you write.
- Light and dark mode, or whatever your system uses.

![Dark mode, with the page overview open](docs/screenshots/dark.png)

**Organizing**
- As many notebooks and pages as you like, with a page overview for jumping around and
  reordering pages.
- Saves on its own after every change. Only pages that changed are written, so a thick notebook
  saves as fast as a thin one.
- PDF import: add lecture slides or worksheets as pages and write on them. Notes on PDF pages
  stay out of the LaTeX.
- Search across your handwriting and imported PDFs, in one notebook or all of them. It forgives
  typos and umlauts ("atomata" finds "automata", "Ubergang" finds "Übergang").
- Export as LaTeX (`.tex` and the typeset PDF) and as a handwriting PDF of your pages, paper
  pattern included.

![Notes and highlighter on an imported lecture slide](docs/screenshots/pdf.png)

**Recognition**
- Text and formulas are read by two small vision models (Qwen3-VL-2B and Uni-MuMER) that run
  locally through llama.cpp, while you keep writing.
- The structure comes from the layout of the page: underlined lines become headings, grids of
  lines become tables (booktabs), circles with arrows become automata (TikZ), a box around a
  sentence frames it, and a paragraph that starts with "Definition", "Theorem" or "Proof"
  becomes that environment.
- Notes can be in English or German, set per notebook. German notes get German LaTeX
  (babel `ngerman`, "Satz", "Beweis") and German keywords work as well ("Def.", "Satz", "Bsp.").
- Tap a paragraph in the margin to correct any reading. The correction stays until you rewrite
  that paragraph.
- Pencil and highlighter are just for you and never show up in the LaTeX.
- Optionally, a pixel look for formulas with [MinecrafTeX](https://github.com/ChattelionLuo/MinecrafTeX).

![Colors, widths and pen types of the active tool](docs/screenshots/pens.png)

## Installation

**The apps** for Linux (`.deb`, `.rpm`, `.AppImage`), Windows (`.msi`, `.exe`), macOS (`.dmg`)
and Android (`.apk`) are built by GitHub Actions. A tag `v*` (for example `git tag v0.3.0 && git push
origin v0.3.0`) makes a draft [release](https://github.com/SirJulss/Paigares/releases) with all of
them. Every run of **Apps and server image** also keeps them as downloads under Actions.

- Without models of their own (Windows, macOS, Android), the apps have the handwriting read by your
  home server, started with AI on (see below).
- The macOS app is not signed: open it the first time with a right click, **Open**.
- On Android, allow installing apps from your browser or file manager when it asks.

**Linux with the models.** On Linux, Paigares can run the recognition models itself. It then opens
in a Chromium-based browser (Chromium, Chrome, Brave, Edge or Vivaldi) as its own window. The
install script takes care of the rest:

```bash
git clone https://github.com/SirJulss/Paigares.git
```

```bash
cd Paigares && ./install.sh
```

The script recognizes Arch (including CachyOS), Fedora and Debian/Ubuntu, and

1. installs the packages: a compiler, CMake, Vulkan headers, TeX Live (with German, TikZ and
   LuaLaTeX) and Chromium if no Chromium-based browser is installed,
2. installs Rust with [rustup](https://rustup.rs) if it is missing or older than 1.89, and builds
   Paigares,
3. builds `llama-server` from llama.cpp, with Vulkan if your graphics card supports it,
   otherwise for the CPU only,
4. downloads the two models (about 5 GB, or about 3 GB with `--small`),
5. puts `paigares` into `~/.local/bin` and adds an entry to your app menu.

It asks before every step that installs something. So far the script has been run on Ubuntu;
the Arch and Fedora paths are written but untested. Options:

| Option | Effect |
|---|---|
| `--yes` | don't ask |
| `--small` | smaller models (~3 GB instead of ~5 GB), a little less accurate |
| `--cpu` | don't use the graphics card |
| `--no-tex` | no TeX Live (no typeset PDF then, the LaTeX source still works) |
| `--no-packages` | don't touch system packages |
| `--no-models` | download the models later with `paigares setup` |
| `--uninstall` | remove the program, models and menu entry; your notebooks stay |

You can also set it up by hand: put `llama-server` somewhere, then

```bash
cargo build --release
```

```bash
target/release/paigares setup --llama-server /path/to/llama-server
```

```bash
target/release/paigares
```

`paigares check` shows what was found and what is missing.

## Sync and the home server

The home server keeps the notebooks of all your devices; each device keeps a full copy and syncs
when it reaches the server. By default the server only syncs and shows the notebooks in a browser,
read only. With AI on, it also reads handwriting for devices without models, and can be used in a
browser like the app.

```bash
docker compose up -d
```

```bash
docker exec paigares paigares pair
```

The second command shows a pairing code. In the app: **Settings → Sync**, the server's address
and the code. [docs/home-server.md](docs/home-server.md) covers Docker, running it without Docker
as a service, Tailscale, the browser and backups.

## Starting

Run `paigares` in a terminal or pick "Paigares" in your app menu. It opens in its own window.
If Paigares is already running, starting it again only opens another window for it.

| Command | Effect |
|---|---|
| `paigares` | Paigares in its own window |
| `paigares --no-window` | only the server; then open `http://127.0.0.1:8765` in a browser |
| `paigares --no-math` | without the formula model, saves about 2.5 GB of memory |
| `paigares --data FOLDER` | keep notebooks somewhere else |
| `paigares check` | check the setup |
| `paigares --hub` | the home server, sync only; add `--ai` to run the models there |
| `paigares pair` | a pairing code from the running home server |
| `paigares devices` | the devices and browsers paired with it; `paigares remove 3` removes device 3 |

Settings live in `~/.config/paigares/config.json`, the program files and models in
`~/.local/share/paigares/`.

## Using it

A stylus writes, a finger moves the page. If you want to write with your finger, change that in
the settings (the gear on the home screen, or **Settings and sync** in the menu of a notebook).

The colour and the width next to the tools open all colors, widths and pen types. The preview on
the right shows what Paigares has read; the button with the TeX icon hides it, so the page gets the
full width. On a phone the tools sit at the bottom, the preview below the page, and the menu holds
the pages, the search, pencil and lasso.

![The home screen with your notebooks](docs/screenshots/home.png)

**Keyboard**

| Key | Effect |
|---|---|
| `P` `M` `B` `E` `L` | pen, highlighter (marker), pencil, eraser, lasso |
| `Ctrl+Z`, `Ctrl+Y` | undo, redo |
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Ctrl+D` | copy, cut, paste, duplicate the selection |
| `Delete` | delete the selection |
| `Ctrl+F` | search |
| `Ctrl+Plus`, `Ctrl+Minus`, `Ctrl+0` | zoom, fit the page width |
| `Ctrl+.` | preview on/off |
| `Page Up`, `Page Down` | scroll |
| `Esc` | clear the selection, close popups |

**How Paigares reads your pages.** The **?** on the home screen opens a cheat sheet and the
example notebook. In short: underline
headings or write them larger, start list items with a dot, a dash, "1." or "a)", draw tables
as a grid of lines (with or without a frame), draw automata as circles with arrows (double
circle = final state, arrow from outside = start). Code, formulas and freehand sketches can be
switched in the margin of a paragraph if Paigares gets them wrong.

## Your data

Every notebook is a folder in `~/Paigares`:

```
~/Paigares/<name>/notebook.json             title, settings, order of the pages
~/Paigares/<name>/pages/<page>.json         one file per page: every stroke, reading and correction
~/Paigares/<name>/pages/.deleted/           deleted pages, to restore them
~/Paigares/<name>/files/<hash>.pdf          imported PDFs
~/Paigares/<name>/<name>.tex, <name>.pdf    LaTeX export
~/Paigares/<name>/<name>-handwriting.pdf   handwriting export
~/Paigares/.trash/                          deleted notebooks
```

Every stroke is a list of points with pressure and time, readable as JSON. So you can have your
pages read again later by a better model. To back up, copy the `~/Paigares` folder. Files are
written atomically: a crash in the middle of saving never leaves half a file behind.

Paigares used to be called Kladde. On its first start it moves `~/Kladde`, `~/.config/kladde`
and `~/.local/share/kladde` to the new names, unless those already exist.

## Stylus on Linux

Paigares takes the stylus through the browser's pointer events. On Wayland, Chromium can report
pressure and the eraser end if the compositor supports the tablet protocol; niri, GNOME and KDE
do. If the stylus still acts like a mouse (no pressure, your hand draws strokes), try running
it through XWayland:

```bash
PAIGARES_BROWSER_ARGS=--ozone-platform=x11 paigares
```

Pick a specific browser with `PAIGARES_BROWSER=brave` (or another name).

## Troubleshooting

- **Nothing gets recognized.** `paigares check` tells you whether `llama-server` and the models
  were found. The model logs are in `~/.local/share/paigares/logs/`.
- **Recognition is slow.** Without a graphics card, reading a full page for the first time can
  take about two minutes; after that, Paigares only reads what changed. `--small` or `--no-math` help on slower machines.
- **No PDF from the LaTeX.** TeX Live or a package is missing; the message is in the PDF tab.
  The LaTeX source is there either way.
- **Encrypted PDFs** can be imported and written on. In the handwriting PDF they are embedded
  as images, because encrypted pages can't be copied over.

## Development

The program is written in Rust (`crates/`):

- `paigares-core` keeps the notebooks on disk, searches them and merges changes from several
  devices.
- `paigares-server` has the HTTP API, recognition, LaTeX export, sync and the `paigares` command.
- `paigares-app` is the app (Tauri 2). It runs the same server inside, on `127.0.0.1`, and shows
  its pages.

The interface is plain JavaScript without a build step (`static/`).

```bash
cargo test --workspace
```

```bash
node --test tests/*.test.mjs
```

`tools/e2e.mjs` drives the whole app with Playwright (synthetic handwriting from Hershey fonts,
the real models):

```bash
cargo run --release -- --no-window
```

```bash
node tools/e2e.mjs http://127.0.0.1:8765 /tmp/paigares-e2e
```

The app, for this computer (Linux needs the WebKitGTK development packages, see
`.github/workflows/apps.yml`):

```bash
cd crates/paigares-app && npm ci && npx tauri build
```

`npx tauri android build --apk` builds the Android app, with the Android SDK and NDK installed.

GitHub Actions builds all apps and the server image: `.github/workflows/apps.yml`, by hand
(Actions → Apps and server image → Run workflow) or for a tag `v*`, which also makes a draft
release. Android only installs an update over an older version if both are signed with the same
key. Make one once with `tools/android-key.sh`, and add the three secrets it names
(Settings → Secrets and variables → Actions). Without them, every build is signed with a key of its
own.

## License

MIT, see [LICENSE](LICENSE). Bundled third-party components and the models have their own
licenses, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
