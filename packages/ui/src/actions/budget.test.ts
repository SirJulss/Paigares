import { describe, expect, it } from 'vitest';
import {
  BUDGET,
  checkBudgets,
  checkGestures,
  checkShortcuts,
  countControls,
  type Gesture,
  REST_EXCEPTIONS,
} from './budget';
import type { Action, ActionContext, Frequency, Place, RestState } from './types';
import { everywhere } from './types';

const noop = () => {};

/** A test action; every field the rules read can be set. */
function make(id: string, over: Partial<Action> = {}): Action {
  return {
    id,
    label: { de: `de ${id}`, en: `en ${id}` },
    scope: 'page',
    frequency: 'M',
    priority: 1,
    placement: everywhere('bar'),
    run: noop,
    ...over,
  };
}

function many(n: number, over: Partial<Action> = {}): Action[] {
  return Array.from({ length: n }, (_, i) => make(`a${i}`, { ...over, run: () => {} }));
}

const at = (width: ActionContext['width'], extra: Partial<ActionContext> = {}): RestState => ({
  name: `editor ${width}`,
  ctx: { screen: 'editor', width, ...extra },
});

const rules = (violations: { rule: string }[]) => violations.map((v) => v.rule);

describe('budgets', () => {
  it('allows exactly 8 controls on compact and 12 on medium and expanded', () => {
    expect(BUDGET).toEqual({ compact: 8, medium: 12, expanded: 12 });
    expect(checkBudgets(many(8), [at('compact')])).toEqual([]);
    expect(checkBudgets(many(12), [at('medium'), at('expanded')])).toEqual([]);
  });

  it('fails the 9th control on compact and the 13th on medium and expanded', () => {
    const compact = checkBudgets(many(9), [at('compact')]);
    expect(rules(compact)).toEqual(['budget']);
    expect(compact[0]?.detail).toBe('9 controls at rest, the budget for compact is 8');
    expect(rules(checkBudgets(many(13), [at('medium'), at('expanded')]))).toEqual([
      'budget',
      'budget',
    ]);
  });

  it('counts the reserved slot, the header and content, but not list rows or menus', () => {
    const registry = [
      ...many(6),
      make('redo', { placement: everywhere('slot'), run: () => {} }),
      make('head', { placement: everywhere('header'), run: () => {} }),
      make('handin', { placement: everywhere('content'), run: () => {} }),
      make('row', { placement: everywhere('row'), frequency: 'R', run: () => {} }),
      make('menu', { placement: everywhere('menu'), frequency: 'R', run: () => {} }),
      make('context', { placement: everywhere('context'), run: () => {} }),
    ];
    expect(countControls(registry, at('compact').ctx)).toBe(9);
    expect(rules(checkBudgets(registry, [at('compact')]))).toEqual(['budget']);
  });

  // Regression: content did not count, so any control could leave the budget by declaring itself
  // content (plan, Zählregel: every focusable or tappable element at rest counts).
  it('counts content like a bar and applies the frequency rule to it', () => {
    const registry = [
      ...many(8),
      make('extra', { placement: everywhere('content'), frequency: 'R', run: () => {} }),
    ];
    expect(rules(checkBudgets(registry, [at('compact')]))).toEqual(['budget', 'frequency']);
  });

  it('counts only what is visible in the state', () => {
    const registry = many(9, { visibleWhen: (ctx) => ctx.mode === 'write' });
    expect(checkBudgets(registry, [at('compact', { mode: 'read' })])).toEqual([]);
    expect(rules(checkBudgets(registry, [at('compact', { mode: 'write' })]))).toEqual(['budget']);
  });

  it('resolves placement per width class', () => {
    const registry = many(10, { placement: { c: 'menu', m: 'bar', e: 'bar' } });
    expect(checkBudgets(registry, [at('compact'), at('medium')])).toEqual([]);
    expect(countControls(registry, at('compact').ctx)).toBe(0);
    expect(countControls(registry, at('medium').ctx)).toBe(10);
  });
});

