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
  // hide or preview, so Ansicht takes the page-layout icon. Bar round of 20 December 2026: the
  // page with an arrow (`file-input`) read as opening a file, and round 2 found the stacked boxes
  // (`between-horizontal-start`) said nothing, so the move takes a page with an arrow into it.
  it('gives Ansicht the page layout and Auf Seite verschieben a page with an arrow into it', () => {
    expect(actionById('view.menu').icon).toBe('file-search');
    expect(actionById('sel.move').icon).toBe('file-symlink');
  });

  it('passes every rule in every resting state, apart from the open decisions', () => {
    const found = checkRegistry(REGISTRY, REST_STATES, GESTURES).map((v) => `${v.rule}@${v.state}`);
    expect(found).toEqual(OPEN_VIOLATIONS.map((v) => `${v.rule}@${v.state}`));
  });

  it('has the compact editor bar: 6 at rest, 7 with Redo', () => {
    const ctx = { screen: 'editor', width: 'compact' } as const;
    expect(resting(ctx)).toEqual([
      'nav.back',
      'pen.main',
      'pen.marker',
      'tool.eraser',
      'edit.undo',
      'more.open',
    ]);
    expect(countControls(REGISTRY, ctx)).toBe(6);
    expect(countControls(REGISTRY, { ...ctx, canRedo: true })).toBe(7);
  });

  // Owner decision 1 of 19 December 2026: one Stift and one Textmarker replace the four pens.
  it('has the medium and expanded bar: 8 at rest with "+", 9 with Redo', () => {
    for (const width of ['medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width } as const;
      expect(resting(ctx)).toEqual([
        'nav.back',
        'pen.main',
        'pen.marker',
        'tool.eraser',
        'tool.lasso',
        'edit.undo',
        'insert.sheet',
        'more.open',
      ]);
      expect(countControls(REGISTRY, ctx)).toBe(8);
      expect(countControls(REGISTRY, { ...ctx, canRedo: true })).toBe(9);
    }
  });

  // Owner decision 2 of 19 December 2026: "+" in the bar on medium and expanded, in ⋮ on phones;
  // I opens it everywhere, Mod+O picks a PDF; PDF… sits in its popover, not in ⋮.
  it('puts "+" in the bar, Hinzufügen… in ⋮ on phones, and PDF… in the popover', () => {
    const compact = { screen: 'editor', width: 'compact' } as const;
    expect(placeOf(actionById('insert.sheet'), compact)).toBe('palette');
    expect(placed(compact, 'menu')).toContain('insert.menu');
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width } as const;
      expect(shortcutAction(key('i'), ctx)?.id, width).toBe('insert.sheet');
      expect(shortcutAction(key('o', { ctrlKey: true }), ctx)?.id, width).toBe('pdf.import');
      expect(placeOf(actionById('insert.pdf'), ctx), width).toBe('menu');
      expect(placeOf(actionById('pdf.import'), ctx), width).toBe('palette');
    }
    for (const width of ['medium', 'expanded'] as const) {
      expect(placeOf(actionById('insert.menu'), { screen: 'editor', width })).toBe('none');
    }
    // Kurs: PDF importieren… in ⋮ (pdf-import.md).
    const course = { screen: 'course', width: 'expanded' } as const;
    expect(placeOf(actionById('pdf.import'), course)).toBe('menu');
    expect(actionById('pdf.import').label).toEqual({
      de: 'PDF importieren…',
      en: 'Import PDF…',
    });
    expect(actionById('insert.pdf').label).toEqual({ de: 'PDF…', en: 'PDF…' });
  });

  it('switches with 1 and 2 to the Stift and the Textmarker; 3 and 4 do nothing', () => {
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width } as const;
      expect(shortcutAction(key('1'), ctx)?.id, width).toBe('pen.main');
      expect(shortcutAction(key('2'), ctx)?.id, width).toBe('pen.marker');
      expect(shortcutAction(key('3'), ctx), width).toBeUndefined();
      expect(shortcutAction(key('4'), ctx), width).toBeUndefined();
    }
  });

  it('puts Ansicht’s entries into ⋮ on phones', () => {
    const compact = placed({ screen: 'editor', width: 'compact' }, 'menu');
    expect(compact).toEqual(expect.arrayContaining(['tool.lasso', 'view.pages', 'zoom.in']));
  });

  // Plan, "Ansicht bis Test 3": until the Reinschrift views arrive, no width has Ansicht; zoom
  // and Seitenübersicht are in ⋮ everywhere, and V opens nothing.
  it('has no Ansicht until Test 3: zoom and Seitenübersicht in ⋮ at every width', () => {
    for (const width of ['compact', 'medium', 'expanded'] as const) {
      const ctx = { screen: 'editor', width, canRedo: true, hasClipboard: true } as const;
      expect(placeOf(actionById('view.menu'), ctx), width).toBe('none');
      expect(placed(ctx, 'menu'), width).toEqual(
        expect.arrayContaining(['view.pages', 'zoom.out', 'zoom.fit', 'zoom.in']),
      );
      expect(shortcutAction(key('v'), ctx), width).toBeUndefined();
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
    expect(resting(ctx)).toEqual(['nav.back', 'more.open']);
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
    for (const id of ['find.open', 'photo.board', 'sel.readas', 'sel.mark', 'insert.image']) {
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
    expect(actionById('pen.main').label).toEqual({ de: 'Stift', en: 'Pen' });
    expect(actionById('pen.marker').label).toEqual({ de: 'Textmarker', en: 'Highlighter' });
    for (const gone of ['pen.1', 'pen.2', 'pen.3', 'pen.4']) {
      expect(() => actionById(gone)).toThrow();
    }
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
      [
        'pen.main',
        'pen.marker',
        'tool.eraser',
        'tool.lasso',
        'edit.undo',
        'edit.redo',
        'view.menu',
        'more.open',
      ],
      ['view.pages', 'zoom.out', 'zoom.fit', 'zoom.in', 'view.menu'],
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
      ],
      ['sel.colour', 'sel.copy', 'sel.move', 'sel.delete', 'edit.redo'],
    ];
    for (const ids of groups) {
      const icons = ids.map((id) => actionById(id).icon);
      expect(new Set(icons).size, ids.join(' ')).toBe(ids.length);
    }
  });

  it('throws for an unknown id', () => {
    expect(() => actionById('edit.redoo')).toThrow('unknown action edit.redoo');
  });
});
