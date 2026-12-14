// A simulated Linux convertible for the pen helper's source: the helper's wire messages and
// WebKit's emulated mouse (synthetic PointerEvents into the real Pointer Events source) feed the
// Linux helper source, whose batches go into the real InputController. The x of every sample is
// the pen's true time in ms, so the ink that is lost or drawn twice is measured in ms of
// writing. After every order two clean contacts (the probes) show whether the pen still writes,
// and a finger shows whether the page still scrolls.
//
// The world takes the code under test as a value, so the same orders run against the files of
// this checkout and against those of another revision (scripts/record-pen-sim-base.mjs).
//
// What the world holds to, because the real parts do:
// - a stream never overtakes itself: the helper's messages arrive in the order they were sent
//   (one Channel), also after a stall and with jittered lag, and so do the mouse's events;
// - a pen that rests until it lifts lifts where it rests: that lift is no ink.
// It also does what the real helper cannot: a hover sample may arrive inside a contact (the
// hover before a contact that begins less than 16 ms after the one before). The source must
// not read anything into a hover.

import type { InputController } from '../controller';
import type { createClockSync, createLinuxHelperSource } from '../linux-helper';
import type { InputSink, InputSource, SampleBatch } from '../source';

/** The code under test: the helper source, the Pointer Events source and the controller. */
export interface Implementation {
  createLinuxHelperSource: typeof createLinuxHelperSource;
  createClockSync: typeof createClockSync;
  createPointerSource(): InputSource;
  InputController: typeof InputController;
}

/** One contact of the pen with the page, from `start` to `end` (true time, ms). */
export interface Contact {
  start: number;
  end: number;
  /** How long after a sample was taken the helper's message arrives, in ms; default 2. */
  hLag?: number;
  /** The same for the emulated mouse's events; default 1. */
  dLag?: number;
  /** The helper reports nothing of this contact. */
  hMiss?: boolean;
  /** The helper's `up` is lost. */
  hLostUp?: boolean;
  /** The mouse's `pointerup` is lost. */
  dLostUp?: boolean;
  /** The browser takes the mouse's capture away at this time (`lostpointercapture`). */
  dCancelAt?: number;
  /** One mouse move at this time reports no button. */
  dSplitAt?: number;
  /** The mouse lifts and goes down again at this time while the pen stays down. */
  dDoublePressAt?: number;
  /** The pen holds still in [from, to): no sample is taken, by the helper or by the mouse. */
  rest?: [number, number];
  /** The mouse is reported once more at this time, a move where it is (inside a rest). */
  dStillAt?: number;
  /**
   * After the lift the pen hovers this long: the helper reports it every 8 ms, the mouse moves
   * without a button every 10 ms.
   */
  hoverAfter?: number;
  /** The helper sends proximity-out at [0] and proximity-in at [1] while the pen touches. */
  proxBlip?: [number, number];
  /** With `proxBlip`: the helper sends no samples between the two. */
  proxGap?: boolean;
  /** The mouse's y differs from the helper's by this many px. */
  dyOff?: number;
}

/** One order of events: what the pen does and what goes wrong on the way. */
export interface Order {
  name: string;
  contacts: Contact[];
  /** The window loses the focus at these times: the engine ends the stroke in progress. */
  blurAt?: number[];
  /** The helper sends nothing it samples from this time on. */
  helperDeadFrom?: number;
  /** Helper messages sampled in [from, to) arrive at `to`, in order. */
  stalls?: [number, number][];
  /** Error of the measured clock offset, in ms. */
  offsetErr?: number;
  /**
   * The page is busy in [from, to): what arrives meanwhile is handled at `to`, the events of
   * `first` before the other side's. A timer that is due meanwhile fires before all of them
   * or after (`timers`).
   */
  busy?: { from: number; to: number; first: 'dom' | 'helper'; timers: 'first' | 'last' }[];
  /** Extra lag of the helper's messages that wanders smoothly in [0, hJit] ms. */
  hJit?: number;
  /** The same for the mouse's events, in [0, dJit] ms. */
  dJit?: number;
  /** Where in their wave the two start. */
  jitPhase?: number;
  /** The helper's messages arrive in bursts: at the next multiple of this many ms. */
  burst?: number;
  /** The setting goes to `Aus` at this time, */
  offAt?: number;
  /** and back to `Automatisch` at this time. */
  onAt?: number;
  /** The editor is mounted again at this time: a new controller and a new source. */
  remountAt?: number;
  /** A finger rests on the page in [from, to), far from the pen. */
  touch?: [number, number];
  /** A real mouse (the touchpad) moves without a button at these times, far away. */
  bumpAt?: number[];
}

