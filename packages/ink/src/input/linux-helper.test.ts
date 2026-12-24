import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { InputCaps } from '@paigares/api';
import {
  ACTIVE_TAIL_MS,
  HELPER_POINTER_BASE,
  LATE_DOM_MS,
  MAX_DEGRADED,
  RESYNC_MS,
  COVER_MS,
  STALE_CONTACT_MS,
  STALE_MOVE_PX,
  SYNC_PINGS,
  WATCHDOG_MS,
  createClockSync,
  createLinuxHelperSource,
  decodeMessage,
  measureOffset,
  toBatch,
  type HelperStatus,
  type LinuxHelperOptions,
  type PenHelperBridge,
} from './linux-helper';
import { InputController } from './controller';
import {
  Buttons,
  packSamples,
  sampleAt,
  sampleCount,
  type InputSink,
  type InputSource,
  type SampleBatch,
} from './source';

/** The messages the Rust encoder writes (crates/plugin-pen-gtk, golden test). */
const golden = JSON.parse(
  readFileSync(
    new URL('../../../../crates/plugin-pen-gtk/fixtures/wire-v1.json', import.meta.url),
    'utf8',
  ),
) as unknown[];

describe('wire format', () => {
  it('decodes the golden messages of the Rust encoder', () => {
    const msgs = golden.map(decodeMessage);
    expect(msgs.every((m) => m !== undefined)).toBe(true);
    expect(msgs.map((m) => m?.phase)).toEqual([5, 0, 1, 2, 2, 3, 6, 5, 0, 6]);
    const move = msgs[3];
    expect(move).toMatchObject({ tool: 0, flags: 6, id: 1, t0: 5003, flush: 5004.25, n: 2 });
    expect(move?.samples).toEqual([101, 201, 32768, 9, -18, 0, 102, 202, 32768, 9, -18, 1]);
  });

  it('rejects other versions and malformed arrays', () => {
    expect(decodeMessage([2, 0, 0, 0, 1, 0, 0, 0])).toBeUndefined();
    expect(decodeMessage([1, 0, 0, 0, 1, 0, 0, 1, 1, 2])).toBeUndefined();
    expect(decodeMessage([1, 0, 0, 0, 1, 0, 0, Number.NaN])).toBeUndefined();
    expect(decodeMessage('[1]')).toBeUndefined();
    expect(decodeMessage({})).toBeUndefined();
  });

  it('maps the golden stroke to batches on the page clock', () => {
    const offset = 4000; // helper clock − performance.now()
    const batches = golden
      .map(decodeMessage)
      .map((m) => (m ? toBatch(m, offset, undefined, { x: 1, y: 2 }) : undefined));
    expect(batches[0]).toBeUndefined(); // proximity in has no batch
    const down = batches[2] as SampleBatch;
    expect(down).toMatchObject({
      pointerId: HELPER_POINTER_BASE + 1,
      kind: 'pen',
      phase: 'down',
      buttons: Buttons.contact,
      pressure: true,
      tilt: true,
      contactSize: false,
    });
    expect(sampleAt(down, 0)).toEqual({
      x: 100.25,
      y: 200.5,
      pressure: 32768 / 65535,
      tiltX: 9,
      tiltY: -18,
      time: 1002,
    });
    const move = batches[3] as SampleBatch;
    expect(sampleCount(move)).toBe(2);
    expect(sampleAt(move, 1).time).toBe(1004);
    // Barrel held: the flag becomes the barrel bit.
    expect((batches[4] as SampleBatch).buttons).toBe(Buttons.contact | Buttons.barrel);
    expect((batches[5] as SampleBatch).buttons).toBe(Buttons.barrel);
    expect((batches[5] as SampleBatch).phase).toBe('up');
    // Leave carries the last position and its own time.
    const leave = batches[6] as SampleBatch;
    expect(leave.phase).toBe('leave');
    expect(sampleAt(leave, 0)).toEqual({ x: 1, y: 2, time: 1010 });
    // The eraser end: a new pointer without pressure.
    const eraser = batches[8] as SampleBatch;
    expect(eraser).toMatchObject({ kind: 'eraser', phase: 'hover', pressure: false });
    expect(eraser.pointerId).toBe(HELPER_POINTER_BASE + 2);
    expect(sampleAt(eraser, 0).pressure).toBeUndefined();
  });

  it('maps through the visual viewport', () => {
    const msg = decodeMessage([1, 1, 1, 2, 3, 10, 10, 1, 200, 100, 65535, 0, 0, 0]);
    if (!msg) throw new Error('decodes');
    const b = toBatch(msg, 0, { offsetLeft: 30, offsetTop: 40, scale: 2 }) as SampleBatch;
    expect(sampleAt(b, 0)).toMatchObject({ x: 130, y: 90, pressure: 1 });
    expect(b.buttons).toBe(Buttons.eraser);
  });

  it('keeps sub-ms times after a day of uptime', () => {
    const day = 86_400_000;
    const msg = decodeMessage([1, 2, 0, 2, 1, day + 0.125, day, 1, 0, 0, 1, 0, 0, 0.5]);
    if (!msg) throw new Error('decodes');
    const b = toBatch(msg, 0.0625, undefined) as SampleBatch;
    expect(sampleAt(b, 0).time).toBe(day + 0.125 + 0.5 - 0.0625);
  });
});

describe('clock offset', () => {
  it('uses the ping with the shortest round trip', async () => {
    // Page clock advances by the round trips 5, 1, 3 ms; the helper answers mid-way + 1000.
    const rtts = [5, 1, 3];
    let t = 0;
    let i = 0;
    const now = () => t;
    const ping = () => {
      const rtt = rtts[i++] as number;
      const mono = t + 1000 + (i === 2 ? 0.25 : 0); // the short ping is exact-ish
      t += rtt;
      return Promise.resolve(mono);
    };
    const offset = await measureOffset(ping, now, 3);
    // Second ping: t0 = 5, t1 = 6, mono = 5 + 1000.25 → offset = 1005.25 − 5.5.
    expect(offset).toBe(999.75);
  });
});

// ----- the source -----

class FakeMouseEvent extends Event {
  readonly button: number;
  constructor(type: string, button = 0) {
    super(type, { bubbles: true, cancelable: true });
    this.button = button;
  }
}

/** A DOM source whose sink the test drives directly. */
type FakeDom = InputSource & { sink: InputSink | undefined; caps: InputCaps };

function fakeDom(): FakeDom {
  const dom: FakeDom = {
    sink: undefined,
    kind: 'pointer',
    caps: { pen: false, pressure: false, tilt: false, eraser: false, barrel: false, touch: false },
    attach(_target, sink) {
      dom.sink = sink;
      return () => (dom.sink = undefined);
    },
  };
  return dom;
}

