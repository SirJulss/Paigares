// The overlay canvas above the ink: the lasso while it is drawn, the selection (its strokes with
// a soft outline in the lasso colour, a dashed frame and handles), and the eraser's outline. Canvas drawing only, inside dirty rectangles.

import type { InkTheme } from './theme';

/** Half the edge of a selection handle in CSS px. */
export const HANDLE_PX = 5;

/** Opacity of the selection's halo: a soft accent outline that leaves the ink readable. */
const HALO_ALPHA = 0.45;

/** Width of the selection's halo beyond the strokes, in CSS px. */
export const HALO_PX = 2;

interface Rect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** What the overlay shows of a selection, in device px. */
export interface SelectionPicture {
  /** The selected strokes, pre-rendered; drawn into `box`. */
  sprite: CanvasImageSource | undefined;
  /**
   * The selected strokes widened and filled with the lasso colour, `pad` px of the image beyond
   * the sprite on each side. Drawn under the sprite, so the selection marks its own strokes and
   * not the unselected ink that crosses its box (fresh round, 13 December 2026).
   */
  halo?: { image: CanvasImageSource & { width: number }; pad: number } | undefined;
  /** Where the selection's bounds are now. */
  box: { x: number; y: number; w: number; h: number };
  /** Draw the frame and the corner handles (not while the selection is dragged). */
  frame: boolean;
  /** Opacity of the sprite: 1, or the pencil's and highlighter's. */
  alpha: number;
}

export class Overlay {
  readonly #canvas: HTMLCanvasElement;
  readonly #ctx: CanvasRenderingContext2D;
  #dpr = 1;
  #w = 0;
  #h = 0;
  /** Everything drawn since the last clear. */
  #dirty: Rect | undefined;
  #lassoLast: { x: number; y: number } | undefined;

  constructor(canvas: HTMLCanvasElement) {
    this.#canvas = canvas;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('the overlay canvas has no 2d context');
    this.#ctx = ctx;
  }

  resize(width: number, height: number, dpr: number): void {
    this.#w = width;
    this.#h = height;
    this.#dpr = dpr;
    this.#canvas.width = width;
    this.#canvas.height = height;
    this.#dirty = undefined;
    this.#lassoLast = undefined;
  }

  #touch(x0: number, y0: number, x1: number, y1: number): void {
    const pad = 2 * this.#dpr + 2;
    const r = {
      x0: Math.max(0, Math.floor(Math.min(x0, x1) - pad)),
      y0: Math.max(0, Math.floor(Math.min(y0, y1) - pad)),
      x1: Math.min(this.#w, Math.ceil(Math.max(x0, x1) + pad)),
      y1: Math.min(this.#h, Math.ceil(Math.max(y0, y1) + pad)),
    };
    const d = this.#dirty;
    this.#dirty = d
      ? {
          x0: Math.min(d.x0, r.x0),
          y0: Math.min(d.y0, r.y0),
          x1: Math.max(d.x1, r.x1),
          y1: Math.max(d.y1, r.y1),
        }
      : r;
  }

  /** Removes everything the overlay shows. */
  clear(): void {
    const d = this.#dirty;
    this.#lassoLast = undefined;
    if (!d) return;
    this.#ctx.setTransform(1, 0, 0, 1, 0, 0);
    this.#ctx.clearRect(d.x0, d.y0, d.x1 - d.x0, d.y1 - d.y0);
    this.#dirty = undefined;
  }

  /** Extends the lasso line to (x, y) in device px; the first call starts it. */
  lassoTo(theme: InkTheme, x: number, y: number): void {
    const from = this.#lassoLast;
    this.#lassoLast = { x, y };
    if (!from) return;
    const ctx = this.#ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.strokeStyle = theme.lasso;
    ctx.lineWidth = 1.5 * this.#dpr;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(from.x, from.y);
    ctx.lineTo(x, y);
    ctx.stroke();
    this.#touch(from.x, from.y, x, y);
  }

  /** Shows the selection, replacing whatever the overlay showed. */
  selection(theme: InkTheme, picture: SelectionPicture): void {
    this.clear();
    const ctx = this.#ctx;
    const { x, y, w, h } = picture.box;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    let halo = 0;
    const image = picture.halo?.image;
    if (picture.frame && picture.halo && image && w > 0 && h > 0) {
      // The halo image is the sprite plus `pad` on each side; scale it with the box.
      const inner = image.width - 2 * picture.halo.pad;
      halo = inner > 0 ? (picture.halo.pad * w) / inner : 0;
      ctx.globalAlpha = HALO_ALPHA;
      ctx.drawImage(image, x - halo, y - halo, w + 2 * halo, h + 2 * halo);
      ctx.globalAlpha = 1;
    }
    if (picture.sprite && w > 0 && h > 0) {
      ctx.globalAlpha = picture.alpha;
      ctx.drawImage(picture.sprite, x, y, w, h);
      ctx.globalAlpha = 1;
    }
    const pad = 4 * this.#dpr;
    const fx = Math.round(x - pad) + 0.5;
    const fy = Math.round(y - pad) + 0.5;
    const fw = Math.round(w + 2 * pad);
    const fh = Math.round(h + 2 * pad);
    ctx.strokeStyle = theme.lasso;
    ctx.lineWidth = this.#dpr;
    ctx.setLineDash([4 * this.#dpr, 3 * this.#dpr]);
    ctx.strokeRect(fx, fy, fw, fh);
    ctx.setLineDash([]);
    if (picture.frame) {
      const r = HANDLE_PX * this.#dpr;
      for (const [hx, hy] of [
        [fx, fy],
        [fx + fw, fy],
        [fx + fw, fy + fh],
        [fx, fy + fh],
      ] as const) {
        ctx.fillStyle = theme.paper;
        ctx.fillRect(hx - r, hy - r, 2 * r, 2 * r);
        ctx.strokeRect(hx - r, hy - r, 2 * r, 2 * r);
      }
    }
    const reach = Math.max(pad + HANDLE_PX * this.#dpr, halo);
    this.#touch(x - reach, y - reach, x + w + reach, y + h + reach);
  }

  /** Shows the eraser's outline at (x, y) with radius `r`, all in device px. */
  eraser(theme: InkTheme, x: number, y: number, r: number): void {
    this.clear();
    const ctx = this.#ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.strokeStyle = theme.lasso;
    ctx.lineWidth = this.#dpr;
    ctx.beginPath();
    ctx.arc(x, y, Math.max(1, r), 0, Math.PI * 2);
    ctx.stroke();
    this.#touch(x - r, y - r, x + r, y + r);
  }
}
