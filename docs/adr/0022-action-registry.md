# ADR-0022: Action registry

**Status:** Accepted

**Date:** 2026-12-13

**Deciders:** SirJulss (owner)

## Context

The owner asks for every button to be questioned: can it be simpler, combined, better placed, is there too much on the screen? 0.3 added controls one by one.

## Decision

- One list in `@paigares/ui` creates the bars, menus, command palette, shortcut list, tooltips and the `data-action` attributes that the beauty round measures.
- Fields: `id, label{de,en}, icon, shortcut, scope, frequency (M, L, W, R), priority, placement{c,m,e}, run, enabled, visibleWhen`, plus a frequency per screen. M means several times a minute, L every lecture, W weekly, R rarely.
- CI checks: only M and L actions are visible at rest, no action has two visible routes, the budgets 8/12/12 hold (compact, medium, expanded), and every gesture has a visible action.
- The counting rule is the plan's: every focusable or tappable element at rest counts; context surfaces have their own limit of 6.

## Consequences

- A new control means a registry entry with a frequency; nothing is added to a bar by hand.
- The beauty round reads the same data, so its control count matches CI.

## Links

- [Plan: Oberfläche (Aktionsregister, Zählregel)](../plan.md)
- [Architecture §3](../design/architecture.md)
- [UX design system §4](../design/ux-design-system.md)
- [Review: product and UX (P11)](../design/reviews/product-ux.md)
