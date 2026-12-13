// The Linux pen helper as an input source (plan "Eingabe und Darstellung › Linux-Helfer";
// ADR-0002; crates/plugin-pen-gtk). WebKitGTK reports a pen as a mouse without pressure, tilt or
// eraser; the helper reads them from GTK and streams batches over a Tauri Channel. This source:
//
// - decodes the helper's messages (wire format v1, crates/plugin-pen-gtk/src/map.rs) into
//   SampleBatches: viewport CSS px through the visual viewport, monotonic times onto
//   `performance.now()` by a ping offset;
// - wraps the Pointer Events source for touch and a real mouse, and drops the mouse events the
//   pen generates in WebKit while the helper reports the pen;
// - suppresses `contextmenu`, `auxclick`, the middle button and wry's back/forward mouseups while
//   the helper reports the pen, so the barrel button opens no menu and navigates nowhere;
// - falls back to Pointer Events when no helper samples arrive, when the helper misses contacts
//   (a watchdog), or when the setting "Linux-Stifthelfer" is `Aus`.
//
// It runs no timer while idle: the watchdog's 50 ms timeout exists only after a DOM contact the
// helper did not announce, and the clock resyncs when the pen comes into range.
//
// Every editor mounts a source of its own. The clock offset belongs to the helper, not to a
// source: sources that share a {@link ClockSync} measure it once and reuse it while it is
// younger than 30 s, so the next lecture subscribes without the 8 pings.

import type { InputCaps } from '@paigares/api';
import { createPointerSource } from './pointer';
import {
  Buttons,
  SAMPLE_STRIDE,
  SampleField,
  type InputSink,
  type InputSource,
  type SampleBatch,
  type SamplePhase,
} from './source';

/** Version of the wire format this receiver reads. */
export const WIRE_VERSION = 1;
const HEADER = 8;
const FIELDS = 6;

/** Helper pointer ids start here, far from DOM mouse (1) and touch ids. */
export const HELPER_POINTER_BASE = 2 ** 30;
/** The helper counts as active this long after the pen left range, in ms. */
export const ACTIVE_TAIL_MS = 150;
/** A DOM contact the helper did not announce within this many ms is drawn from the DOM. */
export const WATCHDOG_MS = 50;
/**
 * A DOM contact that starts within this many ms after the helper finished a contact no DOM
 * contact was matched to is that contact's emulated mouse, arriving late: on a busy page both
 * helper messages of a short tap can be evaluated before WebKit delivers the tap's mouse-down.
 */
export const LATE_DOM_MS = 100;
/** After this many missed contacts the helper is off for the session. */
export const MAX_DEGRADED = 3;
/**
 * The clock offset is renewed at the next proximity after this many ms. A source that starts
 * while the offset is younger subscribes without measuring it again.
 */
export const RESYNC_MS = 30_000;
/** Pings per clock sync; the one with the shortest round trip wins. */
export const SYNC_PINGS = 8;

const CMD = {
  subscribe: 'plugin:paigares-pen|subscribe',
  unsubscribe: 'plugin:paigares-pen|unsubscribe',
  status: 'plugin:paigares-pen|status',
  now: 'plugin:paigares-pen|now',
  setEnabled: 'plugin:paigares-pen|set_enabled',
} as const;

const FLAG_BARREL = 1;
const FLAG_PRESSURE = 2;
const FLAG_TILT = 4;

/** Wire phases. */
export const WirePhase = {
  hover: 0,
  down: 1,
  move: 2,
  up: 3,
  cancel: 4,
  proximityIn: 5,
  proximityOut: 6,
} as const;

/** One helper message, decoded. */
export interface HelperMessage {
  phase: number;
  /** 0 pen, 1 eraser end. */
  tool: number;
  flags: number;
  id: number;
  /** ms on the helper's monotonic clock. */
  t0: number;
  /** When the helper sent it, same clock. */
  flush: number;
  /** `n` samples of x, y, pressure 0..65535, tiltX, tiltY, dt. */
  samples: readonly number[];
  n: number;
}

