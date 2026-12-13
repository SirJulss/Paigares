// The ink engine (architecture §3 and §11): framework-free TypeScript around paigares-ink (WASM).
// It draws the live stroke on a `desynchronized` canvas (only the last 32 points per event), keeps
// finished ink in 512 px tiles painted by a worker, and reports finished strokes at pen-up. While
// the pen is down it neither calls the core nor writes to the DOM.

import type { DocId, Hash, HighlighterId, InkId, StrokeId, Tool } from '@paigares/api';

/** Page units: an A4 page is 1000 units wide, so 5 mm are 23.81 units. */
export type Units = number;

/** Paper of one page. Pages with a PDF or photo background are always light. */
export interface Paper {
  pattern: 'grid' | 'lined' | 'dotted' | 'blank';
  format: 'a4' | 'endless';
  /** The course's paper tone; `theme` follows the light or dark theme. */
  tone: 'theme' | 'light' | 'dark';
}

/** Where a page sits in the scrolling column. */
export interface PageLayout {
  id: DocId;
  /** Top edge in units from the start of the column. */
  top: Units;
  width: Units;
  /** Height in units; grows with the ink on endless paper. */
  height: Units;
  paper: Paper;
  /** A PDF page or photo under the ink. */
  background?: { blob: Hash; page: number };
}

/** A stroke in the stroke format v1, as `paigares-ink` encodes it. */
export interface EncodedStroke {
  id: StrokeId;
  data: Uint8Array;
}

/** Changes to the ink of one page, from the core (other windows, other people, undo). */
export interface PageDelta {
  page: DocId;
  add?: EncodedStroke[];
  remove?: StrokeId[];
}

/** One of the saved pens: tool, colour and width in one button. */
export interface ToolPreset {
  tool: Tool | 'eraser' | 'lasso';
  colour?: InkId | HighlighterId;
  /** Width in units. */
  width?: Units;
}

/** What is on screen. */
export interface Viewport {
  /** The page at the top of the screen. */
  page: DocId;
  /** Scroll offset in units from the start of the column. */
  top: Units;
  /** 0.25 to 6. */
  zoom: number;
}

/** Settings of the engine for one mounted editor. */
export interface EngineOptions {
  /** Byte budget of the tile cache: 48 MiB on desktops, 24 MiB on phones. */
  tileBudget: number;
  /** Left or right hand: decides where the selection toolbar goes and the palm heuristics. */
  hand: 'left' | 'right';
  /** Fingers write until the first pen contact (tablets without a pen; phones in write mode). */
  fingerWrites: boolean;
}

/** Events the engine reports to the UI. */
export interface InkEvents {
  /** A finished stroke at pen-up, encoded and with its id, ready for the core. */
  stroke: { page: DocId; stroke: EncodedStroke };
  /** Strokes erased; a precise erase replaces a stroke by its pieces. */
  erase: { page: DocId; removed: StrokeId[]; pieces: EncodedStroke[] };
  /** The pen touched down or lifted. No toast, dialog or focus change while it is down. */
  pen: { down: boolean };
  /** A gesture that has a visible button too. */
  gesture: { action: 'undo' | 'redo' | 'bars' };
  /** The visible area changed (scroll or zoom); never animated. */
  viewport: Viewport;
}

/** The ink engine of one editor. */
export interface InkEngine {
  mount(host: HTMLElement, options: EngineOptions): void;
  setLayout(pages: PageLayout[]): void;
  apply(delta: PageDelta): void;
  setTool(preset: ToolPreset): void;
  view(): Viewport;
  on<E extends keyof InkEvents>(event: E, listener: (value: InkEvents[E]) => void): () => void;
  destroy(): void;
}
