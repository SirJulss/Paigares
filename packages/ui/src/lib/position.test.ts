import { describe, expect, it } from 'vitest';
import { dockAboveBar, placeNear, selectionSide } from './position';

const view = { width: 1000, height: 800 };
const size = { width: 200, height: 100 };

describe('placeNear', () => {
  it('puts the panel below the anchor, aligned to its end', () => {
    const anchor = { x: 700, y: 10, width: 40, height: 40 };
    expect(placeNear(anchor, size, view, { side: 'below', align: 'end' })).toEqual({
      x: 540,
      y: 54,
      side: 'below',
    });
  });

  it('flips above when there is no room below', () => {
    const anchor = { x: 100, y: 740, width: 40, height: 40 };
    expect(placeNear(anchor, size, view, { side: 'below', align: 'start' }).side).toBe('above');
  });

  it('stays inside the window', () => {
    const anchor = { x: -50, y: 10, width: 40, height: 40 };
    expect(placeNear(anchor, size, view, { side: 'below', align: 'start' }).x).toBe(4);
    const right = { x: 990, y: 10, width: 40, height: 40 };
    expect(placeNear(right, size, view, { side: 'below', align: 'start' }).x).toBe(796);
  });
});

// Beauty round of 13 December 2026 (fresh, loop 0): on a phone the selection toolbar above a
// selection in the upper half sat out of thumb reach.
describe('selectionSide', () => {
  const phone = { width: 412, height: 915 };

  it('puts the bar below a selection in the upper half on compact', () => {
    expect(selectionSide({ x: 40, y: 120, width: 200, height: 80 }, phone, true)).toBe('below');
  });

  it('keeps the bar above a selection in the lower half on compact', () => {
    expect(selectionSide({ x: 40, y: 600, width: 200, height: 80 }, phone, true)).toBe('above');
  });

  it('keeps the bar above the selection on medium and expanded', () => {
    expect(selectionSide({ x: 40, y: 120, width: 200, height: 80 }, phone, false)).toBe('above');
  });
});

// Fresh round, loop 1: below a selection in the upper half the bar still sat at y ≈ 205 of 915,
// out of thumb reach. On compact it now docks just above the bottom bar, unless it would cover
// the selection; then the thumb-side rule above applies.
describe('dockAboveBar', () => {
  const size = { width: 260, height: 56 };

  it('docks the bar 8 px above the bottom bar under a selection in the upper half', () => {
    expect(dockAboveBar({ x: 40, y: 120, width: 200, height: 80 }, size, 851, 8)).toBe(787);
  });

  it('gives up when the docked bar would cover the selection', () => {
    expect(dockAboveBar({ x: 40, y: 700, width: 200, height: 120 }, size, 851, 8)).toBeUndefined();
  });
});
