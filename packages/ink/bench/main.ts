// The bench page: one engine on three A4 pages, driven by bench/*.spec.ts with synthetic pen
// events. `?renderer=main` paints tiles on the main thread, `?strokes=N` fills the first page
// with N strokes before the test starts, `?listen=late` leaves the engine without listeners
// until the test calls `bench.listen()` (an editor that is still loading), and `?penSeen=0`
// starts as on a device that has not seen a pen yet.

import { IdGenerator, type InkRecord } from '@paigares/api';
import { A4_HEIGHT, InkEngine, type InkOp, type InkTheme } from '../src/index';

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

export interface Bench {
  engine: InkEngine;
  pages: string[];
  ops: InkOp[];
  events: string[];
  /** Starts listening to the engine (`?listen=late`); does nothing the second time. */
  listen: () => void;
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
  const engine = await InkEngine.mount(host, {
    theme,
    ids,
    renderer: params.get('renderer') === 'main' ? 'main' : 'worker',
    penSeen: params.get('penSeen') !== '0',
  });
  const pages = [ids.next(), ids.next(), ids.next()];
  const gap = 24;
  engine.setLayout(pages.map((id, i) => ({ id, top: i * (A4_HEIGHT + gap), height: A4_HEIGHT })));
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
  window.bench = { engine, pages, ops, events, listen };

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
