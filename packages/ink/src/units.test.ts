import { describe, expect, it } from 'vitest';
import { GRID_STEP, LINE_STEP } from './render/paper';
import {
  A4_HEIGHT,
  MAX_ZOOM,
  MIN_ZOOM,
  PAGE_WIDTH,
  PX_PER_UNIT,
  clampView,
  clampZoom,
  fitWidthZoom,
  panBy,
  scaleOf,
  zoomAround,
} from './units';

describe('a page that gets as narrow as the host', () => {
  it('does not jump into the middle', () => {
    const limits = { width: 1280, height: 750, columnHeight: 6000 };
    const fit = fitWidthZoom(1280);
    for (const x of [-500, 0, 500]) {
      let last: number | undefined;
      for (let zoom = fit * 1.1; zoom > fit * 0.95; zoom -= fit / 2000) {
        const view = clampView({ x, y: 0, zoom }, limits);
        // Where the page's left edge is, in CSS px.
        const left = -view.x * scaleOf(zoom);
        if (last !== undefined) expect(Math.abs(left - last)).toBeLessThan(3);
        last = left;
      }
    }
  });
});

describe('units', () => {
  it('a page is A4: 210 by 297 mm, and the rules are 5 and 8 mm', () => {
    expect(PAGE_WIDTH * PX_PER_UNIT).toBeCloseTo((210 / 25.4) * 96, 6);
    expect(A4_HEIGHT).toBeCloseTo(1414.2857, 3);
    expect(GRID_STEP).toBeCloseTo(23.8095, 3);
    expect(LINE_STEP).toBeCloseTo(38.0952, 3);
  });

  it('zoom stays between 0.25 and 6', () => {
    expect(clampZoom(0.01)).toBe(MIN_ZOOM);
    expect(clampZoom(99)).toBe(MAX_ZOOM);
    expect(clampZoom(Number.NaN)).toBe(1);
    expect(clampZoom(2)).toBe(2);
    expect(fitWidthZoom(793.7007874 + 32, 16)).toBeCloseTo(1, 6);
    expect(fitWidthZoom(10)).toBe(MIN_ZOOM);
  });

  it('zooming keeps the point under the fingers in place', () => {
    const view = { x: 100, y: 200, zoom: 1 };
    const next = zoomAround(view, 2, 300, 150);
    const before = { x: view.x + 300 / scaleOf(1), y: view.y + 150 / scaleOf(1) };
    const after = { x: next.x + 300 / scaleOf(2), y: next.y + 150 / scaleOf(2) };
    expect(after.x).toBeCloseTo(before.x, 9);
    expect(after.y).toBeCloseTo(before.y, 9);
    // At the limit the view does not move.
    expect(zoomAround({ ...view, zoom: MAX_ZOOM }, 2, 300, 150)).toEqual({
      ...view,
      zoom: MAX_ZOOM,
    });
  });

  it('panning moves the content with the finger', () => {
    const next = panBy({ x: 0, y: 100, zoom: 2 }, 0, 40);
    expect(next.y).toBeCloseTo(100 - 40 / scaleOf(2), 9);
  });

  it('the column cannot leave the screen', () => {
    const limits = { columnHeight: 3000, width: 1000, height: 800 };
    // Narrower than the host: centred.
    const centred = clampView({ x: 500, y: 0, zoom: 1 }, limits);
    expect(centred.x).toBeCloseTo((PAGE_WIDTH - 1000 / PX_PER_UNIT) / 2, 6);
    // Wider than the host: stops at the edges.
    expect(clampView({ x: -500, y: 0, zoom: 4 }, limits).x).toBe(-24);
    expect(clampView({ x: 5000, y: 0, zoom: 4 }, limits).x).toBeCloseTo(
      PAGE_WIDTH + 24 - 1000 / scaleOf(4),
      6,
    );
    expect(clampView({ x: 0, y: -900, zoom: 1 }, limits).y).toBe(-24);
    expect(clampView({ x: 0, y: 9000, zoom: 1 }, limits).y).toBeCloseTo(
      3000 + 24 - 800 / PX_PER_UNIT,
      6,
    );
    // A column shorter than the screen stays at the top.
    expect(clampView({ x: 0, y: 50, zoom: 1 }, { ...limits, columnHeight: 100 }).y).toBe(-24);
  });

  /** The desk left and right of the page in CSS px, for a view of a host `width` px wide. */
  const gutters = (view: { x: number; zoom: number }, width: number) => {
    const s = scaleOf(view.zoom);
    return { left: -view.x * s, right: width - (PAGE_WIDTH - view.x) * s };
  };

  it('a page fitted to the width has the same margin on both sides, at every width', () => {
    // The beauty round of 13 December 2026: from about 700 px on the page sat at x = 2 with a
    // strip of 30 px on its right.
    for (const width of [360, 412, 600, 699, 700, 800, 1280, 1366, 1920, 2560, 3840]) {
      const limits = { columnHeight: 3000, width, height: 800 };
      const view = clampView({ x: 0, y: 0, zoom: fitWidthZoom(width, 16) }, limits);
      const { left, right } = gutters(view, width);
      expect(left, `left at ${width}`).toBeCloseTo(16, 6);
      expect(right, `right at ${width}`).toBeCloseTo(16, 6);
    }
  });

  it('a page narrower than the host is centred wherever the view was', () => {
    for (const width of [412, 800, 1280, 1920]) {
      const limits = { columnHeight: 3000, width, height: 800 };
      const fit = fitWidthZoom(width);
      for (const zoom of [fit, fit * 0.99, fit * 0.8, fit * 0.5, MIN_ZOOM]) {
        for (const x of [-500, 0, 37, 5000]) {
          const { left, right } = gutters(clampView({ x, y: 0, zoom }, limits), width);
          expect(left, `${width} px, zoom ${zoom}, from ${x}`).toBeCloseTo(right, 6);
          expect(left).toBeGreaterThanOrEqual(-1e-9);
        }
      }
    }
  });

  it('a page pushed aside stays there at every zoom and never leaves the screen', () => {
    for (const width of [412, 1280, 1920]) {
      const limits = { columnHeight: 3000, width, height: 800 };
      for (const zoom of [MIN_ZOOM, fitWidthZoom(width, 16), 3]) {
        const s = scaleOf(zoom);
        const page = PAGE_WIDTH * s;
        const centre = (PAGE_WIDTH - width / s) / 2;
        const put = centre + 40 / s;
        expect(clampView({ x: put, y: 0, zoom }, limits, true).x).toBeCloseTo(put, 9);
        const least = Math.min(page, width) / 4;
        for (const x of [-90_000, 90_000]) {
          const view = clampView({ x, y: 0, zoom }, limits, true);
          const seen = Math.min(width, page - view.x * s) - Math.max(0, -view.x * s);
          expect(seen, `${width} px, zoom ${zoom}, from ${x}`).toBeCloseTo(least, 6);
        }
      }
    }
  });
});