describe('only M and L at rest', () => {
  it.each<[Frequency, number]>([
    ['M', 0],
    ['L', 0],
    ['W', 1],
    ['R', 1],
  ])('frequency %s in the bar gives %i finding', (frequency, findings) => {
    const v = checkBudgets([make('x', { frequency })], [at('medium')]);
    expect(v.filter((x) => x.rule === 'frequency')).toHaveLength(findings);
  });

  it('allows W and R in menus, context toolbars, list rows and the palette', () => {
    const registry = (['menu', 'context', 'row', 'palette'] as Place[]).map((place) =>
      make(place, { frequency: 'R', placement: everywhere(place), run: () => {} }),
    );
    expect(checkBudgets(registry, [at('compact'), at('expanded')])).toEqual([]);
  });

  it('knows exactly two exceptions: the first start of the library and "+" in the editor', () => {
    expect(REST_EXCEPTIONS.map((e) => e.id)).toEqual(['course.create', 'insert.sheet']);
    // "+" (owner decision 2 of 19 December 2026): in the editor bar on medium and expanded only.
    const insert = make('insert.sheet', {
      frequency: 'W',
      placement: { c: 'menu', m: 'bar', e: 'bar' },
    });
    expect(checkBudgets([insert], [at('medium'), at('expanded'), at('compact')])).toEqual([]);
    expect(
      rules(
        checkBudgets(
          [{ ...insert, placement: everywhere('bar') }],
          [{ name: 'course', ctx: { screen: 'course', width: 'medium' } }],
        ),
      ),
    ).toEqual(['frequency']);
    const create = make('course.create', { frequency: 'R', placement: everywhere('content') });
    const library = (empty: boolean): RestState => ({
      name: `library ${empty}`,
      ctx: { screen: 'library', width: 'compact', empty },
    });
    expect(checkBudgets([create], [library(true)])).toEqual([]);
    expect(rules(checkBudgets([create], [library(false)]))).toEqual(['frequency']);
    expect(rules(checkBudgets([create], [at('compact', { empty: true })]))).toEqual(['frequency']);
  });

  it('follows a frequency that depends on the screen', () => {
    const search = make('find.open', {
      frequency: (ctx) => (ctx.width === 'compact' ? 'L' : 'W'),
      placement: { c: 'bar', m: 'bar', e: 'menu' },
    });
    const v = checkBudgets([search], [at('compact'), at('medium'), at('expanded')]);
    expect(v.map((x) => `${x.rule}@${x.state}`)).toEqual(['frequency@editor medium']);
  });
});

describe('no two visible routes', () => {
  it('fails two resting controls that run the same function', () => {
    const open = () => {};
    const registry = [
      make('lib.search', { run: open, label: { de: 'Suchen', en: 'Search' } }),
      make('find.open', {
        run: open,
        placement: everywhere('content'),
        label: { de: 'Finden', en: 'Find' },
      }),
    ];
    const v = checkBudgets(registry, [at('expanded')]);
    expect(v.map((x) => [x.rule, x.ids])).toEqual([['route', ['lib.search', 'find.open']]]);
  });

  it('fails two resting controls with the same label', () => {
    const registry = [
      make('a', { label: { de: 'Suchen', en: 'Search' } }),
      make('b', { label: { de: 'Suchen', en: 'Find' }, run: () => {} }),
    ];
    expect(rules(checkBudgets(registry, [at('compact')]))).toEqual(['route']);
  });

  it('allows the same label when one of them is only in a menu or a context toolbar', () => {
    const registry = [
      make('more.open', { label: { de: 'Mehr', en: 'More' } }),
      make('sel.more', {
        label: { de: 'Mehr', en: 'More' },
        placement: everywhere('context'),
        run: () => {},
      }),
    ];
    expect(checkBudgets(registry, [at('compact')])).toEqual([]);
  });

  it('fails a registry that uses an id twice', () => {
    const v = checkBudgets([make('x'), make('x', { run: () => {} })], []);
    expect(v.map((x) => x.rule)).toEqual(['id']);
  });
});

describe('shortcuts', () => {
  it('fails two actions with one shortcut in the same state', () => {
    const registry = [
      make('a', { shortcut: 'E' }),
      make('b', { shortcut: 'e', placement: everywhere('menu'), run: () => {} }),
    ];
    expect(rules(checkShortcuts(registry, [at('compact')]))).toEqual(['shortcut']);
  });

  it('allows one shortcut on different screens', () => {
    const registry = [
      make('pen.main', { shortcut: '1', visibleWhen: (c) => c.screen === 'editor' }),
      make('card.rate.again', {
        shortcut: '1',
        visibleWhen: (c) => c.screen === 'study',
        run: () => {},
      }),
    ];
    const states: RestState[] = [
      at('compact'),
      { name: 'study', ctx: { screen: 'study', width: 'compact' } },
    ];
    expect(checkShortcuts(registry, states)).toEqual([]);
  });
});

describe('gestures', () => {
  const states = [at('compact'), at('medium'), at('expanded')];

  it('passes a gesture whose action is in a bar or a menu', () => {
    const registry = [
      make('edit.undo'),
      make('zoom.in', { placement: everywhere('menu'), run: () => {} }),
    ];
    const gestures: Gesture[] = [
      { id: 'two-finger-tap', action: 'edit.undo' },
      { id: 'pinch', action: 'zoom.in' },
    ];
    expect(checkGestures(gestures, registry, states)).toEqual([]);
  });

  it('fails a gesture whose action is a gesture or a shortcut only', () => {
    const registry = [
      make('snap', { placement: everywhere('gesture') }),
      make('hide', { placement: { c: 'palette', m: 'menu', e: 'menu' }, run: () => {} }),
    ];
    const v = checkGestures(
      [
        { id: 'hold', action: 'snap' },
        { id: 'four-finger-tap', action: 'hide' },
        { id: 'swipe', action: 'missing' },
      ],
      registry,
      states,
    );
    expect(v.map((x) => x.detail)).toEqual([
      'gesture hold has no visible alternative at compact width',
      'gesture hold has no visible alternative at medium width',
      'gesture hold has no visible alternative at expanded width',
      'gesture four-finger-tap has no visible alternative at compact width',
      'gesture swipe triggers missing, which is not in the registry',
    ]);
  });
});
