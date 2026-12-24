import { describe, expect, it } from 'vitest';
import { Rail } from './rail';

/** Moves by (dx, dy) in `n` equal steps and adds up what counts to the side. */
function drag(rail: Rail, dx: number, dy: number, n = 20, pinch?: (i: number) => number) {
  let side = 0;
  let push = false;
  for (let i = 1; i <= n; i++) {
    const step = rail.step(dx / n, dy / n, 1, pinch?.(i / n));
    side += step.dx;
    push ||= step.push;
  }
  return { side, push };
}

describe('Rail', () => {
  it('a scroll that slants does not move the page to the side', () => {
    for (const slant of [-250, -90, 0, 90, 250]) {
      const rail = new Rail();
      rail.start(slant / 40, 10);
      expect(drag(rail, slant, 400)).toEqual({ side: 0, push: false });
    }
    // The wheel starts without any travel.
    const wheel = new Rail();
    wheel.start();
    expect(drag(wheel, 60, -900)).toEqual({ side: 0, push: false });
  });

  it('a drag to the side moves the page by all of it', () => {
    for (const from of [0, 10]) {
      const rail = new Rail();
      rail.start(from, 0);
      const { side, push } = drag(rail, 300, 60, 100);
      expect(side).toBeCloseTo(300, 6);
      expect(push).toBe(true);
    }
  });

  it('a scroll that turns to the side is let go, and stays free', () => {
    const rail = new Rail();
    rail.start(0, 10);
    expect(drag(rail, 0, 300).push).toBe(false);
    const turned = drag(rail, 200, 0, 40);
    expect(turned.push).toBe(true);
    expect(turned.side).toBeGreaterThan(120);
    expect(drag(rail, 20, 200).side).toBeCloseTo(20, 6);
  });

  it('two fingers that zoom follow the page, and push it only if they move it', () => {
    // The thumb rests and one finger moves by 200 px: the middle moves by half of that.
    const zoom = new Rail();
    zoom.start(5, 0);
    const pinched = drag(zoom, 100, 0, 20, (t) => 200 * t);
    expect(pinched.side).toBeCloseTo(100, 6);
    expect(pinched.push).toBe(false);
    // Both move by 200 px and come 30 px closer.
    const move = new Rail();
    move.start(-10, 0);
    expect(drag(move, -200, 0, 20, (t) => 30 * t).push).toBe(true);
  });
});
