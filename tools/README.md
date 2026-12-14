# Tools

Developer tools that are not part of any shipped package. Each runs from the repository root.

| Tool | What it does | State |
| --- | --- | --- |
| `behave-audit/` | Counts the patterns of `ui-ux-audit.json` in the UI sources (`confirm(`, OK buttons, `innerHTML`, raw hex colours, fonts under 12 px, blocked zoom and more) and fails when a count rises above `ui-ux-baseline.json`. pr-fast runs it. | done |
| `latency/` | Camera analysis for budget row 3 (pen tip to light): tracks the pen tip and the end of the ink in 240 fps video; Python and OpenCV, dev only. | planned in M0 |
| `devicecheck/` | Device checks with one command: `adb` scripts on Android, the GTK helper's log and `grim` screenshots on Linux. Records model, CPU, RAM, refresh rate and pen in `docs/devices.md` on the first run and uploads logs to the lab. | planned in M0 |
| `beauty-shots/` (v2) | Screenshots and `metrics.json` for the beauty and practicality round: visible controls, target sizes, font sizes, page share, step counts and which caps a shot hits. It builds `@paigares/ui`, serves it with `vite preview` and opens each screen and state of `docs/screens/` with the MockBackend's demo data (`?mock=demo`), not with `paigares serve --demo`. Options `--states`, `--scale` and `--dist` select states, device pixel ratio and build folder. See `tools/beauty-shots/README.md`. Ported from 0.3. | done (Test 1) |
| `synth/` | Synthetic handwriting from Hershey fonts for tests and the golden-set harness. Ported from 0.3. | planned in M0 |

## behave-audit

```sh
node tools/behave-audit/index.mjs                   # check; exit 1 when a count rises
node tools/behave-audit/index.mjs --json            # counts as JSON, for the lab's metrics
node tools/behave-audit/index.mjs --write-baseline  # store the current counts
node --test 'tools/**/*.test.mjs'                   # the tool's own tests
```

The format of `ui-ux-audit.json` is the one the `ui-ux-behaves:audit` skill reads: `include` and `exclude` globs, and per check a regular expression (`pattern`), the behave it protects, the fix, and optionally `skip` globs and a `with` text that the file must also contain. Patterns are JavaScript regular expressions; a leading `(?i)` makes one case-insensitive. The baseline maps check, then file, to the allowed count. It starts at zero everywhere: the ratchet only lets counts fall, and raising one needs a reason in the pull request.
