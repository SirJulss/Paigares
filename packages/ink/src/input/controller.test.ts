import { describe, expect, it } from 'vitest';
import {
  FREE_HAND_PX,
  InputController,
  PALM_ABOVE_PX,
  PALM_BESIDE_PX,
  PALM_QUIET_MS,
  PINCH_NEAR_PX,
  PRESS_MS,
  guardTouches,
  type InputActions,
  type InputConfig,
} from './controller';
import { Buttons, packSamples, type Sample, type SampleBatch, type SamplePhase } from './source';

const DEFAULTS: InputConfig = {
  fingerMode: 'auto',
  penSeen: false,
  handedness: 'right',
  twoFingerUndo: true,
  barrelErase: true,
};

/** A controller whose actions are written down as short strings. */
function setup(config: Partial<InputConfig> = {}) {
  const log: string[] = [];
  const actions: InputActions = {
    strokeStart: (kind, role) => log.push(`start ${kind} ${role}`),
    strokeMove: (batch) => log.push(`move ${batch.samples.length / 8}`),
    strokeEnd: () => log.push('end'),
    strokeCancel: () => log.push('cancel'),
    pan: (dx, dy) => log.push(`pan ${dx} ${dy}`),
    zoom: (factor) => log.push(`zoom ${factor.toFixed(4)}`),
    tap: (fingers) => log.push(`tap ${fingers}`),
    penSeen: () => log.push('penSeen'),
  };
  const controller = new InputController({ ...DEFAULTS, ...config }, actions);
  const take = () => log.splice(0);
  return { controller, log, take };
}

function batch(
  kind: SampleBatch['kind'],
  phase: SamplePhase,
  pointerId: number,
  samples: Sample[],
  extra: Partial<SampleBatch> = {},
): SampleBatch {
  return {
    pointerId,
    kind,
    phase,
    buttons: phase === 'hover' || phase === 'leave' || phase === 'up' ? 0 : Buttons.contact,
    pressure: kind === 'pen' || kind === 'eraser',
    tilt: false,
    contactSize: samples.some((s) => s.width !== undefined),
    samples: packSamples(samples),
    ...extra,
  };
}

const pen = (
  phase: SamplePhase,
  x: number,
  y: number,
  time: number,
  extra?: Partial<SampleBatch>,
) => batch('pen', phase, 1, [{ x, y, time, pressure: 0.4 }], extra);
const touch = (phase: SamplePhase, id: number, x: number, y: number, time: number, size?: number) =>
  batch('touch', phase, id, [
    size === undefined ? { x, y, time } : { x, y, time, width: size, height: size },
  ]);

