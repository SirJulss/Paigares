# ui-review, Papierkorb, loop 0 (without UXKIN, unreachable)

Reviewed from the 56 German and 56 English shots, in the order the skill asks.

1. Hierarchy and clarity: title, count line, one framed row. The row name is the strongest text, the meta line is muted, one accent action. At 1280x800 the list column is 776 px wide and centred on the 1280 frame; the rest is empty, as on the other list screens.
2. Layout and spacing: phone rows stack name, meta, then an end-aligned action line (as the spec says); desktop rows put the actions centred on the right. Skeleton rows match the ready rows. No jump between loading and ready.
3. Consistency: same header, frame, count line and row style as Bibliothek; menus and dialog use the shared components. Header ⋮ after the title is a deliberate spec decision.
4. Copy: plain, du-form, dates written out, buttons name the action (see copy-check).
5. Generic AI look: none. No gradient, glow, card grid, illustration, emoji or sparkle.
6. Accessibility, touch targets, mobile layout: see accessibility-review; targets 48/40, nothing overflows, destructive dialog is a bottom sheet on the phone.
7. States: loading, empty, error, ready, both menus and the confirmation are captured and complete. Restore toast is covered by e2e.
8. Platform conventions: Restore per item, Empty trash in the overflow, named confirmation for permanent deletion, 30-day rule in the empty state. Matches common desktop and phone trash behaviour.

Defects against the standard, plan or spec:
- The open menus sit outside any landmark (axe `region`, moderate). Low effect: focus is in the menu.
- The demo's ready state has one lecture only; the spec's "plus a trashed page" is not rendered, so the page row and the course row (the "Kurs, wird am ... gelöscht" meta) have no evidence in the shots.

Nothing else found that a user would notice.
