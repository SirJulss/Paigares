import { BackendError, type Hash, type JobId, type SlideWanted } from '@paigares/api';
import { afterEach, describe, expect, it } from 'vitest';
import { SLIDE_PNG_MAX, answerSlides, useSlideRenderer, type SlideRenderer } from './export-slides';

const job = 'job-1' as JobId;
const blob = 'ab'.repeat(32) as Hash;
const slide = (page: number, width = 1654): SlideWanted => ({ blob, page, width, height: 930 });

/** Records what was answered and when the pen was asked about. */
function deps(render?: SlideRenderer, fail?: (page: number) => unknown) {
  const log: string[] = [];
  const sent: { page: number; bytes: number }[] = [];
  return {
    log,
    sent,
    deps: {
      render,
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

afterEach(() => useSlideRenderer(undefined));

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
    useSlideRenderer(() => Promise.resolve(new Uint8Array(5)));
    const t = deps();
    await answerSlides(t.deps, job, [slide(1)]);
    expect(t.sent).toEqual([{ page: 1, bytes: 5 }]);
  });

  it('renders narrower when the PNG is too large for one call', async () => {
    const widths: number[] = [];
    const t = deps((_b, _p, width) => {
      widths.push(width);
      return Promise.resolve(new Uint8Array(width > 1000 ? SLIDE_PNG_MAX + 1 : 100));
    });
    await answerSlides(t.deps, job, [slide(1)]);
    expect(widths).toEqual([1654, 1157, 809]);
    expect(t.sent).toEqual([{ page: 1, bytes: 100 }]);
  });

  it('answers empty when pdf.js fails or stays too large', async () => {
    const t = deps((_b, page) =>
      page === 1
        ? Promise.reject(new Error('broken PDF'))
        : Promise.resolve(new Uint8Array(SLIDE_PNG_MAX + 1)),
    );
    await answerSlides(t.deps, job, [slide(1), slide(2)]);
    expect(t.sent).toEqual([
      { page: 1, bytes: 0 },
      { page: 2, bytes: 0 },
    ]);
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
});
