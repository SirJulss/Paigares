// The two renderers behind one interface: a worker with OffscreenCanvas, or the main thread in
// idle slices of at most 8 ms where a worker cannot draw (ADR-0003). Neither runs a timer or an
// animation frame while it has nothing to paint.

import type { InkCore } from '../wasm/core';
import type { FromRenderer, PaintJob, ToRenderer } from './protocol';
import { RenderCore } from './render-core';

/** The longest slice of main-thread rendering in ms. */
export const SLICE_MS = 8;

export interface Renderer {
  /** `worker`: tiles come from a worker. `main`: they are painted on the main thread. */
  readonly mode: 'worker' | 'main';
  send(message: ToRenderer): void;
  /** Called for every finished job and for failures. */
  onmessage: ((message: FromRenderer) => void) | undefined;
  /**
   * Main-thread rendering stops while the pen writes, so no slice delays a pen event. A
   * worker ignores this.
   */
  setPaused(paused: boolean): void;
  destroy(): void;
}

/** Whether this browser can paint in a worker: module workers and OffscreenCanvas with 2D. */
export function canRenderInWorker(): boolean {
  if (typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return false;
  try {
    return new OffscreenCanvas(1, 1).getContext('2d') !== null;
  } catch {
    return false;
  }
}

/** A renderer in a worker. `wasm` are the module's bytes; the worker instantiates its own core. */
export function workerRenderer(
  wasm: Uint8Array<ArrayBuffer>,
  onFailure: (reason: string) => void,
): Renderer {
  const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
  const renderer: Renderer = {
    mode: 'worker',
    onmessage: undefined,
    send(message) {
      // A picture moves to the worker instead of being copied.
      worker.postMessage(
        message,
        message.type === 'backdrop' && message.image ? [message.image] : [],
      );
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
  worker.onerror = (event) => onFailure(event.message || 'the tile worker failed to start');
  // The worker gets its own copy of the module's bytes.
  worker.postMessage({ type: 'init', wasm } satisfies ToRenderer);
  return renderer;
}

interface Running {
  job: PaintJob;
  canvas: HTMLCanvasElement;
  rev: number;
  steps: Generator<void, void, void>;
}

type IdleDeadline = { timeRemaining(): number };

/** A renderer on the main thread, sharing the engine's core. */
export function mainRenderer(core: InkCore, doc: Document): Renderer {
  const render = new RenderCore(core);
  const jobs = new Map<string, PaintJob>();
  let rev = 0;
  let paused = false;
  let scheduled = false;
  let dead = false;
  let running: Running | undefined;
  /** Canvases to reuse, so a job does not allocate one each time. */
  const spare: HTMLCanvasElement[] = [];

  const view = doc.defaultView;
  const idle = view && typeof view.requestIdleCallback === 'function' ? view : undefined;
  const channel = new MessageChannel();

  const slice = (deadline?: IdleDeadline) => {
    scheduled = false;
    if (dead || paused) return;
    const start = performance.now();
    const budget = Math.min(SLICE_MS, Math.max(2, deadline?.timeRemaining() ?? SLICE_MS));
    const over = () => performance.now() - start >= budget;
    while (!over()) {
      if (!running) {
        const next = jobs.entries().next().value;
        if (!next) break;
        const [key, job] = next;
        jobs.delete(key);
        const canvas = spare.pop() ?? doc.createElement('canvas');
        if (canvas.width !== job.w) canvas.width = job.w;
        if (canvas.height !== job.h) canvas.height = job.h;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          renderer.onmessage?.({ type: 'failed', message: 'no 2d context' });
          continue;
        }
        running = { job, canvas, rev, steps: render.paint(ctx, job, over) };
      }
      const step = running.steps.next();
      if (step.done) {
        const { job, canvas, rev: painted } = running;
        running = undefined;
        // The receiver copies the canvas at once; it can be reused afterwards.
        renderer.onmessage?.({ type: 'painted', key: job.key, rev: painted, image: canvas });
        spare.push(canvas);
      }
    }
    schedule();
  };

  channel.port1.onmessage = () => slice();

  function schedule(): void {
    if (scheduled || dead || paused || (!running && jobs.size === 0)) return;
    scheduled = true;
    if (idle) idle.requestIdleCallback(slice, { timeout: 100 });
    else channel.port2.postMessage(0);
  }

  const renderer: Renderer = {
    mode: 'main',
    onmessage: undefined,
    send(message) {
      switch (message.type) {
        case 'theme':
          rev = message.rev;
          render.setTheme(message.theme, message.light);
          break;
        case 'backdrop':
          rev = message.rev;
          render.setBackdrop(message.page, message.image);
          break;
        case 'layout':
          rev = message.rev;
          render.setLayout(message.paper, message.pages);
          break;
        case 'strokes':
          rev = message.rev;
          render.putStrokes(message.page, message.put, message.remove);
          break;
        case 'drop':
          rev = message.rev;
          render.dropPage(message.page);
          break;
        case 'hidden':
          rev = message.rev;
          render.setHidden(message.page, message.handles);
          break;
        case 'paint':
          for (const job of message.jobs) jobs.set(job.key, job);
          schedule();
          break;
        case 'cancel':
          for (const key of message.keys) jobs.delete(key);
          break;
        case 'init':
          break;
      }
      // A job that was being painted shows the old state: start it again.
      if (running && message.type !== 'paint' && message.type !== 'cancel') {
        jobs.set(running.job.key, running.job);
        spare.push(running.canvas);
        running = undefined;
        schedule();
      }
    },
    setPaused(value) {
      paused = value;
      if (!value) schedule();
    },
    destroy() {
      dead = true;
      jobs.clear();
      running = undefined;
      channel.port1.close();
    },
  };
  return renderer;
}
