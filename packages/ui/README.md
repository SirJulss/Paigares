# @paigares/ui

The Svelte 5 UI of Paigares. One build serves every shell: the Tauri apps load `dist/` (their
`frontendDist`), and the home server serves the same files as the web UI.

```sh
pnpm --filter @paigares/ui dev       # Vite on http://localhost:5173 (Tauri's devUrl)
pnpm --filter @paigares/ui build     # dist/
pnpm --filter @paigares/ui test      # Vitest: registry rules, themes, width classes
pnpm --filter @paigares/ui check     # svelte-check, tsc for the Vite config, licence gate
```

## Layout

| Path                         | Contents                                                                                                                                                                                                                                                                                                                |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/main.ts`                | Startup: language and theme before the first paint, then the backend and its session, then the app.                                                                                                                                                                                                                     |
| `src/actions/`               | The action registry: every control of bars, menus, the palette and the shortcut list comes from `registry.ts`. `budget.ts` holds the CI rules, `states.ts` the resting states they cover.                                                                                                                               |
| `src/screens/`               | The Test 1 screens, each with its spec in `docs/screens/`: `Library`, `Course`, `Editor` (mounts `@paigares/ink`), `Settings`, `Trash`.                                                                                                                                                                                 |
| `src/components/`            | Building blocks from ux-design §8.13.                                                                                                                                                                                                                                                                                   |
| `src/lib/`                   | Theme, language, width class; `connect.ts` (TauriBackend in the apps, the MockBackend in a browser: `?mock=empty\|demo\|fail`, `&latency=ms`), `app.svelte.ts` (session, preferences, the window's undo journal, clipboard), `router.svelte.ts` (hash routes), `toast.svelte.ts`, `resource.svelte.ts` (loader timing). |
| `src/styles/`                | Fonts and base styles. Colours and sizes come only from `@paigares/design`.                                                                                                                                                                                                                                             |
| `vite-plugins.ts`            | Build time only: the theme list from `themes.json` without colours, the Lucide icon shapes of `src/actions/icons.ts`, the font preload, and the app icon as `favicon.png`.                                                                                                                                              |
| `scripts/check-licences.mjs` | Fails when a shipped package is outside the plan's licence list; `spdx.mjs` reads the licence expressions.                                                                                                                                                                                                              |

## The action registry

Each action has the plan's fields: `id`, `label {de, en}`, `icon`, `shortcut`, `scope`,
`frequency` (M, L, W, R), `priority`, `placement {c, m, e}`, `run`, `enabled`, `visibleWhen`.
Frequency and placement may be functions of the context where they differ by screen or state
(search is L on phones, W elsewhere). Labels come from `@paigares/i18n`, so the glossary check
covers them. `run` calls the handler that a mounted screen provides (`handlers.ts`), so the
registry imports no screen.

`checkRegistry()` is what CI runs over `REST_STATES`:

- at most 8 controls at rest on compact screens and 12 on medium and expanded ones, counting the
  bar, the reserved Redo slot, the header and controls in the content (an empty state, the sheet
  header); only list rows (place `row`) do not count, as the plan's counting rule says;
- only M and L actions at rest, apart from the first start of the library (`REST_EXCEPTIONS`);
- known violations wait for a decision in `OPEN_VIOLATIONS` (`states.ts`): today the exercise
  sheet at medium width, 13 controls with "Abgeben". Any other violation fails, and so does an
  entry that no longer occurs;
- no two visible controls that run the same action or carry the same label;
- no shortcut twice in one state, and every gesture reachable through a visible control.

The tests pin the plan's bars: compact writing 6 at rest and 7 with Redo, compact reading 7,
medium and expanded 11 and 12.

## Themes and language

`data-theme` on `<html>` selects one of the 19 variants in `@paigares/design/themes.css`. System,
Hell or Dunkel plus a chosen light and dark theme decide which; System follows the operating
system live. The language is an explicit choice, else the system's languages, else English.

## Screens

**Bibliothek, first start** (`src/screens/Library.svelte`, spec in `docs/screens/library.md`).
Pattern 1, List / Index, with the exception E3 of `.ux-profile.md` (no pagination below 50 rows).
The page heading and the L1 list frame stay; the empty state sits inside the frame: "Noch keine
Kurse", what a course is and that notes are saved on this device, then Kurs anlegen (primary), Mit
Heimserver verbinden (apps only), Notizen aus Paigares 0.3 übernehmen (only when `~/Paigares`
exists) and Beispiel öffnen. Search and the filter appear with the first course. On phones held
upright the frame fills the screen and the actions sit at its foot. Acceptance criteria, covered by
`e2e/tests/library.spec.ts`:

1. Given a German or English system, the screen shows in that language and `<html lang>` matches.
2. Given a light or dark system, the house theme in that tone is set, and it follows a switch live.
3. With the keyboard alone, the first Tab reaches Kurs anlegen.
4. At 360 × 800 with touch, nothing scrolls sideways and every control is at least 48 px high.
5. axe finds nothing serious or critical, in light and dark.
6. On a phone held upright the actions sit in the bottom 40 % of the screen, in reach of the thumb.

The buttons run registry actions whose handlers arrive with the core in M1.
