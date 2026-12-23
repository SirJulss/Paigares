# UX audit: settings (Einstellungen), second loop
Shots `l2/shots-A` (48 settings shots: ready, pen, marker, reading, loading, error in 4 sizes and 2 themes), Settings.svelte, Segmented.svelte, PenEditor.svelte, lib/app.svelte.ts. No browser run.
Metrics: overflow 0, console errors 0, smallest target 48 touch and 40 at 1280, smallest font 14, at most 4 type sizes (14, 16, 20, 26), weights 400/500/600.
Pattern: Settings, one column; the Heimserver block is a component of its own under it.

## Hard gate
1 Banned list: one profile conflict, cosmetic 1. 2 Modal vs inline: pass; the pen editor unfolds in its row (Settings.svelte:~268). 3 Rename: n/a. 4 Destructive: n/a. 5 Verb-first copy: pass. 6 Validation: n/a, every control saves at once; failure now rolls back (below). 7 Motion: pass. 8 Pattern: pass. 9 Overflow and targets: pass. 10 Finish: pass (settings-ready-412x915-paigares-light, -1280x800-paigares-dark).

## First loop, rechecked
| # | First loop | Now |
| --- | --- | --- |
| 1 | A refused save leaves the rejected choice selected | **fixed**: `setPrefs` shows the change at once and takes it back when the core refuses (lib/app.svelte.ts:270-290, `#showPrefs`); the alert sits under the control that failed (Settings.svelte, `error(key)` snippet); covered by e2e/tests/settings.spec.ts:297-360 for segmented, switch, theme, language, pen kind, colour and width. Test not run here |
| 2 | Swatch inside the theme select | **open**, cosmetic |
| 3 | "Gesten" h3 against plain legends | **partly fixed**: same type style now (Settings.svelte, h3 rule), heading level still differs |
| 4 | Finger: yes/no title, mode options | **open** |
| 5 | Language hint always on screen | **fixed**: gone (no "lädt neu" text in de.json or the shots) |
| 6 | Two gestures in one switch | **open** |
| - | No reader setting | **fixed**: "Handschrift lesen: Automatisch, Dieses Gerät, Aus" with a line saying who reads (Settings.svelte:395-419; settings-reading-412x915-paigares-light) |

## Open findings (no defects)
1. **cosmetic** The theme select carries a swatch inside the field (Settings.svelte:~197-216; settings-ready-412x915-paigares-light). The profile allows icons in inputs only for search and clear; no exception is recorded.
2. **cosmetic** "Gesten" is an h3, "Schreibhand", "Mit dem Finger schreiben" and "Handschrift lesen" are legends; the heading outline does not match the visual group.
3. **cosmetic** "Mit dem Finger schreiben" is answered with "Automatisch / Immer" (finger_auto, finger_on).
4. **cosmetic** `gesture_taps`: one switch for undo (two fingers) and redo (three).
5. **cosmetic** Switch labels wrap to two lines at 412 (settings-ready-412x915-paigares-light), so rows differ in height.
6. **cosmetic** No preview of the pen, and the row summary "Füller, Tinte" omits the width (Settings.svelte, `penSummary`; settings-pen-412x915-paigares-light).
7. **cosmetic** The reader line prints a raw model id ("qwen3-vl-2b-q4", settings-reading-412x915-paigares-light) and does not say what "Automatisch" versus "Dieses Gerät" means; "Heimserver" is left out on purpose (Settings.svelte comment).
8. **cosmetic** "Handschrift lesen" sits last in "Schreiben" under hand and finger, though it concerns the Reinschrift; a student coming from the panel is led there by focus, others scroll past it.

## Domain skills
page-patterns, labels, defaults (saves at once), keyboard (Esc folds the row, focus returns, :121-135), errors (rollback plus alert), loaders (skeleton after 100 ms in the ready layout, settings-loading-412x915-paigares-light): pass. forms: pass now.
## Unproven
Contrast, the Linux pen-helper row (only on Linux), reader states other than "ready" (no shots for off, no_model, downloading), the rollback in a live browser.
Open: 0 defects, 8 cosmetic here; 10 cosmetic in total across the six reports (adds the repeated words and the generic save error).

## After this report

The line under "Handschrift lesen" no longer names the model file: it says who reads ("Dieses Gerät liest deine Handschrift."), or that the model is missing and how big it is.
