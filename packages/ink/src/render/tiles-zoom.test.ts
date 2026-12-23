// What stays on the screen while the tiles of a new zoom are painted (review of PR #100,
// finding 7: the page went blank during a zoom, for a whole stroke if the pen came down).
//
// "Covered" here: a point of the screen is covered when a tile lies under it that is visible
// (not `visibility: hidden`) and has been painted at least once. The share is taken over a
// 16 px grid of the points of the screen that lie on the page column and that were on screen
// before the zoom: after a zoom out the rim that comes into view was never painted, and only
// the paper shows there until its tiles come. 100 % means that nothing the person saw before
// the zoom left the screen before its sharp replacement was there.
//
// The byte budget is the engine's own (`DEFAULT_TILE_BUDGET`, 48 MiB, which the app uses on
// every device) and the 24 MiB the README names for phones. The budget is what the layer keeps
// once a zoom has settled; while the tiles of a zoom are painted it holds, on top of the
// budget, at most the tiles of the old zoom that are on the screen.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PAGE_WIDTH, fitWidthZoom, scaleOf } from '../units';
import type { PaintJob, ToRenderer } from './protocol';
import { DEFAULT_TILE_BUDGET, TILE_BYTES, TileLayer } from './tiles';

type Style = Record<string, string>;

/** Just enough of an element for the tile layer, and whether anything was drawn into it. */
class FakeElement {
  readonly style: Style = {};
  readonly dataset: Record<string, string> = {};
  readonly children: FakeElement[] = [];
  parent: FakeElement | undefined;
  width = 0;
  height = 0;
  painted = false;
  readonly ownerDocument: { createElement: (tag: string) => FakeElement };

  constructor(doc?: { createElement: (tag: string) => FakeElement }) {
    this.ownerDocument = doc ?? { createElement: () => new FakeElement(this.ownerDocument) };
  }

  getContext(): object {
    return {
      globalCompositeOperation: 'source-over',
      drawImage: () => {
        this.painted = true;
      },
    };
  }

  appendChild(child: FakeElement): FakeElement {
    child.parent = this;
    this.children.push(child);
    return child;
  }

  prepend(child: FakeElement): void {
    child.parent = this;
    this.children.unshift(child);
  }

  remove(): void {
    const siblings = this.parent?.children;
    if (siblings) siblings.splice(siblings.indexOf(this), 1);
    this.parent = undefined;
  }
}

const COLUMN = 50_000;
const px = (v: string | undefined) => Number.parseFloat(v ?? 'NaN');

interface Screen {
  name: string;
  w: number;
  h: number;
  dpr: number;
  budget: number;
}

const MIB = 1024 * 1024;
const SCREENS: Screen[] = [
  { name: '1920x1080 @2x, 48 MiB', w: 1920, h: 1080, dpr: 2, budget: DEFAULT_TILE_BUDGET },
  { name: 'a phone, 412x915 @2.625x, 48 MiB', w: 412, h: 915, dpr: 2.625, budget: 48 * MIB },
  { name: 'a phone, 412x915 @2.625x, 24 MiB', w: 412, h: 915, dpr: 2.625, budget: 24 * MIB },
];

function setup(screen: Screen) {
  const { w, h, dpr, budget } = screen;
  const stage = new FakeElement();
  const sent: ToRenderer[] = [];
  let read = 0;
  const layer = new TileLayer(stage as unknown as HTMLElement, (m) => sent.push(m), { budget });
  const fit = fitWidthZoom(w, 16);
  // Somewhere down the lecture, so tiles lie above and below the screen.
  const top = 3000;
  const at = (zoom: number) => ({ x: (PAGE_WIDTH - w / scaleOf(zoom)) / 2, y: top, zoom });
  layer.setView(at(fit));
  layer.setViewport(w, h, dpr, COLUMN);
  const tiles = () => stage.children.filter((c) => c !== (layer.units as unknown as FakeElement));
  /** The jobs sent since the last call, without the ones cancelled since. */
  const waiting = (): PaintJob[] => {
    const jobs = new Map<string, PaintJob>();
    for (; read < sent.length; read++) {
      const m = sent[read];
      if (m?.type === 'paint') for (const job of m.jobs) jobs.set(job.key, job);
      if (m?.type === 'cancel') for (const key of m.keys) jobs.delete(key);
    }
    return [...jobs.values()];
  };
  const deliver = (job: PaintJob) =>
    layer.receive({ type: 'painted', key: job.key, rev: 0, image: {} as HTMLCanvasElement });
  /** Paints until the renderer has nothing left to do. */
  const paintAll = () => {
    for (let jobs = waiting(); jobs.length > 0; jobs = waiting()) jobs.forEach(deliver);
  };
  /** The part of the column on screen now, in units. */
  const seen = () => layer.visible();
  /**
   * The share in percent of the points that were on screen in `before` and are on the page
   * column which a painted, visible tile covers now. See the top of this file.
   */
  const cover = (before: ReturnType<typeof seen>): number => {
    const m = /translate\((-?[\d.e-]+)px, (-?[\d.e-]+)px\)(?: scale\(([\d.e-]+)\))?/.exec(
      stage.style['transform'] ?? '',
    );
    if (!m) throw new Error(`no transform: ${stage.style['transform']}`);
    const tx = Number(m[1]);
    const ty = Number(m[2]);
    const k = Number(m[3] ?? 1);
    const now = seen();
    const unit = (now.x1 - now.x0) / w;
    const shown = tiles()
      .filter((t) => t.style['visibility'] !== 'hidden' && t.painted)
      .map((t) => {
        const left = px(t.style['left']);
        const topPx = px(t.style['top']);
        return [left, topPx, left + px(t.style['width']), topPx + px(t.style['height'])] as const;
      });
    let all = 0;
    let hit = 0;
    for (let y = 4; y < h; y += 16) {
      for (let x = 4; x < w; x += 16) {
        const ux = now.x0 + x * unit;
        const uy = now.y0 + y * unit;
        if (ux < 0 || ux > PAGE_WIDTH || uy < 0 || uy > COLUMN) continue;
        if (ux < before.x0 || ux > before.x1 || uy < before.y0 || uy > before.y1) continue;
        all += 1;
        const sx = (x - tx) / k;
        const sy = (y - ty) / k;
        if (shown.some(([l, t, r, b]) => l <= sx && sx < r && t <= sy && sy < b)) hit += 1;
      }
    }
    if (all === 0) throw new Error('no point of the page on screen');
    return (100 * hit) / all;
  };
  const bytes = () => layer.stats().bytes;
  /** The tiles of the scale on screen that meet the screen: what a zoom must not take away. */
  const onScreen = () => tiles().filter((t) => t.style['visibility'] !== 'hidden').length;
  return { stage, layer, fit, at, tiles, waiting, deliver, paintAll, seen, cover, bytes, onScreen };
}

