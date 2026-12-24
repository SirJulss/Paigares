// Closing the window while strokes are not saved (#19): the real window state and save queue
// against a core that fails, answers late or refuses, with the shell's question and the browser's.

import { BackendError } from '@paigares/api';
import { MockBackend } from '@paigares/api/mock';
import type { InkOp } from '@paigares/ink';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AppState } from './app.svelte';
import { CLOSE_EVENT, CLOSE_WAIT_MS, Closing } from './closing.svelte';
import { InkSaver, RETRY_MAX_MS } from './ink-saver';

/** Lets every promise that is ready run, without the clock. */
const settle = () => vi.advanceTimersByTimeAsync(0);

const stroke = (id: string): InkOp => ({
  type: 'add',
  page: 'p',
  records: [{ id, stroke: new Uint8Array([1]) }],
});

/** How the core answers a save. */
type Core = 'saves' | 'fails' | 'refuses' | 'silent';

let page: EventTarget;

/** One editor's save queue on the window's state; `core` says how the saves go. */
function editor(app: AppState, world: { core: Core; saved: string[] }) {
  let under: InkOp | undefined;
  const saver = new InkSaver(app.pen, {
    send: async (op) => {
      if (world.core === 'silent') await new Promise(() => {});
      if (world.core !== 'saves') {
        const retryable = world.core === 'fails';
        throw new BackendError({ code: 'internal', msg_key: 'error.internal', retryable });
      }
      if (op.type === 'add') world.saved.push(...op.records.map((r) => r.id));
      return () => {};
    },
    retryable: (error) => error instanceof BackendError && error.retryable,
    failing: () => {},
    refused: () => {},
    // The ink engine: the operation first, then the pen is up.
    finish: () => {
      if (!under) return;
      saver.enqueue(under);
      under = undefined;
      app.pen.set(false);
    },
  });
  const leave = app.behindSaves(saver);
  return {
    write: (id: string) => saver.enqueue(stroke(id)),
    penDown: (id: string) => {
      under = stroke(id);
      app.pen.set(true);
    },
    /** The person goes to another screen; the queue goes on until it is empty. */
    close: () => void saver.settled().then(leave),
  };
}

function setup(core: Core = 'saves', browser = false) {
  const app = new AppState();
  app.backend = new MockBackend();
  const world = { core, saved: [] as string[] };
  const close = vi.fn(() => Promise.resolve());
  const closing = new Closing(app, close);
  const detach = closing.attach(browser);
  /** The shell's question; true when the page lets the window go at once. */
  const ask = (type = CLOSE_EVENT) => page.dispatchEvent(new Event(type, { cancelable: true }));
  return { app, world, close, closing, ask, detach, ink: editor(app, world) };
}

