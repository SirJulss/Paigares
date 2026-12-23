// The bench page: one engine on three A4 pages, driven by bench/*.spec.ts with synthetic pen
// events. `?renderer=main` paints tiles on the main thread, `?strokes=N` fills the first page
// with N strokes before the test starts, `?listen=late` leaves the engine without listeners
// until the test calls `bench.listen()` (an editor that is still loading), `?penSeen=0`
// starts as on a device that has not seen a pen yet, and `?source=gtk` gives the engine the
// Linux pen helper's source over a bridge the test drives (`bench.helper`); with `&bar=1` a
// 56 px bar like the editor's lies over the top of the page. `?slides=N` lays out N pages with a
// picture under the ink (a 4:3 slide), drawn by a source the test steers (`bench.slides`);
// `&budget=MiB` sets the bytes those pictures may hold, and `?theme=dark` gives the engine a dark
// theme, with the light one for the slides.

import { IdGenerator, type InkRecord } from '@paigares/api';
import {
  A4_HEIGHT,
  InkEngine,
  createLinuxHelperSource,
  type BackdropSource,
  type HelperState,
  type InkOp,
  type InkTheme,
  type LinuxHelperSource,
} from '../src/index';

const theme: InkTheme = {
  tone: 'light',
  paper: '#fffdf8',
  paperEdge: '#afb1b4',
  ruleMinor: '#e8e7e4',
  ruleMajor: '#d6d6d5',
  ruleMargin: '#c6c7c7',
  ruleDot: '#c4c5c5',
  inks: {
    ink: '#1b1f2a',
    blue: '#1d4fb8',
    red: '#b3261e',
    green: '#146c3c',
    orange: '#9c4a00',
    violet: '#6a35a8',
    teal: '#0b6670',
    grey: '#5b6270',
  },
  highlighters: {
    yellow: '#ffd83d',
    green: '#7ee08f',
    blue: '#7cc0ff',
    pink: '#ff8fc6',
    orange: '#ffaa55',
  },
  highlighterMode: 'multiply',
  highlighterAlpha: { yellow: 0.79, green: 0.54, blue: 0.41, pink: 0.37, orange: 0.43 },
  lasso: '#2f6f6a',
  lassoFill: 'rgba(47, 111, 106, 0.08)',
};

/** The same on dark paper: light inks, as the app's dark themes have them. */
const dark: InkTheme = {
  ...theme,
  tone: 'dark',
  paper: '#1c1d21',
  paperEdge: '#3a3c42',
  ruleMinor: '#2a2c31',
  ruleMajor: '#34363c',
  ruleMargin: '#3d4047',
  ruleDot: '#44474e',
  inks: { ...theme.inks, ink: '#ecebe7', blue: '#8fb4ff' },
  highlighterMode: 'opaque',
  lasso: '#7fd1c9',
  lassoFill: 'rgba(127, 209, 201, 0.12)',
};

/** The colour of the bench's slides. */
export const SLIDE_RGB = [48, 96, 192] as const;

/** The source of the slides' pictures, as the test steers and reads it. */
export interface FakeSlides {
  /** Every picture asked for: its key, its width, and whether the pen was down then. */
  calls: { key: string; width: number; penDown: boolean }[];
  /** Pictures being drawn now, and the most at once so far. */
  running: number;
  peak: number;
  /** Milliseconds a picture takes. */
  delay: number;
  /**
   * Keys that fail: `once` and `always` for a passing reason (the core was busy), `permanent`
   * for good (the file is broken).
   */
  fail: Map<string, 'once' | 'always' | 'permanent'>;
}

