# Accessibility review: editor (WCAG 2.2 AA target, second loop)
Method: code, shots, `metrics` of 120 shots. No screen reader, no axe, no browser run: anything about speech output, focus order on a device or touch long-press needs a live check.
Issues open: 1 major (code-only), 3 minor.

## First loop, rechecked
| First loop | Now |
| --- | --- |
| Page position `aria-hidden` | **fixed**: `<p id="editor-place" aria-live="polite">` says the page once a scroll rests, the stage is `aria-describedby` it (Editor.svelte:1683, 1690-1695); zoom is said too (:1695, 870) |
| Zoom costly, no value | **fixed**: value in the menu row with `label` "Zoom 157 %" (Editor.svelte:1469) |
| Stage not focusable, no keyboard scroll | **open** |
| Undo cannot say it is empty | **open**, minor |
| Tooltip names need a long press on touch | by spec; names exist as `aria-label`s |
| Dot colour only | minor; `description` carries the name |

## Findings
| # | Issue | WCAG | Sev | Source and fix |
| --- | --- | --- | --- | --- |
| 1 | The canvas is one `role="img"` with no `tabindex` and no page or arrow keys; a keyboard user cannot move to later pages (zoom has keys) | 2.1.1 | Major | Editor.svelte:1676-1687, Esc only at :1443. Add key scrolling on the stage. Code-only; check live |
| 2 | Undo has no disabled or `aria-disabled` state on an empty page | 4.1.2 | Minor | Editor.svelte:226 (`canRedo` only) |
| 3 | Pen and marker state is a dot colour in the bar; the name sits in the `description` | 1.4.1 | Minor | IconButton description; fine for AT, sighted users learn the colour only from the dot |
| 4 | The visual page chip is `aria-hidden`; that is right only while the live region speaks | 4.1.3 | Minor | Editor.svelte:1738-1745 |

## Passes
Targets 48 on touch sizes, 40 at 1280 (metrics). Swatches are radios with names (PenEditor). Popovers: `role=dialog`, Esc closes, focus returns (Floating.svelte). Pressed tool: `aria-pressed` plus tint plus hairline. The sheet and Vollbild cover the page with `inert` on the stage (Editor.svelte:1686) and Esc ends them (:1452). Toast has an action and a close button. Reduced motion handled in CSS.

## Contrast
Gates run in CI (`cargo xtask themes --check`); not recomputed. Dark ⋮ rows look dim in editor-more-1280x800-paigares-dark; whether that is muted text at 4.5:1 needs a live measurement.

## Keyboard
Bar buttons in tab order; 1, 2, E, L, I, V, G act while the page has focus. Esc ends a selection and closes popovers. Mod+-, Mod+=, Mod+0 zoom.

## Screen reader
Not run. From code: stage "Seiten von Vorlesung 8", place line "Vorlesung 8, Seite 1 von 2", zoom line "Zoom 157 %".
Priority: 1, then 2.

## After this report

Changed after these reports: page and arrow keys move through the lecture, so the defect on keyboard scrolling is fixed; "PDF hinzufügen…" has its own icon, the selection bar keeps its distance from the handles, and an ink dot over a slide has a rim of paper.
