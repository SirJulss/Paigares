// Finished ink on screen: 512 px tiles of the page column, painted by the renderer and moved
// by one CSS transform. Panning and zooming never repaint; after a zoom the tiles are painted
// again at the new scale once the view has been quiet for 150 ms.
//
// Tiles are laid out in CSS px of the scale they are shown at, on whole device pixels, inside
// the stage element. Once the tiles for a zoom are there the stage's transform is a translation
// alone, snapped to device pixels, so a tile is shown 1:1. Only between a zoom and the next
// settle does the stage scale (the tiles of the old zoom stretched to the new one). A stage that
// scales for good leaves its tiles' edges between device pixels: WebKitGTK, painting on the CPU
// and compositing on the GPU, then shows the paper through a 1 px seam at every tile edge (#24).
//
// The screen shows the tiles of one scale at a time. Tiles of a new zoom are made hidden and
// shown together, in the request that finds every one of them on screen painted, which is also
// when the old ones go. Shown one by one as they arrived, they made a patchwork of sharp and
// stretched tiles with seams and jumping line weights for as long as the renderer painted: on
// every lecture's first screen, which opens at the zoom the page fits at (editor review of
// 20 December 2026). The stage says `data-tiles="ready"` once its screen is painted at the
// current zoom and `painting` before; tools and tests wait for it.

import { PAGE_WIDTH, scaleOf, type ViewState } from '../units';
import { boxesMeet, type Box } from '../wasm/core';
import type { FromRenderer, PaintJob, Painted, ToRenderer } from './protocol';

/** Edge of a tile in device px. */
export const TILE_PX = 512;
/** Bytes of one tile's bitmap. */
export const TILE_BYTES = TILE_PX * TILE_PX * 4;
/** Bytes the tiles may hold unless the editor says otherwise: 48 MiB. */
export const DEFAULT_TILE_BUDGET = 48 * 1024 * 1024;
/** The view has to be quiet this long before tiles are painted at a new zoom, in ms. */
export const SETTLE_MS = 150;
/** Prefix of the job keys of tiles. */
export const TILE_KEY = 't:';
/** Tiles this many device px above and below the screen are painted ahead. */
const AHEAD_PX = 256;

interface Tile {
  key: string;
  ix: number;
  iy: number;
  /** Device px per unit this tile is painted at. */
  scale: number;
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D;
  /** The revision the tile shows; -1 before its first paint. */
  applied: number;
  /** The revision the tile has to show at least. */
  wanted: number;
  /** A result kept back while the pen is down (see `hold`). */
  held: { image: Painted; rev: number } | undefined;
  /** When the tile was last on screen (a counter, not a time). */
  seen: number;
}

export interface TileLayerOptions {
  /** Bytes the tiles may use: 48 MiB on desktops, 24 MiB on phones. */
  budget: number;
  /** Called after a tile showed new content. */
  onApplied?: () => void;
  /**
   * Asked for every result that arrives: `true` keeps it back until {@link TileLayer.release}.
   * The engine holds tiles that would show a stroke twice while it is still on the live layer.
   */
  hold?: (column: Box) => boolean;
}

export class TileLayer {
  readonly #stage: HTMLElement;
  readonly #send: (message: ToRenderer) => void;
  readonly #options: TileLayerOptions;
  readonly #tiles = new Map<string, Tile>();
  #view: ViewState = { x: 0, y: 0, zoom: 1 };
  #width = 0;
  #height = 0;
  #dpr = 1;
  #columnHeight = 0;
  /** Device px per unit of the tiles being shown. */
  #scale = 0;
  /** CSS px per unit in the stage's own coordinates: the zoom the tiles were laid out for. */
  #ref = 0;
  /** The device pixel ratio the tiles were laid out for: their edges sit on its pixels. */
  #refDpr = 0;
  /** Holds what is laid out in units (the page sheets), mapped to the stage's coordinates. */
  readonly #units: HTMLElement;
  #rev = 0;
  #frozen = false;
  #clock = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #settlePending = false;
  /** Device px per unit of the tiles that are visible; 0 before the first tile. */
  #shown = 0;
  /** The part of the column that was on screen when the visible scale was last the current one. */
  #shownBox: Box | undefined;
  /** What the stage's `data-tiles` says. */
  #state: 'painting' | 'ready' | undefined;

