import { describe, expect, it } from 'vitest';
import { placeNear } from './position';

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
