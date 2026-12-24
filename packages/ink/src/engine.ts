// The ink engine (ADR-0003): framework-free TypeScript around paigares-ink (WASM).
//
// - The stroke under the pen is drawn on the live layer, per event only what the core returns
//   for the new samples. While the pen is down the engine does not write to the DOM, sends no
//   event that would make the UI do so, and runs no timer.
// - Finished ink lives in 512 px tiles painted by a worker; pan and zoom are one CSS transform.
// - At pen-up the engine reports what changed as an operation for the core (`op`).
//
// packages/ink/README.md documents the API for the editor.

import {
  IdGenerator,
  isValidMatrix,
  penColourCode,
  type DocId,
  type EraserPrefs,
  type Gestures,
  type InkRecord,
  type InputCaps,
  type Matrix,
  type PageRect,
  type Paper,
  type PenColour,
  type StrokeId,
  type StyleOverride,
} from '@paigares/api';
import {
  InputController,
  guardTouches,
  type InputActions,
  type StrokeRole,
} from './input/controller';
import { createPointerSource } from './input/pointer';
import {
  SAMPLE_STRIDE,
  SampleField,
  type InputSource,
  type SampleBatch,
  type SampleKind,
} from './input/source';
import { Metrics } from './metrics';
import { opStrokes } from './ops';
import { isPermanentFailure } from './pictures';
import { PageMove } from './page-move';
import { LiveLayer, type PageMatrix, type Parked } from './render/live';
import { HALO_PX, HANDLE_PX, Overlay } from './render/overlay';
import type { PageBox } from './render/paper';
import type { FromRenderer, PaintJob, StrokePut, ToRenderer } from './render/protocol';
import { canRenderInWorker, mainRenderer, workerRenderer, type Renderer } from './render/renderer';
import { fillOf, themeOf, type InkTheme } from './render/theme';
import { DEFAULT_TILE_BUDGET, TILE_KEY, TileLayer } from './render/tiles';
import type {
  BackdropSource,
  EngineOptions,
  InkEvents,
  InkOp,
  PageLayout,
  PenStats,
  InkTool,
  Selection,
  Viewport,
} from './types';
import {
  MM_PER_UNIT,
  PAGE_WIDTH,
  QUANTA_PER_UNIT,
  clampZoom,
  fitWidthZoom,
  panBy,
  scaleOf,
  zoomAround,
  type ViewLimits,
  type ViewState,
} from './units';
import {
  CORE_SAMPLE_STRIDE,
  EMPTY_BOX,
  InkCore,
  InkCoreError,
  boxEmpty,
  boxUnion,
  boxesMeet,
  replayPath,
  type Box,
} from './wasm/core';
import { wasmBytes } from './wasm/bytes';

/** Eraser radius in units by size: 0.8 mm, 2.1 mm and 5 mm. */
export const ERASER_RADIUS = { small: 4, medium: 10, large: 24 } as const;
/** Predicted samples are drawn at most this far ahead of the pen (3 mm), in quanta. */
const PREDICT_CAP_Q = (3 / MM_PER_UNIT) * QUANTA_PER_UNIT;
/** Opacity of the pencil under render profile 1 (`crates/ink/src/profile.rs`). */
export const PENCIL_OPACITY = 0.75;
/** A lasso shorter than this is a tap: it picks the stroke under it. CSS px. */
const TAP_PX = 6;
/** The mouse has to move this far to bring its cursor back, in CSS px. */
const MOUSE_SLOP_PX = 4;
/**
 * And for this long, in ms: WebKitGTK reports a pen that comes near as a mouse, a little before
 * the pen helper says that it is one.
 */
const MOUSE_RUN_MS = 100;
/** The most that the time between two mouse moves counts as moving, in ms. */
const MOUSE_STEP_MS = 30;
/** How long after a touch a mouse move is the browser's echo of it, in ms. */
const TOUCH_MOUSE_MS = 500;
/** Wheel events closer together than this are one drag on the trackpad, in ms. */
const WHEEL_RUN_MS = 200;
/** A wheel step that zooms by less than this is a pinch on a trackpad, in CSS px. */
const WHEEL_NOTCH_PX = 40;
/** How much later than the fingers' lift their last wheel events may say they were, in ms. */
const WHEEL_LATE_MS = 8;
/** A page held out of its bounds goes back once the pen has been up for this long, in ms. */
const PEN_REST_MS = 1000;
/** A tap picks strokes within this distance of their ink, in CSS px. */
const PICK_PX = 12;
/** The reach of a selection handle around its corner, in CSS px (a 48 px target). */
const HANDLE_REACH_PX = 24;
/** Lasso points closer than this to the previous one are skipped, in CSS px. */
const LASSO_STEP_PX = 2;
/** The longest edge of the picture of a selection, in device px. */
const SPRITE_MAX_PX = 4096;
/** Desk around the page column when a page is fitted to the width, in CSS px. */
const FIT_MARGIN_PX = 16;
/**
 * Bytes the pictures under the ink (PDF slides) may hold unless the editor says otherwise:
 * 128 MiB. Chosen so that the slide in view and the one on either side of it are held as sharp
 * as the screen shows them up to a screen 3840 device px wide: three 4:3 slides at the width a
 * page fits there (3776 x 2832 px, 41 MiB each) are 122 MiB, three 16:9 slides 92 MiB. A count
 * said nothing about memory: six pictures of an A4 portrait page at 4096 px were 570 MiB.
 */
export const DEFAULT_BACKDROP_BUDGET = 128 * 1024 * 1024;
/** The page in view and its two nearest keep a picture whatever the budget: narrower if need be. */
const BACKDROPS_NEAR = 3;
/** A picture is drawn again when it is narrower than this share of what the view asks for. */
const BACKDROP_TOO_SMALL = 0.75;
/** A picture wider than this many times what is asked for is drawn again, smaller. */
const BACKDROP_TOO_LARGE = 1.5;
/** A picture that failed for a passing reason is asked for again after this long, in ms. */
const BACKDROP_RETRY_MS = 1000;
/** The wait doubles with every failure in a row, up to this, in ms. */
const BACKDROP_RETRY_MAX_MS = 30_000;
/** A picture is drawn this many device px wide at most, and at least. */
const BACKDROP_MAX_PX = 4096;
const BACKDROP_MIN_PX = 256;

/** The width in device px to draw a picture `w` units wide at `scale` device px per unit. */
function backdropWidth(w: number, scale: number): number {
  return Math.min(BACKDROP_MAX_PX, Math.max(BACKDROP_MIN_PX, Math.round(w * scale)));
}
const TOOL_CODE = { fountain: 0, ballpoint: 1, pencil: 2, highlighter: 3 } as const;
const INPUT_CODE: Record<SampleKind, number> = { pen: 0, eraser: 0, touch: 1, mouse: 2 };
const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

interface StrokeState {
  id: StrokeId;
  handle: number;
  bytes: Uint8Array;
  xf: Matrix | undefined;
  style: StyleOverride | undefined;
  /** The box around the ink in page units. */
  bounds: Box;
}

interface PageState {
  id: DocId;
  handle: number;
  top: number;
  height: number;
  /** Whether the page is part of the current layout. */
  placed: boolean;
  /**
   * Whether the core has the page, or will have it by the time a later operation arrives: its
   * ink came from the core ({@link InkEngine.setPageInk}, {@link InkEngine.applyInk}), or the
   * engine emitted an `add` for it. The editor's stand-in for the next empty page is not known.
   */
  known: boolean;
  strokes: Map<StrokeId, StrokeState>;
  byHandle: Map<number, StrokeState>;
  /** The paper under the tiles: visible at once, before any tile is painted. */
  sheet: HTMLElement | undefined;
  /** The picture under the ink (a PDF slide), if the page has one. */
  backdrop: { key: string; rect: PageRect } | undefined;
  /** How wide in device px the renderer has the picture; 0 while it has none. */
  backdropShown: number;
  /** The picture being drawn for this page. */
  backdropTask: AbortController | undefined;
}

interface DrawSession {
  kind: 'draw';
  page: PageState;
  /** `performance.now()` clock of the first sample. */
  t0: number;
  input: number;
  pressure: boolean;
  tilt: boolean;
  colour: string;
  /** The last two real samples in quanta and 0.5 ms, for the linear predictor. */
  prev: [number, number, number];
  last: [number, number, number];
  lastPressure: number;
}

interface EraseSession {
  kind: 'erase';
  page: PageState;
  precise: boolean;
  radius: number;
  last: { x: number; y: number } | undefined;
  /** Strokes of the page that are gone. */
  removed: Map<StrokeId, StrokeState>;
  /** Pieces by handle, with the stroke of the page they come from. */
  pieces: Map<number, { bytes: Uint8Array; bounds: Box; parent: StrokeState }>;
}

interface LassoSession {
  kind: 'lasso';
  page: PageState;
  /** x, y pairs in page units. */
  points: number[];
  /** The start and the last point kept, in client px. */
  x0: number;
  y0: number;
  lastX: number;
  lastY: number;
  moved: boolean;
}

interface DragSession {
  kind: 'drag';
  mode: 'move' | 'scale';
  /** Where the drag started, in page units of the selection's page. */
  startX: number;
  startY: number;
  /** The fixed corner of a scale. */
  anchorX: number;
  anchorY: number;
  matrix: Matrix;
}

type Session = DrawSession | EraseSession | LassoSession | DragSession | { kind: 'ignored' };

interface SelectionState {
  page: PageState;
  strokes: StrokeState[];
  /** The box around the selected ink in page units. */
  bounds: Box;
  sprite: HTMLCanvasElement | undefined;
  /** The selected strokes widened by `haloPad` px, in the lasso colour: the overlay's halo. */
  halo: HTMLCanvasElement | undefined;
  haloPad: number;
  /** Device px per unit the sprite was painted at. */
  spriteScale: number;
}

/** A stroke as the core knows it, with its transform and style. */
function recordOf(s: StrokeState): InkRecord {
  const record: InkRecord = { id: s.id, stroke: s.bytes };
  if (s.xf) record.xf = [...s.xf];
  if (s.style) record.style = { ...s.style };
  return record;
}

function compose(after: Matrix, first: Matrix | undefined): Matrix {
  if (!first) return [...after];
  const [a, b, c, d, e, f] = after;
  const [a2, b2, c2, d2, e2, f2] = first;
  return [
    a * a2 + c * b2,
    b * a2 + d * b2,
    a * c2 + c * d2,
    b * c2 + d * d2,
    a * e2 + c * f2 + e,
    b * e2 + d * f2 + f,
  ];
}

function isIdentity(m: Matrix): boolean {
  return m.every((v, i) => Math.abs(v - (IDENTITY[i] as number)) < 1e-9);
}

/** The box a translation or uniform scale maps `b` to. */
function mapBox(m: Matrix, b: Box): Box {
  const [a, , , d, e, f] = m;
  return { x0: a * b.x0 + e, y0: d * b.y0 + f, x1: a * b.x1 + e, y1: d * b.y1 + f };
}

function rectOf(b: Box): PageRect {
  return { x: b.x0, y: b.y0, w: b.x1 - b.x0, h: b.y1 - b.y0 };
}

function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** The ink engine of one editor. Create it with {@link InkEngine.mount}. */
export class InkEngine {
  readonly #host: HTMLElement;
  readonly #stage: HTMLElement;
  /** The canvases the engine added to the host. */
  readonly #layers: HTMLCanvasElement[] = [];
  readonly #core: InkCore;
  #renderer: Renderer;
  readonly #wasm: Uint8Array<ArrayBuffer>;
  readonly #tiles: TileLayer;
  readonly #live: LiveLayer;
  readonly #overlay: Overlay;
  readonly #controller: InputController;
  readonly #detach: (() => void)[] = [];
  readonly #metrics = new Metrics();
  readonly #ids: { next(): StrokeId };
  readonly #listeners = new Map<keyof InkEvents, Set<(value: never) => void>>();
  readonly #source: InputSource;
  readonly #prediction: 'source' | 'linear' | 'off';
  readonly #predictMs: number;

  #theme: InkTheme;
  /** The theme of pages with a picture under the ink in a dark theme. */
  readonly #lightTheme: InkTheme;
  readonly #backdrops: BackdropSource | undefined;
  /** An idle callback for the pictures is asked for. */
  #backdropIdle = false;
  readonly #backdropBudget: number;
  /** Pictures that can never be drawn (the file is broken): not asked for again in this editor. */
  readonly #backdropFailed = new Set<string>();
  /** Pictures that failed for a passing reason: how often in a row, and when to ask again. */
  readonly #backdropRetry = new Map<string, { tries: number; after: number }>();
  /** The one timer that asks again after such a failure; none while nothing failed. */
  #backdropTimer: ReturnType<typeof setTimeout> | undefined;
  /** Thumbnails of pages with a picture are painted one after the other. */
  #thumbChain: Promise<unknown> = Promise.resolve();
  readonly #closing = new AbortController();
  #paper: Paper;
  #tool: InkTool;
  #eraser: EraserPrefs;

  readonly #pages = new Map<DocId, PageState>();
  /** The pages of the layout, top to bottom. */
  #column: PageState[] = [];
  #columnHeight = 0;
  #nextPage = 1;
  #nextStroke = 1;
  #rev = 0;