function domBatch(
  phase: SampleBatch['phase'],
  kind: SampleBatch['kind'] = 'mouse',
  pointerId = 1,
  at: { x: number; y: number; time: number } = { x: 5, y: 6, time: 0 },
): SampleBatch {
  return {
    pointerId,
    kind,
    phase,
    buttons: phase === 'down' || phase === 'move' ? 1 : 0,
    pressure: false,
    tilt: false,
    contactSize: false,
    samples: packSamples([at]),
  };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

function setup(
  opts: Partial<LinuxHelperOptions> & {
    status?: Partial<HelperStatus>;
    at?: number;
    /**
     * What lies under a point of the window: `true` for the target (the canvas). Default: no
     * hit test at all.
     */
    hit?: (x: number, y: number) => boolean;
    /** The pen is in range already: the plugin says so while it handles `subscribe`. */
    near?: boolean;
  } = {},
) {
  let t = opts.at ?? 100;
  const timers: { at: number; fn: () => void; id: number }[] = [];
  let nextId = 0;
  const clock = {
    now: () => t,
    setTimeout: (fn: () => void, ms: number) => {
      const id = ++nextId;
      timers.push({ at: t + ms, fn, id });
      return id;
    },
    clearTimeout: (id: unknown) => {
      const i = timers.findIndex((x) => x.id === id);
      if (i >= 0) timers.splice(i, 1);
    },
  };
  const advance = (ms: number) => {
    t += ms;
    for (const timer of timers.filter((x) => x.at <= t)) {
      timers.splice(timers.indexOf(timer), 1);
      timer.fn();
    }
  };
  const calls: string[] = [];
  let onMessage: ((m: unknown) => void) | undefined;
  let status: HelperStatus = {
    backend: 'wayland',
    tabletSeat: true,
    enabled: true,
    forcedOff: false,
    ...opts.status,
  };
  const bridge: PenHelperBridge = {
    invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
      const name = cmd.replace('plugin:paigares-pen|', '');
      calls.push(name === 'set_enabled' ? `${name}(${String(args?.enabled)})` : name);
      if (name === 'now') return Promise.resolve((t + 4000) as T);
      if (name === 'status') return Promise.resolve(status as T);
      if (name === 'set_enabled') {
        status = { ...status, enabled: args?.enabled === true && !status.forcedOff };
        return Promise.resolve(status as T);
      }
      // The message is evaluated before the answer to `subscribe` is.
      if (name === 'subscribe' && opts.near) onMessage?.([1, 5, 0, 0, 1, t + 4000, t + 4000, 0]);
      return Promise.resolve(undefined as T);
    },
    channel(fn) {
      onMessage = fn;
      return { id: 'channel' };
    },
  };
  const dom = fakeDom();
  const source = createLinuxHelperSource({ bridge, dom, clock, ...opts });
  const view = new EventTarget();
  const doc = Object.assign(new EventTarget(), { defaultView: view, visibilityState: 'visible' });
  const target = Object.assign(new EventTarget(), { ownerDocument: doc });
  const { hit } = opts;
  if (hit) {
    // Another element (a bar, a popover) is on top wherever the target is not hit.
    const other = new EventTarget();
    Object.assign(doc, {
      elementFromPoint: (x: number, y: number) => (hit(x, y) ? target : other),
    });
    Object.assign(target, { contains: (node: unknown) => node === target });
  }
  const batches: SampleBatch[] = [];
  const caps: InputCaps[] = [];
  const lifts: number[] = [];
  const detach = source.attach(target as unknown as HTMLElement, {
    batch: (b) => batches.push(b),
    caps: (c) => caps.push(c),
    scrollEnd: (time) => lifts.push(time),
  });
  /** A helper message at helper time `at` (page time = at − 4000). */
  const send = (phase: number, flags = 6, n = 1, tool = 0, at = t + 4000, x = 10, y = 20) => {
    const samples = n === 1 ? [x, y, 65535, 0, 0, 0] : [];
    onMessage?.([1, phase, tool, flags, 1, at, at, n, ...samples]);
  };
  /** A helper message with one sample at (x, y), taken `ago` ms before now. */
  const pen = (phase: number, x = 10, y = 20, ago = 0) => {
    const at = t + 4000 - ago;
    onMessage?.([1, phase, 0, 6, 1, at, t + 4000, 1, x, y, 65535, 0, 0, 0]);
  };
  /** A batch of the pen's emulated mouse at (x, y), sampled now. */
  const mouse = (phase: SampleBatch['phase'], x = 5, y = 6) =>
    dom.sink?.batch(domBatch(phase, 'mouse', 1, { x, y, time: t }));
  const fire = (type: string, button = 0) => {
    const e = new FakeMouseEvent(type, button);
    view.dispatchEvent(e);
    return e;
  };
  return {
    source,
    dom,
    pen,
    mouse,
    /** What reached the engine, as `kind phase` lines. */
    seen: () => batches.map((b) => `${b.kind} ${b.phase}`),
    /** The page became visible again (it was hidden: the clocks may have drifted apart). */
    visible: () => doc.dispatchEvent(new Event('visibilitychange')),
    batches,
    caps,
    /** When fingers lifted from the touchpad, on the page clock. */
    lifts,
    calls,
    send,
    raw: (message: number[]) => onMessage?.(message),
    fire,
    advance,
    detach,
    timers,
    now: () => t,
    hasChannel: () => onMessage !== undefined,
  };
}