/** What an order did to the ink. */
export interface Outcome {
  /** ms of the order's contacts no stroke covers. */
  lost: number;
  /** ms of the order's contacts two strokes cover. */
  dup: number;
  /** ms of pen or mouse ink that belongs to no contact: a hover or a jump that was drawn. */
  ghost: number;
  /** Contacts counted as missed by the helper (`state().degraded`). */
  missed: number;
  /** Both probes were drawn, once and whole. */
  probes: boolean;
  /** A finger moved the page after the pen had left. */
  finger: boolean;
  /** The helper was switched off. */
  off: boolean;
  /** How often the hint was asked for (`onDegraded`). */
  hints: number;
  /** The strokes the engine kept, as `kind[first-last]`. */
  strokes: string;
  /** The same with the probes' strokes and the dropped ones, for a person to read. */
  all: string;
}

/** Helper clock minus page clock. */
const OFFSET = 4000;
const STRIDE = 8;
/** Samples this close to a stroke's end count as covered by it: one batch interval and a half. */
const SEAM_MS = 12;

class FakePointerEvent extends Event {
  readonly pointerId: number;
  readonly pointerType: string;
  readonly clientX: number;
  readonly clientY: number;
  readonly pressure: number;
  readonly tiltX = 0;
  readonly tiltY = 0;
  readonly width = 1;
  readonly height = 1;
  readonly buttons: number;
  readonly button = 0;
  readonly relatedTarget = null;
  readonly #time: number;
  constructor(
    type: string,
    init: { x: number; y: number; buttons: number; time: number; id: number; kind: string },
  ) {
    super(type, { bubbles: true, cancelable: true });
    this.pointerId = init.id;
    this.pointerType = init.kind;
    this.clientX = init.x;
    this.clientY = init.y;
    this.pressure = init.buttons ? 0.5 : 0;
    this.buttons = init.buttons;
    this.#time = init.time;
  }
  override get timeStamp(): number {
    return this.#time;
  }
  getCoalescedEvents(): FakePointerEvent[] {
    return [this];
  }
  getPredictedEvents(): FakePointerEvent[] {
    return [];
  }
}

interface Stroke {
  kind: string;
  xs: number[];
  kept: boolean | undefined;
}

const xsOf = (batch: SampleBatch): number[] => {
  const out: number[] = [];
  for (let o = 0; o < batch.samples.length; o += STRIDE) out.push(batch.samples[o] as number);
  return out;
};