  constructor(stage: HTMLElement, send: (message: ToRenderer) => void, options: TileLayerOptions) {
    this.#stage = stage;
    this.#send = send;
    this.#options = options;
    this.#units = stage.ownerDocument.createElement('div');
    const s = this.#units.style;
    s.position = 'absolute';
    s.left = '0';
    s.top = '0';
    s.width = '0';
    s.height = '0';
    s.transformOrigin = '0 0';
    stage.prepend(this.#units);
  }

  /**
   * The element for what is laid out in column units below the tiles, such as the page sheets:
   * its children are positioned in units.
   */
  get units(): HTMLElement {
    return this.#units;
  }

  /** Device px per unit at the current zoom. */
  #target(): number {
    return scaleOf(this.#view.zoom) * this.#dpr;
  }

  /** The size of the host in CSS px, the device pixel ratio and the column's height in units. */
  setViewport(width: number, height: number, dpr: number, columnHeight: number): void {
    const rescale = dpr !== this.#dpr;
    this.#width = width;
    this.#height = height;
    this.#dpr = dpr;
    this.#columnHeight = columnHeight;
    if (rescale) this.#scale = 0;
    this.setView(this.#view);
  }

  /**
   * Moves the tiles to a view. Free of layout and paint: one transform on the stage. Tiles for
   * a new zoom follow after {@link SETTLE_MS}; `now` paints them at once.
   */
  setView(view: ViewState, now = false): void {
    this.#view = view;
    this.#place();
    if (this.#scale === 0 || now) {
      this.#settle();
    } else if (Math.abs(this.#target() - this.#scale) > 1e-9) {
      this.#settlePending = true;
      if (!this.#frozen) this.#mark(false);
      if (this.#timer !== undefined) clearTimeout(this.#timer);
      this.#timer = setTimeout(() => {
        this.#timer = undefined;
        this.#settle();
      }, SETTLE_MS);
    } else {
      this.#request();
    }
  }

  #settle(): void {
    if (this.#frozen) {
      this.#settlePending = true;
      return;
    }
    if (this.#timer !== undefined) clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#settlePending = false;
    this.#scale = this.#target();
    const ref = this.#scale / this.#dpr;
    if (ref !== this.#ref || this.#dpr !== this.#refDpr) {
      this.#ref = ref;
      this.#refDpr = this.#dpr;
      this.#units.style.transform = `scale(${ref})`;
      for (const t of this.#tiles.values()) this.#layOut(t);
      this.#place();
    }
    this.#request();
  }

  /** The stage's transform for the view: a translation, and a scale only until tiles settle. */
  #place(): void {
    const k = scaleOf(this.#view.zoom);
    const snap = (v: number) => Math.round(v * this.#dpr) / this.#dpr;
    const move = `translate(${snap(-this.#view.x * k)}px, ${snap(-this.#view.y * k)}px)`;
    const stretch = this.#ref > 0 ? k / this.#ref : 1;
    this.#stage.style.transform = Math.abs(stretch - 1) < 1e-9 ? move : `${move} scale(${stretch})`;
  }

  /** Column units to the stage's CSS px, rounded to a whole device pixel. */
  #px(u: number): number {
    return Math.round(u * this.#ref * this.#dpr) / this.#dpr;
  }

  /** Positions a tile's canvas in the stage's coordinates. */
  #layOut(t: Tile): void {
    const size = TILE_PX / t.scale;
    const left = this.#px(t.ix * size);
    const top = this.#px(t.iy * size);
    const s = t.canvas.style;
    s.left = `${left}px`;
    s.top = `${top}px`;
    s.width = `${this.#px((t.ix + 1) * size) - left}px`;
    s.height = `${this.#px((t.iy + 1) * size) - top}px`;
  }

  /** While frozen (the pen is down) no element is added or removed; canvases still update. */
  setFrozen(frozen: boolean): void {
    if (this.#frozen === frozen) return;
    this.#frozen = frozen;
    if (frozen) return;
    if (this.#settlePending && this.#timer === undefined) this.#settle();
    else this.#request();
  }

  /** The part of the column on screen, in units. */
  visible(): Box {
    const k = scaleOf(this.#view.zoom);
    return {
      x0: this.#view.x,
      y0: this.#view.y,
      x1: this.#view.x + this.#width / k,
      y1: this.#view.y + this.#height / k,
    };
  }

  #box(t: { ix: number; iy: number; scale: number }): Box {
    const size = TILE_PX / t.scale;
    return { x0: t.ix * size, y0: t.iy * size, x1: (t.ix + 1) * size, y1: (t.iy + 1) * size };
  }

  /** Tile indices at the shown scale that meet a column box, clipped to the page column. */
  #indices(area: Box): { x0: number; x1: number; y0: number; y1: number } | undefined {
    if (this.#scale <= 0) return undefined;
    const size = TILE_PX / this.#scale;
    const x0 = Math.max(area.x0, 0);
    const x1 = Math.min(area.x1, PAGE_WIDTH);
    const y0 = Math.max(area.y0, 0);
    const y1 = Math.min(area.y1, this.#columnHeight);
    if (x1 <= x0 || y1 <= y0) return undefined;
    return {
      x0: Math.floor(x0 / size),
      x1: Math.floor((x1 - 1e-9) / size),
      y0: Math.floor(y0 / size),
      y1: Math.floor((y1 - 1e-9) / size),
    };
  }

  #key(ix: number, iy: number): string {
    return `${TILE_KEY}${this.#scale.toFixed(6)}:${ix}:${iy}`;
  }

  /**
   * Whether two scales are the same for the tiles: equal in the six decimals of the keys. A zoom
   * there and back can land a rounding error away from where it was (#28).
   */
  #same(a: number, b: number): boolean {
    return a.toFixed(6) === b.toFixed(6);
  }

  #job(t: Tile): PaintJob {
    const size = TILE_PX / t.scale;
    return { key: t.key, x: t.ix * size, y: t.iy * size, scale: t.scale, w: TILE_PX, h: TILE_PX };
  }

  /**
   * Makes sure every tile on screen exists and is being painted, shows the tiles of the current
   * scale once the screen is painted at it, and removes what is not needed.
   */
  #request(): void {
    if (this.#frozen || this.#scale <= 0 || this.#width <= 0) return;
    const vis = this.visible();
    const ahead = AHEAD_PX / this.#scale;
    const range = this.#indices({ ...vis, y0: vis.y0 - ahead, y1: vis.y1 + ahead });
    const screen = this.#indices(vis);
    this.#clock += 1;
    const jobs: PaintJob[] = [];
    /** Every tile on screen has had its first paint. */
    let painted = true;
    /** Every tile on screen shows the revision it has to. */
    let current = true;
    if (this.#shown === 0) this.#shown = this.#scale;
    const hidden = !this.#same(this.#shown, this.#scale);
    if (!hidden) this.#shownBox = vis;
    if (range) {
      const doc = this.#stage.ownerDocument;
      for (let iy = range.y0; iy <= range.y1; iy++) {
        for (let ix = range.x0; ix <= range.x1; ix++) {
          const key = this.#key(ix, iy);
          let tile = this.#tiles.get(key);
          if (!tile) {
            const canvas = doc.createElement('canvas');
            canvas.width = TILE_PX;
            canvas.height = TILE_PX;
            const ctx = canvas.getContext('2d');
            if (!ctx) continue;
            canvas.style.position = 'absolute';
            canvas.style.pointerEvents = 'none';
            if (hidden) canvas.style.visibility = 'hidden';
            tile = {
              key,
              ix,
              iy,
              scale: this.#scale,
              canvas,
              ctx,
              applied: -1,
              wanted: this.#rev,
              held: undefined,
              seen: this.#clock,
            };
            this.#layOut(tile);
            this.#tiles.set(key, tile);
            this.#stage.appendChild(canvas);
            jobs.push(this.#job(tile));
          }
          tile.seen = this.#clock;
          const onScreen =
            screen !== undefined &&
            iy >= screen.y0 &&
            iy <= screen.y1 &&
            ix >= screen.x0 &&
            ix <= screen.x1;
          if (onScreen && tile.applied < 0) painted = false;
          if (onScreen && tile.applied < tile.wanted) current = false;
        }
      }
    }
    if (jobs.length > 0) this.#send({ type: 'paint', jobs });
    const switched = hidden && (painted || !this.#anyShown()) ? this.#show() : false;
    this.#prune(!hidden || switched);
    this.#mark(current && this.#same(this.#shown, this.#scale) && this.#timer === undefined);
    if (switched) this.#options.onApplied?.();
  }

  /** Whether a tile of the visible scale is left. */
  #anyShown(): boolean {
    for (const t of this.#tiles.values()) if (this.#same(t.scale, this.#shown)) return true;
    return false;
  }

  /** Shows the tiles of the current scale, all at once. */
  #show(): boolean {
    this.#shown = this.#scale;
    for (const t of this.#tiles.values()) {
      if (this.#same(t.scale, this.#scale)) t.canvas.style.visibility = '';
    }
    return true;
  }

  /** Writes `data-tiles` when it changes. */
  #mark(ready: boolean): void {
    const state = ready ? 'ready' : 'painting';
    if (state === this.#state) return;
    this.#state = state;
    this.#stage.dataset['tiles'] = state;
  }

  /**
   * Removes what is not needed. `current`: the screen shows the tiles of the current scale.
   *
   * - Tiles of another scale go once the screen shows the current one. Until then the tiles of
   *   the scale on screen stay where they meet the screen, or met it when the zoom began (the
   *   person may come back to it), whatever the budget says: they are what the person sees,
   *   and the new ones are still hidden (review of PR #100, finding 7: the budget
   *   took them, and the page was blank until the last new tile was painted, for a whole stroke
   *   if the pen came down meanwhile).
   * - Hidden tiles of a zoom that was left before it was painted go at once.
   * - Beyond the byte budget the least recently seen of the rest go: tiles off the screen.
   *
   * So the layer holds the budget, or one screen where a screen is more than the budget, and
   * while the tiles of a zoom are painted the old screen on top.
   */
  #prune(current: boolean): void {
    if (this.#frozen) return;
    const gone: Tile[] = [];
    /** Tiles the budget may take, off the screen. */
    const spare: Tile[] = [];
    const vis = this.visible();
    for (const t of this.#tiles.values()) {
      if (this.#same(t.scale, this.#scale)) {
        if (t.seen !== this.#clock) spare.push(t);
      } else if (current || !this.#same(t.scale, this.#shown)) {
        gone.push(t);
      } else {
        const box = this.#box(t);
        const was = this.#shownBox;
        if (!boxesMeet(box, vis) && !(was && boxesMeet(box, was))) spare.push(t);
      }
    }
    const limit = Math.max(1, Math.floor(this.#options.budget / TILE_BYTES));
    const kept = this.#tiles.size - gone.length;
    if (kept > limit) {
      spare.sort((a, b) => a.seen - b.seen);
      gone.push(...spare.slice(0, kept - limit));
    }
    if (gone.length === 0) return;
    for (const t of gone) this.#remove(t);
    this.#send({ type: 'cancel', keys: gone.map((t) => t.key) });
  }

  #remove(t: Tile): void {
    this.#tiles.delete(t.key);
    t.canvas.remove();
    // Frees the bitmap at once instead of at the next garbage collection.
    t.canvas.width = 0;
    t.canvas.height = 0;
    if (t.held && 'close' in t.held.image) t.held.image.close();
  }

  /**
   * Tiles meeting `area` (column units; all tiles without it) have to show revision `rev`:
   * they are painted again.
   */
  invalidate(area: Box | undefined, rev: number): void {
    this.#rev = rev;
    const jobs: PaintJob[] = [];
    for (const t of this.#tiles.values()) {
      if (area && !boxesMeet(this.#box(t), area)) continue;
      t.wanted = rev;
      jobs.push(this.#job(t));
    }
    if (jobs.length === 0) return;
    this.#send({ type: 'paint', jobs });
    if (!this.#frozen) this.#mark(false);
  }

  /**
   * Whether every tile on screen that meets `area` shows revision `rev` or newer. False while
   * tiles for the current zoom are still to come.
   */
  covered(area: Box, rev: number): boolean {
    if (Math.abs(this.#target() - this.#scale) > 1e-9) return false;
    // Painted but still hidden behind the tiles of the old zoom.
    if (!this.#same(this.#shown, this.#scale)) return false;
    const vis = this.visible();
    const clipped: Box = {
      x0: Math.max(area.x0, vis.x0),
      y0: Math.max(area.y0, vis.y0),
      x1: Math.min(area.x1, vis.x1),
      y1: Math.min(area.y1, vis.y1),
    };
    if (clipped.x1 < clipped.x0 || clipped.y1 < clipped.y0) return true;
    const range = this.#indices(clipped);
    if (!range) return true;
    for (let iy = range.y0; iy <= range.y1; iy++) {
      for (let ix = range.x0; ix <= range.x1; ix++) {
        const tile = this.#tiles.get(this.#key(ix, iy));
        if (!tile || tile.applied < rev) return false;
      }
    }
    return true;
  }

  /** Takes a finished tile from the renderer; the engine routes messages whose key starts with {@link TILE_KEY}. */
  receive(message: FromRenderer): void {
    if (message.type !== 'painted') return;
    const tile = this.#tiles.get(message.key);
    const bitmap = 'close' in message.image ? message.image : undefined;
    if (!tile || message.rev < tile.wanted) {
      bitmap?.close();
      return;
    }
    if (this.#options.hold?.(this.#box(tile))) {
      if (tile.held && 'close' in tile.held.image) tile.held.image.close();
      let image = message.image;
      if (!bitmap) {
        // A main-thread canvas is reused by the renderer: keep a copy.
        const copy = this.#stage.ownerDocument.createElement('canvas');
        copy.width = TILE_PX;
        copy.height = TILE_PX;
        copy.getContext('2d')?.drawImage(message.image, 0, 0);
        image = copy;
      }
      tile.held = { image, rev: message.rev };
      return;
    }
    this.#apply(tile, message.image, message.rev);
    this.#options.onApplied?.();
    if (this.#same(tile.scale, this.#scale)) this.#request();
  }

  #apply(tile: Tile, image: Painted, rev: number): void {
    tile.ctx.globalCompositeOperation = 'copy';
    tile.ctx.drawImage(image, 0, 0);
    if ('close' in image) image.close();
    tile.applied = rev;
  }

  /** Shows the results that `hold` kept back. */
  release(): void {
    let any = false;
    for (const t of this.#tiles.values()) {
      if (!t.held) continue;
      const { image, rev } = t.held;
      t.held = undefined;
      if (rev >= t.wanted) {
        this.#apply(t, image, rev);
        any = true;
      } else if ('close' in image) {
        image.close();
      }
    }
    if (any) {
      this.#options.onApplied?.();
      this.#request();
    }
  }

  /** The number of tiles and the bytes they hold; for tests and the budget report. */
  stats(): { tiles: number; bytes: number; scale: number } {
    return { tiles: this.#tiles.size, bytes: this.#tiles.size * TILE_BYTES, scale: this.#scale };
  }

  destroy(): void {
    if (this.#timer !== undefined) clearTimeout(this.#timer);
    this.#timer = undefined;
    for (const t of [...this.#tiles.values()]) this.#remove(t);
    this.#units.remove();
  }
}