describe('linux helper source', () => {
  it('subscribes after status, switching on and a clock sync', async () => {
    const s = setup();
    await tick();
    expect(s.calls).toEqual([
      'status',
      'set_enabled(true)',
      ...Array<string>(8).fill('now'),
      'subscribe',
    ]);
    expect(s.source.state()).toMatchObject({ subscribed: true, verified: false });
    s.send(5, 0, 0);
    s.send(0);
    expect(s.batches.map((b) => b.phase)).toEqual(['hover']);
    // The fake helper clock is page time + 4000, and the round trips are 0.
    expect(sampleAt(s.batches[0] as SampleBatch, 0)).toMatchObject({ x: 10, y: 20, time: 100 });
    expect(s.source.state()).toMatchObject({ verified: true, active: true });
    expect(s.source.caps).toMatchObject({ pen: true, pressure: true, tilt: true });
    expect(s.caps.length).toBeGreaterThan(0);
    expect(s.source.latency()).toMatchObject({ count: 2, p95: 0 });
  });

  it('passes DOM input through while no helper samples arrive', async () => {
    const s = setup();
    await tick();
    s.dom.sink?.batch(domBatch('down'));
    s.dom.sink?.batch(domBatch('up'));
    s.dom.sink?.batch(domBatch('down', 'touch', 7));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual([
      'mouse down',
      'mouse up',
      'touch down',
    ]);
  });

  it('falls back to Pointer Events when the plugin is missing', async () => {
    const s = setup({
      bridge: {
        invoke: () => Promise.reject(new Error('not in the app')),
        channel: () => ({}),
      },
    });
    await tick();
    expect(s.source.state().subscribed).toBe(false);
    s.dom.sink?.batch(domBatch('down', 'pen'));
    expect(s.batches).toHaveLength(1);
  });

  it('drops the emulated mouse while the helper draws', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(1);
    s.dom.sink?.batch(domBatch('down'));
    s.dom.sink?.batch(domBatch('move'));
    s.send(2);
    s.dom.sink?.batch(domBatch('up'));
    s.send(3);
    s.dom.sink?.batch(domBatch('down', 'touch', 9));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual([
      'pen down',
      'pen move',
      'pen up',
      'touch down',
    ]);
    expect(s.timers).toHaveLength(0);
  });

  it('suppresses the context menu, the middle button and back/forward only while active', async () => {
    const s = setup();
    await tick();
    expect(s.fire('contextmenu').defaultPrevented).toBe(false);
    s.send(5, 0, 0);
    expect(s.fire('contextmenu').defaultPrevented).toBe(true);
    expect(s.fire('auxclick', 1).defaultPrevented).toBe(true);
    expect(s.fire('mousedown', 1).defaultPrevented).toBe(true);
    expect(s.fire('pointerdown', 1).defaultPrevented).toBe(true);
    expect(s.fire('mouseup', 3).defaultPrevented).toBe(true);
    expect(s.fire('mouseup', 4).defaultPrevented).toBe(true);
    expect(s.fire('mousedown', 0).defaultPrevented).toBe(false);
    s.send(6, 0, 0);
    s.advance(ACTIVE_TAIL_MS - 1);
    expect(s.fire('contextmenu').defaultPrevented).toBe(true);
    s.advance(2);
    expect(s.fire('contextmenu').defaultPrevented).toBe(false);
  });

  it('a contact the helper missed is drawn from the DOM with the helper pressure', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(0); // hover with pressure 1 (the fake sends 65535)
    s.dom.sink?.batch(domBatch('down'));
    s.dom.sink?.batch(domBatch('move'));
    expect(s.batches.map((b) => b.phase)).toEqual(['hover']);
    s.advance(WATCHDOG_MS);
    s.dom.sink?.batch(domBatch('up'));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual([
      'pen hover',
      'mouse down',
      'mouse move',
      'mouse up',
    ]);
    expect(s.batches[1]?.pressure).toBe(true);
    expect(s.source.state().degraded).toBe(1);
  });

  it('a late helper down cancels the watchdog', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.dom.sink?.batch(domBatch('down'));
    s.advance(WATCHDOG_MS - 10);
    s.send(1);
    s.advance(20);
    s.dom.sink?.batch(domBatch('up'));
    s.send(3);
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen down', 'pen up']);
    expect(s.source.state().degraded).toBe(0);
  });

  it('a tap the helper finished before its DOM contact arrived is drawn once', async () => {
    // A busy page: both helper messages of a short tap are evaluated before WebKit delivers
    // the emulated mouse of the same tap.
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(1);
    s.send(3);
    s.dom.sink?.batch(domBatch('down'));
    s.dom.sink?.batch(domBatch('move'));
    s.dom.sink?.batch(domBatch('up'));
    s.advance(WATCHDOG_MS);
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen down', 'pen up']);
    expect(s.source.state().degraded).toBe(0);
    expect(s.timers).toHaveLength(0);
  });

  it('a finished helper contact takes one late DOM contact, and only for a moment', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(1);
    s.send(3);
    s.dom.sink?.batch(domBatch('down', 'mouse', 1));
    s.dom.sink?.batch(domBatch('up', 'mouse', 1));
    // A second DOM contact has no helper contact left to belong to: the watchdog draws it.
    s.dom.sink?.batch(domBatch('down', 'mouse', 2));
    s.advance(WATCHDOG_MS);
    s.dom.sink?.batch(domBatch('up', 'mouse', 2));
    expect(s.batches.map((b) => `${b.kind} ${b.phase} ${b.pointerId}`).slice(2)).toEqual([
      'mouse down 2',
      'mouse up 2',
    ]);
    expect(s.source.state().degraded).toBe(1);

    // A helper contact whose DOM contact was matched while it was down takes no second one.
    s.send(1);
    s.dom.sink?.batch(domBatch('down', 'mouse', 3));
    s.send(3);
    s.dom.sink?.batch(domBatch('up', 'mouse', 3));
    s.dom.sink?.batch(domBatch('down', 'mouse', 4));
    s.advance(WATCHDOG_MS);
    expect(s.batches.at(-1)).toMatchObject({ kind: 'mouse', phase: 'down', pointerId: 4 });
    s.dom.sink?.batch(domBatch('up', 'mouse', 4));

    // Long after a helper contact ended, a DOM contact is one the helper missed.
    const other = setup();
    await tick();
    other.send(5, 0, 0);
    other.send(1);
    other.send(3);
    other.advance(LATE_DOM_MS + 1);
    other.dom.sink?.batch(domBatch('down'));
    other.advance(WATCHDOG_MS);
    expect(other.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual([
      'pen down',
      'pen up',
      'mouse down',
    ]);
  });

  it('a tap the helper finished before its DOM contact arrived is drawn once, also when the pen was near before the source subscribed', async () => {
    // The pen opened the lecture: the helper announced it before this source subscribed and
    // does not say so again. The source sees hover, down and up, and no proximity-in.
    const s = setup();
    await tick();
    s.send(0);
    s.send(1);
    s.send(3);
    s.dom.sink?.batch(domBatch('down'));
    s.dom.sink?.batch(domBatch('move'));
    s.dom.sink?.batch(domBatch('up'));
    s.advance(WATCHDOG_MS);
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual([
      'pen hover',
      'pen down',
      'pen up',
    ]);
    expect(s.source.state().degraded).toBe(0);
    expect(s.timers).toHaveLength(0);
  });

  it('hears of a pen that was in range before it subscribed', async () => {
    // The plugin answers a subscription with the pen's proximity at once. From then on the
    // pen's emulated mouse is no mouse: a contact whose DOM down comes first waits for the
    // helper's instead of being drawn twice.
    const s = setup({ near: true });
    await tick();
    expect(s.source.state()).toMatchObject({ subscribed: true, active: true });
    s.dom.sink?.batch(domBatch('down'));
    expect(s.batches).toEqual([]);
    s.send(1);
    s.send(3);
    s.dom.sink?.batch(domBatch('up'));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen down', 'pen up']);
    expect(s.source.state().degraded).toBe(0);
    expect(s.timers).toHaveLength(0);
  });

  it('a pen tap the DOM never gave to the target starts no contact', async () => {
    // The helper reports the pen over the whole WebView. The canvas lies below a 56 px bar; a
    // tap on a button of the bar goes to that button in the DOM and is no contact on the page.
    const s = setup({ hit: (_x, y) => y >= 56 });
    await tick();
    const at = s.now() + 4000;
    s.send(5, 0, 0);
    s.send(0, 6, 1, 0, at, 600, 20);
    s.send(1, 6, 1, 0, at, 600, 20);
    s.send(2, 6, 1, 0, at, 600, 70);
    s.send(3, 6, 1, 0, at, 600, 70);
    // The hover still reaches the sink: palm rejection needs the pen over the bars too.
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen hover']);

    // Switching the helper off in the middle of such a contact has no stroke to end: no
    // `cancel`. The pen the hover reported is taken out of range, as at every stop.
    s.send(1, 6, 1, 0, at, 600, 20);
    s.source.setMode('off');
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen hover', 'pen leave']);
    s.source.setMode('auto');
    await tick();

    // The next contact on the canvas is drawn, also when it leaves the canvas on its way.
    s.send(1, 6, 1, 0, at, 600, 300);
    s.send(2, 6, 1, 0, at, 600, 20);
    s.send(3, 6, 1, 0, at, 600, 20);
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`).slice(2)).toEqual([
      'pen down',
      'pen move',
      'pen up',
    ]);
    expect(s.source.state().degraded).toBe(0);
    expect(s.timers).toHaveLength(0);
  });

  it('a contact the DOM gave to the target is drawn, whatever the hit test says', async () => {
    // The page's own hit test decides: a DOM contact that reached the target is on it.
    const s = setup({ hit: () => false });
    await tick();
    s.send(5, 0, 0);
    // The DOM contact came first: the helper draws it.
    s.dom.sink?.batch(domBatch('down', 'mouse', 1));
    s.send(1);
    s.send(3);
    s.dom.sink?.batch(domBatch('up', 'mouse', 1));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen down', 'pen up']);

    // The helper's down came first and was taken for a contact beside the target: the DOM
    // contact is drawn in its place, with the helper's pressure.
    s.advance(LATE_DOM_MS + 1);
    s.send(1);
    s.dom.sink?.batch(domBatch('down', 'mouse', 2));
    s.send(2);
    s.dom.sink?.batch(domBatch('move', 'mouse', 2));
    s.send(3);
    s.dom.sink?.batch(domBatch('up', 'mouse', 2));
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`).slice(2)).toEqual([
      'mouse down',
      'mouse move',
      'mouse up',
    ]);
    expect(s.batches[2]?.pressure).toBe(true);
    expect(s.source.state().degraded).toBe(0);
    expect(s.timers).toHaveLength(0);
  });

  it('a finger scrolls after the pen left, and not while the helper still reports it', async () => {
    // Palm rejection listens to the helper alone for the pen's range: only its proximity-out
    // lets a finger scroll again where the pen wrote (crates/plugin-pen-gtk sends it when GDK
    // hands the toplevel the pen's proximity-out).
    const drag = (leave: boolean) => {
      const s = setup();
      const pans: number[] = [];
      const c = new InputController(
        {
          fingerMode: 'auto',
          penSeen: true,
          handedness: 'right',
          twoFingerUndo: true,
          barrelErase: true,
        },
        {
          strokeStart() {},
          strokeMove() {},
          strokeEnd() {},
          strokeCancel() {},
          pan: (_dx, dy) => pans.push(dy),
          zoom() {},
          tap() {},
          penSeen() {},
        },
      );
      return tick().then(() => {
        s.send(5, 0, 0);
        s.send(0);
        s.send(1);
        s.send(3);
        s.send(0);
        if (leave) s.send(6, 0, 0);
        for (const b of s.batches) c.batch(b);
        const touch = (phase: SampleBatch['phase'], y: number, time: number): SampleBatch => ({
          ...domBatch(phase, 'touch', 7),
          buttons: 0,
          samples: packSamples([{ x: 60, y, time }]),
        });
        // Ten seconds later a finger drags 100 px right where the pen wrote.
        const t0 = s.now() + 10_000;
        c.batch(touch('down', 300, t0));
        c.batch(touch('move', 250, t0 + 300));
        c.batch(touch('move', 200, t0 + 400));
        c.batch(touch('up', 200, t0 + 500));
        return pans.length;
      });
    };
    expect(await drag(true)).toBeGreaterThan(0);
    expect(await drag(false)).toBe(0);
  });

  it('tells the engine when fingers lift from the touchpad, and learns no pen from it', async () => {
    const s = setup();
    await tick();
    s.raw([1, 7, 0, 0, 0, s.now() + 4000 - 3, s.now() + 4000, 0]);
    expect(s.lifts).toEqual([s.now() - 3]);
    expect(s.batches).toHaveLength(0);
    expect(s.source.caps.pen).toBe(false);
  });

  it(`turns the helper off after ${MAX_DEGRADED} missed contacts`, async () => {
    let told = 0;
    const s = setup({ onDegraded: () => told++ });
    await tick();
    for (let i = 0; i < MAX_DEGRADED; i++) {
      s.send(5, 0, 0);
      s.dom.sink?.batch(domBatch('down', 'mouse', 10 + i));
      s.advance(WATCHDOG_MS);
      s.dom.sink?.batch(domBatch('up', 'mouse', 10 + i));
    }
    expect(told).toBe(1);
    expect(s.source.state().subscribed).toBe(false);
    expect(s.calls.at(-1)).toBe('unsubscribe');
    // From now on the DOM draws, and helper messages are ignored.
    s.send(0);
    s.dom.sink?.batch(domBatch('down', 'mouse', 20));
    expect(s.batches.at(-1)?.pointerId).toBe(20);
  });

  it('the setting Aus unsubscribes, switches the helper off and ends a stroke', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(1);
    s.source.setMode('off');
    await tick();
    expect(s.batches.map((b) => b.phase)).toEqual(['down', 'cancel', 'leave']);
    expect(s.calls.slice(-2)).toEqual(['unsubscribe', 'set_enabled(false)']);
    expect(s.source.state()).toMatchObject({ mode: 'off', subscribed: false, active: false });
    s.dom.sink?.batch(domBatch('down'));
    expect(s.batches.at(-1)?.kind).toBe('mouse');
    s.source.setMode('auto');
    await tick();
    expect(s.source.state().subscribed).toBe(true);
  });

  it('starts switched off when the setting is Aus', async () => {
    const s = setup({ mode: 'off' });
    await tick();
    expect(s.calls).toEqual([]);
    expect(s.hasChannel()).toBe(false);
  });

  it('respects PAIGARES_PEN_GTK=0', async () => {
    const s = setup({ status: { forcedOff: true, enabled: false } });
    await tick();
    expect(s.calls).toEqual(['status']);
    expect(s.source.state().subscribed).toBe(false);
  });

  const pings = (calls: string[]) => calls.filter((c) => c === 'now').length;

  it('a source that mounts within 30 s of the last clock sync subscribes without pinging', async () => {
    // Every editor mounts a source of its own. The 8 pings before `subscribe` are 8 round
    // trips during which the pen is not the helper's yet.
    const sync = createClockSync();
    const first = setup({ sync });
    await tick();
    expect(pings(first.calls)).toBe(SYNC_PINGS);
    first.detach();

    // The next lecture opens 10 s later: the offset still holds.
    const second = setup({ sync, at: 100 + 10_000 });
    await tick();
    expect(second.calls).toEqual(['status', 'set_enabled(true)', 'subscribe']);
    expect(second.source.state().subscribed).toBe(true);
    // Its samples are on the page clock, by the offset the first source measured.
    second.send(5, 0, 0);
    second.send(0);
    expect(sampleAt(second.batches[0] as SampleBatch, 0).time).toBe(100 + 10_000);
    second.detach();

    // At exactly 30 s it still holds; after that the next mount measures again.
    const third = setup({ sync, at: 100 + RESYNC_MS });
    await tick();
    expect(pings(third.calls)).toBe(0);
    third.detach();
    const fourth = setup({ sync, at: 100 + RESYNC_MS + 1 });
    await tick();
    expect(pings(fourth.calls)).toBe(SYNC_PINGS);
    expect(fourth.calls.at(-1)).toBe('subscribe');
  });

  it('switching the helper on again soon after a sync does not ping either', async () => {
    const s = setup();
    await tick();
    s.source.setMode('off');
    await tick();
    s.calls.length = 0;
    s.advance(5_000);
    s.source.setMode('auto');
    await tick();
    expect(s.calls).toEqual(['status', 'set_enabled(true)', 'subscribe']);
  });

  it('a window that was hidden measures the clock again at the next mount', async () => {
    const sync = createClockSync();
    const first = setup({ sync });
    await tick();
    first.visible();
    first.detach();
    const second = setup({ sync, at: 100 + 1_000 });
    await tick();
    expect(pings(second.calls)).toBe(SYNC_PINGS);
  });

  it('a message cannot arrive before it was sent: a clock offset that is too small is raised', async () => {
    const sync = createClockSync();
    const s = setup({ sync });
    await tick();
    expect(sync.offset).toBe(4000);
    s.send(5, 0, 0);
    // The helper's clock is 200 ms further on than the pings said: by the old offset this
    // message was sent 200 ms from now.
    s.send(1, 6, 1, 0, s.now() + 4200);
    expect(sync.offset).toBe(4200);
    expect(sampleAt(s.batches[0] as SampleBatch, 0).time).toBe(s.now());
    // A message that was under way for a while changes nothing.
    s.advance(8);
    s.send(2, 6, 1, 0, s.now() + 4195);
    expect(sync.offset).toBe(4200);
    expect(sampleAt(s.batches[1] as SampleBatch, 0).time).toBe(s.now() - 5);
  });

  it('detach unsubscribes and removes the listeners', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.detach();
    expect(s.calls.at(-1)).toBe('unsubscribe');
    expect(s.dom.sink).toBeUndefined();
    expect(s.fire('contextmenu').defaultPrevented).toBe(false);
  });
});

