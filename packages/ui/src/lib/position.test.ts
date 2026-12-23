import { describe, expect, it } from 'vitest';
import { dockAboveBar, placeNear, roomNear, selectionSide } from './position';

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

// Bar round of 20 December 2026, polish loop 1: at 800x1280 the selection toolbar above a
// selection near the top overlapped the tool bar by 8 px, and on a phone the Stift popover sat on
// the bottom bar's edge and wider than the page.
describe('placeNear inside edges', () => {
  const tablet = { width: 800, height: 1280 };
  const toolbar = { width: 220, height: 56 };

  it('keeps a panel 8 px below the top bar and takes the selection’s lower side then', () => {
    const selection = { x: 70, y: 110, width: 420, height: 275 };
    const at = placeNear(selection, toolbar, tablet, { side: 'above', align: 'start' }, 8, {
      top: 56 + 8,
    });
    expect(at.side).toBe('below');
    expect(at.y).toBe(110 + 275 + 8);
  });

  it('stays above the selection where there is room below the bar', () => {
    const selection = { x: 70, y: 300, width: 420, height: 275 };
    const at = placeNear(selection, toolbar, tablet, { side: 'above', align: 'start' }, 8, {
      top: 64,
    });
    expect(at).toEqual({ x: 70, y: 300 - 8 - 56, side: 'above' });
  });

  it('never covers the bar, also when neither side has room', () => {
    const selection = { x: 70, y: 70, width: 420, height: 1190 };
    const at = placeNear(selection, toolbar, tablet, { side: 'above', align: 'start' }, 8, {
      top: 64,
    });
    expect(at.y).toBe(64);
  });

  it('keeps a phone popover 8 px above the bottom bar and inside the page’s margins', () => {
    const phone = { width: 412, height: 915 };
    const stift = { x: 64, y: 859, width: 48, height: 48 };
    const at = placeNear(
      stift,
      { width: 380, height: 300 },
      phone,
      { side: 'above', align: 'start' },
      4,
      {
        left: 16,
        right: 16,
        bottom: 915 - 851 + 8,
      },
    );
    expect(at).toEqual({ x: 16, y: 851 - 8 - 300, side: 'above' });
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

// Round of 23 December 2026: on a phone held sideways (915x412) ⋮ was 491 px tall in a window of
// 412, and its last entries lay outside.
describe('roomNear', () => {
  const sideways = { width: 915, height: 412 };
  const bar = { x: 860, y: 348, width: 48, height: 64 };
  const edges = { top: 4, bottom: 72 };

  it('gives a menu above the bottom bar the height up to the window’s edge', () => {
    expect(roomNear(bar, 491, sideways, 'above', 4, edges)).toEqual({ side: 'above', room: 336 });
    const at = placeNear(
      bar,
      { width: 280, height: 336 },
      sideways,
      { side: 'above', align: 'end' },
      4,
      edges,
    );
    expect(at.y).toBe(4);
  });

  it('keeps to the safe areas', () => {
    expect(roomNear(bar, 491, sideways, 'above', 4, { ...edges, top: 48 }).room).toBe(292);
  });

  it('takes the other side only when it has more room', () => {
    const trigger = { x: 100, y: 500, width: 40, height: 40 };
    expect(roomNear(trigger, 200, view, 'below')).toEqual({ side: 'below', room: 252 });
    expect(roomNear(trigger, 400, view, 'below')).toEqual({ side: 'above', room: 492 });
    const high = { x: 100, y: 200, width: 40, height: 40 };
    expect(roomNear(high, 700, view, 'below')).toEqual({ side: 'below', room: 552 });
  });
});