describe('pen', () => {
  it('draws from down to up and reports the first pen after its stroke', () => {
    const { controller, take } = setup();
    controller.batch(pen('down', 100, 100, 0));
    controller.batch(pen('move', 110, 100, 8));
    expect(take()).toEqual(['start pen draw', 'move 1']);
    expect(controller.penDown).toBe(true);
    controller.batch(pen('up', 110, 100, 16));
    // The app stores `pen_seen` only now: never while the pen is down.
    expect(take()).toEqual(['end', 'penSeen']);
    expect(controller.penDown).toBe(false);
    controller.batch(pen('down', 100, 100, 100));
    controller.batch(pen('up', 100, 100, 110));
    expect(take()).toEqual(['start pen draw', 'end']);
  });

  it('reports the first pen at its first hover', () => {
    const { controller, take } = setup();
    controller.batch(pen('hover', 100, 100, 0));
    expect(take()).toEqual(['penSeen']);
  });

  it('erases with the eraser end and with the barrel button', () => {
    const { controller, take } = setup();
    controller.batch(batch('eraser', 'down', 1, [{ x: 0, y: 0, time: 0 }]));
    controller.batch(batch('eraser', 'up', 1, [{ x: 0, y: 0, time: 8 }]));
    controller.batch(pen('down', 0, 0, 20, { buttons: Buttons.eraser }));
    controller.batch(pen('up', 0, 0, 28));
    controller.batch(pen('down', 0, 0, 40, { buttons: Buttons.barrel }));
    controller.batch(pen('up', 0, 0, 48));
    expect(take().filter((l) => l.startsWith('start'))).toEqual([
      'start pen erase',
      'start pen erase',
      'start pen erase',
    ]);
  });

  it('writes with the eraser end and the barrel button when the gesture is off', () => {
    const { controller, take } = setup({ barrelErase: false });
    controller.batch(batch('eraser', 'down', 1, [{ x: 0, y: 0, time: 0 }]));
    controller.batch(batch('eraser', 'up', 1, [{ x: 0, y: 0, time: 8 }]));
    controller.batch(pen('down', 0, 0, 40, { buttons: Buttons.barrel }));
    expect(take().filter((l) => l.startsWith('start'))).toEqual([
      'start pen draw',
      'start pen draw',
    ]);
  });

  it('keeps the stroke when the system takes the pen contact away', () => {
    // Ink is never thrown away because the system interrupted (a broken grab, `pointercancel`,
    // a lost pointer capture): the stroke ends where the pen was and stays.
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('down', 0, 0, 0));
    controller.batch(pen('move', 5, 0, 4));
    controller.batch(pen('cancel', 0, 0, 8));
    expect(take()).toEqual(['start pen draw', 'move 1', 'end']);
    expect(controller.penDown).toBe(false);
    expect(controller.strokeActive).toBe(false);
    // The next contact writes again.
    controller.batch(pen('down', 0, 0, 100));
    controller.batch(pen('up', 0, 0, 110));
    expect(take()).toEqual(['start pen draw', 'end']);
  });

  it('a pen that goes down while its last contact never ended keeps that stroke', () => {
    // WebKitWebDriver's pen sends a `pointerdown` and never its `pointerup`.
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('down', 0, 0, 0));
    controller.batch(pen('move', 5, 0, 8));
    expect(take()).toEqual(['start pen draw', 'move 1']);
    controller.batch(pen('down', 40, 40, 500));
    expect(take()).toEqual(['end', 'start pen draw']);
    controller.batch(batch('pen', 'down', 2, [{ x: 80, y: 80, time: 900, pressure: 0.4 }]));
    expect(take()).toEqual(['end', 'start pen draw']);
    controller.batch(batch('pen', 'up', 2, [{ x: 80, y: 80, time: 910, pressure: 0.4 }]));
    expect(take()).toEqual(['end']);
    expect(controller.strokeActive).toBe(false);
  });

  it('a paused stroke is kept and leaves a pen without hover out of range', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('down', 100, 100, 0));
    controller.batch(pen('move', 105, 100, 8));
    // The window lost the focus and the lift never arrives.
    controller.pauseStroke();
    expect(take()).toEqual(['start pen draw', 'move 1', 'end']);
    expect(controller.penDown).toBe(false);
    expect(controller.strokeActive).toBe(false);
    // Fingers scroll again once the quiet time is over, also right next to where the pen was.
    expect(controller.touchBlocked(110, 100, 8 + PALM_QUIET_MS - 1)).toBe(true);
    expect(controller.touchBlocked(110, 100, 8 + PALM_QUIET_MS)).toBe(false);
    // The next contact writes; pausing with no stroke does nothing.
    controller.pauseStroke();
    controller.batch(pen('down', 0, 0, 2000));
    controller.batch(pen('up', 0, 0, 2010));
    expect(take()).toEqual(['start pen draw', 'end']);
  });

  it('a paused contact that is still alive writes on in a new stroke', () => {
    // A window that takes the focus for a moment must not swallow the rest of a word.
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('down', 100, 100, 0, { buttons: Buttons.barrel }));
    controller.batch(pen('move', 105, 100, 8));
    controller.pauseStroke();
    expect(take()).toEqual(['start pen erase', 'move 1', 'end']);
    controller.batch(pen('move', 110, 100, 16));
    expect(take()).toEqual(['start pen erase']);
    expect(controller.penDown).toBe(true);
    controller.batch(pen('move', 115, 100, 24));
    controller.batch(pen('up', 115, 100, 32));
    expect(take()).toEqual(['move 1', 'end']);
    expect(controller.penDown).toBe(false);

    // A lift right after the pause ends nothing twice, and later moves start nothing.
    controller.batch(pen('down', 100, 100, 100));
    controller.pauseStroke();
    controller.batch(pen('up', 100, 100, 110));
    controller.batch(pen('move', 100, 100, 120));
    expect(take()).toEqual(['start pen draw', 'end']);
  });

  it('ends the stroke before a rotation and ignores the rest of the contact', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('down', 0, 0, 0));
    controller.batch(pen('move', 5, 0, 8));
    controller.endStroke();
    expect(take()).toEqual(['start pen draw', 'move 1', 'end']);
    controller.batch(pen('move', 50, 0, 16));
    controller.batch(pen('up', 50, 0, 24));
    expect(take()).toEqual([]);
    // The next contact writes again.
    controller.batch(pen('down', 0, 0, 100));
    expect(take()).toEqual(['start pen draw']);
  });
});

