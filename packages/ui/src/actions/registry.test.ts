import { describe, expect, it } from 'vitest';
import { checkRegistry, countControls, restingActions } from './budget';
import { ICONS } from './icons';
import { actionById, REGISTRY } from './registry';
import { GESTURES, OPEN_VIOLATIONS, REST_STATES } from './states';
import type { ActionContext } from './types';

const resting = (ctx: ActionContext) =>
  restingActions(REGISTRY, ctx).map(({ action }) => action.id);

describe('the registry', () => {
  it('passes every rule in every resting state, apart from the open decisions', () => {
    const found = checkRegistry(REGISTRY, REST_STATES, GESTURES).map((v) => `${v.rule}@${v.state}`);
    expect(found).toEqual(OPEN_VIOLATIONS.map((v) => `${v.rule}@${v.state}`));
  });

  it('has the plan’s compact write bar: 6 at rest, 7 with Redo', () => {
    const write = { screen: 'editor', width: 'compact', mode: 'write' } as const;
    expect(resting(write)).toEqual([
      'pen.1',
      'pen.2',
      'tool.eraser',
      'edit.undo',
      'mode.done',
      'more.open',
    ]);
    expect(countControls(REGISTRY, write)).toBe(6);
    expect(countControls(REGISTRY, { ...write, canRedo: true })).toBe(7);
  });

  it('has the plan’s compact read bars: 7 controls', () => {
    const read = { screen: 'editor', width: 'compact', mode: 'read' } as const;
    expect(resting(read)).toEqual([
      'nav.back',
      'view.menu',
      'nav.contents',
      'find.open',
      'photo.board',
      'mode.write',
      'more.open',
    ]);
    expect(countControls(REGISTRY, read)).toBe(7);
  });

  it('has the plan’s medium and expanded bar: 11 at rest, 12 with Redo', () => {
    for (const width of ['medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width } as const;
      expect(countControls(REGISTRY, ctx)).toBe(11);
      expect(countControls(REGISTRY, { ...ctx, canRedo: true })).toBe(12);
    }
  });

  it('hides every writing tool from a viewer', () => {
    const ctx = { screen: 'editor', width: 'expanded', readOnly: true } as const;
    expect(resting(ctx)).toEqual(['nav.back', 'view.menu', 'more.open']);
  });

  it('counts the first-start actions in the library frame: 3, or 4 with the 0.3 import', () => {
    const ctx = { screen: 'library', width: 'compact', empty: true } as const;
    expect(resting(ctx)).toEqual(['course.create', 'server.connect', 'example.open']);
    expect(countControls(REGISTRY, ctx)).toBe(3);
    expect(resting({ ...ctx, legacyNotes: true })).toContain('import.v03');
    expect(countControls(REGISTRY, { ...ctx, legacyNotes: true })).toBe(4);
    expect(resting({ ...ctx, webUi: true })).not.toContain('server.connect');
    expect(resting({ ...ctx, empty: false })).toEqual([]);
  });

  it('labels every action in German and English, with the plan’s terms', () => {
    for (const action of REGISTRY) {
      expect(action.label.de.trim(), action.id).not.toBe('');
      expect(action.label.en.trim(), action.id).not.toBe('');
    }
    expect(actionById('edit.redo').label).toEqual({ de: 'Wiederholen', en: 'Redo' });
    expect(actionById('insert.sheet').label).toEqual({ de: 'Hinzufügen', en: 'Insert' });
    expect(actionById('pen.3').label).toEqual({ de: 'Stift 3', en: 'Pen 3' });
    expect(actionById('course.create').label).toEqual({ de: 'Kurs anlegen', en: 'Create course' });
  });

  it('uses only icons from the sprite list', () => {
    const icons = new Set<string>(ICONS);
    for (const action of REGISTRY)
      if (action.icon) expect(icons.has(action.icon), action.id).toBe(true);
  });

  it('throws for an unknown id', () => {
    expect(() => actionById('edit.redoo')).toThrow('unknown action edit.redoo');
  });
});
