<!--
Copy this file to docs/screens/<id>.md before any markup for the screen exists (plan, "Qualität",
step 2). <id> is short kebab case, for example library, editor-write, review-queue. Fill every
section; write "none" where a section really has nothing. Delete these comments.
-->

# Screen: <name in German> (<name in English>)

| Field | Value |
| --- | --- |
| Id | `<id>` |
| Milestone | M<n> |
| Scope tier | v1 / v1.1 (plan, "Umfang") |
| Spec status | draft / ready / built / passed |
| Beauty tier | frequent (bar 9) / rare (bar 8), from the actions at rest (ADR-0036) |
| Depends on | screens this one builds on (a blocked screen blocks this one) |

## Job

One sentence: what the student does here, how often, with which input (pen, finger, keyboard, mouse) and on which width class.

## Pattern

Skill: `vectorlab-ux-skills:page-patterns`; for overlays first `vectorlab-ux-skills:surfaces`.

- **Pattern:** one of the ten product patterns (List, Detail, Form, Dashboard, Settings, Board, Calendar, Split Pane, Analytics, Inbox), a surface (inline, slide-over, bottom sheet, popover, dialog), or the canvas exception from `.ux-profile.md` (editor screens only).
- **Anatomy:** what sits where, top to bottom.
- **Narrow line:** what changes on compact widths (below 600 dp, or below 480 dp height).
- **Page share** while writing, if the screen shows the page: target ≥ 80 % compact, ≥ 88 % medium, ≥ 90 % expanded.

## Behaves

Skill: `ui-ux-behaves:ui-ux` with the matching sub-skill (`-active`, `-passive`, `-dialog`, `-form`, `-table`, `-tabs`, `-date`, `-chart`).

| Container | Behave key | Trigger | What the user sees |
| --- | --- | --- | --- |
| <page or sheet> | `<context>.loading` | on-async | |
| | `<context>.empty` | | |
| | `<context>.ready` | | |
| | `<context>.error` | | what is safe, and the way out (P7) |
| | `<context>.warning` | | only where something is at risk |

Rules to check: nothing interrupts while the pen is down and for 2 s after (P5); status shows only when the user has to act (P7); dialogs only for irreversible actions.

## Compare

Skill: `ui-design-review:ui-compare`. Say whether real examples were opened or only platform conventions were used; never describe a screen that nobody looked at.

| Product | How it solves this moment | Worth taking over? |
| --- | --- | --- |
| Goodnotes | | |
| Notability | | |
| OneNote or Samsung Notes | | |
| Xournal++ or another open-source peer | | |

What Paigares does differently, and why:

## Copy

Skills: `design:ux-copy`, then an `unslop:unslop` pass on both languages; VectorLab `verbs`, `labels`, `errors`.

| Key | Deutsch | English | Note |
| --- | --- | --- | --- |
| `<screen>.<element>` | | | |

Checks: du-form; buttons start with a verb ("PDF exportieren"), never "OK"; no middle dots in meta lines; terms from `packages/i18n/glossary.json` (the UI says "Vorlesung 9" or "Blatt 5", never "Termin"); both catalogues change together.

## Registry actions

Every control comes from the action registry in `@paigares/ui` (ADR-0022). Frequency on this screen: M several times a minute, L every lecture, W weekly, R rarely. Only M and L may be visible at rest.

| Action id | Label de / en | Icon | Shortcut | Frequency here | Compact | Medium | Expanded | Visible when |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `pen.1` | | | 1 | M | bar | bar | bar | |

| Width class | Controls at rest (counting rule) | Budget |
| --- | --- | --- |
| Compact | | ≤ 8 |
| Medium | | ≤ 12 |
| Expanded | | ≤ 12 |
| Each context surface (selection bar, sheet, popover) | | ≤ 6 |

Gestures on this screen and their visible substitute:

| Gesture | Action | Visible substitute |
| --- | --- | --- |

## States

Every state below is captured by `tools/beauty-shots` v2; a state without a screenshot fails the round (cap: Praktikabilität ≤ 6).

| State | How to reach it (demo data, route, action) | Screenshot name |
| --- | --- | --- |
| Ready | | `<id>-ready` |
| Empty | | `<id>-empty` |
| Loading | | |
| Error | | |
| Offline | | |
| Dark theme | | |

## Acceptance criteria

Numbered and observable; each becomes an automated test (plan, milestone exit E1). Use the forms of `ui-ux-behaves:ui-ux`.

1. Given <situation>, when <action>, then <visible result>.
2. With the pen alone, with fingers alone and with the keyboard alone, <task> succeeds in at most <n> steps (plan, step table).
3. A screen reader announces <name, state or message>.
4. If <operation> fails, <data> is kept and <way out> is offered.
5. At <width or zoom>, <content> stays readable and usable; targets are 48 dp on touch and pen, 40 px with a mouse only.

## Performance

Budget rows this screen touches (`docs/budgets.md`) and how the tests measure them.

## Beauty round

Filled in after the round; the evidence lives in `docs/reviews/<id>/<date>/` (see `docs/reviews/README.md`).

The tier (ADR-0036) follows from the frequencies in "Registry actions" of the actions the screen shows at rest. **Frequent:** at least one action of frequency M or L; every counted score must be at least 9, and after three failed loops the screen is blocked until the owner decides. **Rare:** every action at rest is W or R; the bar is 8, the screen never blocks a release, and open findings become issues. The round writes the tier into `summary.md`, and the header of `summary.md` ends with the line CI reads: `Result: pass` (a note in parentheses may follow, such as `(uncalibrated)`), `Result: fail` or `Result: blocked`.

| Date | Loop | Tier (bar) | Minimalismus | Gesamtwirkung hell | Gesamtwirkung dunkel | Praktikabilität | Zu viel? | Result | Evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | 1 | frequent (9) / rare (8) | | | | | | pass / fail / blocked | [docs/reviews/<id>/<date>/](../reviews/) |

## Open questions

Questions for the owner, each with the options and a recommendation (for an open design question: three concepts and `design:design-critique`).