/** Decodes a message; `undefined` for another version or a malformed array. */
export function decodeMessage(m: unknown): HelperMessage | undefined {
  if (!Array.isArray(m) || m.length < HEADER) return undefined;
  const a = m as unknown[];
  if (!a.every((v) => typeof v === 'number' && Number.isFinite(v))) return undefined;
  const v = a as number[];
  if (v[0] !== WIRE_VERSION) return undefined;
  const n = v[7] as number;
  if (!Number.isInteger(n) || n < 0 || v.length !== HEADER + n * FIELDS) return undefined;
  return {
    phase: v[1] as number,
    tool: v[2] as number,
    flags: v[3] as number,
    id: v[4] as number,
    t0: v[5] as number,
    flush: v[6] as number,
    samples: v.slice(HEADER),
    n,
  };
}

/** The visual viewport: helper positions are screen px of the WebView, `clientX` is layout px. */
export interface ViewportMap {
  offsetLeft: number;
  offsetTop: number;
  scale: number;
}

const PHASES: Record<number, SamplePhase> = {
  [WirePhase.hover]: 'hover',
  [WirePhase.down]: 'down',
  [WirePhase.move]: 'move',
  [WirePhase.up]: 'up',
  [WirePhase.cancel]: 'cancel',
  [WirePhase.proximityOut]: 'leave',
};

/**
 * A helper message as a SampleBatch. `offset` is helper clock minus `performance.now()`.
 * `last` is the position for messages without samples (`leave`, a cancel without position).
 * Proximity-in has no batch.
 */
export function toBatch(
  msg: HelperMessage,
  offset: number,
  vv: ViewportMap | undefined,
  last?: { x: number; y: number },
): SampleBatch | undefined {
  const phase = PHASES[msg.phase];
  if (phase === undefined) return undefined;
  const eraser = msg.tool === 1;
  const pressure = (msg.flags & FLAG_PRESSURE) !== 0;
  const tilt = (msg.flags & FLAG_TILT) !== 0;
  let buttons = (msg.flags & FLAG_BARREL) !== 0 ? Buttons.barrel : 0;
  if (phase === 'down' || phase === 'move') {
    buttons |= eraser ? Buttons.eraser : Buttons.contact;
  }
  const n = msg.n === 0 && last ? 1 : msg.n;
  const out = new Float64Array(n * SAMPLE_STRIDE);
  const s = msg.samples;
  const scale = vv && vv.scale > 0 ? vv.scale : 1;
  for (let i = 0; i < n; i++) {
    const o = i * SAMPLE_STRIDE;
    const j = i * FIELDS;
    if (msg.n === 0 && last) {
      out[o + SampleField.x] = last.x;
      out[o + SampleField.y] = last.y;
      out[o + SampleField.pressure] = Number.NaN;
      out[o + SampleField.tiltX] = Number.NaN;
      out[o + SampleField.tiltY] = Number.NaN;
      out[o + SampleField.time] = msg.t0 - offset;
    } else {
      out[o + SampleField.x] = (vv?.offsetLeft ?? 0) + (s[j] as number) / scale;
      out[o + SampleField.y] = (vv?.offsetTop ?? 0) + (s[j + 1] as number) / scale;
      out[o + SampleField.pressure] = pressure ? (s[j + 2] as number) / 65535 : Number.NaN;
      out[o + SampleField.tiltX] = tilt ? (s[j + 3] as number) : Number.NaN;
      out[o + SampleField.tiltY] = tilt ? (s[j + 4] as number) : Number.NaN;
      out[o + SampleField.time] = msg.t0 + (s[j + 5] as number) - offset;
    }
    out[o + SampleField.width] = Number.NaN;
    out[o + SampleField.height] = Number.NaN;
  }
  return {
    pointerId: HELPER_POINTER_BASE + msg.id,
    kind: eraser ? 'eraser' : 'pen',
    phase,
    buttons,
    pressure: pressure && n > 0 && msg.n > 0,
    tilt: tilt && n > 0 && msg.n > 0,
    contactSize: false,
    samples: out,
  };
}

