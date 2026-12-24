import { BackendError, type Hash, type JobId, type SlideWanted } from '@paigares/api';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  SLIDES_BYTES_MAX,
  SLIDE_PICTURE_MAX,
  SLIDE_TIME_MAX,
  answerSlides,
  slideRenderer,
  useSlideRenderer,
  type SlideRenderer,
} from './export-slides';

const job = 'job-1' as JobId;
const blob = 'ab'.repeat(32) as Hash;
const slide = (page: number, width = 1654): SlideWanted => ({ blob, page, width, height: 930 });

/** A renderer that only draws. */
const drawing = (render: SlideRenderer['render']): SlideRenderer => ({
  ready: () => Promise.resolve(),
  render,
  close: () => Promise.resolve(),
});

/** Records what was answered and when the pen was asked about. */
function deps(render?: SlideRenderer['render'], fail?: (page: number) => unknown) {
  const log: string[] = [];
  const sent: { page: number; bytes: number }[] = [];
  return {
    log,
    sent,
    deps: {
      renderer: render && drawing(render),
      penUp: () => {
        log.push('up');
        return Promise.resolve();
      },
      answer: (_job: JobId, _blob: Hash, page: number, png: Uint8Array) => {
        log.push(`answer ${page}`);
        const error = fail?.(page);
        if (error) return Promise.reject(error);
        sent.push({ page, bytes: png.length });
        return Promise.resolve();
      },
    },
  };
}

afterEach(() => {
  useSlideRenderer(undefined);
  vi.useRealTimers();
});

