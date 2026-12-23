// The thumbnail painter of the Kurs screen (types.ts holds the contract). It drives the editor's
// renderer headless, one page at a time: theme, a layout of one page box at y = 0, the page's
// strokes, one `paint` job with `page` set, then `drop` (render/protocol.ts). The renderer is the
// editor's worker (render/worker.ts) where a worker can draw, and the editor's main-thread
// renderer in idle slices where it cannot (render/renderer.ts), so a thumbnail and the editor
// paint a page with the same code.
//
// Nothing here starts a timer, an interval or an animation frame, and nothing runs without a
// `paint` call: the worker and the core are started by the first miss, and an empty queue means
// no work. (The main-thread renderer asks for idle callbacks only while it has a job.)

import { decodeInkBatch, type DocId } from '@paigares/api';
import type { FromRenderer, Painted, PaintJob, StrokePut, ToRenderer } from '../render/protocol';
import {
  SLICE_MS,
  canRenderInWorker,
  mainRenderer,
  workerRenderer,
  type Renderer,
} from '../render/renderer';
import { isPermanentFailure } from '../pictures';
import { themeOf, type InkTheme } from '../render/theme';
import type { BackdropSource } from '../types';
import { A4_HEIGHT, PAGE_WIDTH } from '../units';
import { InkCore } from '../wasm/core';
import { bucketOf, ThumbCache } from './cache';
import { strokesOf } from './prepare';
import type {
  PaintOptions,
  PaperTone,
  ThumbInk,
  ThumbKey,
  ThumbnailPainter,
  ThumbnailPainterOptions,
  ThumbPage,
  ThumbStats,
  WidthBucket,
} from './types';

/** One caller of `paint` waiting for a job. */
interface Waiter {
  resolve(bitmap: ImageBitmap): void;
  reject(reason: unknown): void;
  signal: AbortSignal | undefined;
  onAbort: (() => void) | undefined;
}

/** The ink of a page as the renderer takes it, and the rev it shows. */
interface Prepared {
  rev: number;
  put: StrokePut[];
}

interface Job {
  /** Page and bucket: a newer call for the same slot replaces a waiting job. */
  slot: string;
  /** Order of arrival; decides between jobs of equal priority. */
  seq: number;
  page: ThumbPage;
  ink: ThumbInk;
  bucket: WidthBucket;
  tone: PaperTone;
  priority: number;
  waiters: Set<Waiter>;
  /** The loaded ink; started when the job is next in line or being painted. */
  prepared: Promise<Prepared> | undefined;
  /** Set by `invalidate` while the job is painted: a result of an older rev is thrown away. */
  staleBelow: number | undefined;
}

/** The worker is gone; the job can be painted again on the main thread. */
class RendererLost extends Error {}

function abortError(): Error {
  return new DOMException('The thumbnail was aborted.', 'AbortError');
}

function toError(reason: unknown): Error {
  return reason instanceof Error ? reason : new Error(String(reason));
}

function defaultDpr(): number {
  return typeof devicePixelRatio === 'number' && devicePixelRatio > 0 ? devicePixelRatio : 1;
}

/** A renderer around a worker the caller made (`ThumbnailPainterOptions.renderer`). */
function rendererOf(
  worker: Worker,
  wasm: Uint8Array<ArrayBuffer>,
  onFailure: (reason: string) => void,
): Renderer {
  const renderer: Renderer = {
    mode: 'worker',
    onmessage: undefined,
    send(message) {
      worker.postMessage(message);
    },
    setPaused() {},
    destroy() {
      worker.terminate();
    },
  };
  worker.onmessage = (event: MessageEvent<FromRenderer>) => {
    if (event.data.type === 'failed') onFailure(event.data.message);
    renderer.onmessage?.(event.data);
  };
  worker.onerror = (event) => onFailure(event.message || 'the thumbnail worker failed to start');
  worker.postMessage({ type: 'init', wasm } satisfies ToRenderer);
  return renderer;
}

class Painter implements ThumbnailPainter {
  readonly #wasm: Uint8Array<ArrayBuffer>;
  readonly #workerFactory: (() => Worker) | undefined;
  readonly #cache: ThumbCache;
  readonly #pictures: BackdropSource | undefined;
  readonly #lightTheme: InkTheme | undefined;
  /** Aborts the picture on its way when the painter goes. */
  readonly #closing = new AbortController();
  #themes: Record<PaperTone, InkTheme>;
  /** Counts `setThemes`: a paint that started under an older count is painted again. */
  #themeGen = 0;

