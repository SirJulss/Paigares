import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { InputCaps } from '@paigares/api';
import {
  ACTIVE_TAIL_MS,
  HELPER_POINTER_BASE,
  LATE_DOM_MS,
  MAX_DEGRADED,
  RESYNC_MS,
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
): SampleBatch {
  return {
    pointerId,
    kind,
    phase,
    buttons: phase === 'down' || phase === 'move' ? 1 : 0,
    pressure: false,
    tilt: false,
    contactSize: false,
    samples: packSamples([{ x: 5, y: 6, time: 0 }]),
  };
}

const tick = () => new Promise((r) => setTimeout(r, 0));

function setup(
  opts: Partial<LinuxHelperOptions> & {
    status?: Partial<HelperStatus>;
    at?: number;
    /** Whether the page has the target at a client position; default: no hit test at all. */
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
  const detach = source.attach(target as unknown as HTMLElement, {
    batch: (b) => batches.push(b),
    caps: (c) => caps.push(c),
  });
  /** A helper message at helper time `at` (page time = at − 4000). */
  const send = (phase: number, flags = 6, n = 1, tool = 0, at = t + 4000, x = 10, y = 20) => {
    const samples = n === 1 ? [x, y, 65535, 0, 0, 0] : [];
    onMessage?.([1, phase, tool, flags, 1, at, at, n, ...samples]);
  };
  const fire = (type: string, button = 0) => {
    const e = new FakeMouseEvent(type, button);
    view.dispatchEvent(e);
    return e;
  };
  return {
    source,
    dom,
    /** The page became visible again (it was hidden: the clocks may have drifted apart). */
    visible: () => doc.dispatchEvent(new Event('visibilitychange')),
    batches,
    caps,
    calls,
    send,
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

    // Switching the helper off in the middle of such a contact has no stroke to end.
    s.send(1, 6, 1, 0, at, 600, 20);
    s.source.setMode('off');
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`)).toEqual(['pen hover']);
    s.source.setMode('auto');
    await tick();

    // The next contact on the canvas is drawn, also when it leaves the canvas on its way.
    s.send(1, 6, 1, 0, at, 600, 300);
    s.send(2, 6, 1, 0, at, 600, 20);
    s.send(3, 6, 1, 0, at, 600, 20);
    expect(s.batches.map((b) => `${b.kind} ${b.phase}`).slice(1)).toEqual([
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
    expect(s.batches.map((b) => b.phase)).toEqual(['down', 'cancel']);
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