  #view: ViewState = { x: 0, y: 0, zoom: 1 };
  /** The view the screen shows; `#view` is ahead of it for up to a frame while fingers move it. */
  #viewShown: ViewState = { x: 0, y: 0, zoom: 1 };
  #viewFrame: number | undefined;
  /** A pen hid the mouse cursor; where the mouse was when it moved again. */
  #cursorHidden = false;
  /** The mouse's movement since the pen's last word: where it began, and how long it moved. */
  #mouseRun: { x: number; y: number; moved: number; last: number } | undefined;
  /** How the fingers and the wheel move the page, and whether they pushed it aside. */
  readonly #move = new PageMove();
  /** The time of the last wheel event. */
  #wheelTime = Number.NEGATIVE_INFINITY;
  /** The time of the last one that zoomed. */
  #wheelZoom = Number.NEGATIVE_INFINITY;
  /** The wheel's zoom is a pinch on a trackpad. */
  #wheelPinch = false;
  /** Fingers are on the page. */
  #fingers = false;
  /** Lets go of a page that is held out of its bounds, where nobody says that it is let go. */
  #letGoTimer: ReturnType<typeof setTimeout> | undefined;
  /** When fingers last lifted from the trackpad, where the platform tells. */
  #wheelEnd = Number.NEGATIVE_INFINITY;
  /** The page moves by itself: the next frame, and the time of the last one. */
  #rollFrame: number | undefined;
  #rollTime = 0;
  /** The zoom a pinch asks for, before it is clamped to 0.25 to 6. */
  #pinchZoom = 1;
  /** The host's box in client px and the device pixel ratio. */
  #left = 0;
  #top = 0;
  #width = 0;
  #height = 0;
  #dpr = 1;
  #resizePending = false;

  #session: Session | undefined;
  #penDown = false;
  /** The page of the last contact that wrote, erased or selected: where the person works. */
  #worked: PageState | undefined;
  #selection: SelectionState | undefined;
  /** Where the renderer currently leaves strokes out of the tiles. */
  #lifted: { page: PageState; area: Box } | undefined;
  /** Events that wait for pen-up. */
  #queue: (() => void)[] = [];
  /**
   * Operations and the first pen contact that nobody listened to yet. The engine takes the pen
   * from the moment it is mounted, while the editor may still be loading: what is written then
   * waits here for the first listener instead of being drawn and never saved.
   */
  #heldOps: InkOp[] = [];
  #heldPenSeen = false;
  /** Thumbnails being painted: the job, to ask again after a renderer change, and who waits. */
  #thumbs = new Map<
    string,
    { job: PaintJob; resolve: (image: ImageBitmap | HTMLCanvasElement) => void }
  >();
  #nextThumb = 1;
  #destroyed = false;

  /**
   * Mounts an engine into `host`: an element with a size, which the engine fills. It loads the
   * WASM core, starts the tile worker and attaches the input source. The engine adds its own
   * elements to `host` and sets `touch-action: none` on it.
   */
  static async mount(host: HTMLElement, options: EngineOptions): Promise<InkEngine> {
    const bytes = await wasmBytes();
    const core = await InkCore.load(bytes);
    return new InkEngine(host, options, core, bytes);
  }

  private constructor(
    host: HTMLElement,
    options: EngineOptions,
    core: InkCore,
    wasm: Uint8Array<ArrayBuffer>,
  ) {
    this.#host = host;
    this.#core = core;
    this.#wasm = wasm;
    this.#theme = options.theme;
    this.#lightTheme = options.lightTheme ?? themeOf('light');
    this.#backdrops = options.backdrops;
    this.#backdropBudget = Math.max(0, options.backdropBudget ?? DEFAULT_BACKDROP_BUDGET);
    this.#paper = options.paper ?? { pattern: 'grid', format: 'a4' };
    this.#eraser = options.eraser ?? { mode: 'stroke', size: 'medium' };
    this.#tool = options.tool ?? {
      kind: 'pen',
      pen: { tool: 'fountain', colour: { ink: 'ink' }, width: 230 },
    };
    this.#ids = options.ids ?? new IdGenerator();
    this.#source = options.source ?? createPointerSource();
    this.#prediction = options.prediction ?? (this.#source.kind === 'gtk' ? 'linear' : 'source');
    this.#predictMs = options.predictMs ?? 12;

    const doc = host.ownerDocument;
    const hs = host.style;
    if (getComputedStyle(host).position === 'static') hs.position = 'relative';
    hs.overflow = 'hidden';
    hs.touchAction = 'none';
    hs.userSelect = 'none';
    // One stacking context, so the live layer can blend with the tiles below it.
    hs.isolation = 'isolate';