describe.each(SCREENS)('a zoom on $name', (screen) => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  /** Zooms, lets the view settle, then paints the new tiles one by one; the lowest cover. */
  function zoomAndWatch(s: ReturnType<typeof setup>, factors: number[]) {
    const before = s.seen();
    const keep = s.tiles().length * TILE_BYTES;
    let low = s.cover(before);
    let peak = s.bytes();
    const note = () => {
      low = Math.min(low, s.cover(before));
      peak = Math.max(peak, s.bytes());
    };
    for (const f of factors) {
      s.layer.setView(s.at(s.fit * f));
      note();
      vi.advanceTimersByTime(200);
      note();
    }
    let steps = 0;
    for (let jobs = s.waiting(); jobs.length > 0; jobs = s.waiting()) {
      for (const job of jobs) {
        s.deliver(job);
        steps += 1;
        note();
      }
    }
    return { before, low, peak, keep, steps };
  }

  it.each([
    ['in by one step', [1.25]],
    ['in by two steps, the second before the first is painted', [1.25, 1.5]],
    ['out by one step', [0.8]],
    ['in and out again before anything is painted', [1.25, 1]],
  ])('keeps the screen covered while zooming %s', (_name, factors) => {
    const s = setup(screen);
    s.paintAll();
    expect(s.stage.dataset['tiles']).toBe('ready');
    expect(s.cover(s.seen())).toBe(100);
    const { low, peak, keep, steps } = zoomAndWatch(s, factors);
    if (process.env['TILE_REPORT']) {
      console.log(
        `${screen.name} | ${_name} | lowest cover ${low.toFixed(1)} % | peak ${(peak / MIB).toFixed(0)} MiB | jobs ${steps}`,
      );
    }
    // Never less on screen than before the zoom, at any moment of it.
    expect(low).toBe(100);
    // At the end: only the tiles of the new zoom, all of them to be seen.
    expect(s.stage.dataset['tiles']).toBe('ready');
    expect(s.cover(s.seen())).toBe(100);
    expect(s.tiles().every((t) => t.style['visibility'] !== 'hidden')).toBe(true);
    expect(new Set(s.tiles().map((t) => t.style['width'])).size).toBe(1);
    // Memory: the budget, or the screen where one screen is more than the budget, plus for
    // the time of the switch the tiles that were on screen before it.
    const settled = Math.max(screen.budget, s.bytes());
    expect(peak).toBeLessThanOrEqual(settled + keep);
    expect(s.bytes()).toBeLessThanOrEqual(settled);
  });

  it('keeps the screen covered when the pen comes down before the new tiles are there', () => {
    const s = setup(screen);
    s.paintAll();
    const before = s.seen();
    s.layer.setView(s.at(s.fit * 1.25));
    vi.advanceTimersByTime(200);
    // Two of the new tiles arrive, then the pen comes down and stays for five seconds while
    // the renderer finishes.
    const jobs = s.waiting();
    expect(jobs.length).toBeGreaterThan(2);
    jobs.slice(0, 2).forEach(s.deliver);
    s.layer.setFrozen(true);
    const frozen = s.tiles().length;
    expect(s.cover(before)).toBe(100);
    for (const job of jobs.slice(2)) {
      s.deliver(job);
      expect(s.cover(before)).toBe(100);
    }
    vi.advanceTimersByTime(5000);
    expect(s.cover(before)).toBe(100);
    // No element came or went under the pen.
    expect(s.tiles().length).toBe(frozen);
    // At the lift the sharp tiles show.
    s.layer.setFrozen(false);
    s.paintAll();
    expect(s.cover(s.seen())).toBe(100);
    expect(s.stage.dataset['tiles']).toBe('ready');
    expect(new Set(s.tiles().map((t) => t.style['width'])).size).toBe(1);
  });

  it('keeps within the budget what is off the screen', () => {
    const s = setup(screen);
    s.paintAll();
    // A long scroll at one zoom: tiles pile up behind the view.
    for (let i = 1; i <= 60; i++) {
      s.layer.setView({ ...s.at(s.fit), y: 3000 + i * 400 });
      s.paintAll();
    }
    const range = s.tiles().filter((t) => t.style['visibility'] !== 'hidden').length;
    expect(s.bytes()).toBeLessThanOrEqual(Math.max(screen.budget, range * TILE_BYTES));
    expect(s.cover(s.seen())).toBe(100);
  });
});
