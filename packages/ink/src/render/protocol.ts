// Messages between the engine and its renderer. The renderer paints finished ink into tiles:
// in a worker with OffscreenCanvas, or on the main thread in idle slices where workers cannot
// draw (render/renderer.ts). Both speak this protocol.

import type { Matrix, Paper } from '@paigares/api';
import type { Box } from '../wasm/core';
import type { PageBox } from './paper';
import type { InkTheme } from './theme';

/** A stroke as the renderer needs it. */
export interface StrokePut {
  handle: number;
  /** The stroke in format v1. Absent when only transform, style or box of a known stroke change. */
  bytes?: Uint8Array;
  xf?: Matrix;
  /** Colour byte overriding the stroke's (`ink_style`). */
  colour?: number;
  /** r, g, b and tone when the overriding colour byte is 255. */
  custom?: [number, number, number, number];
  /** Width in 0.01 units overriding the stroke's. */
  width?: number;
  /** The box around the ink in page units. */
  bounds: Box;
}

/** A piece of the column to paint. */
export interface PaintJob {
  /** Chosen by the engine; a newer job with the same key replaces a waiting one. */
  key: string;
  /** Column units of the top-left corner. */
  x: number;
  y: number;
  /** Device px per unit. */
  scale: number;
  /** Size in device px. */
  w: number;
  h: number;
  /**
   * What is painted first: the lowest rank, and in it the oldest job. Absent: 0, the screen;
   * 1 for tiles ahead of it, 2 for the coarse picture under the tiles.
   */
  rank?: number;
  /**
   * For the coarse picture under the tiles: nothing is painted outside the pages or on their
   * outermost pixel, which is several pixels of the screen wide there and would stick out from
   * under the sharp tiles.
   */
  inside?: boolean;
  /** Paint only this page (a thumbnail), without the desk between pages. */
  page?: number;
  /**
   * The picture under the ink of `page`, brought along for this job alone: the renderer keeps
   * the pictures of the pages near the view only. A copy goes to a worker, so the engine can ask
   * again after a renderer change.
   */
  picture?: ImageBitmap;
}

/** Engine to renderer. Every message that changes what tiles show carries the new `rev`. */
export type ToRenderer =
  | { type: 'init'; wasm: Uint8Array<ArrayBuffer> }
  /** `light`: the theme of pages with a picture under the ink (always light paper). */
  | { type: 'theme'; rev: number; theme: InkTheme; light: InkTheme }
  /** The picture of a page (a PDF slide), or `null` to forget it. */
  | { type: 'backdrop'; rev: number; page: number; image: ImageBitmap | null }
  | { type: 'layout'; rev: number; paper: Paper; pages: PageBox[] }
  | { type: 'strokes'; rev: number; page: number; put: StrokePut[]; remove: number[] }
  | { type: 'drop'; rev: number; page: number }
  /** Strokes lifted by the selection: not painted into tiles while they are in the list. */
  | { type: 'hidden'; rev: number; page: number; handles: number[] }
  | { type: 'paint'; jobs: PaintJob[] }
  | { type: 'cancel'; keys: string[] };

/** What a finished job delivers: a bitmap from a worker, a canvas from the main thread. */
export type Painted = ImageBitmap | HTMLCanvasElement;

/** Renderer to engine. */
export type FromRenderer =
  | { type: 'ready' }
  | { type: 'painted'; key: string; rev: number; image: Painted }
  | { type: 'failed'; message: string };
