import { describe, expect, it, vi } from 'vitest';
import { checkRegistry, countControls, restingActions } from './budget';
import { ICONS } from './icons';
import { actionById, REGISTRY } from './registry';
import { shortcutAction } from './run';
import { GESTURES, OPEN_VIOLATIONS, REST_STATES } from './states';
import { placeOf, type ActionContext } from './types';

/** A key press on the page (the unit tests run in Node, which has no DOM classes). */
function key(name: string, mods: Partial<KeyboardEvent> = {}): KeyboardEvent {
  vi.stubGlobal('HTMLElement', function HTMLElement() {});
  return {
    key: name,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    target: null,
    ...mods,
  } as KeyboardEvent;
}

const resting = (ctx: ActionContext) =>
  restingActions(REGISTRY, ctx).map(({ action }) => action.id);
const placed = (ctx: ActionContext, place: string) =>
  REGISTRY.filter((a) => placeOf(a, ctx) === place).map((a) => a.id);

describe('the registry', () => {
  // Beauty round of 13 December 2026 (fresh, loop 0): `scan` read as Vollbild, `move` as
  // dragging; Auf Seite verschieben takes a page with an arrow. Loop 1: the eye read as show and
  // hide or preview, so Ansicht takes the page-layout icon.
  it('gives Reinschrift the sigma and Auf Seite verschieben the page with an arrow', () => {
    // The owner's choice of 19 December 2026: Σ, Lucide `sigma`; Ansicht is gone.
    expect(actionById('view.typeset').icon).toBe('sigma');
    expect(() => actionById('view.menu')).toThrow();
    expect(actionById('sel.move').icon).toBe('file-input');
  });

  it('passes every rule in every resting state, apart from the open decisions', () => {
    const found = checkRegistry(REGISTRY, REST_STATES, GESTURES).map((v) => `${v.rule}@${v.state}`);
    expect(found).toEqual(OPEN_VIOLATIONS.map((v) => `${v.rule}@${v.state}`));
  });

  it('has the Test 1 compact editor bar: 6 at rest, 7 with Redo', () => {
    const ctx = { screen: 'editor', width: 'compact' } as const;
    expect(resting(ctx)).toEqual([
      'nav.back',
      'pen.1',
      'pen.2',
      'tool.eraser',
      'edit.undo',
      'more.open',
    ]);
    expect(countControls(REGISTRY, ctx)).toBe(6);
    expect(countControls(REGISTRY, { ...ctx, canRedo: true })).toBe(7);
  });

  it('has Reinschrift directly left of ⋮ on medium and expanded: 10 at rest, 11 with Redo', () => {
    for (const width of ['medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width } as const;
      expect(resting(ctx)).toEqual([
        'nav.back',
        'pen.1',
        'pen.2',
        'pen.3',
        'pen.4',
        'tool.eraser',
        'tool.lasso',
        'edit.undo',
        'view.typeset',
        'more.open',
      ]);
      expect(countControls(REGISTRY, ctx)).toBe(10);
      expect(countControls(REGISTRY, { ...ctx, canRedo: true })).toBe(11);
      // Beides adds Vollbild and Schließen in the panel's header; the count row is a list row.
      const open = { ...ctx, panel: 'open' } as const;
      expect(placed(open, 'header')).toEqual(['typeset.fullscreen', 'typeset.close']);
      expect(placed(open, 'row')).toEqual(['typeset.check']);
      expect(countControls(REGISTRY, open)).toBe(12);
    }
  });

  it('keeps Reinschrift in ⋮ on phones, where the panel is a sheet with Schließen only', () => {
    const ctx = { screen: 'editor', width: 'compact' } as const;
    expect(placeOf(actionById('view.typeset'), ctx)).toBe('menu');
    const sheet = { ...ctx, panel: 'sheet' } as const;
    expect(placed(sheet, 'header')).toEqual(['typeset.close']);
    expect(countControls(REGISTRY, { ...sheet, canRedo: true })).toBe(8);
    // A narrow medium window shows the sheet as well: no Vollbild there either.
    expect(placed({ screen: 'editor', width: 'medium', panel: 'sheet' }, 'header')).toEqual([
      'typeset.close',
    ]);
  });

  it('puts Ansicht’s entries into ⋮ on phones', () => {
    const compact = placed({ screen: 'editor', width: 'compact' }, 'menu');
    expect(compact).toEqual(expect.arrayContaining(['tool.lasso', 'view.pages', 'zoom.in']));
  });

  // Reinschrift replaced Ansicht (19 December 2026): zoom and Seitenübersicht stay in ⋮ at
  // every width, Exportieren… joins them, and V opens the panel.
  it('keeps zoom and Seitenübersicht in ⋮ and gives V to the Reinschrift', () => {
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width, canRedo: true, hasClipboard: true } as const;
      expect(placed(ctx, 'menu'), width).toEqual(
        expect.arrayContaining(['view.pages', 'zoom.out', 'zoom.fit', 'zoom.in', 'export.open']),
      );
      expect(shortcutAction(key('v'), ctx)?.id, width).toBe('view.typeset');
      expect(shortcutAction(key('e', { ctrlKey: true, shiftKey: true }), ctx)?.id, width).toBe(
        'export.open',
      );
      expect(shortcutAction(key('g'), ctx)?.id, width).toBe('view.pages');
      expect(shortcutAction(key('0', { ctrlKey: true }), ctx)?.id, width).toBe('zoom.fit');
      expect(shortcutAction(key('=', { ctrlKey: true }), ctx)?.id, width).toBe('zoom.in');
      expect(shortcutAction(key('-', { ctrlKey: true }), ctx)?.id, width).toBe('zoom.out');
    }
  });

  it('keeps a selection toolbar of at most 6 controls', () => {
    const ctx = { screen: 'editor', width: 'expanded' } as const;
    const selection = REGISTRY.filter(
      (a) => a.scope === 'selection' && placeOf(a, ctx) === 'context',
    );
    expect(selection.map((a) => a.id)).toEqual([
      'sel.colour',
      'sel.copy',
      'sel.move',
      'sel.delete',
    ]);
  });

  it('hides every writing tool from a viewer', () => {
    const ctx = { screen: 'editor', width: 'expanded', readOnly: true } as const;
    // The Reinschrift only shows; a viewer reads it but corrects nothing.
    expect(resting(ctx)).toEqual(['nav.back', 'view.typeset', 'more.open']);
    expect(placeOf(actionById('block.edit'), { ...ctx, panel: 'open' })).toBe('none');
  });

  it('counts the library: Kurs anlegen in the empty frame, ⋮ in the header', () => {
    const empty = { screen: 'library', width: 'compact', empty: true } as const;
    expect(resting(empty)).toEqual(['more.open', 'course.create']);
    expect(resting({ ...empty, empty: false })).toEqual(['more.open']);
    expect(placed({ ...empty, empty: false }, 'menu')).toEqual([
      'app.settings',
      'course.create',
      'trash.open',
    ]);
  });

  it('keeps Mitschreiben in one place when the lecture list is empty', () => {
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      const ctx = { screen: 'course', width } as const;
      expect(placeOf(actionById('lecture.start'), { ...ctx, empty: true })).toBe(
        placeOf(actionById('lecture.start'), ctx),
      );
    }
    expect(
      placeOf(actionById('lecture.start'), { screen: 'course', width: 'expanded', empty: true }),
    ).toBe('header');
  });

  it('gives the course one primary action', () => {
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      expect(resting({ screen: 'course', width })).toEqual([
        'nav.back',
        'more.open',
        'lecture.start',
      ]);
    }
  });

  it('shows ⋮ in the trash only when there is something to empty', () => {
    expect(resting({ screen: 'trash', width: 'expanded' })).toEqual(['nav.back', 'trash.restore']);
    expect(resting({ screen: 'trash', width: 'expanded', hasItems: true })).toContain('more.open');
  });

  it('offers nothing of later releases', () => {
    for (const id of ['insert.sheet', 'find.open', 'photo.board', 'sel.readas', 'sel.mark']) {
      expect(() => actionById(id)).toThrow();
    }
  });

  it('labels every action in German and English, with the plan’s terms', () => {
    for (const action of REGISTRY) {
      expect(action.label.de.trim(), action.id).not.toBe('');
      expect(action.label.en.trim(), action.id).not.toBe('');
    }
    expect(actionById('edit.redo').label).toEqual({ de: 'Wiederholen', en: 'Redo' });
    expect(actionById('lecture.start').label).toEqual({ de: 'Mitschreiben', en: 'Take notes' });
    expect(actionById('pen.3').label).toEqual({ de: 'Stift 3', en: 'Pen 3' });
    expect(actionById('course.create').label).toEqual({ de: 'Kurs anlegen', en: 'Create course' });
  });

  it('uses only icons from the icon list', () => {
    const icons = new Set<string>(ICONS);
    for (const action of REGISTRY)
      if (action.icon) expect(icons.has(action.icon), action.id).toBe(true);
  });

  it('tells the two trash entries of the editor menu apart by icon', () => {
    // Same scope of menu, so the icon must say which thing goes to the trash.
    expect(actionById('page.trash').icon).not.toBe(actionById('lecture.trash').icon);
  });

  it('gives each action of one bar or menu its own icon', () => {
    const groups = [
      ['pen.1', 'tool.eraser', 'tool.lasso', 'edit.undo', 'edit.redo', 'view.typeset', 'more.open'],
      ['typeset.fullscreen', 'typeset.close', 'view.typeset'],
      [
        'view.pages',
        'zoom.out',
        'zoom.fit',
        'zoom.in',
        'tool.lasso',
        'edit.paste',
        'input.finger',
        'page.trash',
        'lecture.trash',
        'app.settings',
        'export.open',
        'view.typeset',
      ],
      ['sel.colour', 'sel.copy', 'sel.move', 'sel.delete', 'edit.redo'],
    ];
    for (const ids of groups) {
      const icons = ids.map((id) => actionById(id).icon);
      expect(new Set(icons).size, ids.join(' ')).toBe(ids.length);
    }
  });

  // editor.md, "Keyboard map", and latex-panel.md: 1 and E are the page's Stift and Radierer,
  // and the panel's first alternative and LaTeX bearbeiten; each acts only where focus is.
  it('acts on keys without a modifier only in their key scope', () => {
    const inPanel = {
      closest: () => ({ dataset: { keyScope: 'panel' } }),
    } as unknown as EventTarget;
    const ctx = { screen: 'editor', width: 'expanded', panel: 'open' } as const;
    expect(shortcutAction(key('e'), ctx)?.id).toBe('tool.eraser');
    expect(shortcutAction(key('e', { target: inPanel }), ctx)?.id).toBe('block.edit');
    expect(shortcutAction(key('1'), ctx)?.id).toBe('pen.1');
    expect(shortcutAction(key('1', { target: inPanel }), ctx)).toBeUndefined();
    expect(shortcutAction(key('j'), ctx)).toBeUndefined();
    expect(shortcutAction(key('j', { target: inPanel }), ctx)?.id).toBe('block.next');
    // V and F work from both: V closes the panel from inside it.
    expect(shortcutAction(key('v', { target: inPanel }), ctx)?.id).toBe('view.typeset');
    expect(shortcutAction(key('f'), ctx)?.id).toBe('typeset.fullscreen');
    expect(shortcutAction(key('f', { target: inPanel }), ctx)?.id).toBe('typeset.fullscreen');
    // F does nothing while the panel is closed or a sheet.
    expect(shortcutAction(key('f'), { screen: 'editor', width: 'expanded' })).toBeUndefined();
    expect(shortcutAction(key('f'), { ...ctx, panel: 'sheet' })).toBeUndefined();
  });

  it('reports one key in two scopes only where both could fire', () => {
    const state = [
      { name: 'Beides', ctx: { screen: 'editor', width: 'expanded', panel: 'open' } },
    ] as const;
    expect(checkRegistry(REGISTRY, state, [])).toEqual([]);
    const twin = { ...actionById('block.edit'), id: 'x.twin', keys: ['page', 'panel'] as const };
    const found = checkRegistry([...REGISTRY, twin], state, []);
    expect(found.map((v) => v.ids.join(' '))).toEqual(['tool.eraser block.edit x.twin']);
  });

  it('throws for an unknown id', () => {
    expect(() => actionById('edit.redoo')).toThrow('unknown action edit.redoo');
  });
});