// The helper can die, and its Channel can be held up. Nothing is decided while the mouse is
// down: a helper that is only late draws everything it sampled. A helper that still shows the
// contact when the emulated mouse has lifted, and stays silent while the mouse stays up, is
// gone.
describe('a helper that falls silent inside a contact', () => {
  /** The helper draws a contact along y = 20, its mouse is dropped; then it says no more. */
  async function silentContact(opts: Parameters<typeof setup>[0] = {}) {
    const s = setup(opts);
    await tick();
    s.send(5, 0, 0);
    s.pen(1, 10, 20);
    s.mouse('down', 10, 20);
    s.advance(8);
    s.pen(2, 18, 20);
    s.mouse('move', 18, 20);
    expect(s.seen()).toEqual(['pen down', 'pen move']);
    return s;
  }

  it('is switched off when its mouse lifts and it stays silent: its stroke is kept, the mouse draws the rest, and the pen writes on', async () => {
    let told = 0;
    const s = await silentContact({ onDegraded: () => told++ });
    // The helper dies here. The pen writes on and lifts.
    s.advance(8);
    s.mouse('move', 26, 20);
    s.advance(8);
    s.mouse('move', 34, 20);
    s.advance(8);
    s.mouse('up', 34, 20);
    expect(s.seen()).toEqual(['pen down', 'pen move']);
    expect(s.timers).toHaveLength(1);
    s.advance(STALE_CONTACT_MS);
    // `cancel` ends the helper's stroke where it was, and the engine keeps the stroke of a
    // cancelled pen contact. The pen is out of range for the engine, and the mouse's part
    // follows as a stroke of its own.
    expect(s.seen().slice(2)).toEqual([
      'pen cancel',
      'pen leave',
      'mouse down',
      'mouse move',
      'mouse up',
    ]);
    expect(sampleAt(s.batches[4] as SampleBatch, 0)).toMatchObject({ x: 26, y: 20 });
    expect(told).toBe(1);
    expect(s.source.state()).toMatchObject({ subscribed: false, active: false, degraded: 0 });
    expect(s.calls.at(-1)).toBe('unsubscribe');
    // From here the DOM draws at once.
    s.mouse('down', 60, 20);
    expect(s.seen().at(-1)).toBe('mouse down');
    expect(s.timers).toHaveLength(0);
  });

  it(`has ${STALE_CONTACT_MS} ms after its last word, and the watchdog time at least`, async () => {
    const soon = await silentContact();
    soon.advance(8);
    soon.mouse('move', 26, 20);
    soon.mouse('up', 26, 20);
    soon.advance(STALE_CONTACT_MS - 8 - 1);
    expect(soon.source.state().subscribed).toBe(true);
    soon.advance(1);
    expect(soon.source.state().subscribed).toBe(false);

    const late = await silentContact();
    late.advance(1000);
    late.mouse('move', 26, 20);
    late.mouse('up', 26, 20);
    late.advance(WATCHDOG_MS - 1);
    expect(late.source.state().subscribed).toBe(true);
    late.advance(1);
    expect(late.source.state().subscribed).toBe(false);
  });

  it('keeps its contact when it was only held up: any word in time, and the mouse stays dropped', async () => {
    let told = 0;
    const s = await silentContact({ onDegraded: () => told++ });
    s.advance(300);
    s.mouse('move', 26, 20);
    s.mouse('up', 26, 20);
    expect(s.timers).toHaveLength(1);
    s.advance(WATCHDOG_MS - 1);
    // Its backlog arrives: the rest of the stroke and the lift.
    s.pen(2, 26, 20, 300);
    s.pen(3, 26, 20, 49);
    expect(s.seen()).toEqual(['pen down', 'pen move', 'pen move', 'pen up']);
    expect(s.timers).toHaveLength(0);
    s.advance(1000);
    expect(s.seen()).toHaveLength(4);
    expect(told).toBe(0);
    expect(s.source.state()).toMatchObject({ subscribed: true, degraded: 0 });
  });

  it('is not gone when a busy page handles the mouse before the helper: lift, next press, then the messages', async () => {
    const s = await silentContact();
    s.advance(400);
    s.mouse('move', 26, 20);
    s.mouse('up', 26, 20);
    s.mouse('down', 60, 20);
    s.pen(2, 26, 20, 390);
    s.pen(3, 26, 20, 200);
    s.send(0);
    s.pen(1, 60, 20, 5);
    expect(s.seen()).toEqual([
      'pen down',
      'pen move',
      'pen move',
      'pen up',
      'pen hover',
      'pen down',
    ]);
    expect(s.timers).toHaveLength(0);
    // The press that waited with the lift is the new contact's emulated mouse.
    s.mouse('move', 68, 20);
    s.advance(1000);
    expect(s.seen()).toHaveLength(6);
    expect(s.source.state()).toMatchObject({ subscribed: true, degraded: 0 });
  });

  it('is not drawn twice by a mouse that lags: what the helper sampled itself is left out', async () => {
    // The helper's last sample was taken at 108 on the page clock.
    const s = await silentContact();
    const lagging = (phase: SampleBatch['phase'], x: number, time: number) =>
      s.dom.sink?.batch(domBatch(phase, 'mouse', 1, { x, y: 20, time }));
    s.advance(40);
    lagging('move', 14, 104);
    lagging('move', 18, 108);
    lagging('move', 26, 116);
    lagging('up', 26, 124);
    s.advance(STALE_CONTACT_MS);
    const drawn = s.batches.filter((b) => b.kind === 'mouse');
    expect(drawn.map((b) => `${b.phase} ${sampleAt(b, 0).time}`)).toEqual(['down 116', 'up 124']);
  });

  it('is not judged once the mouse is down again: it pressed twice, and the pen may rest for long', async () => {
    let told = 0;
    const s = await silentContact({ onDegraded: () => told++ });
    // The mouse lags: it lifts and presses again where the pen was a while ago. The pen has
    // come to rest meanwhile, so the helper has nothing to say.
    s.advance(20);
    s.mouse('up', 12, 20);
    expect(s.timers).toHaveLength(1);
    s.mouse('down', 12, 20);
    expect(s.timers).toHaveLength(0);
    s.advance(1000);
    expect(told).toBe(0);
    // The pen writes on, and the helper draws.
    s.pen(2, 30, 20);
    s.mouse('move', 30, 20);
    s.pen(3, 30, 20);
    s.mouse('up', 30, 20);
    s.advance(1000);
    expect(s.seen()).toEqual(['pen down', 'pen move', 'pen move', 'pen up']);
    expect(s.source.state()).toMatchObject({ subscribed: true, degraded: 0 });
  });

  it('is found at the next lift when the mouse was down again in time, and both contacts of the mouse are drawn', async () => {
    const s = await silentContact();
    // The helper dies. The pen writes on, lifts, and writes a second stroke at once.
    s.advance(8);
    s.mouse('move', 26, 20);
    s.mouse('up', 26, 20);
    s.advance(WATCHDOG_MS - 1);
    s.mouse('down', 60, 20);
    s.advance(8);
    s.mouse('move', 68, 20);
    s.advance(8);
    s.mouse('up', 68, 20);
    expect(s.seen()).toEqual(['pen down', 'pen move']);
    s.advance(STALE_CONTACT_MS);
    expect(s.seen().slice(2)).toEqual([
      'pen cancel',
      'pen leave',
      'mouse down',
      'mouse up',
      'mouse down',
      'mouse move',
      'mouse up',
    ]);
    expect(sampleAt(s.batches[4] as SampleBatch, 0)).toMatchObject({ x: 26, y: 20 });
    expect(sampleAt(s.batches[6] as SampleBatch, 0)).toMatchObject({ x: 60, y: 20 });
  });

  it('leaves no dot on the end of its stroke: what the mouse reported where the pen was last seen is not drawn', async () => {
    const s = await silentContact();
    // The helper dies. The mouse reports the pen once more where the helper saw it last, and
    // the next stroke is found by its own lift.
    s.advance(8);
    s.mouse('move', 18 + STALE_MOVE_PX - 1, 20);
    s.mouse('up', 18 + STALE_MOVE_PX - 1, 20);
    s.advance(WATCHDOG_MS - 1);
    s.mouse('down', 60, 20);
    s.advance(8);
    s.mouse('up', 68, 20);
    s.advance(STALE_CONTACT_MS);
    expect(s.seen().slice(2)).toEqual(['pen cancel', 'pen leave', 'mouse down', 'mouse up']);
    expect(sampleAt(s.batches[4] as SampleBatch, 0)).toMatchObject({ x: 60, y: 20 });
  });

  it('draws nothing of a mouse that only lifted: a lift is no stroke', async () => {
    let told = 0;
    const s = await silentContact({ onDegraded: () => told++ });
    // The helper dies while the pen rests, and the pen lifts.
    s.advance(300);
    s.mouse('up', 18, 20);
    s.advance(WATCHDOG_MS);
    expect(s.seen().slice(2)).toEqual(['pen cancel', 'pen leave']);
    expect(told).toBe(1);
  });

  it('does not draw the hover of a mouse whose lift was lost: a move without a button is no ink', async () => {
    const s = await silentContact();
    const hover = (x: number) =>
      s.dom.sink?.batch({
        ...domBatch('move', 'mouse', 1, { x, y: 20, time: s.now() }),
        buttons: 0,
      });
    // The helper dies. The pen writes on and lifts, but the mouse's lift never arrives: it
    // hovers on, and the Pointer Events source ends its contact at the next press.
    s.advance(8);
    s.mouse('move', 26, 20);
    s.advance(8);
    hover(30);
    s.advance(8);
    hover(40);
    s.advance(100);
    s.mouse('cancel', 40, 20);
    s.mouse('down', 60, 20);
    s.advance(8);
    s.mouse('up', 68, 20);
    s.advance(STALE_CONTACT_MS);
    const drawn = s.batches.filter((b) => b.kind === 'mouse');
    expect(drawn.map((b) => `${b.phase} ${sampleAt(b, 0).x}`)).toEqual([
      'down 26',
      'cancel 40',
      'down 60',
      'up 68',
    ]);
  });

  it('keeps its contact when the mouse loses its capture: only the helper knows the rest', async () => {
    const s = await silentContact();
    s.advance(400);
    s.mouse('move', 40, 20);
    s.mouse('cancel', 40, 20);
    expect(s.timers).toHaveLength(0);
    s.pen(2, 40, 20, 300);
    s.pen(2, 80, 20);
    s.pen(3, 80, 20);
    expect(s.seen()).toEqual(['pen down', 'pen move', 'pen move', 'pen move', 'pen up']);
  });
});

