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
import { PAGE_WIDTH, clampView, clampZoom, fitWidthZoom, scaleOf, type ViewState } from './units';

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

  it('a drag to the side moves the page from where its direction shows, without a jump', () => {
    for (const from of [0, 10]) {
      const rail = new Rail();
      rail.start(from, 0);
      let side = 0;
      let push = false;
      for (let i = 0; i < 100; i++) {
        const step = rail.step(3, 0.6, 1);
        expect(step.dx).toBeLessThanOrEqual(3);
        side += step.dx;
        push ||= step.push;
      }
      expect(side).toBeGreaterThan(300 - 12);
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
    expect(pinched.side).toBeGreaterThan(100 - 12);
    expect(pinched.push).toBe(false);
    // Both move by 200 px and come 30 px closer.
    const move = new Rail();
    move.start(-10, 0);
    expect(drag(move, -200, 0, 20, (t) => 30 * t).push).toBe(true);
  });
});

/** The page in a window that is wider than it, moved by touches through the controller. */
function desk(start: Partial<ViewState> = {}) {
  const limits = { width: 1280, height: 750, columnHeight: 6000 };
  const move = new PageMove();
  let view: ViewState = move.clamp(
    { x: 0, y: 2000, zoom: fitWidthZoom(1280, 16), ...start },
    limits,
  );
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
    navHold: () => move.stop(),
    navStart: (from) => {
      if (from) move.start(from.dx, from.dy);
      else move.goOn();
      zoom = view.zoom;
    },
    pan: (dx, dy, time, pinch) => (view = move.pan(view, dx, dy, limits, time, pinch)),
    zoom: (factor, x, y, time) => {
      zooms++;
      zoom *= factor;
      view = move.zoom(view, clampZoom(zoom) / view.zoom, x, y, limits, time);
    },
    navEnd: (time) => move.letGo(time ?? Infinity),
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
  /** One frame of a page that moves by itself: how far it went, in CSS px. */
  const frame = (ms = 16) => {
    const was = view;
    view = move.roll(view, ms, limits);
    const k = scaleOf(view.zoom);
    return { x: (was.x - view.x) * k, y: (was.y - view.y) * k };
  };
  return {
    move,
    limits,
    send,
    frame,
    /** Lets the page come to rest; returns its steps. */
    rest() {
      const steps = [];
      while (move.rolls && steps.length < 1000) steps.push(frame());
      expect(move.rolls).toBe(false);
      return steps;
    },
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
          d.send('touch', 'up', 5, a + 6, b, 380);
          d.rest();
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

/** Two fingers whose middle goes from (x, y) by (dx, dy) while they spread from `a` to `b` px. */
function pinch(
  d: ReturnType<typeof desk>,
  [x, y]: readonly [number, number],
  [dx, dy]: readonly [number, number],
  [a, b]: readonly [number, number],
  each: (middle: [number, number], spread: number, i: number) => void = () => {},
  t0 = 0,
) {
  const at = (t: number) => {
    const half = (a + (b - a) * t) / 2;
    return [x + dx * t, y + dy * t, half * 0.6, half * 0.8] as const;
  };
  const STEPS = 60;
  const both = (phase: SamplePhase, t: number, time: number) => {
    const [mx, my, hx, hy] = at(t);
    d.send('touch', phase, 5, mx - hx, my - hy, time);
    d.send('touch', phase, 6, mx + hx, my + hy, time + 1);
  };
  both('down', 0, t0);
  for (let i = 1; i <= STEPS; i++) {
    both('move', i / STEPS, t0 + i * 8);
    const [mx, my, hx, hy] = at(i / STEPS);
    each([mx, my], 2 * Math.hypot(hx, hy), i);
  }
  both('up', 1, t0 + STEPS * 8 + 4);
}

describe('two fingers that scroll and zoom at once', () => {
  it('hold the page: what lies between them stays there, whatever they do', () => {
    for (const spread of [
      [300, 480],
      [480, 300],
      [500, 180],
      [200, 260],
    ] as const) {
      for (const way of [
        [0, -250],
        [120, 200],
        [-200, 60],
        [90, -90],
      ] as const) {
        for (const zoom of [0.8, 1.35, 1.7, 3]) {
          const d = desk({ zoom, y: 2500 });
          let anchor: { x: number; y: number } | undefined;
          let far = 0;
          pinch(d, [700, 400], way, spread, ([mx, my]) => {
            if (d.zooms === 0) return;
            const k = scaleOf(d.view.zoom);
            anchor ??= { x: d.view.x + mx / k, y: d.view.y + my / k };
            const off = Math.hypot((anchor.x - d.view.x) * k - mx, (anchor.y - d.view.y) * k - my);
            far = Math.max(far, off);
          });
          expect(d.zooms).toBeGreaterThan(5);
          expect(far, `spread ${spread}, way ${way}, zoom ${zoom}`).toBeLessThan(1);
        }
      }
    }
  });

  it('let go of it, and it glides back into its bounds without a jump', () => {
    for (const [zoom, way, spread] of [
      [1.7, [30, -100], [500, 330]],
      [1.35, [20, 150], [480, 300]],
      [0.9, [100, 0], [300, 480]],
    ] as const) {
      const d = desk({ zoom, y: 0 });
      pinch(d, [900, 300], way, spread);
      const home = clampView(d.view, d.limits, d.move.aside);
      const k = scaleOf(d.view.zoom);
      const far = Math.hypot(home.x - d.view.x, home.y - d.view.y) * k;
      expect(far).toBeGreaterThan(20);
      const steps = d.rest();
      expect(d.view).toEqual(home);
      // About a quarter of the way in the first frame, and less in each one after it.
      expect(Math.hypot(steps[0]?.x ?? 0, steps[0]?.y ?? 0)).toBeLessThan(far * 0.3);
      expect(steps.length).toBeGreaterThan(5);
      expect(steps.length).toBeLessThan(40);
    }
  });

  it('a finger that comes down on the way back stops the page, and its lift goes on', () => {
    const d = desk({ zoom: 1.7, y: 0 });
    pinch(d, [900, 300], [30, 0], [500, 330]);
    d.frame();
    d.frame();
    d.send('touch', 'down', 7, 600, 400, 560);
    expect(d.move.rolls).toBe(false);
    const { x } = d.view;
    // It scrolls on from there: the page does not leap into the middle.
    for (let i = 1; i <= 10; i++) d.send('touch', 'move', 7, 600, 400 - 6 * i, 700 + 8 * i);
    expect(d.view.x).toBe(x);
    d.send('touch', 'up', 7, 600, 340, 1000);
    d.rest();
    expect(d.view).toEqual(clampView(d.view, d.limits));
  });

  it('do not flick it', () => {
    const d = desk({ zoom: 1.35 });
    pinch(d, [700, 500], [0, -300], [300, 480]);
    const { y } = d.view;
    d.rest();
    expect(d.view.y).toBeCloseTo(y, 6);
  });
});

describe('a page that is flicked', () => {
  /** One finger that goes (dx, dy) in `n` steps of 8 ms and lifts `after` ms later. */
  const swipe = (d: ReturnType<typeof desk>, dx: number, dy: number, n = 20, after = 4) => {
    d.send('touch', 'down', 5, 700, 400, 0);
    for (let i = 1; i <= n; i++) {
      d.send('touch', 'move', 5, 700 + (dx * i) / n, 400 + (dy * i) / n, i * 8);
    }
    d.send('touch', 'up', 5, 700 + dx, 400 + dy, n * 8 + after);
  };

  it('rolls on at the speed of the finger, slower and slower, and stands', () => {
    // 1.5 px per ms.
    const d = desk();
    swipe(d, 0, -240);
    const steps = d.rest();
    expect(steps[0]?.y).toBeLessThan(-23);
    expect(steps[0]?.y).toBeGreaterThan(-24.5);
    for (let i = 1; i < steps.length - 1; i++) {
      expect(Math.abs(steps[i]?.y ?? 0)).toBeLessThan(Math.abs(steps[i - 1]?.y ?? 0));
    }
    const way = steps.reduce((sum, s) => sum + s.y, 0);
    expect(way).toBeLessThan(-380);
    expect(way).toBeGreaterThan(-460);
    expect(steps.length * 16).toBeLessThan(1300);
  });

  it('goes the same way at 60 and at 120 frames per second', () => {
    const ways = [16, 8, 33].map((ms) => {
      const d = desk();
      swipe(d, 0, 240);
      let way = 0;
      while (d.move.rolls) way += d.frame(ms).y;
      return way;
    });
    for (const way of ways) expect(Math.abs(way - (ways[0] ?? 0))).toBeLessThan(10);
  });

  it('keeps its column, unless it was pushed to the side', () => {
    const down = desk();
    swipe(down, 60, -300);
    expect(down.rest().every((s) => s.x === 0)).toBe(true);
    const side = desk();
    swipe(side, -260, 20);
    const { x } = side.view;
    side.rest();
    expect(side.view.x).toBeGreaterThan(x);
    expect(side.move.aside).toBe(true);
  });

  it('stands where the finger rested, moved slowly or was taken away', () => {
    const rested = desk();
    swipe(rested, 0, -240, 20, 90);
    expect(rested.move.rolls).toBe(false);
    const slow = desk();
    swipe(slow, 0, -20, 20);
    expect(slow.move.rolls).toBe(false);
    const taken = desk();
    taken.send('touch', 'down', 5, 700, 400, 0);
    for (let i = 1; i <= 20; i++) taken.send('touch', 'move', 5, 700, 400 - 12 * i, i * 8);
    taken.send('touch', 'cancel', 5, 700, 160, 164);
    expect(taken.move.rolls).toBe(false);
  });

  it('stands at once under a finger, and at the end of the column', () => {
    const d = desk();
    swipe(d, 0, -400);
    d.frame();
    d.send('touch', 'down', 6, 500, 500, 200);
    expect(d.move.rolls).toBe(false);
    d.send('touch', 'up', 6, 500, 500, 230);
    expect(d.move.rolls).toBe(false);
    const top = desk({ y: 60 });
    swipe(top, 0, 300);
    top.rest();
    expect(top.view.y).toBe(-24);
  });

  it('two fingers flick it as well, although they lift one after the other', () => {
    const d = desk();
    d.send('touch', 'down', 5, 700, 500, 0);
    d.send('touch', 'down', 6, 820, 480, 3);
    for (let i = 1; i <= 20; i++) {
      d.send('touch', 'move', 5, 700, 500 - 12 * i, i * 8);
      d.send('touch', 'move', 6, 820, 480 - 12 * i, i * 8 + 1);
    }
    d.send('touch', 'up', 6, 820, 240, 164);
    d.send('touch', 'move', 5, 700, 248, 168);
    d.send('touch', 'move', 5, 700, 236, 176);
    d.send('touch', 'up', 5, 700, 236, 180);
    expect(d.zooms).toBe(0);
    expect(d.rest().reduce((sum, s) => sum + s.y, 0)).toBeLessThan(-300);
  });

  it('a hand that slides beside the pen does not flick it', () => {
    const d = desk();
    d.send('touch', 'down', 5, 700, 500, 0);
    for (let i = 1; i <= 10; i++) d.send('touch', 'move', 5, 700, 500 - 12 * i, i * 8);
    // The pen comes near: the finger was the writing hand.
    d.send('pen', 'hover', 1, 640, 360, 84);
    expect(d.move.rolls).toBe(false);
    d.send('touch', 'up', 5, 700, 380, 90);
    expect(d.move.rolls).toBe(false);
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
