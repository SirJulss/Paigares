// The registry rules CI checks (plan, Oberfläche: "CI prüft: in Ruhe nur M und L, keine doppelten
// Wege, Budgets 8/12/12, jede Geste mit sichtbarer Aktion"). Pure functions over the registry and
// a list of resting states, so the gate needs no browser.

import type { Action, ActionContext, Place, RestState, WidthClass } from './types';
import { keyScopes, placeOf, plainKey, resolve } from './types';

/** Controls allowed at rest (plan, P3): 8 compact, 12 medium and expanded. */
export const BUDGET: Readonly<Record<WidthClass, number>> = {
  compact: 8,
  medium: 12,
  expanded: 12,
};

/**
 * Controls visible at rest: counted against the budget and limited to M and L actions (plan,
 * Zählregel: every focusable or tappable element at rest counts, page content too).
 */
const COUNTED: ReadonlySet<Place> = new Set<Place>(['bar', 'slot', 'header', 'content']);

/** Everything visible at rest, counted or a list row. Two of these may not do the same thing. */
const AT_REST: ReadonlySet<Place> = new Set<Place>(['bar', 'slot', 'header', 'content', 'row']);

/** Places a person can see and reach without a gesture or the keyboard. */
const VISIBLE_ROUTE: ReadonlySet<Place> = new Set<Place>([
  'bar',
  'slot',
  'header',
  'content',
  'row',
  'context',
  'menu',
]);

/** An action that may be visible at rest although its frequency is W or R. */
export interface RestException {
  id: string;
  /** The states the exception covers. */
  when: (ctx: ActionContext) => boolean;
  /** The decision that allows it. */
  reason: string;
}

/**
 * The only exceptions to "only M and L at rest". They still count against the budget. A new
 * entry needs the owner's decision; budget.test.ts lists them, so none slips in unnoticed.
 */
export const REST_EXCEPTIONS: readonly RestException[] = [
  {
    id: 'course.create',
    when: (ctx: ActionContext) => ctx.screen === 'library' && ctx.empty === true,
    reason:
      'The first start of the library offers its only action in the empty list frame, although ' +
      'it is used rarely (decision of 13.12.2026, docs/status/m0-scaffold.md).',
  },
  {
    id: 'insert.sheet',
    when: (ctx: ActionContext) => ctx.screen === 'editor' && ctx.width !== 'compact',
    reason:
      '"+" stands in the editor bar by the owner\'s decision of 19.12.2026 (plan, Entscheidungen ' +
      'beim Bau), although it holds only Bild and PDF until the templates of 0.6 and 0.7 make it L.',
  },
];

function excepted(action: Action, ctx: ActionContext): boolean {
  return REST_EXCEPTIONS.some((e) => e.id === action.id && e.when(ctx));
}

export interface Violation {
  rule: 'id' | 'budget' | 'frequency' | 'route' | 'shortcut' | 'gesture';
  /** The resting state, when the rule is checked per state. */
  state?: string;
  ids: string[];
  detail: string;
}

/** A gesture and the action that is its visible alternative (plan, gesture table). */
export interface Gesture {
  id: string;
  /** The action the gesture triggers; it must also be reachable through visible controls. */
  action: string;
}

/** The editor's bar. The sheet of the Reinschrift on phones covers it and makes it inert. */
const COVERED_BY_SHEET: ReadonlySet<Place> = new Set<Place>(['bar', 'slot']);

/**
 * The actions visible at rest in a context, with their place. Under a full-screen sheet the bar
 * is neither to be seen nor to be reached, so it is not at rest there.
 */
export function restingActions(registry: readonly Action[], ctx: ActionContext) {
  return registry
    .map((action) => ({ action, place: placeOf(action, ctx) }))
    .filter(({ place }) => AT_REST.has(place))
    .filter(({ place }) => ctx.panel !== 'sheet' || !COVERED_BY_SHEET.has(place));
}

/** The number of controls in a context by the plan's counting rule (list rows do not count). */
export function countControls(registry: readonly Action[], ctx: ActionContext): number {
  return restingActions(registry, ctx).filter(({ place }) => COUNTED.has(place)).length;
}

function duplicates<K>(items: readonly Action[], key: (a: Action) => K): Action[][] {
  const groups = new Map<K, Action[]>();
  for (const a of items) {
    const k = key(a);
    groups.set(k, [...(groups.get(k) ?? []), a]);
  }
  return [...groups.values()].filter((g) => g.length > 1);
}

const ids = (actions: readonly Action[]) => actions.map((a) => a.id);
const normal = (label: string) => label.trim().toLocaleLowerCase();