describe('answerSlides', () => {
  it('renders each slide while the pen is up and answers it', async () => {
    const asked: number[] = [];
    const t = deps((_b, page, width) => {
      asked.push(width);
      return Promise.resolve(new Uint8Array(page * 10));
    });
    await answerSlides(t.deps, job, [slide(1), slide(2)]);
    expect(t.sent).toEqual([
      { page: 1, bytes: 10 },
      { page: 2, bytes: 20 },
    ]);
    expect(asked).toEqual([1654, 1654]);
    // The pen is asked before rendering and before calling the core.
    expect(t.log).toEqual(['up', 'up', 'answer 1', 'up', 'up', 'answer 2']);
  });

  it('answers empty without a renderer, so the core draws frames at once', async () => {
    const t = deps();
    await answerSlides(t.deps, job, [slide(1), slide(2)]);
    expect(t.sent).toEqual([
      { page: 1, bytes: 0 },
      { page: 2, bytes: 0 },
    ]);
  });

  it('uses the renderer set from outside', async () => {
    expect(slideRenderer()).toBeUndefined();
    useSlideRenderer(() => drawing(() => Promise.resolve(new Uint8Array(5))));
    const t = deps();
    await answerSlides({ ...t.deps, renderer: slideRenderer() }, job, [slide(1)]);
    expect(t.sent).toEqual([{ page: 1, bytes: 5 }]);
  });

  it('renders narrower when the picture is too large for one call, by what is too much', async () => {
    const widths: number[] = [];
    const t = deps((_b, _p, width) => {
      widths.push(width);
      return Promise.resolve(new Uint8Array(Math.round(width * width * 1.6)));
    });
    await answerSlides(t.deps, job, [slide(1)]);
    // 4.4 MB for the 4.2 MB of one call: a little narrower is enough.
    expect(widths).toEqual([1654, 1537]);
    expect(t.sent).toEqual([{ page: 1, bytes: Math.round(1537 * 1537 * 1.6) }]);
  });

  it('tells the renderer what a picture should take: its share of the export', async () => {
    const asked: number[] = [];
    const t = deps((_b, _p, _w, _s, bytes) => {
      asked.push(bytes);
      return Promise.resolve(new Uint8Array(1000));
    });
    await answerSlides(t.deps, job, [slide(1)]);
    expect(asked).toEqual([SLIDE_PICTURE_MAX]);
    asked.length = 0;
    const many = Array.from({ length: 100 }, (_, i) => slide(i + 1));
    await answerSlides(t.deps, job, many);
    expect(asked[0]).toBeCloseTo(SLIDES_BYTES_MAX / 100);
    // What the light ones before it saved is there for the last ones.
    expect(asked.at(-1)).toBe(SLIDE_PICTURE_MAX);
  });

  it('answers empty when pdf.js fails or stays too large', async () => {
    const t = deps((_b, page) =>
      page === 1
        ? Promise.reject(new Error('broken PDF'))
        : Promise.resolve(new Uint8Array(SLIDE_PICTURE_MAX + 1)),
    );
    await answerSlides(t.deps, job, [slide(1), slide(2)]);
    expect(t.sent).toEqual([
      { page: 1, bytes: 0 },
      { page: 2, bytes: 0 },
    ]);
  });

  it('draws a slide again when drawing it failed, three times at most', async () => {
    const asked: number[] = [];
    const fails: Record<number, number> = { 1: 2, 2: 3 };
    const t = deps((_b, page) => {
      asked.push(page);
      if ((fails[page] ?? 0) > 0) {
        fails[page] = (fails[page] ?? 0) - 1;
        return Promise.reject(new Error('the worker went away'));
      }
      return Promise.resolve(new Uint8Array(10));
    });
    await answerSlides(t.deps, job, [slide(1), slide(2), slide(3)]);
    expect(asked).toEqual([1, 1, 1, 2, 2, 2, 3]);
    expect(t.sent.map((s) => s.bytes)).toEqual([10, 0, 10]);
    // The pen is asked again before every try.
    expect(t.log.slice(0, 5)).toEqual(['up', 'up', 'up', 'up', 'answer 1']);
  });

  it('asks a broken file only once', async () => {
    let asked = 0;
    const broken = Object.assign(new Error('not a PDF'), { permanent: true });
    const t = deps(() => {
      asked++;
      return Promise.reject(broken);
    });
    await answerSlides(t.deps, job, [slide(1)]);
    expect(asked).toBe(1);
    expect(t.sent).toEqual([{ page: 1, bytes: 0 }]);
  });

  it('stops when the job is gone and goes on after a refused picture', async () => {
    const gone = new BackendError({
      code: 'not_found',
      msg_key: 'error.export_not_found',
      retryable: false,
    });
    const refused = new BackendError({
      code: 'bad_request',
      msg_key: 'error.export_slide',
      retryable: false,
    });
    const t = deps(
      () => Promise.resolve(new Uint8Array(3)),
      (page) => (page === 1 ? refused : page === 2 ? gone : undefined),
    );
    await answerSlides(t.deps, job, [slide(1), slide(2), slide(3)]);
    expect(t.log.filter((l) => l.startsWith('answer'))).toEqual(['answer 1', 'answer 2']);
  });

  it('asks for the pen again before every narrower try', async () => {
    const t = deps((_b, _p, width) => {
      t.log.push(`draw ${width}`);
      return Promise.resolve(new Uint8Array(width > 1500 ? SLIDE_PICTURE_MAX + 1 : 100));
    });
    await answerSlides(t.deps, job, [slide(1)]);
    expect(t.log).toEqual([
      'up',
      'draw 1654',
      'up',
      'draw 1571',
      'up',
      'draw 1492',
      'up',
      'answer 1',
    ]);
  });

  it('goes straight to the width that fits when a picture is far too large', async () => {
    const widths: number[] = [];
    // A photo: nine bytes for every four pixels.
    const t = deps((_b, _p, width) => {
      widths.push(width);
      return Promise.resolve(new Uint8Array(Math.round(width * width * 1.4 * 2.25)));
    });
    const scan = Array.from({ length: 100 }, (_, i) => slide(i + 1));
    await answerSlides(t.deps, job, scan);
    // One narrower try is enough, so a scan is not drawn four times.
    expect(widths.length).toBeLessThanOrEqual(200);
    const total = t.sent.reduce((n, s) => n + s.bytes, 0);
    expect(t.sent.every((s) => s.bytes > 0)).toBe(true);
    expect(total).toBeLessThanOrEqual(SLIDES_BYTES_MAX);
    // The limit is used, not only kept.
    expect(total).toBeGreaterThan(SLIDES_BYTES_MAX * 0.7);
  });

  it('leaves light slides alone, however many there are, and gives what they save to heavy ones', async () => {
    const widths: number[] = [];
    const share = SLIDES_BYTES_MAX / 100;
    const t = deps((_b, page, width) => {
      widths.push(width);
      return Promise.resolve(new Uint8Array(page <= 90 ? 1000 : Math.floor(share * 2)));
    });
    await answerSlides(
      t.deps,
      job,
      Array.from({ length: 100 }, (_, i) => slide(i + 1)),
    );
    expect(widths).toHaveLength(100);
    expect(new Set(widths)).toEqual(new Set([1654]));
  });

  it('never sends more than the limit of one export, and frames only what is past it', async () => {
    // Pictures no width makes smaller: each takes more than its share.
    const t = deps(() => Promise.resolve(new Uint8Array(3 * 1024 * 1024)));
    const many = Array.from({ length: 60 }, (_, i) => slide(i + 1));
    await answerSlides(t.deps, job, many);
    expect(t.sent).toHaveLength(60);
    expect(t.sent.reduce((n, s) => n + s.bytes, 0)).toBeLessThanOrEqual(SLIDES_BYTES_MAX);
    expect(t.sent.filter((s) => s.bytes > 0)).toHaveLength(
      Math.floor(SLIDES_BYTES_MAX / (3 * 1024 * 1024)),
    );
  });

  it('gives up a slide that takes too long, so the core still waits for the next one', async () => {
    vi.useFakeTimers();
    let given: AbortSignal | undefined;
    const t = deps((_b, page, _w, signal) => {
      if (page !== 1) return Promise.resolve(new Uint8Array(7));
      given = signal;
      return new Promise(() => {});
    });
    const all = answerSlides(t.deps, job, [slide(1), slide(2)]);
    await vi.advanceTimersByTimeAsync(SLIDE_TIME_MAX - 1);
    expect(t.sent).toEqual([]);
    expect(given?.aborted).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    await all;
    expect(given?.aborted).toBe(true);
    expect(t.sent).toEqual([
      { page: 1, bytes: 0 },
      { page: 2, bytes: 7 },
    ]);
    // Under the 120 s the core waits (`SLIDE_WAIT_MS`).
    expect(SLIDE_TIME_MAX).toBeLessThan(120_000);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('does not count the time the pen rests on the page', async () => {
    vi.useFakeTimers();
    let down = false;
    let lift = (): void => {};
    let done = (_png: Uint8Array): void => {};
    let given: AbortSignal | undefined;
    const t = deps((_b, _p, _w, signal) => {
      given = signal;
      return new Promise((resolve) => (done = resolve));
    });
    const penUp = () =>
      down ? new Promise<void>((resolve) => (lift = resolve)) : Promise.resolve();
    const all = answerSlides({ ...t.deps, penUp }, job, [slide(1)]);
    await vi.advanceTimersByTimeAsync(SLIDE_TIME_MAX / 2);
    // The hand stays on the page for a minute; pdf.js waits for it, too.
    down = true;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(given?.aborted).toBe(false);
    down = false;
    lift();
    await vi.advanceTimersByTimeAsync(SLIDE_TIME_MAX / 4);
    expect(given?.aborted).toBe(false);
    done(new Uint8Array(9));
    await all;
    expect(t.sent).toEqual([{ page: 1, bytes: 9 }]);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('sends the wide picture when the narrower one does not come in time', async () => {
    vi.useFakeTimers();
    const heavy = Math.floor(SLIDES_BYTES_MAX / 100) + 1000;
    const t = deps((_b, _p, width) =>
      width === 1654 ? Promise.resolve(new Uint8Array(heavy)) : new Promise(() => {}),
    );
    const slides = Array.from({ length: 100 }, (_, i) => slide(i + 1));
    void answerSlides(t.deps, job, slides);
    await vi.advanceTimersByTimeAsync(SLIDE_TIME_MAX);
    expect(t.sent[0]).toEqual({ page: 1, bytes: heavy });
  });

  it('stops at once when it is given up: no answer, no further slide, the renderer closed', async () => {
    const stop = new AbortController();
    const drawn: number[] = [];
    let closed = 0;
    let given: AbortSignal | undefined;
    const t = deps();
    const renderer: SlideRenderer = {
      ...drawing((_b, page, _w, signal) => {
        drawn.push(page);
        given = signal;
        if (page === 1) return Promise.resolve(new Uint8Array(4));
        return new Promise(() => {});
      }),
      close: () => {
        closed += 1;
        return Promise.resolve();
      },
    };
    const all = answerSlides({ ...t.deps, renderer, signal: stop.signal }, job, [
      slide(1),
      slide(2),
      slide(3),
    ]);
    await vi.waitFor(() => expect(drawn).toEqual([1, 2]));
    expect(closed).toBe(0);
    stop.abort();
    await all;
    expect(given?.aborted).toBe(true);
    expect(t.sent).toEqual([{ page: 1, bytes: 4 }]);
    expect(drawn).toEqual([1, 2]);
    expect(closed).toBe(1);
  });

  it('gives nothing to the core when it was given up while the pen was down', async () => {
    const stop = new AbortController();
    let lift = (): void => {};
    const t = deps(() => Promise.resolve(new Uint8Array(4)));
    let asked = 0;
    const penUp = () =>
      // The pen comes down after the slide was drawn.
      ++asked === 2 ? new Promise<void>((resolve) => (lift = resolve)) : Promise.resolve();
    const all = answerSlides({ ...t.deps, penUp, signal: stop.signal }, job, [slide(1), slide(2)]);
    await vi.waitFor(() => expect(asked).toBe(2));
    stop.abort();
    lift();
    await all;
    expect(t.log).toEqual([]);
    expect(t.sent).toEqual([]);
  });

  it('closes the renderer after the last slide', async () => {
    const order: string[] = [];
    const t = deps();
    const renderer: SlideRenderer = {
      ...drawing((_b, page) => {
        order.push(`draw ${page}`);
        return Promise.resolve(new Uint8Array(1));
      }),
      close: () => {
        order.push('close');
        return Promise.resolve();
      },
    };
    await answerSlides({ ...t.deps, renderer }, job, [slide(1), slide(2)]);
    expect(order).toEqual(['draw 1', 'draw 2', 'close']);
  });
});
