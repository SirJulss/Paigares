# Accessibility review (design:accessibility-review): Editor, loop 0 of the confirming round

Target: WCAG 2.2 AA with AAA target size on touch and pen (`.ux-profile.md`).

## Automated

axe-core (wcag2a, wcag2aa, wcag21a, wcag21aa, wcag22aa) on every editor state at 412x915 with touch and 1280x800, light and dark, German: 44 state runs, 0 serious or critical findings, 0 moderate or minor findings, 0 runs with an error. Result in `axe.json`.

The contrast gate (`cargo xtask themes --check`) passes for all 19 themes, with "generated files are up to date".

## Manual and e2e

| Criterion | Evidence | Result |
| --- | --- | --- |
| 1.4.3 / 1.4.11 contrast | gate above; paper edge token present against the desk | pass |
| 1.4.4 / 1.4.10 resize and reflow | no overflow at 412 and 800 widths (metrics `overflow` 0 everywhere); `user-scalable` not blocked (behave audit `zoomBlocked` 0) | pass |
| 2.1.1 keyboard | e2e: 1 to 4, E, L, Ctrl+Z, Ctrl+Shift+Z, G, zoom keys, Esc; V does nothing | pass |
| 2.4.3 / 2.4.7 focus | focus visible in the shots; Esc returns focus (e2e) | pass |
| 2.5.1 gestures | every gesture has a button (two-finger tap: Rückgängig; pinch: ⋮ zoom row) | pass |
| 2.5.3 label in name | "Theoretische Informatik, zurück" starts with the visible text | pass |
| 2.5.8 / AAA target size | smallest target 48 px on touch at all sizes; 40 px at 1280x800 only in the mouse capture, e2e proves 48 px with touch | pass |
| 3.3.1 / 3.3.3 errors | the error state says what happened and offers Erneut versuchen; the save error toast stays until saved | pass |
| 4.1.2 names and roles | icon buttons carry aria-labels with the pen's tool and colour (for example "Füller, Tinte"); the screen is the `main` landmark with an h1 ("Vorlesung 8", visible h1 in the error state); the page stack is named "Seiten von Vorlesung 8" | pass |
| 4.1.3 status messages | the toast and the page indicator exist as text in the page (text dump); live-region roles were not probed in this round | not probed |
| Meaning not by colour alone | the active tool has a filled background and the pressed state; the Lasso has text "Beendet die Auswahl" | pass |

## Findings

None.