// WebKit's emulated mouse lags the helper by up to 100 ms, more than a tap or the gap to the
// next contact lasts. Its press is matched to the helper's contact by the time it was sampled.
describe('a mouse that arrives after the helper has finished the contact', () => {
  /** The mouse's batch at x, sampled `ago` ms before now. */
  const lagging = (
    s: ReturnType<typeof setup>,
    phase: SampleBatch['phase'],
    x: number,
    ago: number,
  ) => s.dom.sink?.batch(domBatch(phase, 'mouse', 1, { x, y: 20, time: s.now() - ago }));

  it('is dropped, contact by contact: two taps and their mouse 90 ms later are two dots', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    // Two taps, 30 ms apart.
    s.pen(1, 10, 20);
    s.pen(3, 10, 20);
    s.advance(30);
    s.pen(1, 40, 20);
    s.pen(3, 40, 20);
    // Their mouse arrives 90 ms after each. The first press is the late one the base knows
    // ({@link LATE_DOM_MS}); the second was sampled inside the second tap.
    s.advance(60);
    lagging(s, 'down', 10, 90);
    lagging(s, 'up', 10, 90);
    s.advance(30);
    lagging(s, 'down', 40, 90);
    lagging(s, 'up', 40, 90);
    expect(s.timers).toHaveLength(0);
    s.advance(1000);
    expect(s.seen()).toEqual(['pen down', 'pen up', 'pen down', 'pen up']);
    expect(s.source.state().degraded).toBe(0);
  });

  it(`is told by its own time, ${COVER_MS} ms beside the contact at most`, async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    // A stroke from 100 to 108 with its mouse in time, so no late mouse is expected.
    s.pen(1, 10, 20);
    s.mouse('down', 10, 20);
    s.advance(8);
    s.pen(3, 18, 20);
    s.mouse('up', 18, 20);
    s.advance(200);
    // The mouse presses once more inside that contact (it pressed twice), 200 ms late.
    lagging(s, 'down', 14, 204);
    lagging(s, 'up', 18, 200);
    expect(s.timers).toHaveLength(0);
    // A press sampled later than that is a contact of its own, which the helper missed.
    lagging(s, 'down', 60, 200 - COVER_MS - 1);
    expect(s.timers).toHaveLength(1);
    s.advance(WATCHDOG_MS);
    expect(s.seen().slice(2)).toEqual(['mouse down']);
    expect(s.source.state().degraded).toBe(1);
  });

  it('waits for the helper like a new press when it writes on where the helper drew nothing', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.pen(1, 10, 20);
    s.mouse('down', 10, 20);
    s.advance(8);
    s.pen(3, 18, 20);
    s.mouse('up', 18, 20);
    // The pen touches again 8 ms after the lift, and the helper misses that contact. Its
    // press looks like the late mouse of the stroke before.
    s.advance(200);
    lagging(s, 'down', 30, 200 - COVER_MS);
    expect(s.timers).toHaveLength(0);
    lagging(s, 'move', 40, 180);
    expect(s.timers).toHaveLength(1);
    lagging(s, 'move', 50, 170);
    lagging(s, 'up', 50, 160);
    s.advance(WATCHDOG_MS);
    expect(s.seen().slice(2)).toEqual(['mouse down', 'mouse move', 'mouse up']);
    expect(sampleAt(s.batches[2] as SampleBatch, 0)).toMatchObject({ x: 40 });
    expect(s.source.state().degraded).toBe(1);
  });

  it('is the mouse of the next contact when the helper announces that one in time', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.pen(1, 10, 20);
    s.mouse('down', 10, 20);
    s.advance(8);
    s.pen(3, 18, 20);
    s.mouse('up', 18, 20);
    // The pen touches again 8 ms after the lift. This time the mouse is ahead of the helper.
    s.advance(8);
    s.mouse('down', 30, 20);
    s.advance(5);
    s.mouse('move', 35, 20);
    expect(s.timers).toHaveLength(1);
    s.pen(1, 30, 20, 5);
    s.pen(2, 35, 20);
    s.mouse('move', 40, 20);
    s.advance(1000);
    expect(s.seen().slice(2)).toEqual(['pen down', 'pen move']);
    expect(s.source.state().degraded).toBe(0);
  });
});

