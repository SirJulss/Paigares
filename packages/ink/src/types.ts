// The public types of the ink engine: what the editor passes in and what it gets back.

import type {
  DocId,
  EraserPrefs,
  FingerMode,
  Gestures,
  Handedness,
  InkRecord,
  InputCaps,
  Matrix,
  PageRect,
  Paper,
  PenColour,
  PenPreset,
  StrokeId,
} from '@paigares/api';
import type { InputSource } from './input/source';
import type { InkTheme } from './render/theme';

/** Page units: a page is 1000 units wide, an A4 page 1414.29 units tall. */
export type Units = number;

/** Where a page sits in the scrolling column. Every page is 1000 units wide. */
export interface PageLayout {
  id: DocId;
  /** Top edge in units from the start of the column. */
  top: Units;
  /** Height in units: {@link A4_HEIGHT} on A4 paper; on endless paper whatever the ink needs. */
  height: Units;
  /**
   * A picture under the ink (a PDF slide): `key` names it for {@link BackdropSource}, `rect` is
   * where it lies on the page. A page with one is light paper with the light inks, also in a
   * dark theme (pdf-import.md: "Pages with a PDF background are always light").
   */
  backdrop?: { key: string; rect: PageRect };
}

/**
 * Draws the picture `key` of a page `width` device px wide (a PDF slide through pdf.js). The
 * engine starts a picture only while the pen is up and the window is idle, for the pages near
 * the view, and aborts what it no longer needs. A picture on its way when the pen comes down is
 * not aborted (short strokes would starve it): the source itself must not call the core while
 * the pen is down.
 *
 * A failure is taken as passing, and the engine asks again after a second, then two, up to
 * thirty: the core was busy, a read failed once. Reject with an error whose `permanent` is
 * `true` when the picture can never be drawn (the file is broken); the engine then leaves the
 * page's paper and does not ask again.
 */
export type BackdropSource = (
  key: string,
  width: number,
  signal: AbortSignal,
) => Promise<ImageBitmap>;

/** The tool a pen, a writing finger or the left mouse button uses. */
export type InkTool = { kind: 'pen'; pen: PenPreset } | { kind: 'eraser' } | { kind: 'lasso' };

/** What is on screen. */
export interface Viewport {
  /** The page at the top of the screen; undefined before a layout is set. */
  page: DocId | undefined;
  /** How far the top of the screen is below that page's top edge, in units. */
  y: Units;
  /** 0.25 to 6; 1 shows the page at its physical size. */
  zoom: number;
  /** The screen's top-left corner in column units. */
  column: { x: Units; y: Units };
  /**
   * The desk around the page column in CSS px: how far the page's left and right edges and the
   * top of the first page are inside the host's edges. 0 where the page reaches the host's edge
   * or goes past it. For what the app pins to the page's corner (the page indicator).
   */
  desk: { left: number; right: number; top: number };
}

/** The current selection of the lasso. */
export interface Selection {
  page: DocId;
  ids: StrokeId[];
  /** The box around the selected ink in page units. */
  bounds: PageRect;
  /** The same box in CSS px relative to the host element: where to put the selection toolbar. */
  rect: { x: number; y: number; width: number; height: number };
}

/**
 * A change the person made, ready for the core. The engine already shows it; the editor sends
 * it when it arrives (the pen is up by then):
 *
 * | Operation | Call |
 * | --- | --- |
 * | `add` | `ink.add` with the records as the ink batch |
 * | `erase` | `ink.erase` with `remove`, `parents` and the pieces as the ink batch |
 * | `transform` | `ink.transform` |
 * | `restyle` | `ink.restyle` |
 * | `move` | `ink.move_to_page` |
 */
export type InkOp =
  | { type: 'add'; page: DocId; records: InkRecord[] }
  | {
      type: 'erase';
      page: DocId;
      /** Strokes that are gone: erased whole, cut by the precise eraser, or deleted. */
      remove: StrokeId[];
      /** What the precise eraser left over, with new ids. */
      pieces: InkRecord[];
      /** For every piece, in order, the stroke it was cut from. */
      parents: StrokeId[];
    }
  | { type: 'transform'; page: DocId; ids: StrokeId[]; matrix: Matrix }
  | { type: 'restyle'; page: DocId; ids: StrokeId[]; colour: PenColour }
  | { type: 'move'; from: DocId; to: DocId; ids: StrokeId[]; matrix: Matrix };

