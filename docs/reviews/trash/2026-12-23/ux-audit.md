# UX audit: trash (Papierkorb), round of 23 December 2026
First report for this screen. The pull request's tree; spec docs/screens/trash.md; code packages/ui/src/screens/Trash.svelte, components/ConfirmDialog.svelte, Menu.svelte; shots `l2/shots-A` (56 trash shots: ready, empty, loading, error, menu, row-menu, confirm, in 4 sizes and 2 themes, German). No browser run.
Metrics: overflow 0, console errors 0, no unregistered controls, controls at rest 2 (1 when empty), smallest target 48 touch and 40 at 1280, smallest font 14, at most 4 type sizes (14, 16, 20, 26), weights 400/500/600.
Pattern: List (Pattern 1) with E3 (count line, no pagination below 50 rows).

## Hard gate
1 Banned list: pass. No gradient, blur, caps, `title=`, native dialog in Trash.svelte; the confirmation is the app's own `alertdialog` (ConfirmDialog.svelte).
2 Modal vs inline: pass. Restore is inline and reversible (E1); only permanent deletion has a dialog.
3 Destructive confirm: pass. The title names the item ("„Vorlesung 8“ endgültig löschen?"), the body says it cannot be undone, Abbrechen is focused (ConfirmDialog.svelte:`cancel?.focus()`), the danger button names the action (trash-confirm-1280x800-paigares-dark, trash-confirm-412x915-paigares-light).
4 Verb-first copy: pass (Wiederherstellen, Endgültig löschen, Papierkorb leeren, Abbrechen, Erneut versuchen).
5 Validation: n/a. A failed purge keeps the dialog open with an error inside it (ConfirmDialog `failed`, `role="alert"`).
6 Motion: n/a, none on this screen. 7 Overflow and targets: pass per metrics.
8 Pattern: pass, E3 count line "1 Eintrag" (trash-ready-412x915-paigares-light).
9 Visual finish: pass in light and dark at 412 and 1280.

## Findings
No defects.
1. **cosmetic** The restore toast says „Vorlesung 8“ ist wiederhergestellt. without the course or a way to open it (de.json:640, Trash.svelte:`restoreItem`). Two lectures with the same number from different courses differ only in the meta line.
2. **cosmetic** The purge and empty dialogs say only "Das lässt sich nicht rückgängig machen." (Trash.svelte:181, 194). For a lecture or a course the student is not told what goes with it. The catalogue holds `purge_body` with page and photo counts (de.json:480) but no screen uses it (grep over packages/ui/src), so the better text exists and is not wired. "Papierkorb leeren" ends in a button named "Endgültig löschen", not "Papierkorb leeren".
3. **cosmetic** The header ⋮ sits right after the title, not at the screen edge (trash-ready-412x915-paigares-light). Deliberate (trash.md, Anatomy) so it does not stack above the row ⋮; the cost is that a phone user looks for "Papierkorb leeren" at the right edge.
4. **cosmetic** After a permanent delete or an emptied trash nothing confirms it except the shrinking count line (`aria-live`); no toast. The row just goes.
5. **cosmetic** "gelöscht"/"löschen" repeat: in every row's meta, in the row menu, the dialog title and button (trash-confirm-1280x800-paigares-dark).

## Spec acceptance criteria (trash.md), from code and shots
1 Restore removes the row, toast, focus to the next row: pass in code (Trash.svelte:`restoreItem`). Lecture really back in its course: not shown in a shot, needs a flow check. 2 Dialog names item, Abbrechen focused, Esc closes: pass in code. 3 Papierkorb leeren names the count: pass ("{count} Einträge endgültig löschen?"); no shot of this dialog. 4 Keyboard reach and tooltip: e2e test exists (e2e/tests/trash.spec.ts:39); not run. 5 Phone layout, skeleton height: shots match (trash-ready, trash-loading at 412x915).

## Domain skills
page-patterns, surfaces (destructive named, reversible not), loaders (skeleton at ready height after 100 ms, trash-loading-412x915-paigares-light), empty-states (heading plus a sentence, no illustration, trash-empty-412x915-paigares-light), errors (what, what is safe, retry, trash-error-412x915-paigares-light), keyboard (focus returns to ⋮ or the next row): pass.

## Unproven
The shots show one lecture only. No shot of a page row, a course row, long names, the restore toast, the empty-trash dialog or a failed purge. Contrast not recomputed.
Open: 0 defects, 5 cosmetic here; 9 cosmetic in total across the six reports (adds the phone row height, the one-row menu, the repeated "löschen" and the generic dialog error).