describe('fingers without a pen', () => {
  it('one finger writes', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 5, 100, 100, 0));
    controller.batch(touch('move', 5, 120, 100, 16));
    controller.batch(touch('up', 5, 120, 100, 32));
    expect(take()).toEqual(['start touch draw', 'move 1', 'end']);
  });

  it('a finger stroke the system takes away is dropped', () => {
    // The system's own palm rejection and its gestures arrive as a cancelled touch.
    const { controller, take } = setup();
    controller.batch(touch('down', 1, 100, 100, 0));
    controller.batch(touch('move', 1, 120, 100, 30));
    controller.batch(touch('cancel', 1, 120, 100, 40));
    expect(take()).toEqual(['start touch draw', 'move 1', 'cancel']);
  });

  it('a finger that was writing gives way to the pen, and its stroke is dropped', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 1, 100, 100, 0));
    controller.batch(touch('move', 1, 120, 100, 30));
    controller.batch(batch('pen', 'down', 9, [{ x: 400, y: 400, time: 40, pressure: 0.4 }]));
    expect(take()).toEqual(['start touch draw', 'move 1', 'cancel', 'start pen draw']);
  });

  it('a paused finger stroke is kept and the rest of that touch does nothing', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 1, 100, 100, 0));
    controller.batch(touch('move', 1, 120, 100, 30));
    controller.pauseStroke();
    controller.batch(touch('move', 1, 180, 100, 400));
    controller.batch(touch('up', 1, 180, 100, 410));
    expect(take()).toEqual(['start touch draw', 'move 1', 'end']);
  });

  it('a second finger turns writing into scrolling', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 5, 100, 100, 0));
    controller.batch(touch('down', 6, 200, 100, 30));
    expect(take()).toEqual(['start touch draw', 'cancel']);
    controller.batch(touch('move', 5, 100, 140, 60));
    controller.batch(touch('move', 6, 200, 140, 60));
    controller.batch(touch('move', 5, 100, 160, 80));
    controller.batch(touch('move', 6, 200, 160, 80));
    // Both fingers moved 60 px down. The fingers report one after the other; a step is taken
    // when both have, so the scroll never zooms. The first step only sets the reference.
    expect(take()).toEqual(['pan 0 20']);
  });

  it('two fingers pinch to zoom', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(touch('down', 5, 100, 100, 0));
    controller.batch(touch('down', 6, 200, 100, 10));
    // One finger rests, the other moves away: 100 px apart, then 120, 180 and 240.
    controller.batch(touch('move', 6, 220, 100, 30));
    controller.batch(touch('move', 6, 220, 100, 35));
    controller.batch(touch('move', 6, 280, 100, 50));
    expect(take().filter((a) => a.startsWith('zoom'))).toEqual([]);
    controller.batch(touch('move', 6, 340, 100, 70));
    expect(take()).toContain('zoom 1.3333');
  });
});

