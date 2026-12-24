// The live layer: the stroke under the pen, on a `desynchronized` canvas where the browser has
// one. Per pen event it draws only what the core returns for the new samples:
//
// - the committed piece (the part of the outline that can no longer change) goes once into a
//   hidden canvas, so no edge is painted twice and the stroke looks as it will in its tile;
// - the tip (the last points up to the pen, and the prediction) is drawn on the visible canvas
//   over a copy of the hidden one, inside a small dirty rectangle.
//
// Finished strokes stay here ("parked") until their tiles show them. Nothing in this file
// touches the DOM after construction except `setStyle` and `resize`, which the engine calls
// only while the pen is up.

import { replayPath, type Box, type LiveDelta } from '../wasm/core';
import type { Ctx2D } from './paper';

/** Maps page units to device px: `px = u * scale + (ox, oy)`. */
export interface PageMatrix {
  scale: number;
  ox: number;
  oy: number;
}

/** A finished stroke that is still shown on the live layer. */
export interface Parked {
  /** The page's handle. */
  page: number;
  /** The stroke's outline in page units. */
  path: Path2D;
  /** The box around its ink in page units. */
  box: Box;
  /** The same box in column units, to find the tiles it waits for. */
  column: Box;
  colour: string;
  /** The revision from which tiles contain the stroke. */
  rev: number;
}

/** Device px added around a dirty rectangle for antialiasing. */
const PAD = 2;

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