/** The ping offset: helper clock minus page clock from the ping with the shortest round trip. */
export async function measureOffset(
  ping: () => Promise<number>,
  now: () => number,
  pings = SYNC_PINGS,
): Promise<number> {
  let best = Number.POSITIVE_INFINITY;
  let offset = 0;
  for (let i = 0; i < pings; i++) {
    const t0 = now();
    const mono = await ping();
    const t1 = now();
    if (t1 - t0 < best) {
      best = t1 - t0;
      offset = mono - (t0 + t1) / 2;
    }
  }
  return offset;
}

/**
 * How the source reaches the plugin. The app passes {@link tauriPenBridge} of
 * `@tauri-apps/api/core`; tests pass a fake. Keeping Tauri out of this file lets `@paigares/ink`
 * build and test without it.
 */
export interface PenHelperBridge {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  /** A Channel whose messages go to `onMessage`; passed to the `subscribe` command. */
  channel(onMessage: (message: unknown) => void): unknown;
}

/** The parts of `@tauri-apps/api/core` the bridge needs. */
export interface TauriCore {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
  Channel: new () => { onmessage: (message: unknown) => void };
}

/** A bridge over Tauri's `invoke` and `Channel`. */
export function tauriPenBridge(core: TauriCore): PenHelperBridge {
  return {
    invoke: (cmd, args) => core.invoke(cmd, args),
    channel(onMessage) {
      const ch = new core.Channel();
      ch.onmessage = onMessage;
      return ch;
    },
  };
}

/** The `status` answer of the plugin. */
export interface HelperStatus {
  backend: 'wayland' | 'x11' | 'other';
  tabletSeat: boolean;
  enabled: boolean;
  forcedOff: boolean;
}

/**
 * The helper's clock against the page's, measured by pings. The sources of one window share it
 * (lib/pen-source.ts of the app keeps one), so a source that mounts after another finds the
 * offset there.
 */
export interface ClockSync {
  /** Helper clock minus `performance.now()`, in ms. */
  offset: number;
  /** When the offset was measured, on the page clock; minus infinity before the first time. */
  syncedAt: number;
}

/** A clock sync that has not been measured yet. */
export function createClockSync(): ClockSync {
  return { offset: 0, syncedAt: Number.NEGATIVE_INFINITY };
}

/** The setting "Linux-Stifthelfer": `auto` (Automatisch) or `off` (Aus). */
export type PenHelperMode = 'auto' | 'off';

export interface LinuxHelperOptions {
  bridge: PenHelperBridge;
  /** Default `auto`. */
  mode?: PenHelperMode;
  /** The source for touch and the mouse; default: Pointer Events. */
  dom?: InputSource;
  /** The helper missed contacts {@link MAX_DEGRADED} times and is off for this session. */
  onDegraded?(): void;
  /** The clock sync to use and renew; default: one of this source's own. */
  sync?: ClockSync;
  /** Clock and timers; tests replace them. */
  clock?: {
    now(): number;
    setTimeout(fn: () => void, ms: number): unknown;
    clearTimeout(id: unknown): void;
  };
}

/** Helper to JS latency of the batches seen so far, in ms (SP-PEN-LINUX: p95 ≤ 4). */
export interface HelperLatency {
  count: number;
  p50: number;
  p95: number;
  p99: number;
  max: number;
}

/** What the source currently does; for the spike's diagnostics. */
export interface HelperState {
  mode: PenHelperMode;
  /** Subscribed and receiving. */
  subscribed: boolean;
  /** A helper message with a pen arrived in this session. */
  verified: boolean;
  /** The helper reports the pen (near, touching, or just left). */
  active: boolean;
  degraded: number;
  status: HelperStatus | undefined;
}

export interface LinuxHelperSource extends InputSource {
  readonly kind: 'gtk';
  /** Follows the setting; `off` unsubscribes and switches the native helper off. */
  setMode(mode: PenHelperMode): void;
  state(): HelperState;
  latency(): HelperLatency;
}

const LATENCY_RING = 2048;

const NO_CAPS: InputCaps = {
  pen: false,
  pressure: false,
  tilt: false,
  eraser: false,
  barrel: false,
  touch: false,
};

