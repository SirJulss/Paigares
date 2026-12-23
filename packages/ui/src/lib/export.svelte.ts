// The export of a lecture (docs/screens/export.md; docs/api/test3.md §3): where the file goes
// (`export.choose`, the system save dialog in the app, before anything runs), the job itself
// (`export.run`, off the core's queue), the slides the job asks this window to draw
// (`export_slides`), its progress card, and how it ends: a toast, the browser's download for a
// file in memory, or an error card with one way out.
//
// The job outlives the slide-over (it closes once the file is chosen) and the editor, so it
// lives here, for the window. The card never repaints while the pen is down: progress that
// arrives then is shown at the lift, in one write (CLAUDE.md §3).

import type {
  ApiEvent,
  DocId,
  ExportFailure,
  ExportFormat,
  ExportTarget,
  JobId,
  SectionId,
} from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import { app } from './app.svelte';
import { errorText } from './errors';
import { answerSlides, slideRenderer, useSlideRenderer, type SlideRenderer } from './export-slides';
import { exportSlides } from './slides';
import { toasts } from './toast.svelte';

/** What the surface asks to export. */
export interface ExportRequest {
  course: DocId;
  section: SectionId;
  /** The pages, in the section's order. */
  pages: DocId[];
  /** Their numbers in the section, for the file name of a single PNG. */
  numbers: number[];
  format: ExportFormat;
  /** "Theoretische Informatik, Vorlesung 8": the stem of every file name. */
  stem: string;
  /** "Vorlesung 8": the card's title. */
  section_name: string;
  /** Whether a chosen page lies on a slide: pdf.js is loaded before the core waits for it. */
  slides?: boolean;
}

/** What the progress card shows. */
export type ExportPhase =
  | {
      kind: 'running';
      request: ExportRequest;
      job: JobId | undefined;
      done: number;
      total: number;
    }
  | { kind: 'failed'; request: ExportRequest; reason: Exclude<ExportFailure, 'cancelled'> };

/** The events of the topic `exports`. */
type ExportEvent = Extract<
  ApiEvent,
  { type: 'export_progress' | 'export_slides' | 'export_done' | 'export_failed' }
>;

/** How an export started. */
export type ExportStart = 'cancelled' | 'started' | { error: string };

/** The longest piece `export.read` answers (`BLOB_READ_MAX`). */
const READ_MAX = 4 * 1024 * 1024;

/** The file name without extension for a format; the core appends the extension. */
export function fileStem(request: Pick<ExportRequest, 'format' | 'stem' | 'numbers'>): string {
  const { format, stem, numbers } = request;
  if (format === 'ink_pdf') return m.export_file_ink({ stem });
  if (format === 'tex_zip') return m.export_file_latex({ stem });
  if (format === 'png') {
    return numbers.length === 1
      ? m.export_file_page({ stem, number: numbers[0] ?? 1 })
      : m.export_file_pages({ stem });
  }
  return stem;
}

/** The toast after a file was written. */
export function savedText(format: ExportFormat, name: string, pages: number): string {
  if (format === 'png') return m.toast_export_png({ count: pages, name });
  if (format === 'tex_zip') return m.toast_export_latex({ name });
  return m.toast_export_pdf({ name });
}

class Exports {
  /** The job and its card, or its error card; undefined when nothing shows. */
  phase: ExportPhase | undefined = $state.raw();
  /** Progress that arrived while the pen was down, shown at the lift. */
  #pending: { done: number; total: number } | undefined;
  #stop: (() => void) | undefined;
  /** Abbrechen came before `export.run` named the job: it stops once the job is known. */
  #cancelWanted = false;
  /** What the topic said before `export.run` named the job: it may be another window's export. */
  #early: ExportEvent[] = [];
  /** The core is done and the browser is getting the file: Abbrechen ends that. */
  #downloading = false;
  /** Ends the drawing of slides for the running job. */
  #drawing: AbortController | undefined;

  /**
   * Asks where the file goes and starts the export. Answers `cancelled` when the person closed
   * the save dialog (nothing was written), `started` once the job runs, or the error to show.
   */
  async start(request: ExportRequest): Promise<ExportStart> {
    if (this.phase?.kind === 'running') return { error: m.error_export_running() };
    let chosen;
    try {
      chosen = await app.core.call('export.choose', {
        format: request.format,
        pages: request.pages.length,
        name: fileStem(request),
      });
    } catch (error) {
      return { error: errorText(error) };
    }
    if (chosen.choice === 'cancelled') return 'cancelled';
    return this.#run(request, chosen.target, chosen.name);
  }

