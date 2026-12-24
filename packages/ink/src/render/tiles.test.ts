import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { scaleOf } from '../units';
import type { PaintJob, ToRenderer } from './protocol';
import { TILE_PX, TileLayer } from './tiles';

type Style = Record<string, string>;

/** Just enough of an element for the tile layer: a style, children and a document. */
class FakeElement {
  readonly style: Style = {};
  readonly dataset: Record<string, string> = {};
  readonly children: FakeElement[] = [];
  parent: FakeElement | undefined;
  width = 0;
  height = 0;
  readonly ownerDocument: { createElement: (tag: string) => FakeElement };

  constructor(doc?: { createElement: (tag: string) => FakeElement }) {
    this.ownerDocument = doc ?? { createElement: () => new FakeElement(this.ownerDocument) };
  }

  getContext(): object {
    return { globalCompositeOperation: 'source-over', drawImage() {} };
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

const DPR = 2;
const px = (v: string | undefined) => Number.parseFloat(v ?? 'NaN');

function setup(view = { x: 0, y: 0, zoom: 1 }, dpr = DPR) {
  const stage = new FakeElement();
  const sent: ToRenderer[] = [];
  const layer = new TileLayer(stage as unknown as HTMLElement, (m) => sent.push(m), {
    budget: 256 * TILE_PX * TILE_PX * 4,
  });
  // The view first: before the viewport is known no tile is made.
  layer.setView(view);
  layer.setViewport(800, 600, dpr, 5000);
  const others = [layer.units, layer.underlay] as unknown as FakeElement[];
  /** The sharp tiles; the coarse picture lies in its own element. */
  const tiles = () => stage.children.filter((c) => !others.includes(c));
  /** Delivers every job sent so far, or the ones `pick` keeps, as the renderer would. */
  const paint = (pick: (job: PaintJob) => boolean = () => true, rev = 0) => {
    const jobs = sent.flatMap((m) => (m.type === 'paint' ? m.jobs : []));
    for (const job of jobs.filter(pick)) {
      layer.receive({ type: 'painted', key: job.key, rev, image: {} as HTMLCanvasElement });
    }
  };
  /** The tiles that meet the screen, for a view at (0, 0); the others wait beside it. */
  const onScreen = () =>
    tiles().filter((t) => px(t.style['left']) < 800 && px(t.style['top']) < 600);
  return { stage, layer, tiles, onScreen, sent, paint };
}

const invisible = (t: FakeElement) => t.style['visibility'] === 'hidden';

/** Whether a CSS length lands on a whole device pixel. */
function onDevicePixel(v: string | undefined): boolean {
  const d = px(v) * DPR;
  return Math.abs(d - Math.round(d)) < 1e-6;
}

describe('the tile layer', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  // #24: on R1, WebKitGTK painting on the CPU showed the paper through a 1 px seam at every
  // tile edge while the stage scaled its tiles, at any zoom other than the one they sat 1:1 at.
  it('shows settled tiles without a scale, 1:1 on whole device pixels', () => {
    for (const zoom of [1, 1.25, 1.5625, 2.06, 0.839]) {
      const { stage, tiles } = setup({ x: 37.3, y: 211.7, zoom });
      expect(stage.style['transform']).not.toContain('scale');
      expect(tiles().length).toBeGreaterThan(0);
      for (const t of tiles()) {
        expect(t.width).toBe(TILE_PX);
        expect(t.style['width']).toBe(`${TILE_PX / DPR}px`);
        expect(t.style['height']).toBe(`${TILE_PX / DPR}px`);
        for (const side of ['left', 'top']) {
          expect(onDevicePixel(t.style[side]), `${side} ${t.style[side]} at zoom ${zoom}`).toBe(
            true,
          );
        }
      }
    }
  });

  it('stretches the old tiles until the new zoom settles, then lays them out again', () => {
    const { stage, layer, tiles } = setup();
    expect(stage.style['transform']).toBe('translate(0px, 0px)');
    layer.setView({ x: 0, y: 0, zoom: 1.25 });
    expect(stage.style['transform']).toBe('translate(0px, 0px) scale(1.25)');
    vi.advanceTimersByTime(150);
    expect(stage.style['transform']).toBe('translate(0px, 0px)');
    // The tiles of zoom 1 stay until the new ones are painted, laid out at the new zoom.
    const widths = new Set(tiles().map((t) => t.style['width']));
    expect(widths).toContain(`${(TILE_PX / DPR) * 1.25}px`);
    expect(widths).toContain(`${TILE_PX / DPR}px`);
  });

  it('keeps what is laid out in units at the zoom of the tiles', () => {
    const { layer } = setup({ x: 0, y: 0, zoom: 1.5 });
    const units = layer.units as unknown as FakeElement;
    expect(units.style['transform']).toBe(`scale(${(scaleOf(1.5) * DPR) / DPR})`);
  });

  it('lays the tiles out again when the pixel ratio changes at the same zoom', () => {
    // At 1.25 a tile is 409.6 CSS px; at 1.5 that would be 614.4 device px, off the grid.
    const { layer, tiles } = setup({ x: 0, y: 0, zoom: 1 }, 1.25);
    expect(tiles().length).toBeGreaterThan(0);
    layer.setViewport(800, 600, 1.5, 5000);
    for (const t of tiles()) {
      for (const side of ['left', 'top', 'width', 'height']) {
        const d = px(t.style[side]) * 1.5;
        expect(Math.abs(d - Math.round(d)), `${side} ${t.style[side]}`).toBeLessThan(1e-6);
      }
    }
  });

  it('settles a zoom that came while the pen was down at the lift', () => {
    const { stage, layer } = setup();
    layer.setFrozen(true);
    layer.setView({ x: 0, y: 0, zoom: 1.5 });
    vi.advanceTimersByTime(500);
    // No layout while the pen is down: the old tiles stretch.
    expect(stage.style['transform']).toBe('translate(0px, 0px) scale(1.5)');
    layer.setFrozen(false);
    expect(stage.style['transform']).toBe('translate(0px, 0px)');
    expect(layer.units.style.transform).toBe(`scale(${scaleOf(1.5)})`);
  });

  // Editor review of 20 December 2026: a lecture opens at the zoom its page fits at, and its
  // first screen was a patchwork of sharp new tiles and stretched old ones, with seams and line
  // weights that jumped, until the last new tile came.
  it('shows the tiles of a new zoom together, once the screen is painted at it', () => {
    const { stage, layer, tiles, onScreen, paint } = setup();
    paint();
    expect(stage.dataset['tiles']).toBe('ready');
    const before = new Set(tiles());
    layer.setView({ x: 0, y: 0, zoom: 1.25 });
    expect(stage.dataset['tiles']).toBe('painting');
    vi.advanceTimersByTime(150);
    const fresh = tiles().filter((t) => !before.has(t));
    expect(fresh.length).toBeGreaterThan(1);
    expect(fresh.every((t) => t.style['visibility'] === 'hidden')).toBe(true);
    // All but the top-left one painted: still only the old tiles to be seen.
    const isNew = (job: PaintJob) => job.scale === DPR * scaleOf(1.25);
    paint((job) => isNew(job) && !job.key.endsWith(':0:0'));
    const visible = () => tiles().filter((t) => t.style['visibility'] !== 'hidden');
    expect(visible().every((t) => before.has(t))).toBe(true);
    expect(stage.dataset['tiles']).toBe('painting');
    expect(layer.covered({ x0: 0, y0: 0, x1: 10, y1: 10 }, 0)).toBe(false);
    // The last one: the new tiles show, the old ones go, in the same step.
    paint();
    expect(tiles().every((t) => !before.has(t))).toBe(true);
    expect(onScreen().some(invisible)).toBe(false);
    expect(new Set(tiles().map((t) => t.style['width']))).toEqual(new Set([`${TILE_PX / DPR}px`]));
    expect(stage.dataset['tiles']).toBe('ready');
    expect(layer.covered({ x0: 0, y0: 0, x1: 10, y1: 10 }, 0)).toBe(true);
  });

  it('shows new tiles at once where no tile of the old zoom is left', () => {
    const { layer, onScreen } = setup({ x: 0, y: 0, zoom: 1 });
    // Nothing painted, nothing kept: the first tiles of a view are never hidden.
    expect(onScreen().length).toBeGreaterThan(0);
    expect(onScreen().some(invisible)).toBe(false);
    layer.setView({ x: 0, y: 0, zoom: 2 }, true);
    expect(onScreen().some(invisible)).toBe(true);
  });

  it('adds and removes no tile while the pen is down, and shows the new zoom at the lift', () => {
    const { layer, tiles, onScreen, paint } = setup();
    paint();
    layer.setView({ x: 0, y: 0, zoom: 1.5 }, true);
    paint();
    const shown = tiles().filter((t) => t.style['visibility'] !== 'hidden').length;
    layer.setFrozen(true);
    layer.setView({ x: 0, y: 0, zoom: 1 }, true);
    expect(tiles().filter((t) => t.style['visibility'] !== 'hidden').length).toBe(shown);
    layer.setFrozen(false);
    paint();
    expect(onScreen().length).toBeGreaterThan(0);
    expect(onScreen().some(invisible)).toBe(false);
  });

  // The owner's third test on R1: WebKitGTK shows a canvas empty that it had shown before, once
  // it leaves the rendering and comes back.
  it('keeps the tiles beside the screen in the rendering, invisible', () => {
    const { layer, tiles, onScreen, paint } = setup();
    paint();
    const waiting = () => tiles().filter((t) => !onScreen().includes(t));
    expect(waiting().length).toBeGreaterThan(0);
    expect(waiting().every(invisible)).toBe(true);
    for (const y of [300, 600, 300, 0]) {
      layer.setView({ x: 0, y, zoom: 1 });
      paint();
      expect(tiles().every((t) => t.style['display'] !== 'none')).toBe(true);
    }
    expect(waiting().every(invisible)).toBe(true);
    expect(onScreen().some(invisible)).toBe(false);
  });

  // #28: a zoom there and back lands a rounding error away from where it was; the tiles found
  // by their key were pruned as tiles of another scale, and the page showed bare sheets.
  it('keeps the tiles of a zoom there and back that lands a rounding error away', () => {
    const z1 = 1.1;
    const z2 = z1 * Math.exp(0.25);
    const z3 = z2 * Math.exp(-0.25);
    expect(z3).not.toBe(z1);
    const { layer, tiles, paint } = setup({ x: 0, y: 0, zoom: z1 });
    paint();
    layer.setView({ x: 0, y: 0, zoom: z2 });
    vi.advanceTimersByTime(150);
    layer.setView({ x: 0, y: 0, zoom: z3 });
    vi.advanceTimersByTime(150);
    expect(tiles().length).toBeGreaterThan(0);
    expect(layer.covered({ x0: 0, y0: 0, x1: 10, y1: 10 }, 0)).toBe(true);
  });
});
