// Paints finished ink: paper, highlighters under the ink, then the ink, from the outlines of the
// Rust core. The same class runs in the tile worker and, where workers cannot draw, on the main
// thread in slices.

import type { Paper } from '@paigares/api';
import { PAGE_WIDTH } from '../units';
import { boxesMeet, replayPath, type Box, type InkCore } from '../wasm/core';
import { drawEdge, drawPaper, type Ctx2D, type PageBox } from './paper';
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
  /** The theme of pages with a picture under the ink: always light paper. */
  #light: InkTheme | undefined;
  /** The pictures under the ink (PDF slides), by page. */
  readonly #backdrops = new Map<number, ImageBitmap>();
  #paper: Paper = { pattern: 'grid', format: 'a4' };
  #pages: PageBox[] = [];
  readonly #strokes = new Map<number, Map<number, Stroke>>();
  readonly #hidden = new Map<number, Set<number>>();

  constructor(core: InkCore) {
    this.#core = core;
  }

  setTheme(theme: InkTheme, light?: InkTheme): void {
    this.#theme = theme;
    this.#light = light ?? theme;
  }

  /** The picture under a page's ink, or `null` to forget it (its memory goes at once). */
  setBackdrop(page: number, image: ImageBitmap | null): void {
    this.#backdrops.get(page)?.close();
    if (image) this.#backdrops.set(page, image);
    else this.#backdrops.delete(page);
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
    this.setBackdrop(page, null);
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
    const themeOf = (page: PageBox) => (page.backdrop && this.#light) || theme;
    const ox = Math.round(job.x * job.scale);
    const oy = Math.round(job.y * job.scale);
    for (const page of pages) {
      drawPaper(ctx, themeOf(page), this.#paper, page, job.x, job.y, job.scale, job.w, job.h);
      const image = job.picture ?? this.#backdrops.get(page.page);
      const at = page.backdrop;
      if (at) {
        // The picture over the paper and under all ink, on whole device pixels.
        const x0 = Math.round(at.x * job.scale) - ox;
        const y0 = Math.round((page.top + at.y) * job.scale) - oy;
        const x1 = Math.round((at.x + at.w) * job.scale) - ox;
        const y1 = Math.round((page.top + at.y + at.h) * job.scale) - oy;
        if (x1 > 0 && y1 > 0 && x0 < job.w && y0 < job.h) {
          if (image) {
            ctx.imageSmoothingEnabled = true;
            ctx.imageSmoothingQuality = 'high';
            ctx.drawImage(image, x0, y0, x1 - x0, y1 - y0);
          } else {
            // Until it is here its place is plain paper: rules say that one writes there.
            ctx.fillStyle = themeOf(page).paper;
            ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
          }
        }
      }
      drawEdge(ctx, themeOf(page), this.#paper, page, job.x, job.y, job.scale, job.w, job.h);
    }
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
            themeOf(page),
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
    if (job.inside) {
      ctx.globalCompositeOperation = 'destination-in';
      ctx.beginPath();
      for (const page of pages) {
        // Of the colour only its full opacity counts: it cuts the picture to the pages.
        ctx.fillStyle = themeOf(page).paper;
        const y0 = Math.round(page.top * job.scale) - oy + 1;
        const y1 = Math.round((page.top + page.height) * job.scale) - oy - 1;
        ctx.rect(1 - ox, y0, Math.round(PAGE_WIDTH * job.scale) - 2, y1 - y0);
      }
      ctx.fill();
    }
    ctx.globalCompositeOperation = 'source-over';
  }
}

function sameMatrix(a: StrokePut['xf'], b: StrokePut['xf']): boolean {
  if (a === undefined || b === undefined) return a === b;
  return a.every((v, i) => v === b[i]);
}