describe('palm rejection (plan, "Handfläche")', () => {
  it('after the first pen contact fingers never draw; they scroll', () => {
    const { controller, take } = setup();
    controller.batch(pen('down', 100, 100, 0));
    controller.batch(pen('up', 100, 100, 10));
    controller.batch(pen('leave', 100, 100, 20));
    take();
    expect(controller.config.penSeen).toBe(true);
    // Long after the pen left: one finger pans.
    controller.batch(touch('down', 5, 300, 300, 5000));
    controller.batch(touch('move', 5, 300, 350, 5020));
    controller.batch(touch('move', 5, 300, 380, 5040));
    controller.batch(touch('up', 5, 300, 380, 5060));
    expect(take()).toEqual(['pan 0 30']);
  });

  it('finger mode lets a finger write again', () => {
    const { controller, take } = setup({ penSeen: true, fingerMode: 'on' });
    controller.batch(touch('down', 5, 300, 300, 0));
    expect(take()).toEqual(['start touch draw']);
  });

  it('drops a touch where the writing hand rests while the pen hovers', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('hover', 400, 400, 0));
    // The palm, below and right of the tip.
    controller.batch(touch('down', 5, 460, 470, 100));
    controller.batch(touch('move', 5, 460, 520, 120));
    controller.batch(touch('up', 5, 460, 520, 140));
    expect(take()).toEqual([]);
  });

  it('drops touches until 500 ms after the pen left, then takes them again', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('hover', 400, 400, 0));
    controller.batch(pen('leave', 400, 400, 1000));
    expect(controller.touchBlocked(460, 470, 1000 + PALM_QUIET_MS - 1)).toBe(true);
    controller.batch(touch('down', 5, 460, 470, 1000 + PALM_QUIET_MS - 1));
    controller.batch(touch('move', 5, 460, 520, 1700));
    // A touch that was dropped stays dropped, also after the 500 ms.
    controller.batch(touch('move', 5, 460, 560, 2000));
    controller.batch(touch('up', 5, 460, 560, 2020));
    expect(take()).toEqual([]);
    expect(controller.touchBlocked(460, 470, 1000 + PALM_QUIET_MS)).toBe(false);
    controller.batch(touch('down', 6, 460, 470, 2100));
    controller.batch(touch('move', 6, 460, 520, 2120));
    controller.batch(touch('move', 6, 460, 540, 2140));
    expect(take()).toEqual(['pan 0 20']);
  });

  it('lets the free hand through while the pen writes when it is more than 60 mm away', () => {
    const { controller } = setup({ penSeen: true });
    controller.batch(pen('down', 600, 400, 0));
    controller.batch(pen('up', 600, 400, 5));
    // Left of the tip is the free hand of a right-hander.
    expect(controller.touchBlocked(600 - FREE_HAND_PX - 5, 400, 10)).toBe(false);
    // Just inside 60 mm: dropped.
    expect(controller.touchBlocked(600 - FREE_HAND_PX + 5, 400, 10)).toBe(true);
    // As far away on the side of the writing hand: the forearm, dropped.
    expect(controller.touchBlocked(600 + FREE_HAND_PX + 5, 400, 10)).toBe(true);
  });

  it('takes fingers beside and above a hovering pen', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('hover', 600, 400, 0));
    // The free hand, a little further left than the writing hand reaches: scrolls.
    const beside = 600 - PALM_BESIDE_PX - 5;
    expect(controller.touchBlocked(beside, 400, 10)).toBe(false);
    controller.batch(touch('down', 5, beside, 400, 10));
    controller.batch(touch('move', 5, beside, 450, 30));
    controller.batch(touch('move', 5, beside, 470, 50));
    expect(take()).toEqual(['pan 0 20']);
    // The toolbar above the pen, on either side.
    expect(controller.touchBlocked(700, 400 - PALM_ABOVE_PX - 5, 60)).toBe(false);
    // The hand itself: beside and below the tip.
    expect(controller.touchBlocked(600 - PALM_BESIDE_PX + 5, 400, 60)).toBe(true);
    expect(controller.touchBlocked(700, 600, 60)).toBe(true);
  });

  it('the free hand is on the right for left-handers', () => {
    const { controller } = setup({ penSeen: true, handedness: 'left' });
    controller.batch(pen('hover', 600, 400, 0));
    expect(controller.touchBlocked(600 + PALM_BESIDE_PX + 5, 400, 10)).toBe(false);
    expect(controller.touchBlocked(600 - PALM_BESIDE_PX - 5, 400, 10)).toBe(true);
    // Their hand may lie above the line.
    expect(controller.touchBlocked(580, 200, 10)).toBe(true);
  });

  /** Two fingers from (a, b) apart to (c, d) apart in ten steps, right below the pen. */
  function pinch(log: ReturnType<typeof setup>, from: number, to: number, t0: number, dy = 0) {
    const { controller } = log;
    const at = (i: number) => (from + ((to - from) * i) / 10) / 2;
    controller.batch(touch('down', 5, 650 - at(0), 500, t0));
    controller.batch(touch('down', 6, 650 + at(0), 500, t0 + 4));
    for (let i = 1; i <= 10; i++) {
      const y = 500 + (dy * i) / 10;
      controller.batch(touch('move', 5, 650 - at(i), y, t0 + i * 16));
      controller.batch(touch('move', 6, 650 + at(i), y, t0 + i * 16 + 4));
    }
    controller.batch(touch('up', 5, 650 - at(10), 500 + dy, t0 + 180));
    controller.batch(touch('up', 6, 650 + at(10), 500 + dy, t0 + 184));
  }

  it('two fingers next to a hovering pen zoom', () => {
    const s = setup({ penSeen: true });
    s.controller.batch(pen('hover', 600, 400, 0));
    pinch(s, 100, 300, 1000);
    const zooms = s.take().filter((l) => l.startsWith('zoom'));
    expect(zooms.length).toBeGreaterThan(4);
    pinch(s, 300, 100, 2000);
    expect(s.take().filter((l) => l.startsWith('zoom')).length).toBeGreaterThan(4);
  });

  it('a hand that settles or slides next to a hovering pen moves nothing', () => {
    const s = setup({ penSeen: true });
    s.controller.batch(pen('hover', 600, 400, 0));
    pinch(s, 150, 150 + PINCH_NEAR_PX - 4, 1000, 60);
    pinch(s, 150, 150, 2000, -120);
    // Three contacts are a hand, whatever they do.
    s.controller.batch(touch('down', 7, 700, 620, 2990));
    pinch(s, 100, 300, 3000);
    expect(s.take()).toEqual([]);
  });

  it('a hand that lay there while the pen wrote never zooms', () => {
    const s = setup({ penSeen: true });
    s.controller.batch(pen('hover', 600, 400, 0));
    s.controller.batch(touch('down', 5, 640, 480, 10));
    s.controller.batch(touch('down', 6, 700, 520, 20));
    s.controller.batch(pen('down', 600, 400, 30));
    s.controller.batch(pen('up', 610, 400, 60));
    s.controller.batch(pen('hover', 612, 400, 2000));
    s.take();
    for (let i = 1; i <= 20; i++) {
      s.controller.batch(touch('move', 6, 700 + i * 10, 520, 2000 + i * 16));
      s.controller.batch(touch('move', 5, 640, 480, 2004 + i * 16));
    }
    // Neither do contacts that land right after a stroke.
    s.controller.batch(touch('up', 5, 640, 480, 2400));
    s.controller.batch(touch('up', 6, 900, 520, 2401));
    s.controller.batch(pen('down', 600, 400, 2500));
    s.controller.batch(pen('up', 610, 400, 2550));
    s.take();
    pinch(s, 100, 300, 2600);
    expect(s.take()).toEqual([]);
  });

  it('a pen that comes near lets two fingers finish, one that touches ends it', () => {
    const { controller, take } = setup({ penSeen: true });
    const both = (i: number, t: number) => {
      controller.batch(touch('move', 5, 640 - i * 10, 500, t));
      controller.batch(touch('move', 6, 700 + i * 10, 500, t + 4));
    };
    controller.batch(touch('down', 5, 640, 500, 0));
    controller.batch(touch('down', 6, 700, 500, 4));
    for (let i = 1; i <= 5; i++) both(i, i * 16);
    expect(take().some((l) => l.startsWith('zoom'))).toBe(true);
    controller.batch(pen('hover', 600, 400, 90));
    for (let i = 6; i <= 9; i++) both(i, i * 16);
    expect(take().some((l) => l.startsWith('zoom'))).toBe(true);
    controller.batch(pen('down', 600, 400, 160));
    take();
    for (let i = 10; i <= 14; i++) both(i, i * 16);
    expect(take()).toEqual([]);
  });

  it('a short press on a button counts next to a hovering pen, a resting hand does not', () => {
    const { controller } = setup({ penSeen: true });
    const got: string[] = [];
    const listeners = new Map<string, (e: Event) => void>();
    const root = {
      addEventListener: (type: string, f: (e: Event) => void) => listeners.set(type, f),
      removeEventListener: () => {},
    } as unknown as HTMLElement;
    guardTouches(root, controller);
    const send = (type: string, time: number) => {
      let stopped = false;
      listeners.get(type)?.({
        type,
        pointerType: 'touch',
        pointerId: 9,
        clientX: 650,
        clientY: 460,
        timeStamp: time,
        preventDefault: () => {},
        stopImmediatePropagation: () => (stopped = true),
      } as unknown as Event);
      if (!stopped) got.push(type);
    };
    const press = (from: number, to: number) => {
      send('pointerdown', from);
      send('pointerup', to);
      send('click', to);
    };
    controller.batch(pen('hover', 600, 400, 0));
    press(1000, 1120);
    expect(got.splice(0)).toEqual(['click']);
    press(2000, 2000 + PRESS_MS);
    expect(got.splice(0)).toEqual([]);
    // The pen wrote a moment ago, or while the finger lay there.
    controller.batch(pen('down', 600, 400, 3000));
    controller.batch(pen('up', 600, 400, 3100));
    press(3300, 3400);
    send('pointerdown', 4000);
    controller.batch(pen('down', 600, 400, 4100));
    controller.batch(pen('up', 600, 400, 4110));
    send('click', 4200);
    expect(got.splice(0)).toEqual([]);
  });

  it('WebKitGTK makes a click of a tap on a button, and none of a hand that rested on it', () => {
    const { controller } = setup({ penSeen: true });
    const listeners = new Map<string, (e: Event) => void>();
    const root = {
      addEventListener: (type: string, fn: (e: Event) => void) => listeners.set(type, fn),
      removeEventListener: () => {},
    } as unknown as HTMLElement;
    guardTouches(root, controller);
    const got: string[] = [];
    /** One event; whether the browser goes on with the touch it belongs to. */
    const send = (type: string, pointerType: string, time: number) => {
      let stopped = false;
      let cancelled = false;
      listeners.get(type)?.({
        type,
        pointerType,
        pointerId: pointerType === 'touch' ? 9 : 1,
        clientX: 650,
        clientY: 460,
        timeStamp: time,
        preventDefault: () => (cancelled = true),
        stopImmediatePropagation: () => (stopped = true),
      } as unknown as Event);
      if (!stopped) got.push(`${type} ${pointerType}`);
      return !cancelled;
    };
    /** The touch, and after its lift the mouse events the engine makes of it. */
    const press = (from: number, to: number) => {
      const down = send('pointerdown', 'touch', from);
      if (!send('pointerup', 'touch', to) || !down) return;
      for (const type of ['pointerdown', 'pointerup', 'click']) send(type, 'mouse', to + 2);
    };
    const click = ['pointerdown mouse', 'pointerup mouse', 'click mouse'];
    controller.batch(pen('hover', 600, 400, 0));
    press(1000, 1120);
    expect(got.splice(0)).toEqual(click);
    press(2000, 2000 + PRESS_MS);
    expect(got.splice(0)).toEqual([]);
    // A hand that rests and then slides: the mouse is pressed before the lift.
    send('pointerdown', 'touch', 4000);
    send('pointerdown', 'mouse', 5200);
    send('contextmenu', 'mouse', 5210);
    send('pointerup', 'touch', 5400);
    send('pointerup', 'mouse', 5402);
    send('click', 'mouse', 5403);
    expect(got.splice(0)).toEqual([]);
    // The pen wrote a moment ago.
    controller.batch(pen('down', 600, 400, 6000));
    controller.batch(pen('up', 600, 400, 6100));
    press(6300, 6400);
    expect(got.splice(0)).toEqual([]);
    // The mouse itself clicks.
    send('click', 'mouse', 7000);
    expect(got.splice(0)).toEqual(['click mouse']);
  });

  it('pen, mouse and keyboard work a panel on which the writing hand rests', () => {
    const { controller } = setup({ penSeen: true });
    const listeners = new Map<string, (e: Event) => void>();
    const root = {
      addEventListener: (type: string, fn: (e: Event) => void) => listeners.set(type, fn),
      removeEventListener: () => {},
    } as unknown as HTMLElement;
    guardTouches(root, controller);
    const passes = (type: string, pointerType: string, x: number, time: number) => {
      let stopped = false;
      listeners.get(type)?.({
        type,
        pointerType,
        pointerId: pointerType === 'touch' ? 9 : 1,
        clientX: x,
        clientY: 460,
        timeStamp: time,
        preventDefault: () => {},
        stopImmediatePropagation: () => (stopped = true),
      } as unknown as Event);
      return !stopped;
    };
    controller.batch(pen('hover', 600, 400, 0));
    expect(passes('pointerdown', 'touch', 650, 100)).toBe(false);
    controller.batch(pen('hover', 600, 400, 900));
    for (const time of [1000, 3000, 9000]) {
      for (const type of ['pointerdown', 'pointerup', 'click']) {
        expect(passes(type, 'pen', 600, time)).toBe(true);
        // WebKitGTK reports the pen as a mouse, where its tip is.
        expect(passes(type, 'mouse', 600, time)).toBe(true);
        // What it makes of the hand comes where the hand lies.
        expect(passes(type, 'mouse', 652, time)).toBe(false);
      }
      expect(passes('click', '', 650, time)).toBe(true);
    }
    // The hand slides and lifts elsewhere.
    expect(passes('pointerup', 'touch', 720, 9500)).toBe(false);
    expect(passes('click', 'mouse', 720, 9502)).toBe(false);
    expect(passes('click', 'mouse', 600, 9510)).toBe(true);
  });

  it('contacts over 35 px never count', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 5, 300, 300, 0, 36));
    controller.batch(touch('move', 5, 300, 350, 20, 36));
    controller.batch(touch('up', 5, 300, 350, 40, 36));
    expect(take()).toEqual([]);
    // 35 px is still a finger.
    controller.batch(touch('down', 6, 300, 300, 100, 35));
    expect(take()).toEqual(['start touch draw']);
    // A finger that flattens into a palm stops writing.
    controller.batch(touch('move', 6, 300, 320, 120, 50));
    controller.batch(touch('move', 6, 300, 340, 140, 20));
    expect(take()).toEqual(['cancel']);
  });

  it('a pen that comes into range turns the fingers on the screen into a palm', () => {
    const { controller, take } = setup({ fingerMode: 'on', penSeen: true });
    controller.batch(touch('down', 5, 420, 430, 0));
    controller.batch(touch('move', 5, 425, 430, 10));
    expect(take()).toEqual(['start touch draw', 'move 1']);
    controller.batch(pen('hover', 400, 400, 20));
    expect(take()).toEqual(['cancel']);
    controller.batch(touch('move', 5, 430, 430, 30));
    expect(take()).toEqual([]);
    // The pen writes.
    controller.batch(pen('down', 400, 400, 40));
    expect(take()).toEqual(['start pen draw']);
  });

  it('a pen without hover leaves range when it lifts', () => {
    const { controller } = setup({ penSeen: true });
    controller.batch(pen('down', 400, 400, 0));
    expect(controller.touchBlocked(420, 420, 5)).toBe(true);
    controller.batch(pen('up', 400, 400, 10));
    expect(controller.touchBlocked(420, 420, 10 + PALM_QUIET_MS - 1)).toBe(true);
    expect(controller.touchBlocked(420, 420, 10 + PALM_QUIET_MS)).toBe(false);
  });

  it('a pen with hover stays in range after it lifts, until it leaves', () => {
    const { controller } = setup({ penSeen: true });
    controller.batch(pen('hover', 400, 400, 0));
    controller.batch(pen('down', 400, 400, 5));
    controller.batch(pen('up', 400, 400, 10));
    expect(controller.touchBlocked(420, 420, 5000)).toBe(true);
    controller.batch(pen('leave', 400, 400, 6000));
    expect(controller.touchBlocked(420, 420, 6000 + PALM_QUIET_MS)).toBe(false);
  });

  it('fingers do not move the page while the pen writes', () => {
    const { controller, take } = setup({ penSeen: true });
    const far = 600 - FREE_HAND_PX - 50;
    controller.batch(pen('hover', 600, 400, 0));
    controller.batch(touch('down', 5, far, 400, 10));
    controller.batch(touch('move', 5, far, 450, 30));
    controller.batch(pen('down', 600, 400, 40));
    take();
    controller.batch(touch('move', 5, far, 500, 60));
    controller.batch(touch('move', 5, far, 550, 80));
    expect(take()).toEqual([]);
    // A touch that lands while the pen writes is dropped, wherever it is.
    controller.batch(touch('down', 6, far, 300, 90));
    controller.batch(pen('up', 600, 400, 100));
    take();
    controller.batch(touch('move', 6, far, 380, 120));
    expect(take()).toEqual([]);
  });
});