    this.#stage = doc.createElement('div');
    const ss = this.#stage.style;
    ss.position = 'absolute';
    ss.left = '0';
    ss.top = '0';
    ss.width = '0';
    ss.height = '0';
    ss.transformOrigin = '0 0';
    ss.willChange = 'transform';
    host.appendChild(this.#stage);

    const layer = () => {
      const canvas = doc.createElement('canvas');
      const s = canvas.style;
      s.position = 'absolute';
      s.left = '0';
      s.top = '0';
      s.width = '100%';
      s.height = '100%';
      s.pointerEvents = 'none';
      host.appendChild(canvas);
      this.#layers.push(canvas);
      return canvas;
    };
    this.#live = new LiveLayer(layer());
    this.#overlay = new Overlay(layer());

    this.#renderer = this.#startRenderer(options.renderer ?? 'worker');
    this.#tiles = new TileLayer(this.#stage, (message) => this.#send(message), {
      budget: options.tileBudget ?? DEFAULT_TILE_BUDGET,
      onApplied: () => this.#afterTiles(),
      hold: (column) => this.#penDown && this.#live.parked.some((p) => boxesMeet(p.column, column)),
    });

    const gestures: Gestures = options.gestures ?? { two_finger_undo: false, barrel_erase: true };
    this.#controller = new InputController(
      {
        fingerMode: options.fingerMode ?? 'auto',
        penSeen: options.penSeen ?? false,
        handedness: options.handedness ?? 'right',
        twoFingerUndo: gestures.two_finger_undo,
        barrelErase: gestures.barrel_erase,
      },
      this.#actions(),
    );

    this.#send({ type: 'theme', rev: ++this.#rev, theme: this.#theme, light: this.#light() });
    this.#measure();
    this.#applyToolStyle();

    this.#detach.push(
      this.#source.attach(host, {
        batch: (batch) => this.#input(batch),
        scrollEnd: (time) => this.#wheelLifted(time),
        caps: (caps: InputCaps) => this.#emit('caps', caps),
      }),
    );
    const onWheel = (e: WheelEvent) => this.#wheel(e);
    host.addEventListener('wheel', onWheel, { passive: false });
    this.#detach.push(() => host.removeEventListener('wheel', onWheel));

    const view = doc.defaultView;
    if (view && typeof view.ResizeObserver === 'function') {
      const observer = new view.ResizeObserver(() => this.#resized());
      observer.observe(host);
      this.#detach.push(() => observer.disconnect());
    }
    // The cursor that a pen hid comes back with the mouse. WebKitGTK reports the pen as a mouse
    // too, and a still mouse once more after a layout: neither brings it back.
    // A finger's tap makes one too, where it tapped.
    let touched = Number.NEGATIVE_INFINITY;
    const onTouch = (e: PointerEvent) => {
      if (e.pointerType === 'touch') touched = e.timeStamp;
    };
    const onMouse = (e: PointerEvent) => {
      // Dragging with the pen on the bar or the panel arrives as a mouse with its button down.
      if (!this.#cursorHidden || e.pointerType !== 'mouse' || e.buttons !== 0) return;
      const echo = e.timeStamp - touched < TOUCH_MOUSE_MS;
      if (echo || !this.#controller.penSilent(e.timeStamp)) {
        this.#mouseRun = undefined;
        return;
      }
      const run = (this.#mouseRun ??= {
        x: e.clientX,
        y: e.clientY,
        moved: 0,
        last: e.timeStamp,
      });
      run.moved += Math.min(MOUSE_STEP_MS, e.timeStamp - run.last);
      run.last = e.timeStamp;
      if (run.moved < MOUSE_RUN_MS) return;
      if (Math.hypot(e.clientX - run.x, e.clientY - run.y) < MOUSE_SLOP_PX) return;
      this.#cursorHidden = false;
      this.#emit('cursor', { hidden: false });
    };
    for (const type of ['pointerdown', 'pointerup'] as const) {
      view?.addEventListener(type, onTouch, { capture: true, passive: true });
      this.#detach.push(() => view?.removeEventListener(type, onTouch, { capture: true }));
    }
    view?.addEventListener('pointermove', onMouse, { capture: true, passive: true });
    this.#detach.push(() => view?.removeEventListener('pointermove', onMouse, { capture: true }));
    // Rule 4 of the palm rejection: a stroke ends before the screen rotates.
    const onRotate = () => this.#controller.endStroke();
    view?.addEventListener('orientationchange', onRotate);
    view?.screen.orientation?.addEventListener('change', onRotate);
    // A contact whose end never arrives (WebKitWebDriver's pen sends no `pointerup`) must not
    // hold the pen down for good. When the window loses the focus or the page is hidden, the
    // stroke in progress ends where it is and is kept; a contact that is alive after all
    // writes on in a new stroke.
    const onAway = () => this.#controller.pauseStroke();
    const onHidden = () => {
      if (doc.visibilityState === 'hidden') this.#controller.pauseStroke();
    };
    view?.addEventListener('blur', onAway);
    doc.addEventListener('visibilitychange', onHidden);
    this.#detach.push(() => {
      view?.removeEventListener('orientationchange', onRotate);
      view?.screen.orientation?.removeEventListener('change', onRotate);
      view?.removeEventListener('blur', onAway);
      doc.removeEventListener('visibilitychange', onHidden);
    });
  }

  // ----- renderer -----

  #startRenderer(want: 'worker' | 'main'): Renderer {
    const doc = this.#host.ownerDocument;
    let renderer: Renderer;
    if (want === 'worker' && canRenderInWorker()) {
      renderer = workerRenderer(this.#wasm, (reason) => this.#fallBack(reason));
    } else {
      // No worker that can draw: `info().renderer` says `main` from the start.
      renderer = mainRenderer(this.#core, doc);
    }
    renderer.onmessage = (message) => this.#fromRenderer(message);
    return renderer;
  }

  /** The worker failed: paint on the main thread from now on, from the engine's own state. */
  #fallBack(reason: string): void {
    if (this.#destroyed || this.#renderer.mode === 'main') return;
    this.#renderer.destroy();
    this.#renderer = mainRenderer(this.#core, this.#host.ownerDocument);
    this.#renderer.onmessage = (message) => this.#fromRenderer(message);
    this.#send({ type: 'theme', rev: ++this.#rev, theme: this.#theme, light: this.#light() });
    this.#sendLayout();
    for (const page of this.#pages.values()) {
      const put = [...page.strokes.values()].map((s) => this.#put(s, true));
      if (put.length > 0) {
        this.#send({ type: 'strokes', rev: ++this.#rev, page: page.handle, put, remove: [] });
      }
    }
    this.#lifted = undefined;
    this.#sendHidden();
    // The pictures went with the worker: they are drawn again for the new renderer.
    for (const page of this.#pages.values()) {
      page.backdropTask?.abort();
      page.backdropTask = undefined;
      page.backdropShown = 0;
    }
    this.#wantBackdrops();
    this.#tiles.invalidate(undefined, this.#rev);
    const waiting = [...this.#thumbs.values()].map((t) => t.job);
    if (waiting.length > 0) this.#send({ type: 'paint', jobs: waiting });
    this.#later(() => this.#emit('fallback', { reason }));
  }

  #send(message: ToRenderer): void {
    this.#renderer.send(message);
  }

  #fromRenderer(message: FromRenderer): void {
    if (this.#destroyed || message.type !== 'painted') return;
    if (message.key.startsWith(TILE_KEY)) {
      this.#tiles.receive(message);
      return;
    }
    const thumb = this.#thumbs.get(message.key);
    const resolve = thumb?.resolve;
    this.#thumbs.delete(message.key);
    thumb?.job.picture?.close();
    if (!resolve) {
      if ('close' in message.image) message.image.close();
      return;
    }
    if ('close' in message.image) {
      resolve(message.image);
    } else {
      // The main-thread renderer reuses its canvas: hand out a copy.
      const copy = this.#host.ownerDocument.createElement('canvas');
      copy.width = message.image.width;
      copy.height = message.image.height;
      copy.getContext('2d')?.drawImage(message.image, 0, 0);
      resolve(copy);
    }
  }

  #put(s: StrokeState, withBytes: boolean): StrokePut {
    const put: StrokePut = { handle: s.handle, bounds: s.bounds };
    if (withBytes) put.bytes = s.bytes;
    if (s.xf) put.xf = s.xf;
    const colour = s.style?.colour;
    if (colour) {
      put.colour = colour.code;
      if ('r' in colour) put.custom = [colour.r, colour.g, colour.b, colour.tone];
    }
    if (s.style?.width !== undefined) put.width = s.style.width;
    return put;
  }

  // ----- events -----

  /**
   * Listens to an event; the returned function stops listening. `op` and `penSeen` are never
   * lost: what the engine emitted while nobody listened goes to the first listener, in order
   * (after pen-up, like every `op`).
   */
  on<E extends keyof InkEvents>(event: E, listener: (value: InkEvents[E]) => void): () => void {
    let set = this.#listeners.get(event);
    if (!set) {
      set = new Set();
      this.#listeners.set(event, set);
    }
    set.add(listener as (value: never) => void);
    if (event === 'op' && this.#heldOps.length > 0) this.#later(() => this.#releaseHeld());
    if (event === 'penSeen' && this.#heldPenSeen) {
      this.#later(() => {
        if (!this.#heldPenSeen) return;
        this.#heldPenSeen = false;
        this.#emit('penSeen', {});
      });
    }
    return () => set.delete(listener as (value: never) => void);
  }

  #emit<E extends keyof InkEvents>(event: E, value: InkEvents[E]): void {
    if (event === 'op') this.#noteOp(value as InkOp);
    const set = this.#listeners.get(event);
    if (!set || set.size === 0) {
      // An operation is the person's ink on its way to the core: it is never dropped.
      if (event === 'op') this.#heldOps.push(value as InkOp);
      if (event === 'penSeen') this.#heldPenSeen = true;
      return;
    }
    // Operations arrive in the order they were made: the waiting ones first.
    if (event === 'op') this.#releaseHeld();
    for (const listener of [...set]) (listener as (value: InkEvents[E]) => void)(value);
  }

  /** Hands the operations that waited for a listener to the listeners, oldest first. */
  #releaseHeld(): void {
    const set = this.#listeners.get('op');
    if (!set || set.size === 0) return;
    for (const op of this.#heldOps.splice(0)) {
      for (const listener of [...set]) (listener as (value: InkOp) => void)(op);
    }
  }

  /** The pages an operation makes known to the core once it is sent. */
  #noteOp(op: InkOp): void {
    if (op.type === 'add') {
      const page = this.#pages.get(op.page);
      if (page) page.known = true;
    }
  }

  /** The strokes of a page that operations nobody has taken yet added, removed or changed. */
  #heldStrokes(page: DocId): Set<StrokeId> {
    const ids = new Set<StrokeId>();
    for (const op of this.#heldOps) {
      for (const id of opStrokes(op, page)) ids.add(id);
    }
    return ids;
  }

  /** Runs `send` now, or at pen-up when the pen is down: listeners may write to the DOM. */
  #later(send: () => void): void {
    if (this.#penDown) this.#queue.push(send);
    else send();
  }

  #flush(): void {
    const queue = this.#queue;
    this.#queue = [];
    for (const send of queue) send();
  }

  #emitViewport(): void {
    this.#later(() => {
      this.#emit('viewport', this.viewport());
      if (this.#selection) this.#emit('selection', this.selection());
    });
  }

  // ----- geometry -----

  /** Reads the host's box. A layout read, done at pen-down and on resize, never per sample. */
  #measure(): void {
    const rect = this.#host.getBoundingClientRect();
    const view = this.#host.ownerDocument.defaultView;
    const dpr = view?.devicePixelRatio || 1;
    this.#left = rect.left;
    this.#top = rect.top;
    const w = Math.round(rect.width * dpr);
    const h = Math.round(rect.height * dpr);
    const changed =
      w !== Math.round(this.#width * this.#dpr) ||
      h !== Math.round(this.#height * this.#dpr) ||
      dpr !== this.#dpr;
    this.#width = rect.width;
    this.#height = rect.height;
    this.#dpr = dpr;
    if (!changed) return;
    this.#view = this.#clamp(this.#view);
    this.#viewShown = this.#view;
    this.#live.resize(w, h, (page) => this.#matrixOf(page));
    this.#overlay.resize(w, h, dpr);
    this.#tiles.setViewport(this.#width, this.#height, dpr, this.#columnHeight);
    this.#tiles.setView(this.#view, true);
    this.#drawSelection();
    this.#emitViewport();
  }

  #resized(): void {
    if (this.#penDown) {
      this.#resizePending = true;
      return;
    }
    this.#measure();
  }

  #limits(): ViewLimits {
    return { columnHeight: this.#columnHeight, width: this.#width, height: this.#height };
  }

  #clamp(view: ViewState): ViewState {
    return this.#move.clamp(view, this.#limits());
  }

  /** Device px per unit. */
  #scale(): number {
    return scaleOf(this.#view.zoom) * this.#dpr;
  }

  /** Page units to device px of the live and overlay canvases, matching the tiles' pixels. */
  #matrixOf(pageHandle: number): PageMatrix | undefined {
    const page = this.#column.find((p) => p.handle === pageHandle);
    if (!page) return undefined;
    const scale = this.#scale();
    return {
      scale,
      ox: Math.round(-this.#view.x * scale),
      oy: Math.round(-this.#view.y * scale) + page.top * scale,
    };
  }

  #columnX(clientX: number): number {
    return this.#view.x + (clientX - this.#left) / scaleOf(this.#view.zoom);
  }

  #columnY(clientY: number): number {
    return this.#view.y + (clientY - this.#top) / scaleOf(this.#view.zoom);
  }

  #pageAt(columnY: number): PageState | undefined {
    for (const p of this.#column) {
      if (columnY >= p.top && columnY <= p.top + p.height) return p;
    }
    return undefined;
  }

  /** The page nearest to a column position: an eraser or lasso may start on the desk. */
  #pageNear(columnY: number): PageState | undefined {
    let best: PageState | undefined;
    let bestDistance = Number.POSITIVE_INFINITY;
    for (const p of this.#column) {
      const d = Math.max(p.top - columnY, columnY - (p.top + p.height), 0);
      if (d < bestDistance) {
        bestDistance = d;
        best = p;
      }
    }
    return best;
  }

  #columnBox(page: PageState, b: Box): Box {
    return { x0: b.x0, y0: b.y0 + page.top, x1: b.x1, y1: b.y1 + page.top };
  }

  #invalidate(page: PageState, area: Box): void {
    if (!page.placed || boxEmpty(area)) return;
    this.#tiles.invalidate(this.#columnBox(page, area), this.#rev);
  }

  // ----- pictures under the ink (PDF slides) -----

  /** The light theme pages with a picture use: the theme itself where it is light. */
  #light(): InkTheme {
    return this.#theme.tone === 'light' ? this.#theme : this.#lightTheme;
  }

  /** The theme a page is drawn with: light paper under a picture (pdf-import.md). */
  #themeOf(page: PageState): InkTheme {
    return page.backdrop ? this.#light() : this.#theme;
  }

  /**
   * Asks for the pictures of the pages near the view, one at a time, in the window's idle time
   * and never while the pen is down (plan: "PDF-Seiten rendert pdf.js im Leerlauf"). The
   * renderer keeps the pictures nearest the view that fit into the byte budget
   * ({@link DEFAULT_BACKDROP_BUDGET}); a page further away gives its picture back and asks
   * again when it comes near.
   */
  #wantBackdrops(): void {
    if (!this.#backdrops || this.#destroyed || this.#backdropIdle) return;
    if (!this.#column.some((p) => p.backdrop)) return;
    const view = this.#host.ownerDocument.defaultView;
    const go = () => {
      this.#backdropIdle = false;
      this.#nextBackdrop();
    };
    this.#backdropIdle = true;
    if (view && typeof view.requestIdleCallback === 'function') {
      view.requestIdleCallback(go, { timeout: 500 });
    } else {
      setTimeout(go, 50);
    }
  }

  /** The bytes of a page's picture drawn `width` device px wide. */
  #pictureBytes(page: PageState, width: number): number {
    const r = page.backdrop?.rect;
    if (!r || !(r.w > 0) || width <= 0) return 0;
    return width * Math.max(1, Math.round((width * r.h) / r.w)) * 4;
  }

  /**
   * How wide each page's picture should be held, nearest to the middle of the view first; 0
   * for a page that gives its picture back. The page in view gets the width the screen shows
   * it at. The others get theirs while the byte budget lasts; of those, the two nearest get a
   * narrower picture rather than none, so the pages beside the one in view never show bare
   * paper.
   */
  #backdropPlan(): { p: PageState; d: number; width: number }[] {
    const screen = this.#height / scaleOf(this.#view.zoom);
    const middle = this.#view.y + screen / 2;
    const scale = this.#scale();
    let left = this.#backdropBudget;
    return this.#column
      .filter((p) => p.backdrop)
      .map((p) => ({ p, d: Math.max(p.top - middle, middle - (p.top + p.height), 0) }))
      .sort((a, b) => a.d - b.d)
      .map(({ p, d }, i) => {
        const r = p.backdrop?.rect ?? { x: 0, y: 0, w: PAGE_WIDTH, h: 1 };
        let width = backdropWidth(r.w, scale);
        if (i > 0 && this.#pictureBytes(p, width) > left) {
          const fits = Math.floor(Math.sqrt((left * r.w) / (4 * r.h)));
          width = i < BACKDROPS_NEAR ? Math.max(BACKDROP_MIN_PX, Math.min(width, fits)) : 0;
        }
        left = Math.max(0, left - this.#pictureBytes(p, width));
        return { p, d, width };
      });
  }

  #nextBackdrop(): void {
    const source = this.#backdrops;
    if (!source || this.#destroyed) return;
    if (this.#penDown) return; // asked again at the lift
    const screen = this.#height / scaleOf(this.#view.zoom);
    const plan = this.#backdropPlan();
    // Pages beyond the budget give their pictures back.
    for (const { p, width } of plan) {
      if (width > 0) continue;
      p.backdropTask?.abort();
      p.backdropTask = undefined;
      if (p.backdropShown > 0) {
        p.backdropShown = 0;
        this.#send({ type: 'backdrop', rev: ++this.#rev, page: p.handle, image: null });
      }
    }
    if (plan.some(({ p }) => p.backdropTask)) return;
    const now = performance.now();
    // Wanted now: the page in view with the two beside it, and whatever else is within a
    // screen of the view.
    const missing = plan
      .filter(({ d, width }, i) => width > 0 && (i < BACKDROPS_NEAR || d <= screen))
      .filter(
        ({ p, width }) =>
          (p.backdropShown < width * BACKDROP_TOO_SMALL ||
            p.backdropShown > width * BACKDROP_TOO_LARGE) &&
          !this.#backdropFailed.has(p.backdrop?.key ?? ''),
      )
      .map(({ p, width }) => ({
        p,
        width,
        after: this.#backdropRetry.get(p.backdrop?.key ?? '')?.after ?? 0,
      }));
    const next = missing.find(({ after }) => after <= now);
    const wanted = next?.p.backdrop;
    if (!next || !wanted) {
      // Every picture still missing failed a moment ago: the first of them says when to ask.
      if (missing.length > 0) {
        this.#retryBackdrops(Math.min(...missing.map(({ after }) => after)) - now);
      }
      return;
    }
    const { p, width } = next;
    const key = wanted.key;
    const task = new AbortController();
    p.backdropTask = task;
    source(key, width, task.signal).then(
      (image) => {
        if (p.backdropTask === task) p.backdropTask = undefined;
        this.#backdropRetry.delete(key);
        if (task.signal.aborted || this.#destroyed || p.backdrop?.key !== key || !p.placed) {
          image.close();
          return;
        }
        // Pictures reach the tiles with the pen up, like every other change.
        this.#later(() => {
          // The page may have gone, or got another picture, while the pen was down.
          if (
            this.#destroyed ||
            this.#pages.get(p.id) !== p ||
            !p.placed ||
            p.backdrop?.key !== key
          ) {
            image.close();
            return;
          }
          p.backdropShown = width;
          this.#send({ type: 'backdrop', rev: ++this.#rev, page: p.handle, image });
          const r = wanted.rect;
          this.#invalidate(p, { x0: r.x, y0: r.y, x1: r.x + r.w, y1: r.y + r.h });
          this.#wantBackdrops();
        });
      },
      (error: unknown) => {
        if (p.backdropTask === task) p.backdropTask = undefined;
        if (task.signal.aborted || this.#destroyed) return;
        if (isPermanentFailure(error)) {
          // A picture that can never be drawn stays away: the page shows its light paper.
          this.#backdropFailed.add(key);
        } else {
          // Anything else may pass (the core was busy, a read failed once): the page asks
          // again, later each time, so a core that stays down is not asked without end.
          const tries = (this.#backdropRetry.get(key)?.tries ?? 0) + 1;
          const wait = Math.min(BACKDROP_RETRY_MAX_MS, BACKDROP_RETRY_MS * 2 ** (tries - 1));
          this.#backdropRetry.set(key, { tries, after: performance.now() + wait });
        }
        this.#wantBackdrops();
      },
    );
  }

  /**
   * Asks now for the pictures that failed in passing, without waiting for their turn: what was
   * in their way is gone (the file of a slide arrived on this device). Pictures that can never
   * be drawn stay away.
   */
  retryBackdrops(): void {
    if (this.#destroyed || this.#backdropRetry.size === 0) return;
    this.#backdropRetry.clear();
    this.#wantBackdrops();
  }

  /**
   * Asks for the pictures again in `wait` ms: the one timer of the pictures that failed. It is
   * set anew each time, for the one whose turn comes first.
   */
  #retryBackdrops(wait: number): void {
    if (this.#backdropTimer !== undefined) clearTimeout(this.#backdropTimer);
    this.#backdropTimer = setTimeout(() => {
      this.#backdropTimer = undefined;
      this.#wantBackdrops();
    }, wait + 1);
  }

  // ----- theme, paper, layout -----

  /** Applies a theme: one message to the renderer and one repaint of the tiles. */
  setTheme(theme: InkTheme): void {
    if (this.#penDown) {
      this.#queue.push(() => this.setTheme(theme));
      return;
    }
    this.#theme = theme;
    for (const page of this.#column) {
      if (page.sheet) page.sheet.style.background = this.#themeOf(page).paper;
    }
    this.#send({ type: 'theme', rev: ++this.#rev, theme, light: this.#light() });
    this.#tiles.invalidate(undefined, this.#rev);
    this.#applyToolStyle();
    this.#renderSprite();
    this.#drawSelection();
  }

  /** Sets the course's paper (`course.set_paper`); no ink moves. */
  setPaper(paper: Paper): void {
    if (this.#penDown) {
      this.#queue.push(() => this.setPaper(paper));
      return;
    }
    this.#paper = paper;
    this.#sendLayout();
    this.#tiles.invalidate(undefined, this.#rev);
  }

  /**
   * Sets the pages of the column, top to bottom. On A4 paper leave a gap between pages (the
   * desk shows through); on endless paper lay them out without one. Pages that are not listed
   * any more are forgotten with their ink.
   */
  setLayout(pages: readonly PageLayout[]): void {
    if (this.#penDown) {
      this.#queue.push(() => this.setLayout(pages));
      return;
    }
    // The same pages in the same places: nothing to lay out, and no tile to paint again. The
    // editor sets the layout whenever the page list may have changed, which is often.
    const same =
      pages.length === this.#column.length &&
      pages.every((p, i) => {
        const now = this.#column[i];
        return (
          now?.id === p.id &&
          now.top === p.top &&
          now.height === p.height &&
          now.backdrop?.key === p.backdrop?.key
        );
      });
    if (same && pages.length > 0) return;
    const anchors = this.#anchors();
    for (const page of this.#pages.values()) page.placed = false;
    this.#column = pages.map((p) => {
      const page = this.#page(p.id);
      page.top = p.top;
      page.height = p.height;
      page.placed = true;
      if (page.backdrop?.key !== p.backdrop?.key) {
        // Another picture, or none any more: the old one goes from the renderer.
        page.backdropTask?.abort();
        page.backdropTask = undefined;
        if (page.backdropShown > 0) {
          this.#send({ type: 'backdrop', rev: ++this.#rev, page: page.handle, image: null });
        }
        page.backdropShown = 0;
        if (page.sheet) page.sheet.style.background = '';
      }
      page.backdrop = p.backdrop
        ? { key: p.backdrop.key, rect: { ...p.backdrop.rect } }
        : undefined;
      return page;
    });
    for (const page of [...this.#pages.values()]) {
      if (!page.placed) this.dropPage(page.id);
    }
    this.#columnHeight = this.#column.reduce((h, p) => Math.max(h, p.top + p.height), 0);
    const doc = this.#host.ownerDocument;
    for (const page of this.#column) {
      if (!page.sheet) {
        page.sheet = doc.createElement('div');
        // A stable name for tests and tools, whatever element holds the sheets.
        page.sheet.dataset['sheet'] = '';
        const s = page.sheet.style;
        s.position = 'absolute';
        s.left = '0';
        s.width = `${PAGE_WIDTH}px`;
        this.#tiles.units.prepend(page.sheet);
      }
      page.sheet.style.background = this.#themeOf(page).paper;
      page.sheet.style.top = `${page.top}px`;
      page.sheet.style.height = `${page.height}px`;
    }
    this.#sendLayout();
    // The page the person works on stays where it is on the screen, whatever came, went or
    // grew above it: pages move under the view only by the person's own hand.
    const anchor = anchors.find((a) => a.page.placed);
    const y = anchor ? this.#view.y + anchor.page.top - anchor.top : this.#view.y;
    this.#view = this.#clamp({ ...this.#view, y });
    this.#viewShown = this.#view;
    // Strokes that wait for their tiles moved with their pages.
    this.#live.move((p) => {
      const page = this.#column.find((c) => c.handle === p.page);
      return page ? this.#columnBox(page, p.box) : undefined;
    });
    this.#tiles.setViewport(this.#width, this.#height, this.#dpr, this.#columnHeight);
    this.#tiles.invalidate(undefined, this.#rev);
    this.#tiles.setView(this.#view);
    this.#live.redraw((page) => this.#matrixOf(page));
    this.#drawSelection();
    this.#emitViewport();
    if (!this.#penDown) this.#applyToolStyle();
    this.#wantBackdrops();
  }

  /**
   * The pages the view may be anchored to when the layout changes, best first, each with its
   * top edge as it is now: the page the person last worked on while any of it is on screen,
   * then the page in the middle of the screen, then the other pages on screen from the nearest
   * to the middle. The first that the new layout still has keeps its place on the screen.
   */
  #anchors(): { page: PageState; top: number }[] {
    const k = scaleOf(this.#view.zoom);
    const y0 = this.#view.y;
    const y1 = y0 + this.#height / k;
    const middle = (y0 + y1) / 2;
    const away = (p: PageState) => Math.max(p.top - middle, middle - (p.top + p.height), 0);
    const onScreen = this.#column
      .filter((p) => p.top < y1 && p.top + p.height > y0)
      .sort((a, b) => away(a) - away(b));
    const worked = this.#worked;
    const order =
      worked && onScreen.includes(worked)
        ? [worked, ...onScreen.filter((p) => p !== worked)]
        : onScreen;
    return order.map((page) => ({ page, top: page.top }));
  }

  #sendLayout(): void {
    const pages: PageBox[] = this.#column.map((p) => ({
      page: p.handle,
      top: p.top,
      height: p.height,
      ...(p.backdrop ? { backdrop: p.backdrop.rect } : {}),
    }));
    this.#send({ type: 'layout', rev: ++this.#rev, paper: this.#paper, pages });
  }

  #page(id: DocId): PageState {
    let page = this.#pages.get(id);
    if (!page) {
      page = {
        id,
        handle: this.#nextPage++,
        top: 0,
        height: 0,
        placed: false,
        known: false,
        strokes: new Map(),
        byHandle: new Map(),
        sheet: undefined,
        backdrop: undefined,
        backdropShown: 0,
        backdropTask: undefined,
      };
      this.#pages.set(id, page);
    }
    return page;
  }

  // ----- ink from the core -----

  /**
   * Replaces the ink of a page with the records of `ink.page`, except for two kinds of strokes,
   * which keep the state the engine shows (they are neither replaced nor removed):
   * - strokes that an operation touched which no listener has taken yet: the core cannot know
   *   them, and the operation reaches it later (see {@link InkEngine.on});
   * - the strokes in `keep`: the ones touched by operations the editor has taken but the core
   *   had not answered when the `ink.page` call started, or that came after it
   *   ({@link opStrokes}). The answer may be older than those operations, and a stroke the
   *   person just wrote never leaves the screen because of it.
   */
  setPageInk(page: DocId, records: readonly InkRecord[], keep?: Iterable<StrokeId>): void {
    const state = this.#page(page);
    const held = this.#heldStrokes(page);
    if (keep) for (const id of keep) held.add(id);
    const loaded = new Set(records.map((r) => r.id));
    const remove = [...state.strokes.keys()].filter((id) => !loaded.has(id) && !held.has(id));
    const upsert = held.size > 0 ? records.filter((r) => !held.has(r.id)) : records;
    state.known = true;
    this.applyInk(page, { upsert, remove });
  }

  /**
   * Applies changes from the core: other windows, undo and redo. `upsert` are records fetched
   * with `ink.strokes`, `remove` the ids of an `InkDelta`. While the pen is down the change
   * waits for pen-up.
   */
  applyInk(
    page: DocId,
    change: { upsert?: readonly InkRecord[]; remove?: readonly StrokeId[] },
  ): void {
    if (this.#penDown) {
      this.#queue.push(() => this.applyInk(page, change));
      return;
    }
    const state = this.#page(page);
    state.known = true;
    let area = EMPTY_BOX;
    const removed: number[] = [];
    for (const id of change.remove ?? []) {
      const s = state.strokes.get(id);
      if (!s) continue;
      area = boxUnion(area, s.bounds);
      this.#forget(state, s);
      removed.push(s.handle);
    }
    const put: StrokePut[] = [];
    for (const record of change.upsert ?? []) {
      const old = state.strokes.get(record.id);
      const stroke: StrokeState = {
        id: record.id,
        handle: old?.handle ?? this.#nextStroke++,
        bytes: old && sameBytes(old.bytes, record.stroke) ? old.bytes : record.stroke,
        xf: record.xf,
        style: record.style,
        bounds: EMPTY_BOX,
      };
      if (!this.#index(state, stroke)) continue;
      if (old) area = boxUnion(area, old.bounds);
      area = boxUnion(area, stroke.bounds);
      put.push(this.#put(stroke, stroke.bytes !== old?.bytes));
    }
    if (put.length === 0 && removed.length === 0) return;
    this.#send({ type: 'strokes', rev: ++this.#rev, page: state.handle, put, remove: removed });
    this.#invalidate(state, area);
    this.#pruneSelection();
  }

  /** Puts a stroke into the page's maps and the core's index. False when it does not decode. */
  #index(page: PageState, s: StrokeState): boolean {
    try {
      s.bounds = this.#core.scenePut(page.handle, s.handle, s.bytes, s.xf, s.style?.width);
    } catch (error) {
      if (error instanceof InkCoreError) return false;
      throw error;
    }
    page.strokes.set(s.id, s);
    page.byHandle.set(s.handle, s);
    return true;
  }

  #forget(page: PageState, s: StrokeState): void {
    this.#core.sceneRemove(page.handle, s.handle);
    page.strokes.delete(s.id);
    page.byHandle.delete(s.handle);
  }

  /** Forgets a page and its ink (it left the screen for good, or the section was closed). */
  dropPage(page: DocId): void {
    if (this.#penDown) {
      this.#queue.push(() => this.dropPage(page));
      return;
    }
    const state = this.#pages.get(page);
    if (!state) return;
    if (this.#selection?.page === state) this.clearSelection();
    if (this.#worked === state) this.#worked = undefined;
    // A picture still being drawn for it is not wanted any more (the renderer forgets the one
    // it has with the page).
    state.backdropTask?.abort();
    state.backdropTask = undefined;
    state.backdropShown = 0;
    this.#core.sceneDrop(state.handle);
    this.#send({ type: 'drop', rev: ++this.#rev, page: state.handle });
    state.sheet?.remove();
    this.#pages.delete(page);
    if (state.placed) {
      this.#column = this.#column.filter((p) => p !== state);
      this.#tiles.invalidate(undefined, this.#rev);
    }
  }

  /** The box around a page's ink in page units, or undefined for a page without ink. */
  inkBounds(page: DocId): PageRect | undefined {
    const state = this.#pages.get(page);
    if (!state) return undefined;
    const box = this.#core.sceneBounds(state.handle);
    return boxEmpty(box) ? undefined : rectOf(box);
  }

  /**
   * Strokes of a page as they are now, with their transforms and styles. One the page does not
   * have (erased, or moved to another page) is left out.
   */
  strokes(page: DocId, ids: Iterable<StrokeId>): InkRecord[] {
    const have = this.#pages.get(page)?.strokes;
    const out: InkRecord[] = [];
    for (const id of ids) {
      const s = have?.get(id);
      if (s) out.push(recordOf(s));
    }
    return out;
  }

  /** The number of strokes the engine holds for a page. */
  strokeCount(page: DocId): number {
    return this.#pages.get(page)?.strokes.size ?? 0;
  }

  // ----- tools and settings -----

  /** Selects the tool of the pen tip, of a writing finger and of the left mouse button. */
  setTool(tool: InkTool): void {
    if (this.#penDown) {
      this.#queue.push(() => this.setTool(tool));
      return;
    }
    if (tool.kind !== 'lasso') this.clearSelection();
    this.#tool = tool;
    this.#applyToolStyle();
  }

  get tool(): InkTool {
    return this.#tool;
  }

  /** Mode and size of the eraser: the eraser tool, the pen's eraser end and its barrel button. */
  setEraser(eraser: EraserPrefs): void {
    this.#eraser = eraser;
  }

  /** Settings of the preferences that concern input. */
  setInput(settings: {
    fingerMode?: 'auto' | 'on';
    handedness?: 'right' | 'left';
    gestures?: Gestures;
    penSeen?: boolean;
  }): void {
    this.#controller.configure({
      ...(settings.fingerMode !== undefined && { fingerMode: settings.fingerMode }),
      ...(settings.handedness !== undefined && { handedness: settings.handedness }),
      ...(settings.penSeen !== undefined && { penSeen: settings.penSeen }),
      ...(settings.gestures && {
        twoFingerUndo: settings.gestures.two_finger_undo,
        barrelErase: settings.gestures.barrel_erase,
      }),
    });
  }

  /**
   * Applies the palm rejection to touches outside the canvas: while the pen is in range and
   * for 500 ms after, touch input on `root` is stopped (plan: "verwirft die ganze App jede
   * Berührung"). Returns the function that removes it.
   */
  guardTouches(root: HTMLElement): () => void {
    return guardTouches(root, this.#controller, this.#host);
  }

  #penFill(theme: InkTheme = this.#theme): {
    colour: string;
    alpha: number;
    blend: 'normal' | 'multiply' | 'lighten';
  } {
    if (this.#tool.kind !== 'pen') return { colour: theme.inks.ink, alpha: 1, blend: 'normal' };
    const pen = this.#tool.pen;
    const fill = fillOf(
      theme,
      TOOL_CODE[pen.tool],
      penColourCode(pen.colour),
      [0, 0, 0, 0],
      pen.tool === 'pencil' ? PENCIL_OPACITY : 1,
    );
    if (!fill.under) return { colour: fill.colour, alpha: fill.alpha, blend: 'normal' };
    // A highlighter goes under the ink. Above the tiles that is `multiply` on light paper; on
    // dark paper `lighten` keeps the lighter ink visible through the tint.
    return {
      colour: fill.colour,
      alpha: fill.alpha,
      blend: fill.blend === 'multiply' ? 'multiply' : 'lighten',
    };
  }

  /** The live layer's blend that was set last, so a scroll writes the DOM only on a change. */
  #liveStyle = '';

  /**
   * Blends the live layer like the active pen, on the paper of the page in the middle of the
   * view: a slide is light paper also in a dark theme, where a highlighter blends otherwise. A
   * DOM write, so only with the pen up: on tool, theme, layout and view changes, and only when
   * the blend changes.
   */
  #applyToolStyle(): void {
    const middle = this.#view.y + this.#height / scaleOf(this.#view.zoom) / 2;
    const page = this.#pageAt(middle) ?? this.#pageNear(middle);
    const fill = this.#penFill(page ? this.#themeOf(page) : this.#theme);
    const style = `${fill.alpha} ${fill.blend}`;
    if (style === this.#liveStyle) return;
    this.#liveStyle = style;
    this.#live.setStyle(fill.alpha, fill.blend);
  }

  // ----- view -----

  /** What is on screen. */
  viewport(): Viewport {
    const y = this.#view.y;
    let page = this.#column[0];
    for (const p of this.#column) {
      if (p.top <= y + 1e-6) page = p;
      else break;
    }
    const k = scaleOf(this.#view.zoom);
    return {
      page: page?.id,
      y: page ? y - page.top : y,
      zoom: this.#view.zoom,
      column: { x: this.#view.x, y },
      desk: {
        left: Math.max(0, -this.#view.x * k),
        right: Math.max(0, this.#width - (PAGE_WIDTH - this.#view.x) * k),
        top: Math.max(0, -y * k),
      },
    };
  }

  #setView(view: ViewState, now = false): void {
    this.#stopRolling();
    this.#move.settle();
    this.#view = this.#clamp(view);
    this.#showView(now);
  }

  /**
   * Fingers and the wheel move the view: the state changes at once, the screen once per frame.
   * Two fingers report one after the other and faster than the screen refreshes, so there are
   * several reports per frame, and only the last one is ever seen.
   */
  #moveView(view: ViewState): void {
    this.#view = this.#clamp(view);
    const win = this.#host.ownerDocument.defaultView;
    if (!win) this.#showView();
    else this.#viewFrame ??= win.requestAnimationFrame(() => this.#showView());
  }

  /**
   * The fingers are gone since `time` (page clock): the page rolls on after a flick, and goes
   * back into its bounds after a pinch. Who asked for less motion gets both at once. Under a
   * pen that writes the page stays: it goes back after the stroke ({@link #strokeEnd}).
   */
  #letGo(time = Number.POSITIVE_INFINITY): void {
    if (this.#penDown) return;
    this.#stopRolling();
    this.#move.letGo(time);
    if (!this.#move.rolls) return;
    const win = this.#host.ownerDocument.defaultView;
    if (!win || win.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      this.#setView(this.#view);
      return;
    }
    this.#rollTime = win.performance.now();
    this.#rollFrame = win.requestAnimationFrame((now) => this.#roll(win, now));
  }

  /** Lets go of a page that is still held after `ms` in which nothing touches it. */
  #letGoLater(ms: number): void {
    clearTimeout(this.#letGoTimer);
    this.#letGoTimer = undefined;
    if (!this.#move.held || this.#fingers) return;
    this.#letGoTimer = setTimeout(() => this.#letGo(), ms);
  }

  #roll(win: Window, now: number): void {
    // A window that was away for a while goes on where it was.
    const ms = Math.min(50, Math.max(0, now - this.#rollTime));
    this.#rollTime = now;
    this.#view = this.#move.roll(this.#view, ms, this.#limits());
    this.#rollFrame = this.#move.rolls
      ? win.requestAnimationFrame((next) => this.#roll(win, next))
      : undefined;
    this.#showView();
  }

  /** The page stands where it is seen. */
  #stopRolling(): void {
    this.#move.stop();
    clearTimeout(this.#letGoTimer);
    this.#letGoTimer = undefined;
    if (this.#rollFrame === undefined) return;
    this.#host.ownerDocument.defaultView?.cancelAnimationFrame(this.#rollFrame);
    this.#rollFrame = undefined;
  }

  /** Brings the screen to the view. */
  #showView(now = false): void {
    if (this.#viewFrame !== undefined) {
      this.#host.ownerDocument.defaultView?.cancelAnimationFrame(this.#viewFrame);
      this.#viewFrame = undefined;
    }
    const next = this.#view;
    const was = this.#viewShown;
    const moved = next.x !== was.x || next.y !== was.y || next.zoom !== was.zoom;
    this.#viewShown = next;
    this.#tiles.setView(next, now);
    if (!moved) return;
    this.#live.redraw((page) => this.#matrixOf(page));
    this.#drawSelection();
    this.#emitViewport();
    if (!this.#penDown) this.#applyToolStyle();
    this.#wantBackdrops();
  }

  /** Sets the zoom (0.25 to 6), keeping the point at (x, y) CSS px of the host in place. */
  setZoom(zoom: number, x = this.#width / 2, y = this.#height / 2): void {
    if (this.#penDown) return;
    this.#setView(zoomAround(this.#view, clampZoom(zoom) / this.#view.zoom, x, y));
  }

  /** Fits the page width to the host, and brings a page pushed aside back to the middle. */
  fitWidth(): void {
    if (this.#penDown) return;
    const zoom = fitWidthZoom(this.#width, FIT_MARGIN_PX);
    this.#move.centre();
    this.#setView({ ...this.#view, zoom, x: 0 }, true);
  }

  /** Scrolls down by a share of the host's height, or up where it is negative (the page keys). */
  scrollBy(share: number): void {
    if (this.#penDown) return;
    this.#setView(panBy(this.#view, 0, -share * this.#height), true);
  }

  /** Scrolls so that `y` units below the top of `page` are at the top of the host. */
  scrollTo(page: DocId, y = 0): void {
    const state = this.#pages.get(page);
    if (this.#penDown || !state?.placed) return;
    this.#setView({ ...this.#view, y: state.top + y }, true);
  }

  /**
   * Brings a rectangle of a page into view without zooming, moving as little as needed: where
   * undo and redo changed ink (`Location.rect`). Without `rect` it shows the page's top.
   */
  reveal(page: DocId, rect?: PageRect): void {
    const state = this.#pages.get(page);
    if (this.#penDown || !state?.placed) return;
    if (!rect) {
      this.scrollTo(page);
      return;
    }
    const k = scaleOf(this.#view.zoom);
    const w = this.#width / k;
    const h = this.#height / k;
    const margin = Math.min(24, w / 8, h / 8);
    let { x, y } = this.#view;
    const top = state.top + rect.y;
    if (top - margin < y) y = top - margin;
    else if (top + rect.h + margin > y + h) y = Math.min(top - margin, top + rect.h + margin - h);
    if (rect.x - margin < x) x = rect.x - margin;
    else if (rect.x + rect.w + margin > x + w) {
      x = Math.min(rect.x - margin, rect.x + rect.w + margin - w);
    }
    this.#setView({ x, y, zoom: this.#view.zoom }, true);
  }

  #wheel(e: WheelEvent): void {
    e.preventDefault();
    if (this.#penDown) return;
    const lines = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? this.#height : 1;
    const time = e.timeStamp;
    // What the fingers did before they lifted may arrive after the word that they did.
    if (time > this.#wheelEnd + WHEEL_LATE_MS) this.#stopRolling();
    if (time - this.#wheelTime > WHEEL_RUN_MS) this.#move.start();
    this.#wheelTime = time;
    const zooms = time - this.#wheelZoom < WHEEL_RUN_MS;
    if (e.ctrlKey || e.metaKey) {
      // A pinch on a trackpad arrives as Ctrl and many small steps of the wheel. It holds the
      // page like two fingers on the screen; under a mouse's few large ones it stays in the
      // middle.
      if (!zooms) this.#wheelPinch = Math.abs(e.deltaY * lines) < WHEEL_NOTCH_PX;
      this.#wheelZoom = time;
      const factor = Math.exp(-e.deltaY * lines * 0.0025);
      const [x, y] = [e.clientX - this.#left, e.clientY - this.#top];
      this.#moveView(
        this.#wheelPinch
          ? this.#move.zoom(this.#view, factor, x, y, this.#limits(), time)
          : zoomAround(this.#view, factor, x, y),
      );
    } else {
      // What a pinch on a trackpad drifts follows the fingers and pushes nothing aside.
      const pinch = zooms ? { spread: Infinity, zooms: this.#wheelPinch } : undefined;
      const [dx, dy] = [-e.deltaX * lines, -e.deltaY * lines];
      this.#moveView(this.#move.pan(this.#view, dx, dy, this.#limits(), time, pinch));
    }
    // Nobody says that a pinch has ended: it has once the wheel is quiet.
    if (!this.#move.rolls) this.#letGoLater(WHEEL_RUN_MS);
  }

  /**
   * Two fingers lifted from a trackpad that scrolled (`time` on the page clock). Only the Linux
   * helper says so: macOS and Windows go on sending wheel events of their own instead.
   */
  #wheelLifted(time: number): void {
    this.#wheelEnd = time;
    if (!this.#fingers) this.#letGo(time);
  }

  // ----- input -----

  #input(batch: SampleBatch): void {
    const timed = batch.phase === 'down' || batch.phase === 'move';
    if (!timed) {
      this.#controller.batch(batch);
      return;
    }
    const start = performance.now();
    this.#controller.batch(batch);
    if (this.#session && this.#session.kind !== 'ignored') {
      this.#metrics.record(performance.now() - start);
    }
  }

  #actions(): InputActions {
    return {
      strokeStart: (kind, role, batch) => this.#strokeStart(kind, role, batch),
      strokeMove: (batch) => this.#strokeMove(batch),
      strokeEnd: (batch) => this.#strokeEnd(batch, false),
      strokeCancel: () => this.#strokeEnd(undefined, true),
      navHold: () => {
        this.#fingers = true;
        this.#stopRolling();
      },
      navStart: (from) => {
        if (from) this.#move.start(from.dx, from.dy);
        else this.#move.goOn();
        this.#pinchZoom = this.#view.zoom;
      },
      pan: (dx, dy, time, pinch) =>
        this.#moveView(this.#move.pan(this.#view, dx, dy, this.#limits(), time, pinch)),
      zoom: (factor, x, y, time) => {
        // The pinch is followed unclamped, so the zoom does not drift at its limits.
        this.#pinchZoom *= factor;
        const to = clampZoom(this.#pinchZoom) / this.#view.zoom;
        const [px, py] = [x - this.#left, y - this.#top];
        this.#moveView(this.#move.zoom(this.#view, to, px, py, this.#limits(), time));
      },
      navEnd: (time) => {
        this.#fingers = false;
        this.#letGo(time);
      },
      tap: (fingers) => this.#emit('gesture', { action: fingers === 2 ? 'undo' : 'redo' }),
      penSeen: () => this.#later(() => this.#emit('penSeen', {})),
      hover: (at) => {
        if (!at) return;
        this.#mouseRun = undefined;
        if (this.#cursorHidden) return;
        this.#cursorHidden = true;
        this.#emit('cursor', { hidden: true });
      },
    };
  }

  #strokeStart(kind: SampleKind, role: StrokeRole, batch: SampleBatch): void {
    // The host may have moved since the last stroke (a panel opened): one layout read.
    const rect = this.#host.getBoundingClientRect();
    this.#left = rect.left;
    this.#top = rect.top;
    // The page stands still under the pen. A scroll that waits for its frame is shown first:
    // the stroke is drawn over what is seen.
    this.#stopRolling();
    if (this.#viewFrame !== undefined) this.#showView();
    this.#penDown = true;
    // The contact has a session from here on, whatever fails below: its lift looks for one,
    // and without it the pen would stay down for the engine until the next stroke ended.
    this.#session = { kind: 'ignored' };
    this.#tiles.setFrozen(true);
    try {
      this.#emit('pen', { down: true });
    } finally {
      // A listener that throws must not cost the stroke: it starts all the same.
      this.#open(kind, role, batch);
    }
  }

  /** Starts what the contact does: ink, the eraser, a lasso or the drag of a selection. */
  #open(kind: SampleKind, role: StrokeRole, batch: SampleBatch): void {
    const cx = batch.samples[SampleField.x] as number;
    const cy = batch.samples[SampleField.y] as number;
    const tool = role === 'erase' ? 'eraser' : this.#tool.kind;
    // Ink is written on a page; the eraser and the lasso also work from the desk beside it.
    const y = this.#columnY(cy);
    const page = tool === 'pen' ? this.#pageAt(y) : this.#pageNear(y);

    if (tool === 'lasso' && this.#selection) {
      const drag = this.#dragStart(cx, cy);
      if (drag) {
        this.#session = drag;
        return;
      }
    }
    if (this.#selection) this.#dropSelection();
    if (!page) {
      this.#session = { kind: 'ignored' };
      return;
    }
    this.#worked = page;
    if (tool === 'eraser') {
      this.#session = {
        kind: 'erase',
        page,
        precise: this.#eraser.mode === 'precise',
        radius: ERASER_RADIUS[this.#eraser.size],
        last: undefined,
        removed: new Map(),
        pieces: new Map(),
      };
      this.#erase(this.#session, batch);
    } else if (tool === 'lasso') {
      this.#session = {
        kind: 'lasso',
        page,
        points: [],
        x0: cx,
        y0: cy,
        lastX: Number.NaN,
        lastY: Number.NaN,
        moved: false,
      };
      this.#overlay.clear();
      this.#lasso(this.#session, batch);
    } else {
      this.#drawStart(kind, page, batch);
    }
  }

  #strokeMove(batch: SampleBatch): void {
    const s = this.#session;
    if (!s) return;
    switch (s.kind) {
      case 'draw':
        this.#draw(s, batch);
        break;
      case 'erase':
        this.#erase(s, batch);
        break;
      case 'lasso':
        this.#lasso(s, batch);
        break;
      case 'drag':
        this.#drag(s, batch);
        break;
      case 'ignored':
        break;
    }
  }

  #strokeEnd(batch: SampleBatch | undefined, cancelled: boolean): void {
    const s = this.#session;
    this.#session = undefined;
    if (!s) return;
    try {
      if (batch && !cancelled) {
        // The last sample belongs to the stroke.
        if (s.kind === 'draw') this.#draw(s, batch);
        else if (s.kind === 'erase') this.#erase(s, batch);
        else if (s.kind === 'lasso') this.#lasso(s, batch);
        else if (s.kind === 'drag') this.#drag(s, batch);
      }
      // From here on the pen is up: the DOM may change and the core may be called.
      this.#penDown = false;
      switch (s.kind) {
        case 'draw':
          this.#drawEnd(s, cancelled);
          break;
        case 'erase':
          this.#eraseEnd(s, cancelled);
          break;
        case 'lasso':
          this.#lassoEnd(s, cancelled);
          break;
        case 'drag':
          this.#dragEnd(s, cancelled);
          break;
        case 'ignored':
          break;
      }
    } finally {
      // Whatever went wrong above, the pen is up: nobody waits for a lift that already happened.
      this.#penDown = false;
      // A page that the stroke caught on its way back goes on once the pen rests.
      this.#letGoLater(PEN_REST_MS);
      this.#liftDone();
    }
  }

  /** The rest of a lift: the tiles go on, the listeners hear of it and get what waited. */
  #liftDone(): void {
    this.#tiles.setFrozen(false);
    this.#tiles.release();
    this.#afterTiles();
    this.#renderer.setPaused(false);
    this.#wantBackdrops();
    if (this.#resizePending) {
      this.#resizePending = false;
      this.#measure();
    }
    try {
      this.#emit('pen', { down: false });
    } finally {
      this.#flush();
    }
  }

  /** Tiles changed: strokes that they show now leave the live layer. */
  #afterTiles(): void {
    if (this.#penDown) return;
    this.#live.unpark(
      (p) => this.#tiles.covered(p.column, p.rev),
      (page) => this.#matrixOf(page),
    );
  }

  // ----- drawing -----

  #drawStart(kind: SampleKind, page: PageState, batch: SampleBatch): void {
    if (this.#tool.kind !== 'pen') {
      this.#session = { kind: 'ignored' };
      return;
    }
    const pen = this.#tool.pen;
    const matrix = this.#matrixOf(page.handle);
    if (!matrix) {
      this.#session = { kind: 'ignored' };
      return;
    }
    const session: DrawSession = {
      kind: 'draw',
      page,
      t0: batch.samples[SampleField.time] as number,
      input: INPUT_CODE[kind],
      pressure: batch.pressure,
      tilt: batch.tilt,
      // The ink of the page's paper: a slide is light paper also in a dark theme. The live
      // layer keeps its blend (a DOM write, never at pen-down).
      colour: this.#penFill(this.#themeOf(page)).colour,
      prev: [0, 0, 0],
      last: [0, 0, 0],
      lastPressure: 0,
    };
    try {
      this.#begin(session, pen.tool, penColourCode(pen.colour), pen.width);
    } catch {
      this.#session = { kind: 'ignored' };
      return;
    }
    // Main-thread tile painting waits while the pen writes.
    this.#renderer.setPaused(true);
    this.#session = session;
    this.#live.begin(matrix, session.colour);
    this.#draw(session, batch);
  }

  #begin(s: DrawSession, tool: keyof typeof TOOL_CODE, colour: number, width: number): void {
    this.#core.liveBegin({
      tool: TOOL_CODE[tool],
      colour,
      width: Math.min(65_535, Math.max(1, Math.round(width))),
      input: s.input,
      pressure: s.pressure,
      tilt: s.tilt,
      // Wall clock of pen-down: now, minus how long ago the first sample was taken.
      t0: Math.max(0, Math.round(Date.now() - (performance.now() - s.t0))),
    });
  }

  /** Converts the samples of a batch to quanta, feeds them to the core and draws the result. */
  #draw(s: DrawSession, batch: SampleBatch): void {
    const src = batch.samples;
    const n = src.length / SAMPLE_STRIDE;
    const ahead = this.#prediction === 'source' ? batch.predicted : undefined;
    const aheadMax = ahead ? ahead.length / SAMPLE_STRIDE : this.#prediction === 'linear' ? 1 : 0;
    const out = this.#core.sampleBuffer(n + aheadMax);
    const k = scaleOf(this.#view.zoom);
    const page = s.page;
    const maxX = PAGE_WIDTH * QUANTA_PER_UNIT;
    const maxY = page.height * QUANTA_PER_UNIT;
    const convert = (from: Float64Array, i: number, to: number): void => {
      const o = i * SAMPLE_STRIDE;
      const ux = this.#view.x + ((from[o + SampleField.x] as number) - this.#left) / k;
      const uy = this.#view.y + ((from[o + SampleField.y] as number) - this.#top) / k - page.top;
      const t = to * CORE_SAMPLE_STRIDE;
      // Ink stays on its page: samples beyond the edge are moved onto it.
      out[t] = Math.min(maxX, Math.max(0, Math.round(ux * QUANTA_PER_UNIT)));
      out[t + 1] = Math.min(maxY, Math.max(0, Math.round(uy * QUANTA_PER_UNIT)));
      const p = from[o + SampleField.pressure] as number;
      out[t + 2] = s.pressure && p === p ? Math.round(Math.min(1, Math.max(0, p)) * 1023) : 0;
      const tx = from[o + SampleField.tiltX] as number;
      const ty = from[o + SampleField.tiltY] as number;
      out[t + 3] = s.tilt && tx === tx ? Math.round(tx) : 0;
      out[t + 4] = s.tilt && ty === ty ? Math.round(ty) : 0;
      out[t + 5] = Math.max(0, Math.round(((from[o + SampleField.time] as number) - s.t0) * 2));
    };
    for (let i = 0; i < n; i++) convert(src, i, i);

    const lastAt = (n - 1) * CORE_SAMPLE_STRIDE;
    if (n > 1) {
      const at = lastAt - CORE_SAMPLE_STRIDE;
      s.prev = [out[at] as number, out[at + 1] as number, out[at + 5] as number];
    } else {
      s.prev = s.last;
    }
    s.last = [out[lastAt] as number, out[lastAt + 1] as number, out[lastAt + 5] as number];
    s.lastPressure = out[lastAt + 2] as number;

    // Prediction: drawn, never stored, and at most 3 mm ahead of the pen.
    let predicted = 0;
    if (batch.phase === 'move') {
      if (ahead) {
        for (let i = 0; i < aheadMax; i++) {
          convert(ahead, i, n + predicted);
          const t = (n + predicted) * CORE_SAMPLE_STRIDE;
          const far = Math.hypot(
            (out[t] as number) - s.last[0],
            (out[t + 1] as number) - s.last[1],
          );
          if (far > PREDICT_CAP_Q) break;
          predicted += 1;
        }
      } else if (this.#prediction === 'linear' && batch.kind === 'pen') {
        const dt = s.last[2] - s.prev[2];
        if (dt > 0) {
          const steps = (this.#predictMs * 2) / dt;
          let dx = (s.last[0] - s.prev[0]) * steps;
          let dy = (s.last[1] - s.prev[1]) * steps;
          const far = Math.hypot(dx, dy);
          if (far > PREDICT_CAP_Q) {
            dx *= PREDICT_CAP_Q / far;
            dy *= PREDICT_CAP_Q / far;
          }
          if (far >= 1) {
            const t = n * CORE_SAMPLE_STRIDE;
            out[t] = Math.round(s.last[0] + dx);
            out[t + 1] = Math.round(s.last[1] + dy);
            out[t + 2] = s.lastPressure;
            out[t + 3] = 0;
            out[t + 4] = 0;
            out[t + 5] = s.last[2] + Math.round(this.#predictMs * 2);
            predicted = 1;
          }
        }
      }
    }

    const delta = this.#core.livePush(n, predicted);
    this.#live.draw(delta);
    if (delta.taken < n) this.#continue(s, batch, delta.taken);
  }

  /**
   * The stroke is full (65,535 points): it ends here and the next one starts with the samples
   * that did not fit. The finished part waits for pen-up like any stroke.
   */
  #continue(s: DrawSession, batch: SampleBatch, taken: number): void {
    if (this.#tool.kind !== 'pen') return;
    const record = this.#finish(s);
    const pen = this.#tool.pen;
    const rest = batch.samples.subarray(taken * SAMPLE_STRIDE);
    if (rest.length === 0) return;
    s.t0 = rest[SampleField.time] as number;
    this.#begin(s, pen.tool, penColourCode(pen.colour), pen.width);
    const matrix = this.#matrixOf(s.page.handle);
    if (matrix) this.#live.begin(matrix, s.colour);
    if (record)
      this.#queue.push(() => this.#emit('op', { type: 'add', page: s.page.id, records: [record] }));
    this.#draw(s, { ...batch, samples: rest, phase: 'down' });
  }

  /** Ends the live stroke: it joins the page and parks on the live layer until its tile has it. */
  #finish(s: DrawSession): InkRecord | undefined {
    let bytes: Uint8Array;
    try {
      bytes = this.#core.liveEnd();
    } catch {
      this.#live.end(undefined, (page) => this.#matrixOf(page));
      return undefined;
    }
    const stroke: StrokeState = {
      id: this.#ids.next(),
      handle: this.#nextStroke++,
      bytes,
      xf: undefined,
      style: undefined,
      bounds: EMPTY_BOX,
    };
    if (!this.#index(s.page, stroke)) {
      this.#live.end(undefined, (page) => this.#matrixOf(page));
      return undefined;
    }
    this.#send({
      type: 'strokes',
      rev: ++this.#rev,
      page: s.page.handle,
      put: [this.#put(stroke, true)],
      remove: [],
    });
    const path = new Path2D();
    replayPath(path, this.#core.outline(bytes).path);
    const parked: Parked = {
      page: s.page.handle,
      path,
      box: stroke.bounds,
      column: this.#columnBox(s.page, stroke.bounds),
      colour: s.colour,
      rev: this.#rev,
    };
    this.#live.end(parked, (page) => this.#matrixOf(page));
    this.#invalidate(s.page, stroke.bounds);
    return { id: stroke.id, stroke: bytes };
  }

  #drawEnd(s: DrawSession, cancelled: boolean): void {
    if (cancelled) {
      this.#core.liveCancel();
      this.#live.end(undefined, (page) => this.#matrixOf(page));
      return;
    }
    const record = this.#finish(s);
    if (record) this.#emit('op', { type: 'add', page: s.page.id, records: [record] });
  }

  // ----- erasing -----

  #erase(s: EraseSession, batch: SampleBatch): void {
    const src = batch.samples;
    const n = src.length / SAMPLE_STRIDE;
    const page = s.page;
    const put: StrokePut[] = [];
    const remove: number[] = [];
    let area = EMPTY_BOX;
    let cx = 0;
    let cy = 0;
    for (let i = 0; i < n; i++) {
      cx = src[i * SAMPLE_STRIDE + SampleField.x] as number;
      cy = src[i * SAMPLE_STRIDE + SampleField.y] as number;
      const x = this.#columnX(cx);
      const y = this.#columnY(cy) - page.top;
      const from = s.last ?? { x, y };
      s.last = { x, y };
      if (s.precise) {
        const cuts = this.#core.sceneErase(
          page.handle,
          from.x,
          from.y,
          x,
          y,
          s.radius,
          this.#nextStroke,
        );
        for (const cut of cuts) {
          const piece = s.pieces.get(cut.parent);
          const original = piece?.parent ?? page.byHandle.get(cut.parent);
          if (!original) continue;
          if (piece) {
            s.pieces.delete(cut.parent);
            area = boxUnion(area, piece.bounds);
          } else {
            page.strokes.delete(original.id);
            page.byHandle.delete(original.handle);
            s.removed.set(original.id, original);
            area = boxUnion(area, original.bounds);
          }
          remove.push(cut.parent);
          for (const p of cut.pieces) {
            this.#nextStroke = Math.max(this.#nextStroke, p.handle + 1);
            s.pieces.set(p.handle, { bytes: p.bytes, bounds: p.bounds, parent: original });
            put.push(
              this.#put({ ...original, handle: p.handle, bytes: p.bytes, bounds: p.bounds }, true),
            );
          }
        }
      } else {
        const hits = this.#core.sceneHit(page.handle, from.x, from.y, x, y, s.radius);
        for (const handle of hits) {
          const stroke = page.byHandle.get(handle);
          if (!stroke) continue;
          this.#forget(page, stroke);
          s.removed.set(stroke.id, stroke);
          remove.push(handle);
          area = boxUnion(area, stroke.bounds);
        }
      }
    }
    if (put.length > 0 || remove.length > 0) {
      // A piece that was made and cut again within this batch never reaches the renderer.
      const gone = new Set(remove);
      const kept = put.filter((p) => !gone.has(p.handle));
      this.#send({ type: 'strokes', rev: ++this.#rev, page: page.handle, put: kept, remove });
      this.#invalidate(page, area);
    }
    const scale = this.#scale();
    this.#overlay.eraser(
      this.#themeOf(page),
      (cx - this.#left) * this.#dpr,
      (cy - this.#top) * this.#dpr,
      s.radius * scale,
    );
  }

  #eraseEnd(s: EraseSession, cancelled: boolean): void {
    this.#overlay.clear();
    const page = s.page;
    if (s.removed.size === 0) return;
    if (cancelled) {
      // Put everything back as it was.
      const put: StrokePut[] = [];
      let area = EMPTY_BOX;
      for (const [handle, piece] of s.pieces) {
        this.#core.sceneRemove(page.handle, handle);
        area = boxUnion(area, piece.bounds);
      }
      for (const stroke of s.removed.values()) {
        if (this.#index(page, stroke)) put.push(this.#put(stroke, true));
        area = boxUnion(area, stroke.bounds);
      }
      this.#send({
        type: 'strokes',
        rev: ++this.#rev,
        page: page.handle,
        put,
        remove: [...s.pieces.keys()],
      });
      this.#invalidate(page, area);
      return;
    }
    const pieces: InkRecord[] = [];
    const parents: StrokeId[] = [];
    for (const [handle, piece] of s.pieces) {
      const stroke: StrokeState = {
        id: this.#ids.next(),
        handle,
        bytes: piece.bytes,
        xf: piece.parent.xf,
        style: piece.parent.style,
        bounds: piece.bounds,
      };
      page.strokes.set(stroke.id, stroke);
      page.byHandle.set(handle, stroke);
      pieces.push({ id: stroke.id, stroke: piece.bytes });
      parents.push(piece.parent.id);
    }
    this.#emit('op', {
      type: 'erase',
      page: page.id,
      remove: [...s.removed.keys()],
      pieces,
      parents,
    });
  }

  // ----- lasso and selection -----

  #lasso(s: LassoSession, batch: SampleBatch): void {
    const src = batch.samples;
    const n = src.length / SAMPLE_STRIDE;
    for (let i = 0; i < n; i++) {
      const cx = src[i * SAMPLE_STRIDE + SampleField.x] as number;
      const cy = src[i * SAMPLE_STRIDE + SampleField.y] as number;
      if (Math.hypot(cx - s.lastX, cy - s.lastY) < LASSO_STEP_PX) continue;
      s.lastX = cx;
      s.lastY = cy;
      if (Math.hypot(cx - s.x0, cy - s.y0) >= TAP_PX) s.moved = true;
      s.points.push(this.#columnX(cx), this.#columnY(cy) - s.page.top);
      this.#overlay.lassoTo(
        this.#themeOf(s.page),
        (cx - this.#left) * this.#dpr,
        (cy - this.#top) * this.#dpr,
      );
    }
  }

  #lassoEnd(s: LassoSession, cancelled: boolean): void {
    this.#overlay.clear();
    if (cancelled) return;
    const page = s.page;
    let handles: number[];
    if (!s.moved) {
      const slack = PICK_PX / scaleOf(this.#view.zoom);
      const x = this.#columnX(s.x0);
      const y = this.#columnY(s.y0) - page.top;
      const hit = this.#core.scenePick(page.handle, x, y, slack);
      handles = hit === undefined ? [] : [hit];
    } else {
      handles = [...this.#core.sceneLasso(page.handle, new Float32Array(s.points))];
    }
    const strokes = handles
      .map((h) => page.byHandle.get(h))
      .filter((v): v is StrokeState => v !== undefined);
    this.#select(page, strokes);
  }

  /** Selects strokes: they leave the tiles and are shown on the overlay, ready to be moved. */
  #select(page: PageState, strokes: StrokeState[]): void {
    const had = this.#selection !== undefined;
    this.#selection = undefined;
    if (strokes.length > 0) {
      this.#selection = {
        page,
        strokes,
        bounds: EMPTY_BOX,
        sprite: undefined,
        halo: undefined,
        haloPad: 0,
        spriteScale: 0,
      };
      this.#measureSelection();
    }
    this.#sendHidden();
    this.#renderSprite();
    this.#drawSelection();
    if (had || this.#selection) this.#later(() => this.#emit('selection', this.selection()));
  }

  #measureSelection(): void {
    const sel = this.#selection;
    if (!sel) return;
    sel.bounds = sel.strokes.reduce((b, s) => boxUnion(b, s.bounds), EMPTY_BOX);
  }

  /** Tells the renderer which strokes the selection lifted, and repaints where they are and were. */
  #sendHidden(): void {
    const sel = this.#selection;
    const before = this.#lifted;
    if (before && before.page !== sel?.page && this.#pages.get(before.page.id) === before.page) {
      this.#send({ type: 'hidden', rev: ++this.#rev, page: before.page.handle, handles: [] });
    }
    if (sel) {
      this.#send({
        type: 'hidden',
        rev: ++this.#rev,
        page: sel.page.handle,
        handles: sel.strokes.map((s) => s.handle),
      });
    }
    if (before) this.#invalidate(before.page, before.area);
    this.#lifted = sel ? { page: sel.page, area: sel.bounds } : undefined;
    if (sel) this.#invalidate(sel.page, sel.bounds);
  }

  /** Drops the selection without telling anyone yet (a new stroke starts); the event follows. */
  #dropSelection(): void {
    if (!this.#selection) return;
    this.#selection = undefined;
    this.#overlay.clear();
    this.#sendHidden();
    this.#later(() => this.#emit('selection', null));
  }

  /** Removes strokes from the selection that are gone (erased or changed by another window). */
  #pruneSelection(): void {
    const sel = this.#selection;
    if (!sel) return;
    const strokes = sel.strokes
      .map((s) => sel.page.strokes.get(s.id))
      .filter((v): v is StrokeState => v !== undefined);
    this.#select(sel.page, strokes);
  }

  /** Paints the selected strokes into a picture that the overlay moves around. */
  #renderSprite(): void {
    const sel = this.#selection;
    if (!sel) return;
    const b = sel.bounds;
    if (boxEmpty(b)) return;
    let scale = this.#scale();
    const longest = Math.max(b.x1 - b.x0, b.y1 - b.y0) * scale;
    if (longest > SPRITE_MAX_PX) scale *= SPRITE_MAX_PX / longest;
    const canvas = sel.sprite ?? this.#host.ownerDocument.createElement('canvas');
    canvas.width = Math.max(1, Math.ceil((b.x1 - b.x0) * scale));
    canvas.height = Math.max(1, Math.ceil((b.y1 - b.y0) * scale));
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    // The inks of the page's paper: a slide is light paper also in a dark theme, where the
    // dark theme's light inks would all but vanish on it.
    const theme = this.#themeOf(sel.page);
    ctx.setTransform(scale, 0, 0, scale, -b.x0 * scale, -b.y0 * scale);
    for (const under of [true, false]) {
      for (const s of sel.strokes) {
        const o = this.#core.outline(s.bytes, s.xf, s.style?.width);
        const colour = s.style?.colour;
        const fill = fillOf(
          theme,
          o.tool,
          colour?.code ?? o.colour,
          colour && 'r' in colour ? [colour.r, colour.g, colour.b, colour.tone] : o.custom,
          o.opacity,
        );
        if (fill.under !== under) continue;
        const path = new Path2D();
        replayPath(path, o.path);
        ctx.globalAlpha = fill.alpha;
        ctx.fillStyle = fill.colour;
        ctx.fill(path);
      }
    }
    sel.sprite = canvas;
    sel.spriteScale = scale;
    this.#renderHalo(sel, scale);
  }

  /**
   * Paints the halo: every selected stroke filled and outlined in the lasso colour, so the
   * overlay can mark the selected strokes themselves instead of tinting their whole box.
   */
  #renderHalo(sel: SelectionState, scale: number): void {
    const b = sel.bounds;
    const pad = Math.max(1, Math.ceil((HALO_PX * this.#dpr * scale) / this.#scale()));
    const canvas = sel.halo ?? this.#host.ownerDocument.createElement('canvas');
    canvas.width = Math.max(1, Math.ceil((b.x1 - b.x0) * scale)) + 2 * pad;
    canvas.height = Math.max(1, Math.ceil((b.y1 - b.y0) * scale)) + 2 * pad;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(scale, 0, 0, scale, -b.x0 * scale + pad, -b.y0 * scale + pad);
    const lasso = this.#themeOf(sel.page).lasso;
    ctx.fillStyle = lasso;
    ctx.strokeStyle = lasso;
    ctx.lineWidth = (2 * pad) / scale;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    for (const s of sel.strokes) {
      const o = this.#core.outline(s.bytes, s.xf, s.style?.width);
      const path = new Path2D();
      replayPath(path, o.path);
      ctx.fill(path);
      ctx.stroke(path);
    }
    sel.halo = canvas;
    sel.haloPad = pad;
  }

  /** The selection's box in device px of the overlay, after the drag's matrix. */
  #selectionBox(matrix?: Matrix): { x: number; y: number; w: number; h: number } | undefined {
    const sel = this.#selection;
    const m = sel && this.#matrixOf(sel.page.handle);
    if (!sel || !m || boxEmpty(sel.bounds)) return undefined;
    const b = matrix ? mapBox(matrix, sel.bounds) : sel.bounds;
    return {
      x: b.x0 * m.scale + m.ox,
      y: b.y0 * m.scale + m.oy,
      w: (b.x1 - b.x0) * m.scale,
      h: (b.y1 - b.y0) * m.scale,
    };
  }

  #drawSelection(matrix?: Matrix): void {
    const sel = this.#selection;
    if (!sel) return;
    const box = this.#selectionBox(matrix);
    if (!box) {
      this.#overlay.clear();
      return;
    }
    this.#overlay.selection(this.#themeOf(sel.page), {
      sprite: sel.sprite,
      halo: sel.halo ? { image: sel.halo, pad: sel.haloPad } : undefined,
      box,
      frame: matrix === undefined,
      alpha: 1,
    });
  }

  /** A pen-down with the lasso while something is selected: on a handle, inside, or outside. */
  #dragStart(cx: number, cy: number): DragSession | undefined {
    const sel = this.#selection;
    const box = this.#selectionBox();
    if (!sel || !box) return undefined;
    const px = (cx - this.#left) * this.#dpr;
    const py = (cy - this.#top) * this.#dpr;
    const pad = 4 * this.#dpr;
    const x0 = box.x - pad;
    const y0 = box.y - pad;
    const x1 = box.x + box.w + pad;
    const y1 = box.y + box.h + pad;
    const startX = this.#columnX(cx);
    const startY = this.#columnY(cy) - sel.page.top;
    const b = sel.bounds;
    const reach = Math.max(HANDLE_REACH_PX, HANDLE_PX * 2) * this.#dpr;
    // Corner handles scale around the opposite corner.
    const corners: [number, number, number, number][] = [
      [x0, y0, b.x1, b.y1],
      [x1, y0, b.x0, b.y1],
      [x1, y1, b.x0, b.y0],
      [x0, y1, b.x1, b.y0],
    ];
    let best: DragSession | undefined;
    let bestDistance = reach;
    for (const [hx, hy, anchorX, anchorY] of corners) {
      const d = Math.hypot(px - hx, py - hy);
      if (d <= bestDistance) {
        bestDistance = d;
        best = {
          kind: 'drag',
          mode: 'scale',
          startX,
          startY,
          anchorX,
          anchorY,
          matrix: [...IDENTITY],
        };
      }
    }
    if (best) return best;
    if (px >= x0 && px <= x1 && py >= y0 && py <= y1) {
      return {
        kind: 'drag',
        mode: 'move',
        startX,
        startY,
        anchorX: 0,
        anchorY: 0,
        matrix: [...IDENTITY],
      };
    }
    return undefined;
  }

  #drag(s: DragSession, batch: SampleBatch): void {
    const sel = this.#selection;
    if (!sel) return;
    const o = batch.samples.length - SAMPLE_STRIDE;
    const x = this.#columnX(batch.samples[o + SampleField.x] as number);
    const y = this.#columnY(batch.samples[o + SampleField.y] as number) - sel.page.top;
    if (s.mode === 'move') {
      s.matrix = [1, 0, 0, 1, x - s.startX, y - s.startY];
    } else {
      const from = Math.hypot(s.startX - s.anchorX, s.startY - s.anchorY);
      const to = Math.hypot(x - s.anchorX, y - s.anchorY);
      const k = from > 0 ? Math.min(10, Math.max(0.1, to / from)) : 1;
      s.matrix = [k, 0, 0, k, s.anchorX - k * s.anchorX, s.anchorY - k * s.anchorY];
    }
    this.#drawSelection(s.matrix);
  }

  #dragEnd(s: DragSession, cancelled: boolean): void {
    if (cancelled || isIdentity(s.matrix)) {
      this.#drawSelection();
      return;
    }
    this.#transformSelection(s.matrix);
  }

  /**
   * Applies a matrix to the selection. When its centre ends up on another page of the column,
   * the strokes move to that page.
   */
  #transformSelection(matrix: Matrix, toPage?: PageState): void {
    const sel = this.#selection;
    if (!sel) return;
    const from = sel.page;
    const moved = mapBox(matrix, sel.bounds);
    const centreY = from.top + (moved.y0 + moved.y1) / 2;
    const to = toPage ?? this.#pageAt(centreY) ?? from;
    // Into the target page's coordinates.
    const full: Matrix = to === from ? matrix : compose([1, 0, 0, 1, 0, from.top - to.top], matrix);
    const next = sel.strokes.map((s) => compose(full, s.xf));
    if (!isValidMatrix(full) || next.some((m) => !isValidMatrix(m))) {
      this.#drawSelection();
      return;
    }
    const ids = sel.strokes.map((s) => s.id);
    // A page the core does not have (the editor's stand-in for the next empty page) cannot be
    // the target of `ink.move_to_page`. The strokes go there as copies with new ids, which
    // makes the page, and are erased here: two operations, add first, so a failure between
    // them leaves the ink twice and never lost.
    const copy = to !== from && !to.known;
    let area = EMPTY_BOX;
    const put: StrokePut[] = [];
    sel.strokes.forEach((s, i) => {
      area = boxUnion(area, s.bounds);
      s.xf = next[i];
      if (to !== from) {
        this.#forget(from, s);
        if (copy) s.id = this.#ids.next();
        this.#index(to, s);
      } else {
        s.bounds = this.#core.sceneTransform(from.handle, s.handle, s.xf);
      }
      put.push(this.#put(s, to !== from));
    });
    if (to !== from) {
      this.#send({
        type: 'strokes',
        rev: ++this.#rev,
        page: from.handle,
        put: [],
        remove: sel.strokes.map((s) => s.handle),
      });
      this.#invalidate(from, area);
    }
    this.#send({ type: 'strokes', rev: ++this.#rev, page: to.handle, put, remove: [] });
    sel.page = to;
    this.#measureSelection();
    this.#sendHidden();
    this.#renderSprite();
    this.#drawSelection();
    let ops: InkOp[];
    if (to === from) {
      ops = [{ type: 'transform', page: from.id, ids, matrix: full }];
    } else if (copy) {
      const records = sel.strokes.map((s) => {
        const record: InkRecord = { id: s.id, stroke: s.bytes };
        if (s.xf) record.xf = [...s.xf];
        if (s.style) record.style = { ...s.style };
        return record;
      });
      ops = [
        { type: 'add', page: to.id, records },
        { type: 'erase', page: from.id, remove: ids, pieces: [], parents: [] },
      ];
    } else {
      ops = [{ type: 'move', from: from.id, to: to.id, ids, matrix: full }];
    }
    this.#later(() => {
      for (const op of ops) this.#emit('op', op);
      this.#emit('selection', this.selection());
    });
  }

  /** The current selection, or `null`. */
  selection(): Selection | null {
    const sel = this.#selection;
    if (!sel) return null;
    const k = scaleOf(this.#view.zoom);
    const b = sel.bounds;
    return {
      page: sel.page.id,
      ids: sel.strokes.map((s) => s.id),
      bounds: rectOf(b),
      rect: {
        x: (b.x0 - this.#view.x) * k,
        y: (b.y0 + sel.page.top - this.#view.y) * k,
        width: (b.x1 - b.x0) * k,
        height: (b.y1 - b.y0) * k,
      },
    };
  }

  /** Selects strokes of a page by id (after a paste, or to select what undo brought back). */
  select(page: DocId, ids: readonly StrokeId[]): void {
    const state = this.#pages.get(page);
    if (this.#penDown || !state) return;
    const strokes = ids
      .map((id) => state.strokes.get(id))
      .filter((v): v is StrokeState => v !== undefined);
    this.#select(state, strokes);
  }

  /** Ends the selection; its strokes go back into the tiles. */
  clearSelection(): void {
    if (this.#penDown || !this.#selection) return;
    this.#dropSelection();
  }

  /** Deletes the selected strokes. Emits `erase` without pieces. */
  deleteSelection(): void {
    const sel = this.#selection;
    if (this.#penDown || !sel) return;
    const page = sel.page;
    let area = EMPTY_BOX;
    const remove: number[] = [];
    const ids: StrokeId[] = [];
    for (const s of sel.strokes) {
      this.#forget(page, s);
      area = boxUnion(area, s.bounds);
      remove.push(s.handle);
      ids.push(s.id);
    }
    this.#send({ type: 'strokes', rev: ++this.#rev, page: page.handle, put: [], remove });
    this.#selection = undefined;
    this.#overlay.clear();
    this.#sendHidden();
    this.#emit('op', { type: 'erase', page: page.id, remove: ids, pieces: [], parents: [] });
    this.#emit('selection', null);
  }

  /** Gives the selected strokes another colour. Emits `restyle`. */
  recolourSelection(colour: PenColour): void {
    const sel = this.#selection;
    if (this.#penDown || !sel) return;
    const code = penColourCode(colour);
    const put: StrokePut[] = [];
    for (const s of sel.strokes) {
      s.style = { ...s.style, colour: { code } };
      put.push(this.#put(s, false));
    }
    this.#send({ type: 'strokes', rev: ++this.#rev, page: sel.page.handle, put, remove: [] });
    this.#renderSprite();
    this.#drawSelection();
    this.#emit('op', {
      type: 'restyle',
      page: sel.page.id,
      ids: sel.strokes.map((s) => s.id),
      colour,
    });
  }

  /**
   * The selected strokes as records, with their transforms and styles: what "Kopieren" puts on
   * the app's clipboard and {@link paste} takes back.
   */
  copySelection(): InkRecord[] {
    const sel = this.#selection;
    if (!sel) return [];
    return sel.strokes.map(recordOf);
  }

  /**
   * Adds copies of records to a page with new ids, moved by `offset` units (default 24 right
   * and down, so a paste on the same page does not hide its source), and selects them. Emits
   * `add`.
   */
  paste(page: DocId, records: readonly InkRecord[], offset = { x: 24, y: 24 }): void {
    const state = this.#pages.get(page);
    if (this.#penDown || !state?.placed || records.length === 0) return;
    const shift: Matrix = [1, 0, 0, 1, offset.x, offset.y];
    const added: InkRecord[] = [];
    for (const r of records) {
      const xf = compose(shift, r.xf);
      if (!isValidMatrix(xf)) continue;
      const record: InkRecord = { id: this.#ids.next(), stroke: r.stroke, xf };
      if (r.style) record.style = { ...r.style };
      added.push(record);
    }
    if (added.length === 0) return;
    this.applyInk(page, { upsert: added });
    const kept = added.filter((r) => state.strokes.has(r.id));
    if (kept.length === 0) return;
    this.#emit('op', { type: 'add', page, records: kept });
    if (this.#tool.kind === 'lasso')
      this.select(
        page,
        kept.map((r) => r.id),
      );
  }

  /**
   * "Auf Seite verschieben…": moves the selection to another page of the layout, to the same
   * place on that page. Emits `move`.
   */
  moveSelectionToPage(page: DocId): void {
    const sel = this.#selection;
    const to = this.#pages.get(page);
    if (this.#penDown || !sel || !to?.placed || to === sel.page) return;
    // `#transformSelection` adds the offset between the pages; this takes it out again, so the
    // strokes keep their page coordinates.
    this.#transformSelection([1, 0, 0, 1, 0, to.top - sel.page.top], to);
  }

  // ----- thumbnails, statistics, teardown -----

  /**
   * Paints a page with its paper, its slide and its ink, `width` device px wide: for the page
   * overview and the export's page choice. The page has to be in the layout and its ink loaded.
   *
   * The renderer holds the slides near the view only, so the picture of any other page is
   * drawn for this thumbnail alone, as wide as the thumbnail shows it, and given back as soon
   * as it is painted. Such thumbnails are painted one after the other, each started with the
   * pen up: an overview of a hundred slides holds one picture at a time and never draws
   * against the pen.
   */
  thumbnail(page: DocId, width: number): Promise<ImageBitmap | HTMLCanvasElement> {
    const state = this.#pages.get(page);
    if (!state?.placed) return Promise.reject(new Error('the page is not in the layout'));
    const scale = width / PAGE_WIDTH;
    const paint = (picture?: ImageBitmap): Promise<ImageBitmap | HTMLCanvasElement> => {
      if (this.#pages.get(page) !== state || !state.placed) {
        picture?.close();
        return Promise.reject(new Error('the page is not in the layout'));
      }
      const key = `thumb:${this.#nextThumb++}`;
      const job: PaintJob = {
        key,
        x: 0,
        y: state.top,
        scale,
        w: Math.max(1, Math.round(width)),
        h: Math.max(1, Math.round(state.height * scale)),
        page: state.handle,
        ...(picture && { picture }),
      };
      return new Promise((resolve) => {
        this.#thumbs.set(key, { job, resolve });
        this.#send({ type: 'paint', jobs: [job] });
      });
    };
    const source = this.#backdrops;
    const wide = (): number =>
      Math.max(1, Math.ceil(((state.backdrop?.rect.w ?? 0) * width) / PAGE_WIDTH));
    // No slide, or the renderer has it at least as sharp as the thumbnail shows it.
    if (!source || !state.backdrop || state.backdropShown >= wide()) return paint();
    const run = this.#thumbChain.then(async () => {
      await this.#penUp();
      const slide = state.backdrop;
      if (this.#destroyed || !slide || !state.placed || state.backdropShown >= wide()) {
        return paint();
      }
      // A slide that cannot be drawn leaves the page's light paper, as on the page itself.
      const picture = await source(slide.key, wide(), this.#closing.signal).catch(() => undefined);
      await this.#penUp();
      if (this.#destroyed) {
        picture?.close();
        throw new Error('the engine is gone');
      }
      // The same picture still belongs to the page: else it is painted without.
      if (picture && state.backdrop?.key !== slide.key) {
        picture.close();
        return paint();
      }
      return paint(picture);
    });
    this.#thumbChain = run.catch(() => undefined);
    return run;
  }

  /** Resolves with the pen up: at once, or at the lift. */
  #penUp(): Promise<void> {
    return new Promise((resolve) => this.#later(resolve));
  }

  /**
   * Paints a rectangle of a page with its paper and ink, `width` device px wide: the ink crop of
   * a block in the Reinschrift panel. The page has to be in the layout and its ink loaded.
   * `picture` is the page's slide, for a page that may be far from the view: the engine keeps
   * the pictures near the view only. The engine closes it.
   */
  crop(
    page: DocId,
    rect: PageRect,
    width: number,
    picture?: ImageBitmap,
  ): Promise<ImageBitmap | HTMLCanvasElement> {
    const state = this.#pages.get(page);
    if (!state?.placed || !(rect.w > 0) || !(rect.h > 0)) {
      picture?.close();
      return Promise.reject(new Error('the page is not in the layout'));
    }
    const scale = width / rect.w;
    const key = `thumb:${this.#nextThumb++}`;
    const job: PaintJob = {
      key,
      x: rect.x,
      y: state.top + rect.y,
      scale,
      w: Math.max(1, Math.round(width)),
      h: Math.max(1, Math.round(rect.h * scale)),
      page: state.handle,
      ...(picture && { picture }),
    };
    return new Promise((resolve) => {
      this.#thumbs.set(key, { job, resolve });
      this.#send({ type: 'paint', jobs: [job] });
    });
  }

  /**
   * Where a rectangle of a page is on screen, in CSS px relative to the host: for what the app
   * marks on the page (the strokes of a typeset block). Undefined for a page not in the layout.
   */
  screenRect(
    page: DocId,
    rect: PageRect,
  ): { x: number; y: number; width: number; height: number } | undefined {
    const state = this.#pages.get(page);
    if (!state?.placed) return undefined;
    const k = scaleOf(this.#view.zoom);
    return {
      x: (rect.x - this.#view.x) * k,
      y: (rect.y + state.top - this.#view.y) * k,
      width: rect.w * k,
      height: rect.h * k,
    };
  }

  /** How long the engine took per pen event since the last {@link resetPenStats}. */
  penStats(): PenStats {
    return this.#metrics.stats();
  }

  resetPenStats(): void {
    this.#metrics.reset();
  }

  /** How the engine runs here: for the diagnostics page and SP-PEN-LINUX. */
  info(): {
    renderer: 'worker' | 'main';
    desynchronized: boolean;
    source: 'pointer' | 'gtk';
    tiles: number;
    tileBytes: number;
    /** The pictures under the ink the renderer holds, and their bytes. */
    backdrops: number;
    backdropBytes: number;
    parked: number;
    /** Counts what the engine sent to the renderer: unchanged while nothing has to be painted. */
    rev: number;
  } {
    const tiles = this.#tiles.stats();
    return {
      renderer: this.#renderer.mode,
      desynchronized: this.#live.desynchronized,
      source: this.#source.kind,
      tiles: tiles.tiles,
      tileBytes: tiles.bytes,
      backdrops: this.#column.filter((p) => p.backdropShown > 0).length,
      backdropBytes: this.#column.reduce(
        (sum, p) => sum + this.#pictureBytes(p, p.backdropShown),
        0,
      ),
      parked: this.#live.parked.length,
      rev: this.#rev,
    };
  }

  /**
   * Ends the stroke in progress, if there is one, and keeps it: its `op` and `pen {down: false}`
   * are emitted before this returns. For an editor that closes while a contact is still open;
   * call it before the listeners go and before {@link destroy}, which drops a live stroke.
   */
  finishStroke(): void {
    if (this.#destroyed) return;
    this.#controller.endStroke();
  }

  /** Removes the engine's elements and listeners and stops the worker. */
  destroy(): void {
    if (this.#destroyed) return;
    this.#destroyed = true;
    this.#closing.abort();
    if (this.#backdropTimer !== undefined) clearTimeout(this.#backdropTimer);
    this.#backdropTimer = undefined;
    this.#stopRolling();
    if (this.#viewFrame !== undefined) {
      this.#host.ownerDocument.defaultView?.cancelAnimationFrame(this.#viewFrame);
      this.#viewFrame = undefined;
    }
    for (const detach of this.#detach.splice(0)) detach();
    this.#tiles.destroy();
    this.#renderer.destroy();
    this.#core.liveCancel();
    for (const page of this.#pages.values()) {
      page.backdropTask?.abort();
      this.#core.sceneDrop(page.handle);
    }
    this.#listeners.clear();
    this.#queue = [];
    this.#heldOps = [];
    this.#stage.remove();
    for (const canvas of this.#layers) canvas.remove();
  }
}