// A helper that announces a contact too late has lost it to the DOM (the watchdog). What it
// reports of that contact afterwards is in the past.
describe('a contact the helper reports late', () => {
  /** A tap the helper does not announce in time: the watchdog gives it to the DOM at 150. */
  async function missedTap() {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.mouse('down');
    s.mouse('up');
    s.advance(WATCHDOG_MS);
    expect(s.seen()).toEqual(['mouse down', 'mouse up']);
    return s;
  }

  it('is not drawn a second time once the DOM has drawn it', async () => {
    const s = await missedTap();
    // The helper's Channel was held up. Its report of the tap was sampled before the press.
    s.advance(100);
    s.pen(1, 10, 20, 151);
    s.pen(2, 10, 20, 150);
    s.pen(3, 10, 20, 150);
    expect(s.seen()).toEqual(['mouse down', 'mouse up']);
    expect(s.source.state().degraded).toBe(1);
  });

  it('is told with the watchdog time to spare: the two clocks need not agree to the millisecond', async () => {
    const s = await missedTap();
    s.advance(100);
    // Sampled 49 ms after the press, by the helper's clock: a contact that began then would
    // have been announced before the watchdog gave up, or been drawn with that press.
    s.pen(1, 10, 20, 101);
    s.pen(3, 10, 20, 100);
    expect(s.seen()).toEqual(['mouse down', 'mouse up']);
  });

  it('is told by when the press was sampled, not by when it arrived: a mouse that lags makes no later contact late', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    // A tap at 100 that the helper misses. Its mouse arrives 90 ms later.
    s.advance(90);
    s.dom.sink?.batch(domBatch('down', 'mouse', 1, { x: 5, y: 6, time: 100 }));
    s.dom.sink?.batch(domBatch('up', 'mouse', 1, { x: 5, y: 6, time: 100 }));
    s.advance(WATCHDOG_MS);
    expect(s.seen()).toEqual(['mouse down', 'mouse up']);
    // The next contact began at 200, and the helper reports it at 245.
    s.advance(5);
    s.pen(1, 30, 20, 45);
    s.pen(3, 30, 20, 40);
    expect(s.seen().slice(2)).toEqual(['pen down', 'pen up']);
  });

  it('takes no DOM contact: a press during the late report is drawn from the DOM at once, and its own late report draws nothing', async () => {
    const s = await missedTap();
    s.advance(100);
    s.pen(1, 10, 20, 151);
    s.mouse('down', 50, 6);
    s.mouse('move', 58, 6);
    s.pen(2, 10, 20, 150);
    s.pen(3, 10, 20, 150);
    s.mouse('up', 58, 6);
    expect(s.seen().slice(2)).toEqual(['mouse down', 'mouse move', 'mouse up']);
    expect(s.timers).toHaveLength(0);
    expect(s.source.state().degraded).toBe(1);
    s.pen(1, 50, 6, 10);
    s.pen(3, 58, 6, 2);
    expect(s.seen()).toHaveLength(5);
  });

  it('is a new contact when its down was sampled after the watchdog time of that press: the helper draws it', async () => {
    const s = await missedTap();
    s.advance(10);
    s.pen(1, 30, 20);
    s.pen(3, 30, 20);
    expect(s.seen().slice(2)).toEqual(['pen down', 'pen up']);
  });

  it('that begins while the DOM draws a contact is not drawn and takes no DOM contact of its own', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.mouse('down');
    s.advance(WATCHDOG_MS);
    s.mouse('move');
    s.pen(1, 10, 20, 60);
    s.pen(2, 10, 20, 50);
    s.mouse('up');
    // The pen comes down again before the helper has reported the first lift.
    s.advance(200);
    s.mouse('down', 50, 6);
    expect(s.seen()).toEqual(['mouse down', 'mouse move', 'mouse up', 'mouse down']);
  });
});