/** Events of the engine. `op`, `selection` and `viewport` never fire while the pen is down. */
export interface InkEvents {
  /** A change for the core. */
  op: InkOp;
  /** The pen (or a writing finger, or the mouse) touched down or lifted. */
  pen: { down: boolean };
  /** The first pen contact or hover on this device: store `pen_seen`. */
  penSeen: Record<string, never>;
  /** The pen came near and the mouse cursor is in the way, or the mouse moves again. */
  cursor: { hidden: boolean };
  /** A two-finger tap (undo) or three-finger tap (redo). */
  gesture: { action: 'undo' | 'redo' };
  /** The visible area changed. */
  viewport: Viewport;
  /** The selection changed or moved on screen; `null` when nothing is selected. */
  selection: Selection | null;
  /** The input source learned about the hardware. */
  caps: InputCaps;
  /**
   * The tile worker failed after it had started; the main thread paints tiles from now on.
   * Whether a worker is used at all is in `engine.info().renderer` right after mounting.
   */
  fallback: { reason: string };
}

/** Settings of one mounted engine. Everything but `theme` has a default. */
export interface EngineOptions {
  /** Colours from the theme tokens ({@link themeFromCss}). */
  theme: InkTheme;
  /** The paper of the course. Default: Kariert 5 mm on A4. */
  paper?: Paper;
  /** Bytes the tiles may use. Default 96 MiB (desktop); pass 48 MiB on phones. */
  tileBudget?: number;
  /** `handedness` of the preferences. Default right. */
  handedness?: Handedness;
  /** `finger_mode` of the preferences. Default auto: a finger writes until a pen is seen. */
  fingerMode?: FingerMode;
  /** `pen_seen` of the preferences. */
  penSeen?: boolean;
  /** `gestures` of the preferences. Default: the pen's eraser on, the finger tap off. */
  gestures?: Gestures;
  /** `eraser` of the preferences. Default: whole strokes, medium. */
  eraser?: EraserPrefs;
  /** The first tool. Default: the lasso is never the default; a black fountain pen. */
  tool?: InkTool;
  /** Where input comes from. Default: DOM Pointer Events. */
  source?: InputSource;
  /** Hands out stroke ids; pass the session's `IdGenerator` so ids rise across the app. */
  ids?: { next(): StrokeId };
  /**
   * `worker` paints tiles in a worker and falls back to the main thread when that fails;
   * `main` always paints on the main thread. Default `worker`.
   */
  renderer?: 'worker' | 'main';
  /**
   * Predicted samples drawn ahead of the pen (never stored), capped at 3 mm. `source` uses
   * what the input source predicts; `linear` extrapolates the last two samples by
   * `predictMs`; `off` draws none. Default: `source`, and `linear` for the Linux pen helper.
   */
  prediction?: 'source' | 'linear' | 'off';
  /** How far `linear` looks ahead, in ms. Default 12. */
  predictMs?: number;
  /** Draws the pictures under the ink of pages with a {@link PageLayout.backdrop}. */
  backdrops?: BackdropSource;
  /**
   * Bytes the pictures under the ink may hold. Default 128 MiB: the slide in view and the one
   * on either side, as sharp as a screen 3840 device px wide shows 4:3 slides. The page in view
   * always has its picture at full width; with less, the pages around it get narrower ones.
   */
  backdropBudget?: number;
  /**
   * The light paper and inks of pages with a picture under the ink. Default: the house light
   * set of themes.json.
   */
  lightTheme?: InkTheme;
}

/** How long the app took per pen event, in ms (budget row 1: p95 ≤ 4, p99 ≤ 8). */
export interface PenStats {
  events: number;
  p50: number;
  p95: number;
  p99: number;
  max: number;
}