function createHidden(doc: Document, w: number, h: number): HTMLCanvasElement | OffscreenCanvas {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  const c = doc.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

export class LiveLayer {
  readonly #canvas: HTMLCanvasElement;
  readonly #ctx: CanvasRenderingContext2D;
  #hidden: HTMLCanvasElement | OffscreenCanvas;
  #hctx: Ctx2D;
  #w = 0;
  #h = 0;
  /** The stroke in progress. */
  #matrix: PageMatrix | undefined;
  #tip: Rect | undefined;
  #parked: Parked[] = [];
  /** Whether anything is drawn on the visible canvas. */
  #dirty = false;
  /** Whether anything is drawn on the hidden one. */
  #hiddenDirty = false;

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
    // `desynchronized` lets the browser show the canvas without waiting for the compositor.
    const ctx = canvas.getContext('2d', { desynchronized: true });
    if (!ctx) throw new Error('the live canvas has no 2d context');
    this.#ctx = ctx;
    this.#hidden = createHidden(canvas.ownerDocument, 1, 1);
    this.#hctx = this.#hiddenContext();
  }

  #hiddenContext(): Ctx2D {
    const ctx = this.#hidden.getContext('2d') as Ctx2D | null;
    if (!ctx) throw new Error('the live buffer has no 2d context');
    return ctx;
  }

  /** Whether the browser granted a low-latency canvas. */
  get desynchronized(): boolean {
    const attrs = this.#ctx.getContextAttributes?.();
    return attrs?.desynchronized === true;
  }

  /** Sizes both canvases in device px. Clears them; parked strokes are drawn again. */
  resize(width: number, height: number, matrixOf: (page: number) => PageMatrix | undefined): void {
    this.#w = width;
    this.#h = height;
    this.#canvas.width = width;
    this.#canvas.height = height;
    this.#hidden = createHidden(this.#canvas.ownerDocument, width, height);
    this.#hctx = this.#hiddenContext();
    this.redraw(matrixOf);
  }

  /**
   * How the whole layer is blended over the tiles: the pencil is slightly see-through, the
   * highlighter multiplies on light paper. The stroke itself is drawn opaque, so it never
   * darkens where it crosses itself. A DOM write: only on a tool change.
   */
  setStyle(opacity: number, blend: 'normal' | 'multiply' | 'lighten'): void {
    this.#canvas.style.opacity = String(opacity);
    this.#canvas.style.mixBlendMode = blend;
  }

  /** Whether a stroke is being drawn. */
  get active(): boolean {
    return this.#matrix !== undefined;
  }

  get parked(): readonly Parked[] {
    return this.#parked;
  }

  /** Starts a stroke on the page with the given matrix. */
  begin(matrix: PageMatrix, colour: string): void {
    this.#matrix = matrix;
    this.#tip = undefined;
    this.#hctx.setTransform(matrix.scale, 0, 0, matrix.scale, matrix.ox, matrix.oy);
    this.#hctx.fillStyle = colour;
    this.#ctx.fillStyle = colour;
  }

  #rect(box: Box, m: PageMatrix): Rect | undefined {
    if (box.x1 < box.x0 || box.y1 < box.y0) return undefined;
    const x0 = Math.max(0, Math.floor(box.x0 * m.scale + m.ox) - PAD);
    const y0 = Math.max(0, Math.floor(box.y0 * m.scale + m.oy) - PAD);
    const x1 = Math.min(this.#w, Math.ceil(box.x1 * m.scale + m.ox) + PAD);
    const y1 = Math.min(this.#h, Math.ceil(box.y1 * m.scale + m.oy) + PAD);
    return x1 > x0 && y1 > y0 ? { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } : undefined;
  }

  /** Draws what one batch of samples added. The only work per pen event. */
  draw(delta: LiveDelta): void {
    const m = this.#matrix;
    if (!m) return;
    const commit = this.#rect(delta.commitBounds, m);
    if (commit && delta.commit.length > 0) {
      this.#hctx.beginPath();
      replayPath(this.#hctx, delta.commit);
      this.#hctx.fill();
      this.#hiddenDirty = true;
    }
    const tip = this.#rect(delta.tipBounds, m);
    const ctx = this.#ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    // Repair where the old tip was, and copy the newly committed piece.
    for (const r of [this.#tip, commit, tip]) {
      if (!r) continue;
      ctx.clearRect(r.x, r.y, r.w, r.h);
      ctx.drawImage(this.#hidden, r.x, r.y, r.w, r.h, r.x, r.y, r.w, r.h);
    }
    if (tip && delta.tip.length > 0) {
      ctx.setTransform(m.scale, 0, 0, m.scale, m.ox, m.oy);
      ctx.beginPath();
      replayPath(ctx, delta.tip);
      ctx.fill();
    }
    this.#tip = tip;
    this.#dirty = true;
  }

  /**
   * Ends the stroke in progress. With `parked` it stays visible, drawn from its stored outline
   * (the same shape the committed pieces added up to); without, it disappears (a cancelled
   * stroke).
   */
  end(parked: Parked | undefined, matrixOf: (page: number) => PageMatrix | undefined): void {
    this.#matrix = undefined;
    this.#tip = undefined;
    if (parked) this.#parked.push(parked);
    this.redraw(matrixOf);
  }

  /**
   * Drops the parked strokes for which `baked` is true (their tiles show them now) and draws
   * the rest again. Returns whether any was dropped.
   */
  unpark(
    baked: (stroke: Parked) => boolean,
    matrixOf: (page: number) => PageMatrix | undefined,
  ): boolean {
    if (this.#parked.length === 0) return false;
    const rest = this.#parked.filter((p) => !baked(p));
    if (rest.length === this.#parked.length) return false;
    this.#parked = rest;
    this.redraw(matrixOf);
    return true;
  }

  /**
   * The pages were laid out again: `columnOf` answers each parked stroke's box in the new
   * column, or `undefined` for a stroke whose page is gone, which leaves the layer. The caller
   * draws the layer again.
   */
  move(columnOf: (stroke: Parked) => Box | undefined): void {
    this.#parked = this.#parked.filter((p) => {
      const column = columnOf(p);
      if (column) p.column = column;
      return column !== undefined;
    });
  }

  /** Clears both canvases and draws the parked strokes for the current view. */
  redraw(matrixOf: (page: number) => PageMatrix | undefined): void {
    if (this.#matrix) return;
    // Every step of a scroll comes here, nearly always with nothing drawn and nothing to draw:
    // clearing two canvases of the size of the screen would be most of the step's work.
    if (!this.#dirty && !this.#hiddenDirty && this.#parked.length === 0) return;
    const h = this.#hctx;
    h.setTransform(1, 0, 0, 1, 0, 0);
    h.clearRect(0, 0, this.#w, this.#h);
    for (const p of this.#parked) {
      const m = matrixOf(p.page);
      if (!m) continue;
      h.setTransform(m.scale, 0, 0, m.scale, m.ox, m.oy);
      h.fillStyle = p.colour;
      h.fill(p.path);
    }
    const ctx = this.#ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (this.#dirty || this.#parked.length > 0) {
      ctx.clearRect(0, 0, this.#w, this.#h);
      if (this.#parked.length > 0) ctx.drawImage(this.#hidden, 0, 0);
    }
    this.#dirty = this.#parked.length > 0;
    this.#hiddenDirty = this.#dirty;
  }
}