/** Plays `order` against `impl` and measures the ink. */
export async function play(impl: Implementation, order: Order): Promise<Outcome> {
  let now = 0;
  let nextTimer = 0;
  const timers: { at: number; fn: () => void; id: number }[] = [];
  const clock = {
    now: () => now,
    setTimeout: (fn: () => void, ms: number) => {
      const id = ++nextTimer;
      timers.push({ at: now + ms, fn, id });
      return id;
    },
    clearTimeout: (id: unknown) => {
      const i = timers.findIndex((timer) => timer.id === id);
      if (i >= 0) timers.splice(i, 1);
    },
  };

  let deliver: ((message: unknown) => void) | undefined;
  const offsetErr = order.offsetErr ?? 0;
  const status = { backend: 'wayland', tabletSeat: true, enabled: true, forcedOff: false };
  const bridge = {
    invoke<T>(cmd: string): Promise<T> {
      const name = cmd.replace('plugin:paigares-pen|', '');
      if (name === 'now') return Promise.resolve((now + OFFSET + offsetErr) as T);
      if (name === 'status' || name === 'set_enabled') return Promise.resolve(status as T);
      return Promise.resolve(undefined as T);
    },
    channel(onMessage: (message: unknown) => void) {
      deliver = onMessage;
      return {};
    },
  };

  const view = new EventTarget();
  const doc = Object.assign(new EventTarget(), { defaultView: view, visibilityState: 'visible' });
  const target = Object.assign(new EventTarget(), {
    ownerDocument: doc,
    setPointerCapture: () => undefined,
    releasePointerCapture: () => undefined,
    getBoundingClientRect: () => ({ left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 }),
    contains: () => true,
  });

  const strokes: Stroke[] = [];
  let open: Stroke | undefined;
  let panned = false;
  const makeController = () =>
    new impl.InputController(
      {
        fingerMode: 'auto',
        penSeen: true,
        handedness: 'right',
        twoFingerUndo: false,
        barrelErase: true,
      },
      controllerActions,
    );
  const controllerActions: ConstructorParameters<Implementation['InputController']>[1] = {
    strokeStart(kind, _role, batch) {
      open = { kind, xs: xsOf(batch), kept: undefined };
      strokes.push(open);
    },
    strokeMove(batch) {
      open?.xs.push(...xsOf(batch));
    },
    strokeEnd(batch) {
      if (open) {
        if (batch) open.xs.push(...xsOf(batch));
        open.kept = true;
      }
      open = undefined;
    },
    strokeCancel() {
      if (open) open.kept = false;
      open = undefined;
    },
    pan() {
      panned = true;
    },
    zoom() {},
    tap() {},
    penSeen() {},
  };
  let controller = makeController();
  let hints = 0;
  // The sources of one window share the clock sync (lib/pen-source.ts of the app).
  const sync = impl.createClockSync();
  const makeSource = () =>
    impl.createLinuxHelperSource({
      bridge,
      dom: impl.createPointerSource(),
      clock,
      sync,
      onDegraded: () => hints++,
    });
  let source = makeSource();
  const sink: InputSink = { batch: (batch) => controller.batch(batch) };
  let detach = source.attach(target as unknown as HTMLElement, sink);
  // The source subscribes after a few round trips to its plugin, which answers at once.
  const subscribed = async () => {
    for (let i = 0; i < 1000 && !source.state().subscribed; i++) await Promise.resolve();
  };
  await subscribed();
  if (!deliver || !source.state().subscribed)
    throw new Error('the helper source did not subscribe');
  const send = (message: unknown) => deliver?.(message);
  /** Contacts the sources before a re-mount counted as missed. */
  let missedBefore = 0;

  interface Happening {
    at: number;
    /** Order among what a busy page handles at the same moment. */
    rank: number;
    /** When it was sampled: what arrives at the same moment keeps the order of its stream. */
    taken: number;
    seq: number;
    /** The busy time that held it up. */
    held: number | undefined;
    fn: () => void | Promise<void>;
  }
  const events: Happening[] = [];
  const at = (
    when: number,
    side: 'dom' | 'helper' | 'page',
    fn: () => void | Promise<void>,
    taken = when,
  ) => {
    const busy = (order.busy ?? []).findIndex((b) => when >= b.from && when < b.to);
    const b = order.busy?.[busy];
    events.push({
      at: b ? b.to : when,
      rank: b && side !== 'page' ? (side === b.first ? 0 : 1) : 2,
      taken,
      seq: events.length,
      held: b ? busy : undefined,
      fn,
    });
  };
  /** A lag that wanders smoothly in [0, most], so that the order of a stream is kept. */
  const jitter = (most: number | undefined, time: number, period: number, phase: number) =>
    most ? most * (0.5 + 0.5 * Math.sin(time / period + phase * (order.jitPhase ?? 0))) : 0;

  /** A helper message with the samples taken at `times`, sent at `sentAt`. */
  const helper = (phase: number, times: number[], sentAt: number) => {
    const taken = times[0] ?? sentAt;
    if (order.helperDeadFrom !== undefined && taken >= order.helperDeadFrom) return;
    const t0 = taken + OFFSET;
    const samples: number[] = [];
    for (const time of times) samples.push(time, 100, 30000, 0, 0, time + OFFSET - t0);
    const message = [1, phase, 0, 2, 1, t0, sentAt + OFFSET, times.length, ...samples];
    let arrives = sentAt + jitter(order.hJit, taken, 7, 1);
    if (order.burst) arrives = Math.ceil(arrives / order.burst) * order.burst;
    for (const [from, to] of order.stalls ?? []) {
      if (taken >= from && taken < to && arrives < to) arrives = to;
    }
    at(arrives, 'helper', () => send(message), taken);
  };

  /** An event of the emulated mouse (or of a finger), sampled at `time` at position `x`. */
  const pointer = (
    type: string,
    time: number,
    buttons: number,
    arrives: number,
    finger?: { y: number; id?: number },
    x = time,
    dy = 0,
  ) => {
    const late = finger ? 0 : jitter(order.dJit, time, 50, 2);
    at(
      arrives + late,
      'dom',
      () => {
        const init = {
          x,
          y: (finger?.y ?? 100) + dy,
          buttons,
          time,
          id: finger ? (finger.id ?? 7) : 1,
          kind: finger ? 'touch' : 'mouse',
        };
        // The pointer source hears a press on the window first (another pointer went down).
        if (type === 'pointerdown') view.dispatchEvent(new FakePointerEvent(type, init));
        target.dispatchEvent(new FakePointerEvent(type, init));
      },
      time,
    );
  };

  helper(5, [], 5);
  const lastEnd = Math.max(
    ...order.contacts.map((c) => c.end),
    ...(order.blurAt ?? []),
    ...(order.stalls ?? []).map((s) => s[1]),
  );
  // The probes: two clean contacts, the pen coming back into range before them.
  const probes: Contact[] = [0, 1].map((i) => {
    const start = lastEnd + 1500 + i * 600;
    return { start, end: start + 200 };
  });
  helper(5, [], lastEnd + 1400);

  for (const c of [...order.contacts, ...probes]) {
    // A pen that comes to rest stays where the helper sampled it last: the mouse is made from
    // the same samples.
    const stop = c.rest ? c.start + Math.floor((c.rest[0] - c.start) / 8) * 8 : Number.NaN;
    const rests = (time: number) => c.rest !== undefined && time > stop && time < c.rest[1];
    /** Where the pen is at `time`: it moves 1 px per ms and stays where a rest began. */
    const where = (time: number) => (rests(time) ? stop : time);
    if (!c.hMiss) {
      const lag = c.hLag ?? 2;
      for (const time of [c.start - 16, c.start - 8]) helper(0, [time], time + lag);
      helper(1, [c.start], c.start + lag);
      for (let time = c.start + 8; time < c.end; time += 8) {
        const gap = c.proxBlip && c.proxGap && time >= c.proxBlip[0] && time < c.proxBlip[1];
        if (!rests(time) && !gap) helper(2, [time], time + lag);
      }
      if (c.proxBlip) {
        helper(6, [], c.proxBlip[0] + lag);
        helper(5, [], c.proxBlip[1] + lag);
      }
      if (!c.hLostUp) helper(3, [c.end], c.end + lag);
      for (let time = c.end + 8; time < c.end + Math.max(c.hoverAfter ?? 0, 16); time += 8) {
        helper(0, [time], time + lag);
      }
    }
    const lag = c.dLag ?? 1;
    const mouse = (type: string, time: number, buttons: number) =>
      pointer(type, time, buttons, time + lag, undefined, where(time), c.dyOff ?? 0);
    mouse('pointerdown', c.start, 1);
    // After a lost capture WebKit still reports the moves; the pointer source has no contact
    // for them any more.
    for (let time = c.start + 5; time < c.end; time += 10) {
      if (!rests(time)) mouse('pointermove', time, 1);
    }
    if (c.dStillAt !== undefined) mouse('pointermove', c.dStillAt, 1);
    if (c.dSplitAt !== undefined) mouse('pointermove', c.dSplitAt, 0);
    if (c.dDoublePressAt !== undefined) {
      mouse('pointerup', c.dDoublePressAt, 0);
      mouse('pointerdown', c.dDoublePressAt + 0.5, 1);
    }
    if (c.dCancelAt !== undefined) mouse('lostpointercapture', c.dCancelAt, 0);
    if (!c.dLostUp) mouse('pointerup', c.end, 0);
    for (let time = c.end + 10; time < c.end + (c.hoverAfter ?? 0); time += 10) {
      mouse('pointermove', time, 0);
    }
  }
  for (const time of order.bumpAt ?? []) {
    pointer('pointermove', time, 0, time + 1, undefined, 50_000 + time);
  }
  if (order.touch) {
    const [from, to] = order.touch;
    const palm = { y: 600, id: 9 };
    pointer('pointerdown', from, 1, from + 1, palm, 30_000 + from);
    for (let time = from + 10; time < to; time += 10) {
      pointer('pointermove', time, 1, time + 1, palm, 30_000 + from);
    }
    pointer('pointerup', to, 0, to + 1, palm, 30_000 + from);
  }
  if (order.offAt !== undefined) at(order.offAt, 'page', () => source.setMode('off'));
  if (order.onAt !== undefined) {
    at(order.onAt, 'page', async () => {
      source.setMode('auto');
      await subscribed();
    });
  }
  if (order.remountAt !== undefined) {
    at(order.remountAt, 'page', async () => {
      // The editor closes (it finishes its stroke and detaches), and a new one mounts.
      controller.pauseStroke();
      missedBefore += source.state().degraded;
      detach();
      controller = makeController();
      source = makeSource();
      detach = source.attach(target as unknown as HTMLElement, sink);
      await subscribed();
    });
  }
  for (const when of order.blurAt ?? []) {
    at(when, 'page', () => {
      controller.pauseStroke();
    });
  }

  // The pen leaves range after the probes, and a second later a finger scrolls the page.
  const left = lastEnd + 3000;
  helper(6, [], left);
  const fingerAt = left + 1000;
  pointer('pointerdown', fingerAt, 1, fingerAt, { y: 100 });
  for (let i = 1; i <= 8; i++)
    pointer('pointermove', fingerAt + i * 10, 1, fingerAt + i * 10, { y: 100 + i * 10 });
  pointer('pointerup', fingerAt + 90, 0, fingerAt + 90, { y: 180 });

  events.sort((a, b) => a.at - b.at || a.rank - b.rank || a.taken - b.taken || a.seq - b.seq);
  for (const event of events) {
    const busy = event.held === undefined ? undefined : order.busy?.[event.held];
    for (;;) {
      // A busy page that handles its timers last keeps those that fell due meanwhile waiting.
      const late = busy?.timers === 'last' ? busy.from : Number.POSITIVE_INFINITY;
      const due = timers
        .filter((timer) => timer.at <= event.at && timer.at < late)
        .sort((a, b) => a.at - b.at)[0];
      if (!due) break;
      now = Math.max(now, due.at);
      timers.splice(timers.indexOf(due), 1);
      due.fn();
    }
    now = Math.max(now, event.at);
    await event.fn();
  }
  now += 2000;
  for (const due of timers.splice(0)) due.fn();

  // ----- the ink -----

  const kept = strokes
    .filter((s) => s.kept !== false && s.xs.length > 0)
    .map((s) => ({ kind: s.kind, from: Math.min(...s.xs), to: Math.max(...s.xs) }));
  const measure = (c: Contact) => {
    const mine = kept.filter((s) => s.to >= c.start - 1 && s.from <= c.end + 1);
    let lost = 0;
    let dup = 0;
    for (let time = c.start; time <= c.end; time += 1) {
      // A pen that holds still writes nothing, and nothing by lifting where it rests.
      if (c.rest && time > c.rest[0] - 8 && (time < c.rest[1] || c.rest[1] >= c.end - 1)) continue;
      const near = mine.filter((s) => time >= s.from - SEAM_MS && time <= s.to + SEAM_MS).length;
      if (near === 0) lost++;
      else if (mine.filter((s) => time >= s.from && time <= s.to).length > 1) dup++;
    }
    // A dot drawn twice.
    if (c.end - c.start < 5 && mine.length > 1) dup = Math.max(dup, 1);
    return { lost, dup };
  };
  let lost = 0;
  let dup = 0;
  for (const c of order.contacts) {
    const m = measure(c);
    lost += m.lost;
    dup += m.dup;
  }
  const state = source.state();
  let ghost = 0;
  const contacts = [...order.contacts, ...probes];
  for (const s of kept) {
    if (s.kind === 'touch') continue;
    for (let time = Math.ceil(s.from); time <= s.to; time++) {
      if (!contacts.some((c) => time >= c.start - SEAM_MS && time <= c.end + SEAM_MS)) ghost++;
    }
  }
  return {
    lost,
    dup,
    ghost,
    missed: state.degraded + missedBefore,
    probes: probes.every((c) => {
      const m = measure(c);
      return m.lost === 0 && m.dup === 0;
    }),
    finger: panned,
    off: !state.subscribed,
    hints,
    strokes: kept
      .filter((s) => s.from < lastEnd + 1400)
      .map((s) => `${s.kind}[${s.from.toFixed(0)}-${s.to.toFixed(0)}]`)
      .join(' '),
    all: strokes
      .map(
        (s) =>
          `${s.kind}${s.kept === false ? '(dropped)' : ''}[${Math.min(...s.xs).toFixed(0)}-${Math.max(...s.xs).toFixed(0)}]`,
      )
      .join(' '),
  };
}
