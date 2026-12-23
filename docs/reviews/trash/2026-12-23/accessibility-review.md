# Accessibility review: trash (WCAG 2.2 AA)
Method: Trash.svelte, ConfirmDialog.svelte, Menu.svelte, shots and metrics (56 shots). No screen reader, axe or browser run: speech output, focus return and tooltip behaviour need a live check (the repo's e2e/tests/trash.spec.ts covers some, not run here).
Issues: 0 critical, 0 major, 3 minor.

## Findings
| # | Issue | WCAG | Sev | Source and fix |
| --- | --- | --- | --- | --- |
| 1 | The skeleton is `aria-busy` with the label "Papierkorb" and no text; a screen reader hears an empty busy region for the first 100 ms and then the list | 4.1.3 | Minor | Trash.svelte (loading branch). Fine in practice; check live |
| 2 | After a permanent delete nothing is said except the count line's `aria-live="polite"` change | 4.1.3 | Minor | Trash.svelte (`screen-count`); add a status text |
| 3 | The row ⋮ opens a menu of one item; the menu name "Mehr zu „Vorlesung 8“" is right, but the item is reachable only through it | 2.4.x | Minor | by design, keeps the destructive action apart |

## Passes
- Dialog: native `<dialog>` with `showModal()`, `role="alertdialog"`, labelled and described, Abbrechen focused, Esc cancels unless busy, focus returns to the ⋮ or the row in its place (ConfirmDialog.svelte, Trash.svelte:`closeConfirm`). Error inside the dialog is `role="alert"`.
- Names: Wiederherstellen button carries the item ("„Vorlesung 8“ wiederherstellen"), which contains the visible label (2.5.3); row ⋮ "Mehr zu „Vorlesung 8“"; header ⋮ "Mehr zum Papierkorb" with `aria-haspopup` and `aria-expanded`.
- Headings: h1 "Papierkorb"; empty and error state use h2 in the row style, `role="alert"` on the error.
- Targets: 48 on touch sizes and 40 at 1280 (metrics, all trash shots); smallest font 14.
- Meaning not by colour alone: danger rows carry a trash icon and the word.
- Reflow: the row grid switches at 560 px container width; no overflow in 412 or 800 shots.
- Focus after restore moves to the next row's Wiederherstellen or the heading; no focus loss.

## Contrast
The accent text "Wiederherstellen" on the frame and the red "Endgültig löschen" on the raised menu look sufficient in light and dark (trash-row-menu-412x915-paigares-light, trash-ready-1280x800-paigares-dark); the dark danger button uses dark text on coral (trash-confirm-1280x800-paigares-dark). Values not measured; the CI theme gate covers text, accent and danger at 4.5:1.

## Keyboard
Tab: back, header ⋮ (only with items), then per row Wiederherstellen and ⋮. Menu: arrows, Esc returns to the ⋮. Dialog traps focus (modal). No shortcuts on this screen.
## Screen reader
Not run. From code: count line "1 Eintrag" is polite-live; the toast has an action and a close.
Priority: 2, then 1.