function fakeSlides(isDown: () => boolean): { slides: FakeSlides; source: BackdropSource } {
  const slides: FakeSlides = { calls: [], running: 0, peak: 0, delay: 0, fail: new Map() };
  const source: BackdropSource = async (key, width, signal) => {
    slides.calls.push({ key, width, penDown: isDown() });
    slides.running += 1;
    slides.peak = Math.max(slides.peak, slides.running);
    try {
      if (slides.delay > 0) await new Promise((resolve) => setTimeout(resolve, slides.delay));
      signal.throwIfAborted();
      const mode = slides.fail.get(key);
      if (mode === 'once') slides.fail.delete(key);
      if (mode === 'once' || mode === 'always') throw new Error('the core is busy');
      if (mode === 'permanent') throw Object.assign(new Error('broken'), { permanent: true });
      const canvas = new OffscreenCanvas(width, Math.max(1, Math.round(width * 0.75)));
      const ctx = canvas.getContext('2d');
      if (!ctx) throw new Error('no context');
      ctx.fillStyle = `rgb(${SLIDE_RGB.join(',')})`;
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      return canvas.transferToImageBitmap();
    } finally {
      slides.running -= 1;
    }
  };
  return { slides, source };
}

export interface Bench {
  engine: InkEngine;
  pages: string[];
  ops: InkOp[];
  events: string[];
  /** Starts listening to the engine (`?listen=late`); does nothing the second time. */
  listen: () => void;
  /** The pen helper the test plays (`?source=gtk`). */
  helper?: FakeHelper;
  /** The slides' picture source (`?slides=N`). */
  slides?: FakeSlides;
}

/** The native pen helper, played by the test: what it would send over its Channel. */
export interface FakeHelper {
  /**
   * One helper message of wire format v1: `phase` 0 hover, 1 down, 2 move, 3 up, 4 cancel,
   * 5 proximity in, 6 proximity out; one sample at (x, y) in client px, taken now or at
   * `sampledAt` (a message that was held up), with pressure and tilt. Proximity messages carry
   * no sample.
   */
  send(phase: number, x?: number, y?: number, sampledAt?: number): void;
  /** One wire message as it is (crates/plugin-pen-gtk/src/map.rs). */
  message(raw: number[]): void;
  state(): HelperState;
  /** How often the helper gave up for the session. */
  degraded: number;
}

/** A helper source whose plugin is this page: subscribed, clock offset zero. */
function fakeHelper(): { source: LinuxHelperSource; helper: FakeHelper } {
  let deliver: ((message: unknown) => void) | undefined;
  const status = { backend: 'wayland', tabletSeat: true, enabled: true, forcedOff: false };
  const helper: FakeHelper = {
    send(phase, x = 0, y = 0, sampledAt = performance.now()) {
      const t = sampledAt;
      const proximity = phase === 5 || phase === 6;
      const sample = proximity ? [] : [x, y, 32768, 0, 0, 0];
      deliver?.([1, phase, 0, proximity ? 0 : 6, 1, t, t, proximity ? 0 : 1, ...sample]);
    },
    message: (raw) => deliver?.(raw),
    state: () => source.state(),
    degraded: 0,
  };
  const source = createLinuxHelperSource({
    bridge: {
      invoke<T>(cmd: string): Promise<T> {
        const name = cmd.replace('plugin:paigares-pen|', '');
        if (name === 'now') return Promise.resolve(performance.now() as T);
        if (name === 'status' || name === 'set_enabled') return Promise.resolve(status as T);
        return Promise.resolve(undefined as T);
      },
      channel(onMessage) {
        deliver = onMessage;
        return {};
      },
    },
    onDegraded: () => helper.degraded++,
  });
  return { source, helper };
}

declare global {
  interface Window {
    bench?: Bench;
    benchError?: string;
    __wakeups: { timeout: number; interval: number; frame: number; idle: number };
  }
}