  readonly #waiting = new Map<string, Job>();
  #active: Job | undefined;
  #seq = 0;
  #pumping = false;
  #held: boolean;
  #disposed = false;

  #renderer: Renderer | undefined;
  /** After a worker failed: paint on the main thread from now on. */
  #mainOnly = false;
  /** The core of this thread: stroke boxes, and the outlines of the main-thread renderer. */
  #core: Promise<InkCore> | undefined;
  /** The renderer's rev; every message that changes what it would paint raises it. */
  #rev = 0;
  /** The theme the renderer has. */
  #sent: { gen: number; tone: PaperTone } | undefined;
  #nextPage = 0;
  /** The job the renderer is painting. */
  #inflight:
    | { key: string; resolve: (image: Painted) => void; reject: (reason: unknown) => void }
    | undefined;

  /** Yields between slices of work on this thread; made by the first slice that is over. */
  #tick: MessageChannel | undefined;
  readonly #resumes: (() => void)[] = [];

  #painted = 0;
  #hits = 0;

  constructor(options: ThumbnailPainterOptions) {
    this.#wasm = options.wasm;
    this.#workerFactory = options.renderer;
    this.#themes = options.themes;
    this.#cache = new ThumbCache(options.cache);
    this.#pictures = options.pictures;
    this.#lightTheme = options.lightTheme;
    this.#held = options.hold === true;
  }

  // ----- the interface -----