function percentile(sorted: Float64Array, q: number): number {
  if (sorted.length === 0) return Number.NaN;
  const i = Math.min(sorted.length - 1, Math.ceil(q * sorted.length) - 1);
  return sorted[Math.max(0, i)] as number;
}

const isEnd = (p: SamplePhase) => p === 'up' || p === 'cancel' || p === 'leave';

class GtkSource implements LinuxHelperSource {
  readonly kind = 'gtk' as const;
  #helperCaps: InputCaps = { ...NO_CAPS };
  readonly #dom: InputSource;
  readonly #bridge: PenHelperBridge;
  readonly #clock: NonNullable<LinuxHelperOptions['clock']>;
  readonly #onDegraded: (() => void) | undefined;
  #mode: PenHelperMode;
  #status: HelperStatus | undefined;
  #verified = false;
  #subscribed = false;
  /** Bumped on every start and stop, so a late async answer of an old start does nothing. */
  #generation = 0;
  #degraded = 0;
  readonly #sync: ClockSync;
  #syncing = false;
  #near = false;
  #stroke = false;
  #lastOut = Number.NEGATIVE_INFINITY;
  #last: { x: number; y: number } | undefined;
  #lastPressure = Number.NaN;
  #lastPressureAt = Number.NEGATIVE_INFINITY;
  readonly #latency = new Float64Array(LATENCY_RING);
  #latencyCount = 0;
  #attached: { sink: InputSink; view: Window | null } | undefined;
  /** Ends the current contact the helper reported (setMode off mid-stroke). */
  #cancelStroke: (() => void) | undefined;