describe('a helper that stops while its pen is in range', () => {
  it('the setting Aus takes the pen out of range', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(0);
    s.source.setMode('off');
    expect(s.seen()).toEqual(['pen hover', 'pen leave']);
    expect(s.batches[1]?.pointerId).toBe(HELPER_POINTER_BASE + 1);
    expect(sampleAt(s.batches[1] as SampleBatch, 0)).toEqual({ x: 10, y: 20, time: s.now() });
  });

  it('giving up after three missed contacts takes the pen out of range', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(0);
    for (let i = 0; i < MAX_DEGRADED; i++) {
      s.dom.sink?.batch(domBatch('down', 'mouse', 10 + i));
      s.advance(WATCHDOG_MS);
      s.dom.sink?.batch(domBatch('up', 'mouse', 10 + i));
    }
    expect(s.source.state().subscribed).toBe(false);
    expect(s.seen().filter((line) => line.startsWith('pen'))).toEqual(['pen hover', 'pen leave']);
  });

  it('a pen that left range before is not reported again, and detaching reports nothing', async () => {
    const s = setup();
    await tick();
    s.send(5, 0, 0);
    s.send(0);
    s.send(6, 0, 0);
    s.source.setMode('off');
    expect(s.seen()).toEqual(['pen hover', 'pen leave']);

    const other = setup();
    await tick();
    other.send(5, 0, 0);
    other.send(0);
    other.detach();
    expect(other.seen()).toEqual(['pen hover']);
  });
});