  paint(
    page: ThumbPage,
    ink: ThumbInk,
    width: number,
    tone: PaperTone,
    options: PaintOptions & { dpr?: number } = {},
  ): Promise<ImageBitmap> {
    if (this.#disposed) return Promise.reject(new Error('the thumbnail painter is disposed'));
    const signal = options.signal;
    if (signal?.aborted) return Promise.reject(abortError());
    const bucket = bucketOf(width * (options.dpr ?? defaultDpr()));
    const cached = this.#cache.get(keyOf(page, page.rev, bucket, tone));
    if (cached) {
      this.#hits += 1;
      return Promise.resolve(cached);
    }

    const slot = `${page.id}|${bucket}`;
    const priority = options.priority ?? 0;
    let job = this.#waiting.get(slot);
    const active = this.#active;
    if (job) {
      // The newer call replaces the waiting one; an older rev never replaces a newer.
      if (page.rev >= job.page.rev) {
        if (page.rev !== job.page.rev || page.strokes !== job.page.strokes) {
          job.prepared = undefined;
          job.ink = ink;
        }
        job.page = page;
        job.tone = tone;
      }
      job.priority = priority;
    } else if (
      active?.slot === slot &&
      active.staleBelow === undefined &&
      active.page.rev >= page.rev &&
      active.tone === tone &&
      active.page.background?.key === page.background?.key &&
      active.page.paper.pattern === page.paper.pattern &&
      active.page.paper.format === page.paper.format
    ) {
      // Exactly this is being painted.
      job = active;
    } else {
      job = {
        slot,
        seq: this.#seq++,
        page,
        ink,
        bucket,
        tone,
        priority,
        waiters: new Set(),
        prepared: undefined,
        staleBelow: undefined,
      };
      this.#waiting.set(slot, job);
    }

    const target = job;
    return new Promise<ImageBitmap>((resolve, reject) => {
      const waiter: Waiter = { resolve, reject, signal, onAbort: undefined };
      if (signal) {
        waiter.onAbort = () => this.#abort(target, waiter);
        signal.addEventListener('abort', waiter.onAbort, { once: true });
      }
      target.waiters.add(waiter);
      this.#pump();
    });
  }

  peek(page: ThumbPage, width: number, tone: PaperTone, dpr?: number): ImageBitmap | undefined {
    if (this.#disposed) return undefined;
    const bucket = bucketOf(width * (dpr ?? defaultDpr()));
    const cached = this.#cache.get(keyOf(page, page.rev, bucket, tone));
    if (cached) this.#hits += 1;
    return cached;
  }

  invalidate(page: DocId, rev?: number): void {
    this.#cache.invalidate(page, rev);
    for (const job of [...this.#waiting.values()]) {
      if (job.page.id !== page || (rev !== undefined && job.page.rev >= rev)) continue;
      this.#waiting.delete(job.slot);
      this.#settle(job, (waiter) => waiter.reject(abortError()));
    }
    const active = this.#active;
    if (active && active.page.id === page && (rev === undefined || active.page.rev < rev)) {
      // The renderer cannot stop inside a job: its result is checked against this when it comes.
      active.staleBelow = rev ?? Infinity;
      this.#settle(active, (waiter) => waiter.reject(abortError()));
    }
  }

  setThemes(themes: Record<PaperTone, InkTheme>): void {
    this.#themes = themes;
    this.#themeGen += 1;
    this.#cache.clear();
  }

  release(): void {
    if (!this.#held) return;
    this.#held = false;
    this.#pump();
  }

  stats(): ThumbStats {
    return {
      painted: this.#painted,
      hits: this.#hits,
      queued: this.#waiting.size + (this.#active ? 1 : 0),
      entries: this.#cache.entries,
      bytes: this.#cache.bytes,
    };
  }

  dispose(): void {
    if (this.#disposed) return;
    this.#disposed = true;
    this.#closing.abort();
    for (const job of this.#waiting.values()) {
      this.#settle(job, (waiter) => waiter.reject(abortError()));
    }
    this.#waiting.clear();
    if (this.#active) this.#settle(this.#active, (waiter) => waiter.reject(abortError()));
    const inflight = this.#inflight;
    this.#inflight = undefined;
    inflight?.reject(abortError());
    this.#cache.clear();
    this.#renderer?.destroy();
    this.#renderer = undefined;
    // A load that waits between two slices ends at its next step.
    for (const resume of this.#resumes.splice(0)) resume();
    this.#tick?.port1.close();
    this.#tick?.port2.close();
    this.#tick = undefined;
  }

  // ----- the queue -----

  /** The waiting job with the lowest priority number; the oldest among equals. */
  #next(): Job | undefined {
    let best: Job | undefined;
    for (const job of this.#waiting.values()) {
      if (
        !best ||
        job.priority < best.priority ||
        (job.priority === best.priority && job.seq < best.seq)
      ) {
        best = job;
      }
    }
    return best;
  }

  /** Paints the waiting jobs one after the other. Ends when none is left. */
  #pump(): void {
    if (this.#pumping || this.#held || this.#disposed) return;
    this.#pumping = true;
    void (async () => {
      try {
        // After the calls of this turn: a screen asks for all its sheets at once, and the
        // priorities decide which is first, not the order of the calls.
        await Promise.resolve();
        while (!this.#held && !this.#disposed) {
          const job = this.#next();
          if (!job) break;
          this.#waiting.delete(job.slot);
          await this.#run(job);
        }
      } finally {
        this.#pumping = false;
      }
    })();
  }

  #abort(job: Job, waiter: Waiter): void {
    if (!job.waiters.delete(waiter)) return;
    waiter.reject(abortError());
    // A waiting job nobody waits for is skipped. A job the renderer already has is finished and
    // cached: the work is done, and the way back shows it at once.
    if (job.waiters.size === 0 && this.#waiting.get(job.slot) === job) {
      this.#waiting.delete(job.slot);
    }
  }

  #settle(job: Job, each: (waiter: Waiter) => void): void {
    const waiters = [...job.waiters];
    job.waiters.clear();
    for (const waiter of waiters) {
      if (waiter.onAbort) waiter.signal?.removeEventListener('abort', waiter.onAbort);
      each(waiter);
    }
  }

  async #run(job: Job): Promise<void> {
    this.#active = job;
    try {
      const prepared = await (job.prepared ??= this.#prepare(job.page, job.ink));
      let retried = false;
      for (;;) {
        if (this.#disposed) throw abortError();
        // Aborted or invalidated while the ink loaded: the renderer never sees the job.
        if (job.waiters.size === 0) return;
        const gen = this.#themeGen;
        let image: Painted;
        try {
          image = await this.#render(job, prepared);
        } catch (error) {
          if (error instanceof RendererLost && !retried && typeof document !== 'undefined') {
            retried = true;
            continue;
          }
          throw error;
        }
        // The main-thread renderer reuses its canvas for the next job: copy it now.
        const bitmap = 'close' in image ? image : await createImageBitmap(image);
        this.#painted += 1;
        if (this.#disposed) {
          bitmap.close();
          throw abortError();
        }
        if (gen !== this.#themeGen) {
          // Painted with the colours of before `setThemes`.
          bitmap.close();
          continue;
        }
        if (job.staleBelow !== undefined && prepared.rev < job.staleBelow) {
          bitmap.close();
          return;
        }
        const kept = this.#cache.put(keyOf(job.page, prepared.rev, job.bucket, job.tone), bitmap);
        this.#settle(job, (waiter) => waiter.resolve(kept));
        return;
      }
    } catch (error) {
      const reason = toError(error);
      this.#settle(job, (waiter) => waiter.reject(reason));
    } finally {
      this.#active = undefined;
    }
  }

  // ----- ink -----

  #mainCore(): Promise<InkCore> {
    if (!this.#core) {
      const core = InkCore.load(this.#wasm);
      this.#core = core;
      // A failed load is tried again by the next job.
      core.catch(() => {
        if (this.#core === core) this.#core = undefined;
      });
    }
    return this.#core;
  }

  /** Loads and decodes the ink of a page. A page without strokes costs no call. */
  async #prepare(page: ThumbPage, ink: ThumbInk): Promise<Prepared> {
    if (!(page.strokes > 0)) return { rev: page.rev, put: [] };
    const bytes = typeof ink === 'function' ? await ink() : ink;
    const batch = decodeInkBatch(bytes);
    if (batch.page.toLowerCase() !== page.id.toLowerCase()) {
      throw new Error('the ink batch belongs to another page');
    }
    if (batch.records.length === 0) return { rev: batch.rev, put: [] };
    // The stroke boxes, on this thread in slices, so a full page never holds up a tap.
    const core = await this.#mainCore();
    let start = performance.now();
    const steps = strokesOf(core, batch.records, () => performance.now() - start >= SLICE_MS);
    for (;;) {
      if (this.#disposed) {
        steps.return([]);
        throw abortError();
      }
      const step = steps.next();
      if (step.done) return { rev: batch.rev, put: step.value };
      await this.#breathe();
      start = performance.now();
    }
  }

  /** A turn of the event loop without a timer, so input and painting get in between slices. */
  #breathe(): Promise<void> {
    if (!this.#tick) {
      this.#tick = new MessageChannel();
      // One message per waiting slice; two loads can take turns (the job in line and one that
      // was replaced meanwhile).
      this.#tick.port1.onmessage = () => this.#resumes.shift()?.();
    }
    const tick = this.#tick;
    return new Promise((resolve) => {
      this.#resumes.push(resolve);
      tick.port2.postMessage(0);
    });
  }

  // ----- the renderer -----

  async #ensureRenderer(): Promise<Renderer> {
    if (this.#renderer) return this.#renderer;
    const onFailure = (reason: string) => this.#lost(reason);
    let renderer: Renderer | undefined;
    if (!this.#mainOnly) {
      try {
        if (this.#workerFactory)
          renderer = rendererOf(this.#workerFactory(), this.#wasm, onFailure);
        else if (canRenderInWorker()) renderer = workerRenderer(this.#wasm, onFailure);
      } catch {
        // No worker under this page (its script was refused, for example): the main thread paints.
        this.#mainOnly = true;
      }
    }
    if (!renderer) {
      if (typeof document === 'undefined') throw new Error('no renderer for thumbnails here');
      renderer = mainRenderer(await this.#mainCore(), document);
    }
    if (this.#disposed) {
      renderer.destroy();
      throw abortError();
    }
    renderer.onmessage = (message) => this.#fromRenderer(renderer, message);
    this.#renderer = renderer;
    this.#sent = undefined;
    return renderer;
  }

  /** The worker failed: the job in flight is painted again on the main thread, as are all later. */
  #lost(reason: string): void {
    const renderer = this.#renderer;
    if (this.#disposed || renderer?.mode !== 'worker') return;
    renderer.destroy();
    this.#renderer = undefined;
    this.#mainOnly = true;
    const inflight = this.#inflight;
    this.#inflight = undefined;
    inflight?.reject(new RendererLost(`the thumbnail worker failed: ${reason}`));
  }

  #fromRenderer(from: Renderer, message: FromRenderer): void {
    if (message.type === 'ready') return;
    const inflight = this.#inflight;
    if (message.type === 'failed') {
      if (from !== this.#renderer) return;
      this.#inflight = undefined;
      inflight?.reject(new Error(`the thumbnail renderer failed: ${message.message}`));
      return;
    }
    if (from === this.#renderer && inflight?.key === message.key) {
      this.#inflight = undefined;
      inflight.resolve(message.image);
    } else if ('close' in message.image) {
      // A job nobody waits for any more.
      message.image.close();
    }
  }

  /**
   * The picture under the ink of the job's page, as wide as the thumbnail shows it; undefined
   * for a page without one and for a picture that can never be drawn. The caller closes it.
   */
  async #pictureOf(job: Job): Promise<ImageBitmap | undefined> {
    const slide = job.page.background;
    if (!slide || !this.#pictures) return undefined;
    const width = Math.max(1, Math.ceil((job.bucket * slide.rect.w) / PAGE_WIDTH));
    try {
      return await this.#pictures(slide.key, width, this.#closing.signal);
    } catch (error) {
      if (this.#disposed) throw abortError();
      if (isPermanentFailure(error)) return undefined;
      throw error;
    }
  }

  /** Sends one page to the renderer and waits for its picture. */
  async #render(job: Job, prepared: Prepared): Promise<Painted> {
    const picture = await this.#pictureOf(job);
    try {
      return await this.#renderWith(job, prepared, picture);
    } finally {
      // The renderer drew from its own copy, or from this one before it answered.
      picture?.close();
    }
  }

  async #renderWith(
    job: Job,
    prepared: Prepared,
    picture: ImageBitmap | undefined,
  ): Promise<Painted> {
    const renderer = await this.#ensureRenderer();
    if (this.#sent?.gen !== this.#themeGen || this.#sent.tone !== job.tone) {
      const theme = this.#themes[job.tone];
      renderer.send({
        type: 'theme',
        rev: ++this.#rev,
        theme,
        // A page with a picture is light paper also where the tone asked for is dark.
        light: theme.tone === 'light' ? theme : (this.#lightTheme ?? themeOf('light')),
      });
      this.#sent = { gen: this.#themeGen, tone: job.tone };
    }
    // A plain copy: the screen's page may be a reactive proxy, which no worker can be sent.
    const at = job.page.background?.rect;
    const backdrop = at ? { x: at.x, y: at.y, w: at.w, h: at.h } : undefined;
    const handle = ++this.#nextPage;
    // Every page is painted as one A4 sheet at the top of the column. An endless page shows its
    // top in A4 proportions: the renderer leaves out what lies below the picture.
    renderer.send({
      type: 'layout',
      rev: ++this.#rev,
      paper: job.page.paper,
      pages: [{ page: handle, top: 0, height: A4_HEIGHT, ...(backdrop ? { backdrop } : {}) }],
    });
    if (prepared.put.length > 0) {
      renderer.send({
        type: 'strokes',
        rev: ++this.#rev,
        page: handle,
        put: prepared.put,
        remove: [],
      });
    }
    const scale = job.bucket / PAGE_WIDTH;
    const paint: PaintJob = {
      key: `thumb:${handle}`,
      x: 0,
      y: 0,
      scale,
      w: job.bucket,
      h: Math.max(1, Math.round(A4_HEIGHT * scale)),
      page: handle,
      ...(picture ? { picture } : {}),
    };
    const done = new Promise<Painted>((resolve, reject) => {
      this.#inflight = { key: paint.key, resolve, reject };
    });
    renderer.send({ type: 'paint', jobs: [paint] });
    // While this page is painted, the ink of the next one loads.
    const next = this.#held ? undefined : this.#next();
    if (next && !next.prepared) {
      next.prepared = this.#prepare(next.page, next.ink);
      // Whoever runs the job reads the failure; here it must not count as unhandled.
      next.prepared.catch(() => {});
    }
    try {
      return await done;
    } finally {
      if (this.#renderer === renderer) {
        renderer.send({ type: 'drop', rev: ++this.#rev, page: handle });
      }
    }
  }
}

function keyOf(page: ThumbPage, rev: number, width: WidthBucket, tone: PaperTone): ThumbKey {
  return {
    page: page.id,
    rev,
    width,
    tone,
    pattern: page.paper.pattern,
    format: page.paper.format,
    ...(page.background ? { background: page.background.key } : {}),
  };
}

/** The thumbnail painter (types.ts, `ThumbnailPainter`). */
export function createThumbnailPainter(options: ThumbnailPainterOptions): ThumbnailPainter {
  return new Painter(options);
}
