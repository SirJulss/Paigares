// Paints finished ink: paper, highlighters under the ink, then the ink, from the outlines of the
// Rust core. The same class runs in the tile worker and, where workers cannot draw, on the main
// thread in slices.

import type { Paper } from '@paigares/api';
import { boxesMeet, replayPath, type Box, type InkCore } from '../wasm/core';
import { drawPaper, type Ctx2D, type PageBox } from './paper';
import type { PaintJob, StrokePut } from './protocol';
import { fillOf, type InkTheme } from './theme';

interface Stroke {
  bytes: Uint8Array;
  xf: StrokePut['xf'];
  colour: number | undefined;
  colourCustom: [number, number, number, number] | undefined;
  width: number | undefined;
  bounds: Box;
  /** The outline, built at the first paint. */
  path: Path2D | undefined;
  tool: number;
  /** The stroke's own colour byte and custom colour. */
  ownColour: number;
  custom: [number, number, number, number];
  opacity: number;
}

/** Strokes whose larger side is below this many device px are not painted. */
const MIN_VISIBLE_PX = 0.5;

export class RenderCore {
  readonly #core: InkCore;
  #theme: InkTheme | undefined;
  #paper: Paper = { pattern: 'grid', format: 'a4' };
  #pages: PageBox[] = [];
  readonly #strokes = new Map<number, Map<number, Stroke>>();
  readonly #hidden = new Map<number, Set<number>>();

  constructor(core: InkCore) {
    this.#core = core;
  }

  setTheme(theme: InkTheme): void {
    this.#theme = theme;
  }

  setLayout(paper: Paper, pages: PageBox[]): void {
    this.#paper = paper;
    this.#pages = pages;
  }

  putStrokes(page: number, put: readonly StrokePut[], remove: readonly number[]): void {
    let strokes = this.#strokes.get(page);
    if (!strokes) {
      strokes = new Map();
      this.#strokes.set(page, strokes);
    }
    for (const handle of remove) strokes.delete(handle);
    for (const p of put) {
      const old = strokes.get(p.handle);
      const bytes = p.bytes ?? old?.bytes;
      if (!bytes) continue;
      // Only the fill changes when bytes, transform and width stay: keep the outline.
      const sameShape =
        old !== undefined &&
        p.bytes === undefined &&
        old.width === p.width &&
        sameMatrix(old.xf, p.xf);
      strokes.set(p.handle, {
        bytes,
        xf: p.xf,
        colour: p.colour,
        colourCustom: p.custom,
        width: p.width,
        bounds: p.bounds,
        path: sameShape ? old.path : undefined,
        tool: sameShape ? old.tool : 0,
        ownColour: sameShape ? old.ownColour : 0,
        custom: sameShape ? old.custom : [0, 0, 0, 0],
        opacity: sameShape ? old.opacity : 1,
      });
    }
  }

  dropPage(page: number): void {
    this.#strokes.delete(page);
    this.#hidden.delete(page);
  }

  setHidden(page: number, handles: readonly number[]): void {
    if (handles.length === 0) this.#hidden.delete(page);
    else this.#hidden.set(page, new Set(handles));
  }

  #outline(s: Stroke): Path2D {
    if (s.path) return s.path;
    const path = new Path2D();
    try {
      const o = this.#core.outline(s.bytes, s.xf, s.width);
      replayPath(path, o.path);
      s.tool = o.tool;
      s.ownColour = o.colour;
      s.custom = o.custom;
      s.opacity = o.opacity;
    } catch {
      // A stroke this build cannot draw (a newer render profile) stays invisible.
    }
    s.path = path;
    return path;
  }

  /**
   * Paints a job into `ctx`. A generator, so the main thread can stop between strokes: it
   * yields whenever `pause()` says the slice is over. The canvas is complete only when the
   * generator is done.
   */
  *paint(ctx: Ctx2D, job: PaintJob, pause?: () => boolean): Generator<void, void, void> {
    const theme = this.#theme;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    ctx.clearRect(0, 0, job.w, job.h);
    if (!theme) return;
    const view: Box = {
      x0: job.x,
      y0: job.y,
      x1: job.x + job.w / job.scale,
      y1: job.y + job.h / job.scale,
    };
    const pages = this.#pages.filter(
      (p) =>
        (job.page === undefined || job.page === p.page) &&
        p.top < view.y1 &&
        p.top + p.height > view.y0,
    );
    for (const page of pages) {
      drawPaper(ctx, theme, this.#paper, page, job.x, job.y, job.scale, job.w, job.h);
    }
    const ox = Math.round(job.x * job.scale);
    const oy = Math.round(job.y * job.scale);
    // Highlighters go under all ink of the page, so they are painted first.
    for (const under of [true, false]) {
      for (const page of pages) {
        const strokes = this.#strokes.get(page.page);
        if (!strokes) continue;
        const hidden = this.#hidden.get(page.page);
        const local: Box = {
          x0: view.x0,
          y0: view.y0 - page.top,
          x1: view.x1,
          y1: view.y1 - page.top,
        };
        ctx.setTransform(job.scale, 0, 0, job.scale, -ox, page.top * job.scale - oy);
        for (const [handle, s] of strokes) {
          if (hidden?.has(handle) || !boxesMeet(s.bounds, local)) continue;
          const size = Math.max(s.bounds.x1 - s.bounds.x0, s.bounds.y1 - s.bounds.y0);
          if (size * job.scale < MIN_VISIBLE_PX) continue;
          const path = this.#outline(s);
          const fill = fillOf(
            theme,
            s.tool,
            s.colour ?? s.ownColour,
            s.colourCustom ?? s.custom,
            s.opacity,
          );
          if (fill.under !== under) continue;
          ctx.globalAlpha = fill.alpha;
          ctx.globalCompositeOperation = fill.blend;
          ctx.fillStyle = fill.colour;
          ctx.fill(path);
          if (pause?.()) {
            yield;
            // Another job may have used the context meanwhile.
            ctx.setTransform(job.scale, 0, 0, job.scale, -ox, page.top * job.scale - oy);
          }
        }
      }
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
  }
}

function sameMatrix(a: StrokePut['xf'], b: StrokePut['xf']): boolean {
  if (a === undefined || b === undefined) return a === b;
  return a.every((v, i) => v === b[i]);
}
