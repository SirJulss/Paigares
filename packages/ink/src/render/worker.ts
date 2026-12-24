// The tile worker: its own instance of the ink core and an OffscreenCanvas. It paints one job
// at a time and hands the result over as an ImageBitmap. Between jobs it lets queued messages
// in, so a newer job for the same tile replaces the waiting one.

import { InkCore } from '../wasm/core';
import type { FromRenderer, PaintJob, ToRenderer } from './protocol';
import { takeNext, tileContext } from './queue';
import { RenderCore } from './render-core';

interface Scope {
  onmessage: ((event: MessageEvent<ToRenderer>) => void) | null;
  postMessage(message: FromRenderer, transfer?: Transferable[]): void;
}

const scope = globalThis as unknown as Scope;

let render: RenderCore | undefined;
let rev = 0;
/** Waiting jobs by key, oldest first; `takeNext` picks by rank. */
const jobs = new Map<string, PaintJob>();
let running = false;
/** Messages that arrived before the core was ready. */
const early: ToRenderer[] = [];
let canvas: OffscreenCanvas | undefined;

/** A turn of the event loop without a timer. */
const tick = new MessageChannel();
let resume: (() => void) | undefined;
tick.port1.onmessage = () => resume?.();
function breathe(): Promise<void> {
  return new Promise((resolve) => {
    resume = resolve;
    tick.port2.postMessage(0);
  });
}

async function run(): Promise<void> {
  if (running || !render) return;
  running = true;
  try {
    for (let job = takeNext(jobs); job; job = takeNext(jobs)) {
      if (!canvas || canvas.width !== job.w || canvas.height !== job.h) {
        canvas = new OffscreenCanvas(job.w, job.h);
      }
      const ctx = tileContext(canvas);
      if (!ctx) throw new Error('no 2d context on OffscreenCanvas');
      const painted = rev;
      for (const _ of render.paint(ctx, job)) {
        // A worker never pauses inside a job.
      }
      job.picture?.close();
      const image = canvas.transferToImageBitmap();
      scope.postMessage({ type: 'painted', key: job.key, rev: painted, image }, [image]);
      await breathe();
    }
  } catch (error) {
    scope.postMessage({ type: 'failed', message: String(error) });
  } finally {
    running = false;
  }
}

function handle(message: ToRenderer): void {
  if (!render) return;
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
      // A key that is already waiting keeps its turn and takes the newer job.
      for (const job of message.jobs) jobs.set(job.key, job);
      void run();
      break;
    case 'cancel':
      for (const key of message.keys) jobs.delete(key);
      break;
    case 'init':
      break;
  }
}

scope.onmessage = (event) => {
  const message = event.data;
  if (message.type === 'init') {
    InkCore.load(message.wasm).then(
      (core) => {
        render = new RenderCore(core);
        scope.postMessage({ type: 'ready' });
        for (const m of early.splice(0)) handle(m);
      },
      (error: unknown) => scope.postMessage({ type: 'failed', message: String(error) }),
    );
    return;
  }
  if (!render) early.push(message);
  else handle(message);
};