  constructor(options: LinuxHelperOptions) {
    this.#bridge = options.bridge;
    this.#dom = options.dom ?? createPointerSource();
    this.#mode = options.mode ?? 'auto';
    this.#onDegraded = options.onDegraded;
    this.#sync = options.sync ?? createClockSync();
    this.#clock = options.clock ?? {
      now: () => performance.now(),
      setTimeout: (fn, ms) => setTimeout(fn, ms),
      clearTimeout: (id) => clearTimeout(id as ReturnType<typeof setTimeout>),
    };
  }

  get caps(): InputCaps {
    const d = this.#dom.caps;
    const h = this.#helperCaps;
    return {
      pen: d.pen || h.pen,
      pressure: d.pressure || h.pressure,
      tilt: d.tilt || h.tilt,
      eraser: d.eraser || h.eraser,
      barrel: d.barrel || h.barrel,
      touch: d.touch || h.touch,
    };
  }

  state(): HelperState {
    return {
      mode: this.#mode,
      subscribed: this.#subscribed,
      verified: this.#verified,
      active: this.#active(),
      degraded: this.#degraded,
      status: this.#status,
    };
  }

  latency(): HelperLatency {
    const count = Math.min(this.#latencyCount, LATENCY_RING);
    const sorted = this.#latency.slice(0, count).sort();
    return {
      count: this.#latencyCount,
      p50: percentile(sorted, 0.5),
      p95: percentile(sorted, 0.95),
      p99: percentile(sorted, 0.99),
      max: count > 0 ? (sorted[count - 1] as number) : Number.NaN,
    };
  }

  #active(): boolean {
    return this.#near || this.#stroke || this.#clock.now() - this.#lastOut < ACTIVE_TAIL_MS;
  }

  setMode(mode: PenHelperMode): void {
    if (mode === this.#mode) return;
    this.#mode = mode;
    if (!this.#attached) return;
    if (mode === 'off') {
      this.#stop(true);
    } else {
      this.#start();
    }
  }

  attach(target: HTMLElement, sink: InputSink): () => void {
    const view = target.ownerDocument.defaultView;
    const doc = target.ownerDocument as Document | undefined;
    this.#attached = { sink, view };

    // ----- the DOM path, filtered -----

    /** DOM pointers the pen made while the helper reports it: dropped until they end. */
    const dropped = new Set<number>();
    /** A DOM contact waiting for the helper's down (watchdog). */
    let waiting: { id: number; batches: SampleBatch[]; timer: unknown } | undefined;
    /** A DOM contact drawn from the DOM because the helper missed it. */
    let degradedId: number | undefined;
    /** Whether the helper's current contact has its DOM contact already. */
    let matched = false;
    /** When the helper finished a contact that no DOM contact was matched to. */
    let unmatchedEnd = Number.NEGATIVE_INFINITY;
    /** The helper's current contact began beside the target: on a bar or a popover over it. */
    let outside = false;

    /** Whether the page has the target, or something inside it, at a client position. */
    const onTarget = (x: number, y: number): boolean => {
      // Without a position or a hit test (not in a browser) every contact counts.
      if (!Number.isFinite(x) || !Number.isFinite(y)) return true;
      const hit = doc?.elementFromPoint?.(x, y);
      return hit === undefined || (hit !== null && target.contains(hit));
    };

    const withHelperPressure = (b: SampleBatch): SampleBatch => {
      // Plan fallback 1: positions from the DOM, pressure from the helper while it has some.
      const fresh = this.#clock.now() - this.#lastPressureAt < WATCHDOG_MS * 2;
      if (!fresh || !(this.#lastPressure > 0)) return b;
      const samples = b.samples.slice();
      for (let o = 0; o < samples.length; o += SAMPLE_STRIDE) {
        samples[o + SampleField.pressure] = this.#lastPressure;
      }
      return { ...b, samples, pressure: true };
    };

    const giveUp = () => {
      if (!waiting) return;
      const w = waiting;
      waiting = undefined;
      this.#degraded++;
      degradedId = w.id;
      for (const b of w.batches) {
        if (isEnd(b.phase)) degradedId = undefined;
        sink.batch(withHelperPressure(b));
      }
      if (this.#degraded >= MAX_DEGRADED && this.#subscribed) {
        this.#stop(false);
        this.#onDegraded?.();
      }
    };

    const fromDom: InputSink = {
      batch: (b) => {
        if (b.kind === 'touch') {
          sink.batch(b);
          return;
        }
        const id = b.pointerId;
        if (dropped.has(id)) {
          if (isEnd(b.phase)) dropped.delete(id);
          return;
        }
        if (waiting?.id === id) {
          waiting.batches.push(b);
          return;
        }
        if (degradedId === id) {
          if (isEnd(b.phase)) degradedId = undefined;
          sink.batch(withHelperPressure(b));
          return;
        }
        if (!this.#subscribed || !this.#active()) {
          sink.batch(b);
          return;
        }
        // The helper reports the pen: this DOM input is the pen's mouse emulation.
        if (b.phase === 'down') {
          if (this.#stroke) {
            dropped.add(id);
            matched = true;
          } else if (outside) {
            // The helper's contact was taken for one beside the target, but the page gave it
            // to the target. The page's hit test decides: this contact is drawn from the DOM.
            degradedId = id;
            sink.batch(withHelperPressure(b));
          } else if (this.#clock.now() - unmatchedEnd <= LATE_DOM_MS) {
            // The helper drew this tap already and its up came before this down. One helper
            // contact takes one DOM contact: the next one waits for its own.
            dropped.add(id);
            unmatchedEnd = Number.NEGATIVE_INFINITY;
          } else {
            waiting = {
              id,
              batches: [b],
              timer: this.#clock.setTimeout(giveUp, WATCHDOG_MS),
            };
          }
        }
        // Hover, moves without a contact and leave of the emulated mouse are dropped.
      },
      caps: () => sink.caps?.(this.caps),
    };

    /** The helper announced a contact: a DOM contact waiting for it is the same one. */
    const helperDown = () => {
      matched = waiting !== undefined;
      unmatchedEnd = Number.NEGATIVE_INFINITY;
      if (!waiting) return;
      this.#clock.clearTimeout(waiting.timer);
      const ended = waiting.batches.some((b) => isEnd(b.phase));
      if (!ended) dropped.add(waiting.id);
      waiting = undefined;
    };

    // ----- the helper path -----

    const learn = (seen: Partial<InputCaps>) => {
      let changed = false;
      const next = { ...this.#helperCaps };
      for (const key of Object.keys(seen) as (keyof InputCaps)[]) {
        if (seen[key] === true && !next[key]) {
          next[key] = true;
          changed = true;
        }
      }
      if (!changed) return;
      this.#helperCaps = next;
      sink.caps?.(this.caps);
    };

    const vvOf = (): ViewportMap | undefined => view?.visualViewport ?? undefined;

    const onMessage = (raw: unknown) => {
      if (!this.#subscribed) return;
      const msg = decodeMessage(raw);
      if (!msg) return;
      const now = this.#clock.now();
      this.#recordLatency(now - (msg.flush - this.#sync.offset));
      this.#verified = true;
      const eraser = msg.tool === 1;
      learn({
        pen: true,
        eraser,
        pressure: (msg.flags & FLAG_PRESSURE) !== 0 && msg.n > 0,
        tilt: (msg.flags & FLAG_TILT) !== 0 && msg.n > 0,
        barrel: (msg.flags & FLAG_BARREL) !== 0,
      });
      if (msg.phase === WirePhase.proximityIn) {
        this.#near = true;
        if (now - this.#sync.syncedAt > RESYNC_MS) void this.#measure(this.#generation);
        return;
      }
      if (msg.phase === WirePhase.proximityOut) {
        this.#near = false;
        this.#lastOut = now;
      } else {
        // Anything else comes from a pen in range. The helper announces a pen once: a source
        // that subscribed later (the pen opened the lecture) never saw that proximity-in.
        this.#near = true;
      }
      const batch = toBatch(msg, this.#sync.offset, vvOf(), this.#last);
      if (!batch) return;
      const ends = msg.phase === WirePhase.up || msg.phase === WirePhase.cancel;
      if (msg.phase === WirePhase.down) {
        // The helper sees the pen over the whole WebView, the page only where the target is
        // on top. A contact is on the page when the DOM gave it to the target already (it
        // waits here) or the page has the target under it; a tap on a bar or in a popover is
        // none. One hit test, at pen-down only.
        outside =
          waiting === undefined &&
          !onTarget(batch.samples[SampleField.x] as number, batch.samples[SampleField.y] as number);
      }
      /** A message of a contact beside the target: nothing of it reaches the sink. */
      const beside = outside && (ends || batch.phase === 'down' || batch.phase === 'move');
      if (batch.phase !== 'down' && batch.phase !== 'move') outside = false;
      if (msg.phase === WirePhase.down && !beside) {
        this.#stroke = true;
        helperDown();
      }
      // A contact the watchdog gave to the DOM stays with the DOM.
      const skip = degradedId !== undefined && (msg.phase !== WirePhase.hover || this.#stroke);
      if (ends && this.#stroke) {
        // Drawn by the helper with no DOM contact seen so far: it may still be on its way.
        if (!matched && !skip) unmatchedEnd = now;
        matched = false;
      }
      if (ends) this.#stroke = false;
      const n = batch.samples.length / SAMPLE_STRIDE;
      if (n > 0) {
        const o = (n - 1) * SAMPLE_STRIDE;
        this.#last = {
          x: batch.samples[o + SampleField.x] as number,
          y: batch.samples[o + SampleField.y] as number,
        };
        if (batch.pressure) {
          this.#lastPressure = batch.samples[o + SampleField.pressure] as number;
          this.#lastPressureAt = now;
        }
      }
      if (beside || (skip && batch.phase !== 'leave')) return;
      sink.batch(batch);
      if (batch.phase === 'down') {
        const { pointerId, kind } = batch;
        const at = batch.samples.slice(0, SAMPLE_STRIDE);
        this.#cancelStroke = () =>
          sink.batch({ ...batch, pointerId, kind, phase: 'cancel', buttons: 0, samples: at });
      } else if (isEnd(batch.phase)) {
        this.#cancelStroke = undefined;
      }
    };
    this.#onMessage = onMessage;

    // ----- suppression of what the barrel button and the emulated mouse would do -----

    const opts = { capture: true, passive: false } as const;
    const swallow = (e: Event) => {
      if (!this.#subscribed || !this.#active()) return;
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    const onMouse = (e: Event) => {
      const button = (e as MouseEvent).button;
      if (e.type === 'mouseup' ? button === 3 || button === 4 : button === 1) swallow(e);
    };
    const onVisible = () => {
      if (doc?.visibilityState === 'visible') this.#sync.syncedAt = Number.NEGATIVE_INFINITY;
    };
    view?.addEventListener('contextmenu', swallow, opts);
    view?.addEventListener('auxclick', swallow, opts);
    view?.addEventListener('mousedown', onMouse, opts);
    view?.addEventListener('pointerdown', onMouse, opts);
    view?.addEventListener('mouseup', onMouse, opts);
    doc?.addEventListener?.('visibilitychange', onVisible);

    const stopDom = this.#dom.attach(target, fromDom);
    if (this.#mode === 'auto') this.#start();

    return () => {
      this.#stop(false);
      if (waiting) this.#clock.clearTimeout(waiting.timer);
      waiting = undefined;
      stopDom();
      view?.removeEventListener('contextmenu', swallow, opts);
      view?.removeEventListener('auxclick', swallow, opts);
      view?.removeEventListener('mousedown', onMouse, opts);
      view?.removeEventListener('pointerdown', onMouse, opts);
      view?.removeEventListener('mouseup', onMouse, opts);
      doc?.removeEventListener?.('visibilitychange', onVisible);
      this.#attached = undefined;
      this.#onMessage = undefined;
    };
  }

  #onMessage: ((raw: unknown) => void) | undefined;

  #recordLatency(ms: number): void {
    if (!Number.isFinite(ms)) return;
    this.#latency[this.#latencyCount % LATENCY_RING] = ms;
    this.#latencyCount++;
  }

  async #measure(generation: number): Promise<void> {
    if (this.#syncing) return;
    this.#syncing = true;
    try {
      const offset = await measureOffset(
        () => this.#bridge.invoke<number>(CMD.now),
        () => this.#clock.now(),
      );
      if (generation === this.#generation) {
        this.#sync.offset = offset;
        this.#sync.syncedAt = this.#clock.now();
      }
    } finally {
      this.#syncing = false;
    }
  }

  #start(): void {
    const generation = ++this.#generation;
    const live = () => generation === this.#generation && this.#mode === 'auto';
    const run = async () => {
      const status = await this.#bridge.invoke<HelperStatus>(CMD.status);
      if (!live()) return;
      this.#status = status;
      if (status.forcedOff) return;
      this.#status = await this.#bridge.invoke<HelperStatus>(CMD.setEnabled, { enabled: true });
      if (!live()) return;
      // The offset of a sync younger than 30 s still holds, whichever source measured it: an
      // editor that mounts again subscribes without the 8 round trips.
      if (this.#clock.now() - this.#sync.syncedAt > RESYNC_MS) await this.#measure(generation);
      if (!live()) return;
      const channel = this.#bridge.channel((m) => this.#onMessage?.(m));
      // Messages count from here on. The plugin answers a subscription with the proximity of
      // a pen that is in range already, and that message is evaluated before the answer.
      this.#subscribed = true;
      await this.#bridge.invoke(CMD.subscribe, { channel });
      if (!live()) void this.#bridge.invoke(CMD.unsubscribe).catch(() => undefined);
    };
    // Not inside the app, or the plugin is missing: Pointer Events only.
    run().catch(() => {
      if (generation === this.#generation) this.#subscribed = false;
    });
  }

  /** Stops receiving; `disable` also switches the native helper off (setting `Aus`). */
  #stop(disable: boolean): void {
    this.#generation++;
    const was = this.#subscribed;
    this.#subscribed = false;
    this.#cancelStroke?.();
    this.#cancelStroke = undefined;
    this.#near = false;
    this.#stroke = false;
    this.#lastOut = Number.NEGATIVE_INFINITY;
    if (was) void this.#bridge.invoke(CMD.unsubscribe).catch(() => undefined);
    if (disable) {
      void this.#bridge
        .invoke<HelperStatus>(CMD.setEnabled, { enabled: false })
        .then((s) => (this.#status = s))
        .catch(() => undefined);
    }
  }
}

/** The Linux source: the pen from the GTK helper, touch and the mouse from Pointer Events. */
export function createLinuxHelperSource(options: LinuxHelperOptions): LinuxHelperSource {
  return new GtkSource(options);
}
