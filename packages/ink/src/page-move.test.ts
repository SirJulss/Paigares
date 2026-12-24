import { describe, expect, it } from 'vitest';
import { InputController, type InputActions } from './input/controller';
import {
  Buttons,
  packSamples,
  type SampleBatch,
  type SampleKind,
  type SamplePhase,
} from './input/source';
import { PageMove, Rail } from './page-move';
import { PAGE_WIDTH, clampZoom, fitWidthZoom, scaleOf, zoomAround, type ViewState } from './units';

/** Moves by (dx, dy) in `n` equal steps and adds up what counts to the side. */
function drag(rail: Rail, dx: number, dy: number, n = 20, pinch?: (i: number) => number) {
  let side = 0;
  let push = false;
  for (let i = 1; i <= n; i++) {
    const spread = pinch?.(i / n);
    // As the controller tells it: the zoom starts once the distance has changed a little.
    const step = rail.step(
      dx / n,
      dy / n,
      1,
      spread === undefined ? undefined : { spread, zooms: spread > 20 },
    );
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

/** The page in a window that is wider than it, moved by touches through the controller. */
function desk() {
  const limits = { width: 1280, height: 750, columnHeight: 6000 };
  const move = new PageMove();
  let view: ViewState = move.clamp({ x: 0, y: 2000, zoom: fitWidthZoom(1280, 16) }, limits);
  let zoom = view.zoom;
  let zooms = 0;
  const nothing = () => {};
  const actions: InputActions = {
    strokeStart: nothing,
    strokeMove: nothing,
    strokeEnd: nothing,
    strokeCancel: nothing,
    tap: nothing,
    penSeen: nothing,
    navStart: (from) => {
      if (from) move.rail.start(from.dx, from.dy);
      else move.rail.goOn();
      zoom = view.zoom;
    },
    pan: (dx, dy, pinch) => (view = move.pan(view, dx, dy, limits, pinch)),
    zoom: (factor, x, y) => {
      zooms++;
      zoom *= factor;
      view = move.clamp(zoomAround(view, clampZoom(zoom) / view.zoom, x, y), limits);
    },
  };
  const controller = new InputController(
    {
      fingerMode: 'auto',
      penSeen: true,
      handedness: 'right',
      twoFingerUndo: false,
      barrelErase: true,
    },
    actions,
  );
  const send = (
    kind: SampleKind,
    phase: SamplePhase,
    pointerId: number,
    x: number,
    y: number,
    time: number,
  ) => {
    const batch: SampleBatch = {
      pointerId,
      kind,
      phase,
      buttons: phase === 'down' || phase === 'move' ? Buttons.contact : 0,
      pressure: false,
      tilt: false,
      contactSize: false,
      samples: packSamples([{ x, y, time }]),
    };
    controller.batch(batch);
  };
  return {
    move,
    send,
    get view() {
      return view;
    },
    get zooms() {
      return zooms;
    },
    /** How far the page is off the middle, in CSS px. */
    get off() {
      return Math.abs((PAGE_WIDTH / 2 - view.x) * scaleOf(view.zoom) - limits.width / 2);
    },
  };
}

describe('fingers on a page that fits', () => {
  it('a pinch leaves the page in the middle, whichever finger does the work', () => {
    for (const share of [0, 0.3, 0.5, 0.7]) {
      for (const angle of [0, 20, 37, 60, 90]) {
        for (const [from, to] of [
          [400, 200],
          [200, 400],
        ] as const) {
          const d = desk();
          const [ax, ay] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
          // The two ends of a line at (450, 500), each by its share of the change.
          const at = (t: number) => {
            const change = (from - to) * t;
            const [p, q] = [change * share, from - change * (1 - share)];
            return [450 + p * ax, 500 - p * ay, 450 + q * ax, 500 - q * ay] as const;
          };
          const [x1, y1, x2, y2] = at(0);
          d.send('touch', 'down', 5, x1, y1, 0);
          d.send('touch', 'down', 6, x2, y2, 4);
          for (let i = 1; i <= 40; i++) {
            const [a, b, c, e] = at(i / 40);
            d.send('touch', 'move', 5, a, b, i * 8);
            d.send('touch', 'move', 6, c, e, i * 8 + 1);
          }
          const name = `share ${share}, ${angle} degrees, ${from} to ${to}`;
          expect(d.zooms, name).toBeGreaterThan(10);
          expect(d.move.aside, name).toBe(false);
          // The other finger lifts first; the last one wobbles on.
          const [a, b, c, e] = at(1);
          d.send('touch', 'up', 6, c, e, 330);
          for (let i = 1; i <= 6; i++) d.send('touch', 'move', 5, a + i, b + (i % 2), 330 + 8 * i);
          expect(d.move.aside, name).toBe(false);
          // Zoomed in it is wider than the window and has no middle to keep.
          if (to < from) expect(d.off, name).toBeLessThan(1);
        }
      }
    }
  });

  it('two fingers push it to the side, and it stays there through the next pinch', () => {
    const d = desk();
    d.send('touch', 'down', 5, 700, 500, 0);
    d.send('touch', 'down', 6, 800, 480, 4);
    for (let i = 1; i <= 30; i++) {
      d.send('touch', 'move', 5, 700 - 8 * i, 500 + i, i * 8);
      d.send('touch', 'move', 6, 800 - 8 * i, 480 + i, i * 8 + 1);
    }
    d.send('touch', 'up', 5, 460, 530, 260);
    d.send('touch', 'up', 6, 560, 510, 261);
    expect(d.move.aside).toBe(true);
    expect(d.off).toBeGreaterThan(200);
    d.send('touch', 'down', 5, 400, 500, 1000);
    d.send('touch', 'down', 6, 700, 480, 1004);
    for (let i = 1; i <= 30; i++) {
      d.send('touch', 'move', 5, 400 + 3 * i, 500, 1000 + i * 8);
      d.send('touch', 'move', 6, 700 - 3 * i, 480, 1001 + i * 8);
    }
    expect(d.move.aside).toBe(true);
    expect(d.off).toBeGreaterThan(100);
  });

  it('after a pinch the last finger can still push it', () => {
    const d = desk();
    d.send('touch', 'down', 5, 400, 500, 0);
    d.send('touch', 'down', 6, 800, 400, 4);
    for (let i = 1; i <= 25; i++) {
      d.send('touch', 'move', 5, 400 + 4 * i, 500, i * 8);
      d.send('touch', 'move', 6, 800 - 4 * i, 400, i * 8 + 1);
    }
    d.send('touch', 'up', 6, 700, 400, 208);
    expect(d.move.aside).toBe(false);
    for (let i = 1; i <= 30; i++) d.send('touch', 'move', 5, 500 - 8 * i, 500, 208 + 8 * i);
    expect(d.move.aside).toBe(true);
    expect(d.off).toBeGreaterThan(150);
  });
});

describe('fingers next to a hovering pen', () => {
  it('one finger of the free hand scrolls while the writing hand rests', () => {
    for (const trembles of [false, true]) {
      for (const [x, dx, dy] of [
        [400, 0, 400],
        [400, 0, -400],
        [420, -300, 100],
        [250, 0, 400],
      ] as const) {
        const d = desk();
        const before = d.view;
        d.send('pen', 'hover', 1, 600, 300, 0);
        d.send('touch', 'down', 5, 700, 420, 10);
        d.send('touch', 'down', 6, x, 400, 1000);
        for (let i = 1; i <= 100; i++) {
          d.send('touch', 'move', 6, x + (dx * i) / 100, 400 + (dy * i) / 100, 1000 + 8 * i);
          if (i % 10 === 0) d.send('touch', 'move', 5, 700 + (i % 4), 420 + (i % 3), 1002 + 8 * i);
          if (trembles) d.send('pen', 'hover', 1, 600 + (i % 2), 300, 1003 + 8 * i);
        }
        expect(d.zooms).toBe(0);
        expect(d.view.zoom).toBe(before.zoom);
        expect((before.y - d.view.y) * scaleOf(before.zoom)).toBeCloseTo(dy, -2);
      }
    }
  });

  it('a pinch goes on while the pen trembles, also with one finger resting', () => {
    for (const both of [false, true]) {
      const d = desk();
      d.send('pen', 'hover', 1, 600, 300, 0);
      d.send('touch', 'down', 5, 640, 500, 1000);
      d.send('touch', 'down', 6, 760, 500, 1004);
      for (let i = 1; i <= 40; i++) {
        if (both) d.send('touch', 'move', 5, 640 - 3 * i, 500, 999 + 8 * i);
        d.send('touch', 'move', 6, 760 + 6 * i, 500, 1000 + 8 * i);
        d.send('pen', 'hover', 1, 600 + (i % 2), 300, 1003 + 8 * i);
      }
      expect(d.zooms).toBeGreaterThan(20);
    }
  });
});
