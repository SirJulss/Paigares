import type { UndoResult } from '@paigares/api';
import { describe, expect, it } from 'vitest';
import { pageTarget } from './undo-target';

const undo = { can_undo: true, can_redo: true };
const [course, section, page1, page2] = ['C', 'S', 'P1', 'P2'];

describe('pageTarget', () => {
  it('follows changed ink to its page and rectangle', () => {
    const rect = { x: 10, y: 400, w: 40, h: 5 };
    const result: UndoResult = {
      applied: true,
      location: { at: 'page', course, section, page: page2, rect },
      ink: [{ page: page2, rev: 3, upserted: [], removed: ['K'] }],
      undo,
    };
    expect(pageTarget(result)).toEqual({ at: 'page', course, section, page: page2, rect });
  });

  it('knows the page of an undone first stroke is gone: the core names the last page', () => {
    const result: UndoResult = {
      applied: true,
      location: { at: 'page', course, section, page: page1 },
      ink: [{ page: page2, rev: 2, upserted: [], removed: ['K'] }],
      undo,
    };
    expect(pageTarget(result)).toEqual({ at: 'page', course, section, page: page1, gone: true });
  });

  it('takes a page that came back from the trash as it is, and no page for other places', () => {
    const restored: UndoResult = {
      applied: true,
      location: { at: 'page', course, section, page: page1 },
      ink: [],
      undo,
    };
    expect(pageTarget(restored)).toEqual({ at: 'page', course, section, page: page1 });
    expect(
      pageTarget({ applied: true, location: { at: 'library' }, ink: [], undo }),
    ).toBeUndefined();
    expect(pageTarget({ applied: false, ink: [], undo })).toBeUndefined();
  });
});
