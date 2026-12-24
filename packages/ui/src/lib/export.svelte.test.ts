// The export job of a window (lib/export.svelte.ts) against a scripted core: the file names by
// format, the save dialog before the job, Abbrechen before the core named the job, and the
// end of a job in a toast or an error card, never written while the pen is down.

import { BackendError } from '@paigares/api';
import type { ApiEvent, Backend, OpName, Req, Res, SlideWanted, Topic } from '@paigares/api';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { app } from './app.svelte';
import { slideRenderer, useSlideRenderer, type SlideRenderer } from './export-slides';
import { exports, fileStem, savedText, type ExportRequest } from './export.svelte';
import { toasts } from './toast.svelte';

/** The renderer the app has, before a test sets its own. */
const byDefault = slideRenderer();

const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

/** A core whose answers the test writes; it notes every call and can send events. */
class Scripted implements Backend {
  calls: { op: string; args: unknown }[] = [];
  answers: Partial<Record<string, (args: unknown) => unknown>> = {};
  #listeners: ((event: ApiEvent) => void)[] = [];

  async call<K extends OpName>(name: K, args: Req<K>): Promise<Res<K>> {
    this.calls.push({ op: name, args });
    const answer = this.answers[name];
    if (!answer) throw new Error(`no answer for ${name}`);
    return (await answer(args)) as Res<K>;
  }