/**
 * The budget rules for every resting state:
 * - at most {@link BUDGET} controls at rest (bar, reserved slot, header, content; not list rows);
 * - only actions of frequency M or L at rest, apart from {@link REST_EXCEPTIONS};
 * - no two visible routes to one thing: no two resting controls run the same function or carry
 *   the same label;
 * and, once for the registry, unique ids.
 */
export function checkBudgets(
  registry: readonly Action[],
  states: readonly RestState[],
): Violation[] {
  const violations: Violation[] = [];
  for (const group of duplicates(registry, (a) => a.id)) {
    violations.push({ rule: 'id', ids: ids(group), detail: `id "${group[0]?.id}" is used twice` });
  }
  for (const { name, ctx } of states) {
    const resting = restingActions(registry, ctx);
    const chrome = resting.filter(({ place }) => COUNTED.has(place)).map(({ action }) => action);
    const budget = BUDGET[ctx.width];
    if (chrome.length > budget) {
      violations.push({
        rule: 'budget',
        state: name,
        ids: ids(chrome),
        detail: `${chrome.length} controls at rest, the budget for ${ctx.width} is ${budget}`,
      });
    }
    for (const action of chrome) {
      const frequency = resolve(action.frequency, ctx);
      if (frequency !== 'M' && frequency !== 'L' && !excepted(action, ctx)) {
        violations.push({
          rule: 'frequency',
          state: name,
          ids: [action.id],
          detail: `frequency ${frequency} is visible at rest; only M and L may be`,
        });
      }
    }
    const visible = resting.map(({ action }) => action);
    for (const group of duplicates(visible, (a) => a.run)) {
      violations.push({
        rule: 'route',
        state: name,
        ids: ids(group),
        detail: 'two visible controls run the same action',
      });
    }
    for (const locale of ['de', 'en'] as const) {
      for (const group of duplicates(visible, (a) => normal(a.label[locale]))) {
        violations.push({
          rule: 'route',
          state: name,
          ids: ids(group),
          detail: `two visible controls are both called "${group[0]?.label[locale]}" (${locale})`,
        });
      }
    }
  }
  return violations;
}

/**
 * Whether two actions with the same shortcut could both fire: always for a key with a modifier,
 * and for a key without one when their key scopes share the page or the panel (editor.md,
 * "Keyboard map": 1 is the Stift on the page and the first alternative in the panel).
 */
function clash(a: Action, b: Action): boolean {
  if (!plainKey(a.shortcut ?? '')) return true;
  return keyScopes(a).some((scope) => keyScopes(b).includes(scope));
}

/** No two actions that exist in the same state and could both fire share a shortcut. */
export function checkShortcuts(
  registry: readonly Action[],
  states: readonly RestState[],
): Violation[] {
  const violations: Violation[] = [];
  for (const { name, ctx } of states) {
    const present = registry.filter((a) => a.shortcut && placeOf(a, ctx) !== 'none');
    for (const group of duplicates(present, (a) => a.shortcut?.toLowerCase())) {
      const clashing = group.filter((a) => group.some((b) => b !== a && clash(a, b)));
      if (clashing.length < 2) continue;
      violations.push({
        rule: 'shortcut',
        state: name,
        ids: ids(clashing),
        detail: `shortcut ${group[0]?.shortcut} is used twice`,
      });
    }
  }
  return violations;
}

/**
 * Every gesture has a visible alternative (plan, P6; WCAG 2.5.1, 2.5.7): at every width class,
 * some resting state offers its action in a bar, a header, the content, a context toolbar or a
 * menu.
 */
export function checkGestures(
  gestures: readonly Gesture[],
  registry: readonly Action[],
  states: readonly RestState[],
): Violation[] {
  const violations: Violation[] = [];
  const widths = [...new Set(states.map((s) => s.ctx.width))];
  for (const gesture of gestures) {
    const action = registry.find((a) => a.id === gesture.action);
    if (!action) {
      violations.push({
        rule: 'gesture',
        ids: [gesture.action],
        detail: `gesture ${gesture.id} triggers ${gesture.action}, which is not in the registry`,
      });
      continue;
    }
    for (const width of widths) {
      const reachable = states.some(
        ({ ctx }) => ctx.width === width && VISIBLE_ROUTE.has(placeOf(action, ctx)),
      );
      if (!reachable) {
        violations.push({
          rule: 'gesture',
          ids: [action.id],
          detail: `gesture ${gesture.id} has no visible alternative at ${width} width`,
        });
      }
    }
  }
  return violations;
}

/** Every registry rule at once; CI fails on any violation. */
export function checkRegistry(
  registry: readonly Action[],
  states: readonly RestState[],
  gestures: readonly Gesture[],
): Violation[] {
  return [
    ...checkBudgets(registry, states),
    ...checkShortcuts(registry, states),
    ...checkGestures(gestures, registry, states),
  ];
}
