import { describe, expect, it } from 'vitest';
import { placeNear, selectionSide } from './position';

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