  events(_topics: Topic[], onEvent: (event: ApiEvent) => void): () => void {
    this.#listeners.push(onEvent);
    return () => (this.#listeners = this.#listeners.filter((l) => l !== onEvent));
  }

  emit(event: ApiEvent) {
    for (const l of this.#listeners) l(event);
  }
}

const request: ExportRequest = {
  course: 'c',
  section: 's',
  pages: ['p1', 'p2'],
  numbers: [1, 2],
  format: 'ink_pdf',
  stem: 'Theoretische Informatik, Vorlesung 8',
  section_name: 'Vorlesung 8',
};

describe('file names and the saved toast', () => {
  // The unit tests run in the base locale, English; the e2e specs check the German names.
  it('name the format and, for one image, its page', () => {
    const stem = 'ThI, Lecture 8';
    expect(fileStem({ format: 'study_pdf', stem, numbers: [1, 2] })).toBe(stem);
    expect(fileStem({ format: 'ink_pdf', stem, numbers: [1] })).toBe(`${stem}, handwriting`);
    expect(fileStem({ format: 'png', stem, numbers: [3] })).toBe(`${stem}, page 3`);
    expect(fileStem({ format: 'png', stem, numbers: [1, 3] })).toBe(`${stem}, pages`);
    expect(fileStem({ format: 'tex_zip', stem, numbers: [1] })).toBe(`${stem}, LaTeX`);
    expect(savedText('png', 'x.zip', 3)).toBe('3 images saved: x.zip');
    expect(savedText('ink_pdf', 'x.pdf', 3)).toBe('PDF saved: x.pdf');
  });
});

describe('the job', () => {
  let core: Scripted;

  beforeEach(() => {
    core = new Scripted();
    app.backend = core;
    exports.phase = undefined;
  });

  afterEach(() => {
    app.pen.set(false);
    toasts.dismiss();
    vi.unstubAllGlobals();
  });

  it('asks for the file first and runs nothing when the dialog is closed', async () => {
    core.answers['export.choose'] = () => ({ choice: 'cancelled' });
    expect(await exports.start(request)).toBe('cancelled');
    expect(core.calls.map((c) => c.op)).toEqual(['export.choose']);
    expect(exports.phase).toBeUndefined();
  });

  it('stops a job whose Abbrechen came before the core named it', async () => {
    // Regression: Abbrechen while `export.run` was still on its way did nothing, and the file
    // was written anyway.
    let answer: (value: unknown) => void = () => {};
    core.answers['export.choose'] = () => ({
      choice: 'target',
      target: { kind: 'file', token: 't' },
      name: 'x.pdf',
    });
    core.answers['export.run'] = () => new Promise((resolve) => (answer = resolve));
    core.answers['export.cancel'] = () => null;
    const started = exports.start(request);
    await tick();
    expect(exports.phase?.kind).toBe('running');
    await exports.cancel();
    answer({ job: 'j1' });
    expect(await started).toBe('started');
    expect(core.calls.at(-1)).toEqual({ op: 'export.cancel', args: { job: 'j1' } });
    core.emit({
      type: 'export_failed',
      job: 'j1',
      format: 'ink_pdf',
      reason: 'cancelled',
      error: { code: 'conflict', msg_key: 'error.cancelled', retryable: false },
    });
    await tick();
    expect(exports.phase).toBeUndefined();
    expect(toasts.current).toBeUndefined();
  });

  it('holds progress under the pen and shows it at the lift, once', async () => {
    core.answers['export.choose'] = () => ({
      choice: 'target',
      target: { kind: 'file', token: 't' },
      name: 'x.pdf',
    });
    core.answers['export.run'] = () => ({ job: 'j2' });
    await exports.start(request);
    app.pen.set(true);
    core.emit({ type: 'export_progress', job: 'j2', done: 1, total: 2 });
    core.emit({ type: 'export_progress', job: 'j2', done: 2, total: 2 });
    await tick();
    expect(exports.phase).toMatchObject({ done: 0 });
    app.pen.set(false);
    await tick();
    expect(exports.phase).toMatchObject({ kind: 'running', done: 2, total: 2 });
  });

  it('ends in an error card for a write failure, and Erneut versuchen asks for the file again', async () => {
    core.answers['export.choose'] = () => ({
      choice: 'target',
      target: { kind: 'file', token: 't' },
      name: 'x.pdf',
    });
    core.answers['export.run'] = () => ({ job: 'j3' });
    await exports.start(request);
    core.emit({
      type: 'export_failed',
      job: 'j3',
      format: 'ink_pdf',
      reason: 'write',
      error: { code: 'internal', msg_key: 'error.internal', retryable: true },
    });
    await tick();
    expect(exports.phase).toMatchObject({ kind: 'failed', reason: 'write' });
    core.calls = [];
    core.answers['export.choose'] = () => ({ choice: 'cancelled' });
    expect(await exports.retry()).toBe('cancelled');
    // Closing the dialog again keeps the card, so the person can try once more.
    expect(exports.phase).toMatchObject({ kind: 'failed', reason: 'write' });
    expect(core.calls.map((c) => c.op)).toEqual(['export.choose']);
  });

  it('keeps the error card and says why when Erneut versuchen is refused', async () => {
    // Review of #63: the card went and nothing said that the export did not run.
    core.answers['export.choose'] = () => ({
      choice: 'target',
      target: { kind: 'file', token: 't' },
      name: 'x.pdf',
    });
    core.answers['export.run'] = () => ({ job: 'j5' });
    await exports.start(request);
    core.emit({
      type: 'export_failed',
      job: 'j5',
      format: 'ink_pdf',
      reason: 'write',
      error: { code: 'internal', msg_key: 'error.internal', retryable: true },
    });
    await tick();
    core.answers['export.choose'] = () => {
      throw new Error('refused');
    };
    const again = await exports.retry();
    expect(again).toMatchObject({ error: expect.any(String) });
    expect(exports.phase).toMatchObject({ kind: 'failed', reason: 'write' });
    expect(toasts.current?.error).toBe(true);
  });

  it('says the file is saved, or which slides are missing from it', async () => {
    core.answers['export.choose'] = () => ({
      choice: 'target',
      target: { kind: 'file', token: 't' },
      name: 'x.pdf',
    });
    core.answers['export.run'] = () => ({ job: 'j4' });
    await exports.start(request);
    core.emit({
      type: 'export_done',
      job: 'j4',
      format: 'ink_pdf',
      name: 'x.pdf',
      pages: 2,
      skipped: [7],
      size: 10,
    });
    await tick();
    expect(exports.phase).toBeUndefined();
    expect(toasts.current?.message).toBe(
      'The slide on page 7 is missing from the export. Your handwriting is in it.',
    );
    expect(toasts.current?.error).toBe(true);
  });

  const file = () => ({
    choice: 'target',
    target: { kind: 'file', token: 't' },
    name: 'x.pdf',
  });
  const memory = () => ({
    choice: 'target',
    target: { kind: 'memory', name: 'x.pdf' },
    name: 'x.pdf',
  });
  const done = (job: string): ApiEvent => ({
    type: 'export_done',
    job,
    format: 'ink_pdf',
    name: 'x.pdf',
    pages: 2,
    skipped: [],
    size: 10,
  });

  // Design round and code review of 23 December 2026.
  it('says that an export runs already when a second one is started', async () => {
    core.answers['export.choose'] = file;
    core.answers['export.run'] = () => ({ job: 'j6' });
    await exports.start(request);
    core.calls = [];
    expect(await exports.start(request)).toEqual({
      error: 'An export is already running. Wait until it is done.',
    });
    expect(core.calls).toEqual([]);
  });

  it('is not ended by the export of another window, not even before its job has a name', async () => {
    let answer: (value: unknown) => void = () => {};
    core.answers['export.choose'] = file;
    core.answers['export.run'] = () => new Promise((resolve) => (answer = resolve));
    const started = exports.start(request);
    await tick();
    core.emit(done('other'));
    // Its own first page, faster than the answer that names the job.
    core.emit({ type: 'export_progress', job: 'j7', done: 1, total: 2 });
    await tick();
    expect(exports.phase).toMatchObject({ kind: 'running', done: 0 });
    answer({ job: 'j7' });
    await started;
    await tick();
    expect(exports.phase).toMatchObject({ kind: 'running', job: 'j7', done: 1 });
    core.emit(done('other'));
    await tick();
    expect(exports.phase?.kind).toBe('running');
    core.emit(done('j7'));
    await tick();
    expect(exports.phase).toBeUndefined();
    expect(toasts.current?.message).toBe('PDF saved: x.pdf');
  });

  it('says that a file in memory is saved only once the browser has it', async () => {
    let read: (value: unknown) => void = () => {};
    let clicked = 0;
    vi.stubGlobal('document', { createElement: () => ({ click: () => clicked++ }) });
    core.answers['export.choose'] = memory;
    core.answers['export.run'] = () => ({ job: 'j8' });
    core.answers['export.read'] = () => new Promise((resolve) => (read = resolve));
    await exports.start(request);
    core.emit(done('j8'));
    await tick();
    expect(toasts.current).toBeUndefined();
    expect(exports.phase?.kind).toBe('running');
    read(new Uint8Array(10));
    await tick();
    expect(clicked).toBe(1);
    expect(toasts.current?.message).toBe('PDF saved: x.pdf');
    expect(exports.phase).toBeUndefined();
  });

  it('shows the error card when the download fails, and no toast', async () => {
    core.answers['export.choose'] = memory;
    core.answers['export.run'] = () => ({ job: 'j9' });
    core.answers['export.read'] = () => {
      throw new Error('gone');
    };
    await exports.start(request);
    core.emit(done('j9'));
    await tick();
    expect(toasts.current).toBeUndefined();
    expect(exports.phase).toMatchObject({ kind: 'failed', reason: 'other' });
  });

  it('stops the download with Abbrechen', async () => {
    let read: (value: unknown) => void = () => {};
    core.answers['export.choose'] = memory;
    core.answers['export.run'] = () => ({ job: 'j10' });
    core.answers['export.read'] = () => new Promise((resolve) => (read = resolve));
    await exports.start(request);
    core.emit(done('j10'));
    await tick();
    await exports.cancel();
    expect(exports.phase).toBeUndefined();
    read(new Uint8Array(4));
    await tick();
    expect(toasts.current).toBeUndefined();
    expect(core.calls.filter((c) => c.op === 'export.read')).toHaveLength(1);
  });

  describe('with slides', () => {
    const blob = 'ab'.repeat(32);
    const slide = (page: number): SlideWanted => ({ blob, page, width: 1654, height: 930 });
    const wanted = (job: string, pages: number[]): ApiEvent => ({
      type: 'export_slides',
      job,
      slides: pages.map(slide),
    });
    /** What the window sent, in order: the slide's page and its first byte. */
    const sent = () =>
      core.calls
        .filter((c) => c.op === 'export.slide')
        .map((c) => {
          const { page, payload } = c.args as { page: number; payload: Uint8Array };
          return [page, payload[0]];
        });
    /** Draws page n as the byte n and notes what it was asked. */
    let drawn: { page: number; width: number }[];
    let signals: AbortSignal[];
    let closed: number;
    let render: SlideRenderer['render'];
    let ready: () => Promise<void>;

    beforeEach(() => {
      drawn = [];
      signals = [];
      closed = 0;
      ready = () => Promise.resolve();
      render = (_blob, page) => Promise.resolve(new Uint8Array([page]));
      useSlideRenderer(() => ({
        ready: () => ready(),
        render: (blob, page, width, signal, bytes) => {
          drawn.push({ page, width });
          signals.push(signal);
          return render(blob, page, width, signal, bytes);
        },
        close: () => {
          closed += 1;
          return Promise.resolve();
        },
      }));
      core.answers['export.choose'] = file;
      core.answers['export.slide'] = () => null;
      core.answers['export.cancel'] = () => null;
    });

    it('draws what its own job asks for and hands it over, one slide after the other', async () => {
      core.answers['export.run'] = () => ({ job: 's1' });
      await exports.start(request);
      // Another window's export draws its own slides.
      core.emit(wanted('other', [9]));
      core.emit(wanted('s1', [1, 2, 3]));
      await vi.waitFor(() => expect(closed).toBe(1));
      expect(drawn).toEqual([1, 2, 3].map((page) => ({ page, width: 1654 })));
      expect(sent()).toEqual([
        [1, 1],
        [2, 2],
        [3, 3],
      ]);
      expect(core.calls.at(-1)?.args).toMatchObject({ job: 's1', blob, page: 3 });
    });

    it('listens before it starts the job, and draws what was asked before the job had a name', async () => {
      core.answers['export.run'] = () => {
        // The core is faster than its own answer.
        core.emit(wanted('s2', [1]));
        core.emit(wanted('other', [9]));
        return { job: 's2' };
      };
      await exports.start(request);
      await vi.waitFor(() => expect(sent()).toEqual([[1, 1]]));
      expect(drawn.map((d) => d.page)).toEqual([1]);
    });

    it('loads what drawing needs before the core begins to wait, only when a page has a slide', async () => {
      let loaded = (): void => {};
      let asked = 0;
      ready = () => {
        asked += 1;
        return new Promise((resolve) => (loaded = resolve));
      };
      core.answers['export.run'] = () => ({ job: 's3' });
      const started = exports.start({ ...request, slides: true });
      await vi.waitFor(() => expect(asked).toBe(1));
      await tick();
      expect(core.calls.map((c) => c.op)).toEqual(['export.choose']);
      // The pen came down meanwhile (Erneut versuchen, over the page): no call before the lift.
      app.pen.set(true);
      loaded();
      await tick();
      expect(core.calls.map((c) => c.op)).toEqual(['export.choose']);
      app.pen.set(false);
      expect(await started).toBe('started');
      core.emit(done('s3'));
      await tick();

      // Without a slide nothing is loaded; and a failure to load only costs the pictures.
      await exports.start(request);
      expect(asked).toBe(1);
      core.emit(done('s3'));
      await tick();
      ready = () => Promise.reject(new Error('offline'));
      expect(await exports.start({ ...request, slides: true })).toBe('started');
    });

    it('draws nothing and calls nothing while the pen is down', async () => {
      core.answers['export.run'] = () => ({ job: 's4' });
      await exports.start(request);
      app.pen.set(true);
      core.emit(wanted('s4', [1, 2]));
      await tick();
      expect(drawn).toEqual([]);
      expect(sent()).toEqual([]);
      // The pen comes down again while the first slide is drawn: its answer waits.
      render = (_blob, page) => {
        if (page === 1) app.pen.set(true);
        return Promise.resolve(new Uint8Array([page]));
      };
      app.pen.set(false);
      await tick();
      expect(drawn.map((d) => d.page)).toEqual([1]);
      expect(sent()).toEqual([]);
      app.pen.set(false);
      await vi.waitFor(() =>
        expect(sent()).toEqual([
          [1, 1],
          [2, 2],
        ]),
      );
    });

    it('stops drawing with Abbrechen', async () => {
      core.answers['export.run'] = () => ({ job: 's5' });
      render = (_blob, page) =>
        page === 1 ? Promise.resolve(new Uint8Array([1])) : new Promise(() => {});
      await exports.start(request);
      core.emit(wanted('s5', [1, 2, 3]));
      await vi.waitFor(() => expect(drawn).toHaveLength(2));
      await exports.cancel();
      await vi.waitFor(() => expect(closed).toBe(1));
      expect(signals[1]?.aborted).toBe(true);
      expect(sent()).toEqual([[1, 1]]);
      expect(core.calls.at(-1)?.op).toBe('export.cancel');
      expect(drawn).toHaveLength(2);
    });

    it('draws nothing for a job that was cancelled before it had a name', async () => {
      let answer: (value: unknown) => void = () => {};
      core.answers['export.run'] = () => new Promise((resolve) => (answer = resolve));
      const started = exports.start(request);
      await tick();
      core.emit(wanted('s6', [1]));
      await exports.cancel();
      answer({ job: 's6' });
      await started;
      await tick();
      expect(drawn).toEqual([]);
      expect(core.calls.at(-1)?.op).toBe('export.cancel');
    });

    it('stops drawing when the job ends without its slides', async () => {
      core.answers['export.run'] = () => ({ job: 's7' });
      render = () => new Promise(() => {});
      await exports.start(request);
      core.emit(wanted('s7', [1, 2]));
      await vi.waitFor(() => expect(drawn).toHaveLength(1));
      core.emit(done('s7'));
      await vi.waitFor(() => expect(closed).toBe(1));
      expect(signals[0]?.aborted).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('stops drawing when the core no longer waits', async () => {
      core.answers['export.run'] = () => ({ job: 's8' });
      core.answers['export.slide'] = () => {
        throw new BackendError({
          code: 'not_found',
          msg_key: 'error.export_not_found',
          retryable: false,
        });
      };
      await exports.start(request);
      core.emit(wanted('s8', [1, 2]));
      await vi.waitFor(() => expect(closed).toBe(1));
      expect(drawn).toHaveLength(1);
    });

    it('stops drawing when the window closes', async () => {
      core.answers['export.run'] = () => ({ job: 's9' });
      render = () => new Promise(() => {});
      await exports.start(request);
      core.emit(wanted('s9', [1, 2]));
      await vi.waitFor(() => expect(drawn).toHaveLength(1));
      exports.leave();
      await vi.waitFor(() => expect(closed).toBe(1));
      expect(signals[0]?.aborted).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('answers empty for a slide that cannot be drawn, and names its page at the end', async () => {
      core.answers['export.run'] = () => ({ job: 's10' });
      render = (_blob, page) =>
        page === 2 ? Promise.reject(new Error('broken')) : Promise.resolve(new Uint8Array([page]));
      await exports.start(request);
      core.emit(wanted('s10', [1, 2, 3]));
      await vi.waitFor(() =>
        expect(sent()).toEqual([
          [1, 1],
          [2, undefined],
          [3, 3],
        ]),
      );
      core.emit({ ...done('s10'), skipped: [2] } as ApiEvent);
      await tick();
      expect(toasts.current?.message).toBe(
        'The slide on page 2 is missing from the export. Your handwriting is in it.',
      );
    });

    it('has a renderer without anyone setting one', () => {
      expect(byDefault).toBeDefined();
    });
  });
});