async function start(): Promise<void> {
  const params = new URLSearchParams(location.search);
  const host = document.getElementById('host');
  if (!host) throw new Error('no host element');
  const ids = new IdGenerator();
  const gtk = params.get('source') === 'gtk' ? fakeHelper() : undefined;
  if (params.get('bar') === '1') {
    // The helper reports the pen over the whole WebView, also where something lies on top of
    // the canvas: here a bar like the editor's.
    const bar = document.createElement('div');
    bar.id = 'bar';
    bar.style.cssText = 'position: fixed; left: 0; right: 0; top: 0; height: 56px; z-index: 1';
    document.body.appendChild(bar);
  }
  const slideCount = Number(params.get('slides') ?? 0);
  let penDown = false;
  const fake = slideCount > 0 ? fakeSlides(() => penDown) : undefined;
  const budget = Number(params.get('budget') ?? 0);
  const engine = await InkEngine.mount(host, {
    theme: params.get('theme') === 'dark' ? dark : theme,
    lightTheme: theme,
    ...(fake ? { backdrops: fake.source } : {}),
    ...(budget > 0 ? { backdropBudget: budget * 1024 * 1024 } : {}),
    ids,
    ...(gtk ? { source: gtk.source } : {}),
    renderer: params.get('renderer') === 'main' ? 'main' : 'worker',
    penSeen: params.get('penSeen') !== '0',
  });
  // The pen as the slides' source sees it: listened to from the start, also with `listen=late`.
  engine.on('pen', (pen) => {
    penDown = pen.down;
  });
  const pages = Array.from({ length: Math.max(3, slideCount) }, () => ids.next());
  const gap = 24;
  engine.setLayout(
    pages.map((id, i) => ({
      id,
      top: i * (A4_HEIGHT + gap),
      height: A4_HEIGHT,
      ...(i < slideCount
        ? { backdrop: { key: `deck#${i + 1}`, rect: { x: 0, y: 0, w: 1000, h: 750 } } }
        : {}),
    })),
  );
  engine.fitWidth();

  const ops: InkOp[] = [];
  const events: string[] = [];
  let listening = false;
  const listen = () => {
    if (listening) return;
    listening = true;
    engine.on('op', (op) => ops.push(op));
    engine.on('pen', (pen) => events.push(pen.down ? 'down' : 'up'));
    engine.on('penSeen', () => events.push('penSeen'));
    engine.on('gesture', (g) => events.push(g.action));
    engine.on('selection', (s) => events.push(s ? `selection ${s.ids.length}` : 'selection none'));
    engine.on('fallback', (f) => events.push(`fallback ${f.reason}`));
  };
  if (params.get('listen') !== 'late') listen();
  if (gtk) {
    // The source subscribes after a few round trips to its plugin.
    while (!gtk.source.state().subscribed) await new Promise((resolve) => setTimeout(resolve, 0));
  }
  window.bench = {
    engine,
    pages,
    ops,
    events,
    listen,
    ...(gtk ? { helper: gtk.helper } : {}),
    ...(fake ? { slides: fake.slides } : {}),
  };

  // A page of handwriting: N strokes written through the engine itself, then handed back as
  // if they came from the core.
  const fill = Number(params.get('strokes') ?? 0);
  if (fill > 0) {
    const records: InkRecord[] = [];
    const stop = engine.on('op', (op) => {
      if (op.type === 'add') records.push(...op.records);
    });
    const rect = host.getBoundingClientRect();
    let pointerId = 100;
    const fire = (type: string, x: number, y: number, buttons: number) =>
      host.dispatchEvent(
        new PointerEvent(type, {
          pointerId,
          pointerType: 'pen',
          clientX: x,
          clientY: y,
          pressure: buttons ? 0.3 + 0.4 * Math.random() : 0,
          buttons,
          bubbles: true,
          cancelable: true,
        }),
      );
    const perRow = 20;
    for (let i = 0; i < fill; i++) {
      pointerId += 1;
      const x0 = rect.left + 40 + (i % perRow) * ((rect.width - 100) / perRow);
      const y0 = rect.top + 30 + Math.floor(i / perRow) * 22;
      fire('pointerdown', x0, y0, 1);
      for (let k = 1; k <= 12; k++) {
        fire('pointermove', x0 + k * 1.5, y0 + 8 * Math.sin(k / 2), 1);
      }
      fire('pointerup', x0 + 18, y0, 0);
    }
    stop();
    ops.length = 0;
    events.length = 0;
    engine.resetPenStats();
  }
}

start().catch((error: unknown) => {
  window.benchError = String(error);
});