  async #run(request: ExportRequest, target: ExportTarget, name: string): Promise<ExportStart> {
    const renderer = slideRenderer();
    const hear = this.#listen(request, name, target.kind === 'memory', renderer);
    this.#cancelWanted = false;
    this.phase = {
      kind: 'running',
      request,
      job: undefined,
      done: 0,
      total: request.pages.length,
    };
    try {
      // The core waits 10 s for a slide: pdf.js, which loads with the first PDF, comes before.
      // Without it the slides are frames.
      if (request.slides) {
        await renderer?.ready().catch(() => {});
        await app.pen.up();
      }
      const { job } = await app.core.call('export.run', {
        course: request.course,
        section: request.section,
        pages: request.pages,
        format: request.format,
        target,
      });
      const phase = this.phase;
      if (phase?.kind === 'running' && phase.request === request && phase.job === undefined) {
        this.phase = { ...phase, job };
        for (const event of this.#early.splice(0)) hear(event);
      }
      if (this.#cancelWanted) {
        this.#cancelWanted = false;
        await app.core.call('export.cancel', { job }).catch(() => {});
      }
      return 'started';
    } catch (error) {
      this.#end();
      this.phase = undefined;
      return { error: errorText(error) };
    }
  }

  /** Abbrechen: stops the job; the core removes the half-written file. No toast. */
  async cancel(): Promise<void> {
    const phase = this.phase;
    if (phase?.kind !== 'running') return;
    if (phase.job === undefined) {
      // The core has not named the job yet: it is stopped as soon as it has.
      this.#cancelWanted = true;
      return;
    }
    if (this.#downloading) {
      this.phase = undefined;
      return;
    }
    this.#drawing?.abort();
    await app.core.call('export.cancel', { job: phase.job }).catch(() => {});
  }

  /** The window closes or loads anew: no further slide is begun (the core ends the job). */
  leave(): void {
    this.#drawing?.abort();
  }

  /** Erneut versuchen after a failed write: the save dialog again, then the same export. */
  retry(): Promise<ExportStart> {
    return this.#again((request) => request);
  }

  /** Als Handschrift-PDF exportieren after the typesetting failed. */
  inkInstead(): Promise<ExportStart> {
    return this.#again((request) => ({ ...request, format: 'ink_pdf' }));
  }