// The helper reports the pen wherever it touches the window; Pointer Events only report what
// hits the canvas. A pen tap on a button of the bar must not become a stroke on the page.
describe('a helper contact outside the canvas', () => {
  it('is no stroke, while hover still counts for palm rejection', async () => {
    const s = setup({ hit: () => false });
    await tick();
    s.send(5, 0, 0);
    s.send(0);
    s.send(1);
    s.send(2);
    s.send(3);
    s.send(0);
    expect(s.seen()).toEqual(['pen hover', 'pen hover']);
    // The emulated mouse of that tap pressed a button, not the canvas. A tap on the page
    // right after it is the helper's.
    s.advance(20);
    s.dom.sink?.batch(domBatch('down'));
    expect(s.timers).toHaveLength(1);
  });

  it('asks what lies under the tip at pen down', async () => {
    const asked: [number, number][] = [];
    const s = setup({
      hit: (x, y) => {
        asked.push([x, y]);
        return true;
      },
    });
    await tick();
    s.send(5, 0, 0);
    s.send(0);
    s.send(1);
    s.send(2);
    s.send(3);
    expect(asked).toEqual([[10, 20]]);
    expect(s.seen()).toEqual(['pen hover', 'pen down', 'pen move', 'pen up']);
  });

  it('asks nothing where the pen has no position: a contact without one counts', async () => {
    // The page's hit test throws when it is asked for a position that is no number. A down
    // without a sample, before the helper reported any position, has none.
    const asked: [number, number][] = [];
    const s = setup({
      hit: (x, y) => {
        asked.push([x, y]);
        if (!Number.isFinite(x) || !Number.isFinite(y)) throw new TypeError('not finite');
        return false;
      },
    });
    await tick();
    s.send(5, 0, 0);
    s.send(1, 6, 0);
    s.send(2);
    s.send(3);
    expect(asked).toEqual([]);
    expect(s.seen()).toEqual(['pen down', 'pen move', 'pen up']);
  });

  it('a DOM contact on the canvas decides: it is drawn, by the helper or from the DOM', async () => {
    // The DOM contact came first: the pen is on the canvas whatever the hit test says.
    const first = setup({ hit: () => false });
    await tick();
    first.send(5, 0, 0);
    first.dom.sink?.batch(domBatch('down'));
    first.send(1);
    first.send(2);
    expect(first.seen()).toEqual(['pen down', 'pen move']);
    expect(first.timers).toHaveLength(0);

    // The helper's down came first and is not drawn: the DOM draws its contact, at once.
    const second = setup({ hit: () => false });
    await tick();
    second.send(5, 0, 0);
    second.send(1);
    second.dom.sink?.batch(domBatch('down'));
    second.send(2);
    second.dom.sink?.batch(domBatch('move'));
    second.send(3);
    second.dom.sink?.batch(domBatch('up'));
    expect(second.seen()).toEqual(['mouse down', 'mouse move', 'mouse up']);
    expect(second.source.state().degraded).toBe(0);
    expect(second.timers).toHaveLength(0);
  });
});