describe('taps', () => {
  it('two fingers undo, three redo', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(touch('down', 5, 100, 100, 0));
    controller.batch(touch('down', 6, 160, 100, 20));
    controller.batch(touch('up', 5, 102, 101, 120));
    controller.batch(touch('up', 6, 161, 100, 130));
    expect(take()).toEqual(['tap 2']);
    controller.batch(touch('down', 5, 100, 100, 1000));
    controller.batch(touch('down', 6, 160, 100, 1010));
    controller.batch(touch('down', 7, 220, 100, 1020));
    controller.batch(touch('up', 5, 100, 100, 1100));
    controller.batch(touch('up', 6, 160, 100, 1110));
    controller.batch(touch('up', 7, 220, 100, 1120));
    expect(take()).toEqual(['tap 3']);
  });

  it('a tap in finger mode cancels the dot the first finger began', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 5, 100, 100, 0));
    controller.batch(touch('down', 6, 160, 100, 20));
    controller.batch(touch('up', 5, 100, 100, 100));
    controller.batch(touch('up', 6, 160, 100, 110));
    expect(take()).toEqual(['start touch draw', 'cancel', 'tap 2']);
  });

  it('too slow, too far or switched off is no tap', () => {
    const slow = setup({ penSeen: true });
    slow.controller.batch(touch('down', 5, 100, 100, 0));
    slow.controller.batch(touch('down', 6, 160, 100, 20));
    slow.controller.batch(touch('up', 5, 100, 100, 250));
    slow.controller.batch(touch('up', 6, 160, 100, 260));
    expect(slow.take()).toEqual([]);

    const far = setup({ penSeen: true });
    far.controller.batch(touch('down', 5, 100, 100, 0));
    far.controller.batch(touch('down', 6, 160, 100, 20));
    far.controller.batch(touch('up', 5, 100, 100, 100));
    far.controller.batch(touch('up', 6, 160, 110, 110));
    expect(far.take().filter((a) => a.startsWith('tap'))).toEqual([]);

    const off = setup({ penSeen: true, twoFingerUndo: false });
    off.controller.batch(touch('down', 5, 100, 100, 0));
    off.controller.batch(touch('down', 6, 160, 100, 20));
    off.controller.batch(touch('up', 5, 100, 100, 100));
    off.controller.batch(touch('up', 6, 160, 100, 110));
    expect(off.take()).toEqual([]);
  });

  // Seen on R1 on 24 December 2026: a palm that settles without the pen near took steps back.
  it('a palm that settles in several contacts is no tap', () => {
    // One contact is too large to count, whether it lands first or last.
    for (const large of [0, 1, 2]) {
      const { controller, take } = setup({ penSeen: true });
      for (const i of [0, 1, 2]) {
        const size = i === large ? { width: 60, height: 48 } : { width: 14, height: 12 };
        const at = { x: 500 + 40 * i, y: 600, time: 10 * i, ...size };
        controller.batch(batch('touch', 'down', 5 + i, [at], { contactSize: true }));
      }
      for (const i of [0, 1, 2]) controller.batch(touch('up', 5 + i, 500 + 40 * i, 600, 120 + i));
      expect(take(), `contact ${large} is large`).toEqual([]);
    }
    // Contacts come and go: the third lands after the first has lifted.
    const { controller, take } = setup({ penSeen: true });
    controller.batch(touch('down', 5, 500, 600, 0));
    controller.batch(touch('down', 6, 540, 610, 30));
    controller.batch(touch('up', 5, 500, 600, 80));
    controller.batch(touch('down', 7, 570, 640, 100));
    controller.batch(touch('up', 6, 540, 610, 150));
    controller.batch(touch('up', 7, 570, 640, 200));
    expect(take()).toEqual([]);
    // The next group counts again.
    controller.batch(touch('down', 5, 100, 100, 1000));
    controller.batch(touch('down', 6, 160, 100, 1020));
    controller.batch(touch('up', 5, 100, 100, 1100));
    controller.batch(touch('up', 6, 160, 100, 1110));
    expect(take()).toEqual(['tap 2']);
  });

  it('a palm next to the pen is no tap', () => {
    const { controller, take } = setup({ penSeen: true });
    controller.batch(pen('hover', 400, 400, 0));
    controller.batch(touch('down', 5, 450, 450, 10));
    controller.batch(touch('down', 6, 470, 460, 20));
    controller.batch(touch('up', 5, 450, 450, 100));
    controller.batch(touch('up', 6, 470, 460, 110));
    expect(take()).toEqual([]);
  });
});

