# Kladde

A notebook for your stylus that turns your handwriting into LaTeX. You write as you would on
paper. In the background, Kladde picks out headings, lists, formulas, tables and automata and
sets them as a LaTeX document. Your handwriting is always saved next to the LaTeX.

Everything runs on your own computer. There is no account and no cloud, and once it is set up
Kladde needs no internet connection.

![A page of notes on the left, the LaTeX it became on the right](docs/screenshots/notebook.png)

## What Kladde does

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

Kladde runs on Linux. You need Python 3.10 or newer and a Chromium-based browser (Chromium,
Chrome, Brave, Edge or Vivaldi) for the app window. The install script takes care of the rest:

```bash
git clone https://github.com/SirJulss/kladde.git
```

```bash
cd kladde && ./install.sh
```

The script recognizes Arch (including CachyOS), Fedora and Debian/Ubuntu, and

1. installs the packages: Python, a compiler, Vulkan headers, TeX Live (with German, TikZ and
   LuaLaTeX) and Chromium if no Chromium-based browser is installed,
2. builds `llama-server` from llama.cpp, with Vulkan if your graphics card supports it,
   otherwise for the CPU only,
3. downloads the two models (about 5 GB, or about 3 GB with `--small`),
4. puts `kladde` into `~/.local/bin` and adds an entry to your app menu.

It asks before every step that installs something. So far the script has been run on Ubuntu;
the Arch and Fedora paths are written but untested. Options:

| Option | Effect |
|---|---|
| `--yes` | don't ask |
| `--small` | smaller models (~3 GB instead of ~5 GB), a little less accurate |
| `--cpu` | don't use the graphics card |
| `--no-tex` | no TeX Live (no typeset PDF then, the LaTeX source still works) |
| `--no-packages` | don't touch system packages |
| `--no-models` | download the models later with `kladde setup` |
| `--uninstall` | remove the program, models and menu entry; your notebooks stay |

You can also set it up by hand: put `llama-server` somewhere, then

```bash
python3 kladde.py setup --llama-server /path/to/llama-server
```

```bash
python3 kladde.py
```

`kladde check` shows what was found and what is missing.

## Starting

Run `kladde` in a terminal or pick "Kladde" in your app menu. It opens in its own window.
If Kladde is already running, starting it again only opens another window for it.

| Command | Effect |
|---|---|
| `kladde` | Kladde in its own window |
| `kladde --no-window` | only the server; then open `http://127.0.0.1:8765` in a browser |
| `kladde --no-math` | without the formula model, saves about 2.5 GB of memory |
| `kladde --data FOLDER` | keep notebooks somewhere else |
| `kladde check` | check the setup |

Settings live in `~/.config/kladde/config.json`, the program and models in
`~/.local/share/kladde/`.

## Using it

A stylus writes, a finger moves the page. If you want to write with your finger, change that in
the settings (gear icon at the top right, "This computer").

Tap the active tool again to see all its colors, widths and pen types. The preview on the right
shows what Kladde has read; the button with the TeX icon hides it, so the page gets the full
width.

![The home screen with your notebooks and a cheat sheet](docs/screenshots/home.png)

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

**How Kladde reads your pages.** The home screen has a cheat sheet. In short: underline
headings or write them larger, start list items with a dot, a dash, "1." or "a)", draw tables
as a grid of lines (with or without a frame), draw automata as circles with arrows (double
circle = final state, arrow from outside = start). Code, formulas and freehand sketches can be
switched in the margin of a paragraph if Kladde gets them wrong.

## Your data

Every notebook is a folder in `~/Kladde`:

```
~/Kladde/<name>/notebook.json             title, settings, order of the pages
~/Kladde/<name>/pages/<page>.json         one file per page: every stroke, reading and correction
~/Kladde/<name>/pages/.deleted/           deleted pages, to restore them
~/Kladde/<name>/files/<hash>.pdf          imported PDFs
~/Kladde/<name>/<name>.tex, <name>.pdf    LaTeX export
~/Kladde/<name>/<name>-handwriting.pdf   handwriting export
~/Kladde/.trash/                          deleted notebooks
```

Every stroke is a list of points with pressure and time, readable as JSON. So you can have your
pages read again later by a better model. To back up, copy the `~/Kladde` folder. Files are
written atomically: a crash in the middle of saving never leaves half a file behind.

## Stylus on Linux

Kladde takes the stylus through the browser's pointer events. On Wayland, Chromium can report
pressure and the eraser end if the compositor supports the tablet protocol; niri, GNOME and KDE
do. If the stylus still acts like a mouse (no pressure, your hand draws strokes), try running
it through XWayland:

```bash
KLADDE_BROWSER_ARGS=--ozone-platform=x11 kladde
```

Pick a specific browser with `KLADDE_BROWSER=brave` (or another name).

## Troubleshooting

- **Nothing gets recognized.** `kladde check` tells you whether `llama-server` and the models
  were found. The model logs are in `~/.local/share/kladde/logs/`.
- **Recognition is slow.** Without a graphics card, reading a full page for the first time can
  take about two minutes; after that, Kladde only reads what changed. `--small` or `--no-math` help on slower machines.
- **No PDF from the LaTeX.** TeX Live or a package is missing; the message is in the PDF tab.
  The LaTeX source is there either way.
- **Encrypted PDFs** can be imported and written on. In the handwriting PDF they are embedded
  as images, because encrypted pages can't be copied over.

## Development

No build step: the server is plain Python without dependencies (`kladde.py`, `server/`), the
interface plain JavaScript (`static/`).

```bash
node --test tests/*.test.mjs
```

```bash
python3 -m unittest discover -s tests -p 'test_*.py'
```

`tools/e2e.mjs` drives the whole app with Playwright (synthetic handwriting from Hershey fonts,
the real models):

```bash
node tools/e2e.mjs http://127.0.0.1:8765 /tmp/kladde-e2e
```

## License

MIT, see [LICENSE](LICENSE). Bundled third-party components and the models have their own
licenses, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