beforeEach(() => {
  vi.useFakeTimers();
  page = new EventTarget();
  vi.stubGlobal('addEventListener', page.addEventListener.bind(page));
  vi.stubGlobal('removeEventListener', page.removeEventListener.bind(page));
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('closing the window', () => {
  it('goes at once when nothing waits, also after strokes that are saved', async () => {
    const { ask, close, ink, world } = setup();
    expect(ask()).toBe(true);
    ink.write('a');
    await settle();
    expect(world.saved).toEqual(['a']);
    expect(ask()).toBe(true);
    // The shell closes it: no timer runs and the page does nothing.
    expect(vi.getTimerCount()).toBe(0);
    expect(close).not.toHaveBeenCalled();
  });

  it('tries a waiting stroke at once and closes as soon as it is saved', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    ink.write('b');
    // Minutes of failures: the next try would come only after the longest pause.
    await vi.advanceTimersByTimeAsync(5 * 60_000);
    world.core = 'saves';
    await vi.advanceTimersByTimeAsync(1);
    expect(world.saved).toEqual([]);

    expect(ask()).toBe(false);
    expect(close).not.toHaveBeenCalled();
    await settle();
    expect(world.saved).toEqual(['a', 'b']);
    expect(close).toHaveBeenCalledOnce();
    expect(closing.unsaved).toBe(0);
  });

  it('tries again within the limit when the first try fails too', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    await vi.advanceTimersByTimeAsync(5 * 60_000);
    expect(ask()).toBe(false);
    await vi.advanceTimersByTimeAsync(1_000);
    world.core = 'saves';
    await vi.advanceTimersByTimeAsync(1_000);
    expect(world.saved).toEqual(['a']);
    expect(close).toHaveBeenCalledOnce();
    expect(closing.unsaved).toBe(0);
  });

  it.each(['fails', 'silent'] as const)(
    'asks after the limit when the core %s, and closes only when the person says so',
    async (core) => {
      const { ask, close, closing, ink } = setup(core);
      ink.write('a');
      ink.write('b');
      await settle();
      expect(ask()).toBe(false);
      await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS - 1);
      expect(closing.unsaved).toBe(0);
      await vi.advanceTimersByTimeAsync(1);
      expect(closing.unsaved).toBe(2);
      await vi.advanceTimersByTimeAsync(60_000);
      expect(close).not.toHaveBeenCalled();

      await closing.anyway();
      expect(close).toHaveBeenCalledOnce();
      // Should the window still be there, its next X closes it.
      expect(ask()).toBe(true);
    },
  );

  it('closes behind the question when a later try works', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    ask();
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS);
    expect(closing.unsaved).toBe(1);
    world.core = 'saves';
    await vi.advanceTimersByTimeAsync(RETRY_MAX_MS);
    expect(world.saved).toEqual(['a']);
    expect(close).toHaveBeenCalledOnce();
  });

  it('stays open after "keep writing", and the next request starts afresh', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    ask();
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS);
    closing.stay();
    expect(closing.unsaved).toBe(0);
    world.core = 'saves';
    await vi.advanceTimersByTimeAsync(RETRY_MAX_MS);
    // Saved, and nobody asked any more to close.
    expect(world.saved).toEqual(['a']);
    expect(close).not.toHaveBeenCalled();

    world.core = 'fails';
    ink.write('b');
    expect(ask()).toBe(false);
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS);
    expect(closing.unsaved).toBe(1);
    expect(close).not.toHaveBeenCalled();
  });

  it('a second request does not give up strokes: it tries them again', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    await settle();
    expect(ask()).toBe(false);
    await vi.advanceTimersByTimeAsync(600);
    expect(ask()).toBe(false);
    expect(close).not.toHaveBeenCalled();
    // The limit is the one of the first request.
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS - 600);
    expect(closing.unsaved).toBe(1);
    world.core = 'saves';
    expect(ask()).toBe(false);
    await settle();
    expect(world.saved).toEqual(['a']);
    expect(close).toHaveBeenCalledOnce();
  });

  it('ends the stroke under the pen and saves it first', async () => {
    const { app, ask, close, ink, world } = setup();
    ink.penDown('a');
    expect(ask()).toBe(false);
    expect(app.pen.down).toBe(false);
    await settle();
    expect(world.saved).toEqual(['a']);
    expect(close).toHaveBeenCalledOnce();
  });

  it('waits for an editor that was left, and for strokes written meanwhile', async () => {
    const { app, ask, close, ink, world } = setup('fails');
    ink.write('left');
    ink.close();
    const next = editor(app, world);
    next.write('here');
    await settle();
    expect(ask()).toBe(false);
    await vi.advanceTimersByTimeAsync(100);
    next.penDown('new');
    world.core = 'saves';
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS);
    expect(world.saved.toSorted()).toEqual(['here', 'left', 'new']);
    expect(close).toHaveBeenCalledOnce();
  });

  it('stays open when the core refuses a stroke for good: the toast says so', async () => {
    const { ask, close, closing, ink, world } = setup('fails');
    ink.write('a');
    await settle();
    world.core = 'refuses';
    expect(ask()).toBe(false);
    await vi.advanceTimersByTimeAsync(CLOSE_WAIT_MS);
    expect(close).not.toHaveBeenCalled();
    expect(closing.unsaved).toBe(0);
    expect(ask()).toBe(true);
  });
});

describe('leaving the page in a browser', () => {
  it('asks only while something waits, and tries it again', async () => {
    const { ask, detach, ink, world } = setup('fails', true);
    expect(ask('beforeunload')).toBe(true);
    ink.write('a');
    await vi.advanceTimersByTimeAsync(5 * 60_000);
    world.core = 'saves';
    expect(ask('beforeunload')).toBe(false);
    await settle();
    expect(world.saved).toEqual(['a']);
    expect(ask('beforeunload')).toBe(true);
    detach();
  });

  it('is not asked inside the app, where the shell asks', async () => {
    const { ask, ink } = setup('fails');
    ink.write('a');
    await settle();
    expect(ask('beforeunload')).toBe(true);
  });
});