describe('mouse', () => {
  it('draws with the left button and erases with the right one', () => {
    const { controller, take } = setup();
    const mouse = (phase: SamplePhase, buttons: number, time: number) =>
      batch('mouse', phase, 1, [{ x: 10, y: 10, time }], { buttons });
    controller.batch(mouse('down', Buttons.contact, 0));
    controller.batch(mouse('move', Buttons.contact, 8));
    controller.batch(mouse('up', 0, 16));
    controller.batch(mouse('down', Buttons.barrel, 100));
    controller.batch(mouse('up', 0, 110));
    expect(take()).toEqual(['start mouse draw', 'move 1', 'end', 'start mouse erase', 'end']);
    // A mouse is no pen: fingers still write.
    expect(controller.config.penSeen).toBe(false);
  });

  it('a press ends a pen or mouse contact that never ended, keeps its stroke and writes', () => {
    const { controller, take } = setup({ penSeen: true });
    const mouse = (phase: SamplePhase, id: number, time: number) =>
      batch('mouse', phase, id, [{ x: 10, y: 10, time }]);
    controller.batch(batch('pen', 'down', 7, [{ x: 0, y: 0, time: 0, pressure: 0.4 }]));
    controller.batch(mouse('down', 1, 300));
    expect(take()).toEqual(['start pen draw', 'end', 'start mouse draw']);
    expect(controller.penDown).toBe(false);
    // What the pen still sends belongs to the contact that was ended.
    controller.batch(batch('pen', 'move', 7, [{ x: 5, y: 0, time: 310, pressure: 0.4 }]));
    controller.batch(batch('pen', 'up', 7, [{ x: 5, y: 0, time: 320, pressure: 0.4 }]));
    expect(take()).toEqual([]);
    // The same for a mouse whose release was lost.
    controller.batch(mouse('down', 2, 600));
    expect(take()).toEqual(['end', 'start mouse draw']);
    controller.batch(mouse('up', 2, 610));
    expect(take()).toEqual(['end']);
  });

  it('a paused mouse contact that is still alive writes on in a new stroke', () => {
    const { controller, take } = setup();
    const mouse = (phase: SamplePhase, time: number) =>
      batch('mouse', phase, 1, [{ x: 10 + time, y: 10, time }]);
    controller.batch(mouse('down', 0));
    controller.pauseStroke();
    controller.batch(mouse('move', 8));
    controller.batch(mouse('up', 16));
    expect(take()).toEqual(['start mouse draw', 'end', 'start mouse draw', 'end']);
  });

  it('keeps the stroke when the system takes the mouse contact away', () => {
    const { controller, take } = setup();
    controller.batch(batch('mouse', 'down', 1, [{ x: 10, y: 10, time: 0 }]));
    controller.batch(batch('mouse', 'cancel', 1, [{ x: 10, y: 10, time: 8 }]));
    expect(take()).toEqual(['start mouse draw', 'end']);
  });

  it('a pen that arrives right after a mouse press takes over: the press was its own', () => {
    // WebKitGTK reports the pen as a mouse, and the helper's first message may come after it.
    const { controller, take } = setup({ penSeen: true });
    controller.batch(batch('mouse', 'down', 1, [{ x: 10, y: 10, time: 1000 }]));
    controller.batch(batch('pen', 'down', 9, [{ x: 10, y: 10, time: 1004, pressure: 0.4 }]));
    expect(take()).toEqual(['start mouse draw', 'cancel', 'start pen draw']);
    controller.batch(batch('pen', 'up', 9, [{ x: 10, y: 10, time: 1020, pressure: 0.4 }]));
    expect(take()).toEqual(['end']);
    // A mouse contact that has been open for a while lost its release: its stroke stays.
    controller.batch(batch('mouse', 'down', 1, [{ x: 10, y: 10, time: 2000 }]));
    controller.batch(batch('pen', 'down', 9, [{ x: 10, y: 10, time: 2400, pressure: 0.4 }]));
    expect(take()).toEqual(['start mouse draw', 'end', 'start pen draw']);
  });

  it('a mouse press while a finger writes is ignored', () => {
    const { controller, take } = setup();
    controller.batch(touch('down', 1, 100, 100, 0));
    controller.batch(batch('mouse', 'down', 1, [{ x: 10, y: 10, time: 8 }]));
    expect(take()).toEqual(['start touch draw']);
  });
});
