# beauty-shots v2

Screenshots and metrics for the beauty and practicality round (plan, "Qualität", step 3; the
skill `.claude/skills/schoenheit`). It builds `@paigares/ui`, serves it with `vite preview`, opens
every screen and state of the Test 1 specs in `docs/screens/` with the MockBackend's demo data
(`?mock=demo`, `?mock=empty`, `?mock=fail`, `&latency=`) and writes, per shot, a PNG and a JSON
file, plus `metrics.json` with all shots.

```sh
PLAYWRIGHT_CHROMIUM_EXECUTABLE=/usr/bin/google-chrome node tools/beauty-shots/shoot.mjs
node tools/beauty-shots/shoot.mjs --screens editor,library --themes all --out /tmp/shots
node tools/beauty-shots/shoot.mjs --url http://127.0.0.1:5173 --no-build   # a running dev server
```

| Option | Default | Meaning |
| --- | --- | --- |
| `--out DIR` | `$TMPDIR/paigares-beauty-shots/<date>` | Where shots go; never the repository |
| `--screens a,b` | all | `library`, `course`, `editor`, `settings`, `trash`, `pair`, `pdf-import` |
| `--states a,b` | all | State names from `states.mjs`, such as `editor-ready,library-ready` |
| `--scale N` | `1` | Device pixel ratio; the round measures at 1, pictures for people use 2 |
| `--dist DIR` | `packages/ui/dist` | Build and serve from this folder, so several rounds (and the e2e tests) can build at once |
| `--sizes plan\|all` | `plan` | 412×915, 800×1280, 1280×800 and R1; `all` adds 360×800 |
| `--themes house\|all` | `house` | Paigares Hell and Dunkel; `all` adds the 17 other themes on Bibliothek and Editor at 1280×800 |
| `--locale de\|en` | `de` | The UI language |
| `--url URL`, `--no-build` | build and serve | Use a server that already runs |

R1's size comes from `BEAUTY_R1=WxH` (default 1920×1080 until `tools/devicecheck` records it).
Touch is on for every size but 1280×800, so the 48 px target rule applies there.

A shot waits until the editor's tiles are painted at the current zoom (`data-tiles="ready"` on the
ink engine's stage), then the state's settle time. Before 20 December 2026 the blank lecture was
shot 150 ms after its first tile canvas, while the tiles of two scales still stood side by side.

## Metrics (`metrics.mjs`)

| Field | Meaning |
| --- | --- |
| `controlsAtRest`, `counted` | Controls at rest by the plan's counting rule: bar, reserved slot, header and content (`data-place`); list rows, menus, popovers, dialogs, the selection toolbar and the toast are left out |
| `unregistered` | Counted controls without a `data-place`: each should come from the action registry |
| `contextControls` | The most controls in one open popover, dialog or selection toolbar, without content choices (`data-place="row"`) |
| `pageShare` | The editor's page area over the window; `null` on other screens and while the Reinschrift panel is open (`editor.md`: the page share with the panel open is the panel spec's) |
| `smallestTarget`, `smallestFont` | Smallest hit box side and font size on screen, CSS px; typeset maths (`.katex`) is left out, it follows TeX's script sizes like the PDF (`.ux-profile.md` E4) |
| `overflow` | Sideways scroll of the page, px |
| `typeSizes`, `fontWeights` | Distinct values on screen, typeset maths left out |
| `consoleErrors` | Console errors and uncaught exceptions |
| `caps` | Which caps of the round these numbers hit (budget 8/12/12, context ≤ 6, page share 80/88/90 %, targets 48/40, fonts ≥ 12, overflow, console errors, a state that could not be captured) |

The raters and the contrast gate decide the rest; this tool only measures.