  /**
   * Starts the export of the error card again. When it does not start (the dialog was closed,
   * or the core refused), the card stays, and a refusal is said in a toast (review of #63: the
   * card went and nothing was said).
   */
  async #again(next: (request: ExportRequest) => ExportRequest): Promise<ExportStart> {
    const phase = this.phase;
    if (phase?.kind !== 'failed') return 'cancelled';
    this.phase = undefined;
    const started = await this.start(next(phase.request));
    if (started === 'started') return started;
    if (this.phase === undefined) this.phase = phase;
    if (started !== 'cancelled') toasts.show({ message: started.error, error: true });
    return started;
  }

  /** Schließen on the error card. */
  dismiss(): void {
    if (this.phase?.kind === 'failed') this.phase = undefined;
  }

  /**
   * Follows the job of `request`. The topic carries the exports of every window, so nothing is
   * taken for this one until the core has named its job; what came before is heard then (code
   * review of 23 December 2026: another window's export ended this card). Answers the function
   * that hears one event.
   */
  #listen(
    request: ExportRequest,
    name: string,
    inMemory: boolean,
    renderer: SlideRenderer | undefined,
  ): (event: ExportEvent) => void {
    this.#end();
    const hear = (event: ExportEvent) => {
      if (this.#runs(request)?.job !== event.job) return;
      if (event.type === 'export_slides') void this.#draw(event, renderer);
      else void this.#hear(event, request, name, inMemory);
    };
    this.#stop = app.core.events([{ topic: 'exports' }], (event) => {
      if (
        event.type !== 'export_progress' &&
        event.type !== 'export_slides' &&
        event.type !== 'export_done' &&
        event.type !== 'export_failed'
      ) {
        return;
      }
      const phase = this.#runs(request);
      if (phase && phase.job === undefined) this.#early.push(event);
      else hear(event);
    });
    return hear;
  }

  #end(): void {
    this.#stop?.();
    this.#stop = undefined;
    this.#drawing?.abort();
    this.#drawing = undefined;
    this.#pending = undefined;
    this.#early = [];
  }

  /** The card's phase while the export of `request` runs. */
  #runs(request: ExportRequest): (ExportPhase & { kind: 'running' }) | undefined {
    const phase = this.phase;
    return phase?.kind === 'running' && phase.request === request ? phase : undefined;
  }

  /** Draws the slides the job asked for and hands them over (docs/api/test3.md §3). */
  async #draw(
    event: Extract<ExportEvent, { type: 'export_slides' }>,
    renderer: SlideRenderer | undefined,
  ): Promise<void> {
    // Abbrechen came before the job had a name: it is stopped in a moment.
    if (this.#cancelWanted) return;
    const drawing = new AbortController();
    this.#drawing = drawing;
    await answerSlides(
      {
        answer: async (job, blob, page, payload) => {
          await app.core.call('export.slide', { job, blob, page, payload });
        },
        penUp: () => app.pen.up(),
        renderer,
        signal: drawing.signal,
      },
      event.job,
      event.slides,
    );
  }

  async #hear(
    event: Exclude<ExportEvent, { type: 'export_slides' }>,
    request: ExportRequest,
    name: string,
    inMemory: boolean,
  ): Promise<void> {
    if (event.type === 'export_progress') {
      const waiting = this.#pending !== undefined;
      this.#pending = { done: event.done, total: event.total };
      // One write per lift, whatever arrived under the pen.
      if (waiting) return;
      await app.pen.up();
      const progress = this.#pending;
      this.#pending = undefined;
      const phase = this.#runs(request);
      if (progress && phase) this.phase = { ...phase, ...progress };
      return;
    }
    this.#end();
    if (event.type === 'export_failed') {
      await app.pen.up();
      this.phase =
        event.reason === 'cancelled'
          ? undefined
          : { kind: 'failed', request, reason: event.reason };
      return;
    }
    const file = event.name || name;
    if (inMemory) {
      // No save dialog (the web UI): the file is saved once the browser has it, not before
      // (code review of 23 December 2026: "PDF gespeichert" also stood over a failed download).
      this.#downloading = true;
      const got = await download(
        event.job,
        file,
        event.size,
        () => this.#runs(request) !== undefined,
      )
        .catch(() => 'failed' as const)
        .finally(() => (this.#downloading = false));
      if (got === 'stopped') return;
      if (got === 'failed') {
        await app.pen.up();
        if (this.#runs(request)) this.phase = { kind: 'failed', request, reason: 'other' };
        return;
      }
    }
    await app.pen.up();
    this.phase = undefined;
    if (event.skipped.length > 0) {
      toasts.show({
        message: m.error_export_page({
          count: event.skipped.length,
          pages: event.skipped.join(', '),
        }),
        error: true,
      });
    } else {
      toasts.show({ message: savedText(event.format, file, event.pages) });
    }
  }
}

/**
 * Hands a file the core kept in memory to the browser's download (the web UI and the mock):
 * read in pieces of at most 4 MiB, then one link with the file's name. It stops between two
 * pieces once `wanted` says no (Abbrechen).
 */
async function download(
  job: JobId,
  name: string,
  size: number,
  wanted: () => boolean,
): Promise<'saved' | 'stopped'> {
  const parts: Uint8Array<ArrayBuffer>[] = [];
  let offset = 0;
  while (offset < size) {
    // Never a call while the pen is down (CLAUDE.md §3), also between two pieces.
    await app.pen.up();
    if (!wanted()) return 'stopped';
    const bytes = await app.core.call('export.read', { job, offset, len: READ_MAX });
    // Fewer bytes than the core announced: half a file is not a saved one.
    if (bytes.length === 0) throw new Error('export.read ended early');
    parts.push(new Uint8Array(bytes));
    offset += bytes.length;
  }
  await app.pen.up();
  if (!wanted()) return 'stopped';
  const url = URL.createObjectURL(new Blob(parts));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  // The click has handed the file over; the URL goes in the next task, once.
  setTimeout(() => URL.revokeObjectURL(url), 0);
  return 'saved';
}

useSlideRenderer(() => exportSlides());

export const exports = new Exports();

if (typeof addEventListener === 'function') addEventListener('pagehide', () => exports.leave());
