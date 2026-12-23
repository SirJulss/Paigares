// The PDF import of one window (docs/screens/pdf-import.md): a file dropped on the window or
// chosen with "Datei wählen" (`pdf.choose`, ADR-0049) becomes pages of a lecture. The screen in
// front decides where they go (owner's decision of 19 December 2026): in the editor after the
// last page of its lecture, in Kurs a new lecture, in the Bibliothek the student chooses the
// course first. Einstellungen and the trash take no file.
//
// pdf.js reads the file through the core (`pdf.read`, never a path) and reports the page sizes;
// the core copies the file (`pdf.store`) and then writes the pages in one step (`pdf.import`,
// ADR-0041). The progress card, the error card and the course chooser are this controller's
// state; the result is a toast with Öffnen and Rückgängig. While the pen is down nothing here
// changes on screen (P5): every write of the state waits for the lift.
//
// Writing goes on during an import, and every stroke is saved as always (a lost stroke is a
// P0): the copy of the file, however large, runs outside the save queue. Only the short write
// of the pages takes a turn in it (`app.inTurn`), behind the strokes written so far, so the
// core decides with those strokes saved which page is still blank.

import {
  BackendError,
  LIMITS,
  type ApiEvent,
  type DocId,
  type PdfImported,
  type PdfPageSize,
  type SectionId,
} from '@paigares/api';
import { m } from '@paigares/i18n/messages';
import { PdfDocument, PdfOpenError, type PdfSource, type PdfTextLine } from '@paigares/ink';
import { app } from './app.svelte';
import { errorText } from './errors';
import { router } from './router.svelte';
import { toasts } from './toast.svelte';

/** Where the slides of a PDF go. */
export type PdfTarget =
  | {
      kind: 'lecture';
      course: DocId;
      section: SectionId;
      /** "Vorlesung 9": for the drop hint and the result. */
      number: number;
      /**
       * The editor reads its page list again; called with the pen up. The editor that shows the
       * lecture when the import ends is told, which need not be the one it started in.
       */
      imported?: () => void;
      /** Öffnen of the result toast: the editor shows the first new page itself. */
      open?: (page: DocId) => void;
    }
  | { kind: 'course'; course: DocId; imported?: () => void }
  | { kind: 'library' };

/** Why an import did not happen (the error card). */
export type PdfFailure =
  | { kind: 'multiple' }
  | { kind: 'not_pdf' }
  | { kind: 'too_large_size'; size: number; limit: number }
  | { kind: 'too_large_pages'; pages: number; limit: number }
  | { kind: 'unreadable' }
  | { kind: 'encrypted' }
  | { kind: 'save' }
  /** The granted file is gone: the grant expired or the file cannot be read any more. */
  | { kind: 'expired' }
  /** Something else went wrong; nothing was added. */
  | { kind: 'failed' }
  | { kind: 'no_course' }
  /** Another window's import runs (the core imports one PDF at a time). */
  | { kind: 'busy' };

/** A course the chooser offers (Bibliothek drop). */
export interface PdfCourseChoice {
  id: DocId;
  title: string;
}

/** What the window shows of an import. */
export type PdfCard =
  /** The pages are being read: `total` is unknown until pdf.js has opened the file. */
  | { kind: 'reading'; name: string; done: number; total: number | undefined }
  /** The Bibliothek asks for the course. */
  | { kind: 'choosing'; name: string; pages: number; courses: PdfCourseChoice[] }
  | { kind: 'failed'; name: string; failure: PdfFailure; way: PdfWay };

/** The way out an error card offers: the same file again, another one, or none. */
export type PdfWay = 'retry' | 'other' | undefined;

/** Which way out helps after `failure`. */
export function wayOut(failure: PdfFailure): PdfWay {
  switch (failure.kind) {
    case 'save':
    case 'busy':
    case 'failed':
      return 'retry';
    case 'no_course':
      return undefined;
    default:
      return 'other';
  }
}

/** Thrown to end an import that was cancelled. */
class Cancelled extends Error {}

/**
 * `promise`, or the end of the import when Abbrechen comes first: no step of an import waits
 * for an answer that may never come (a read of a file on a drive that went away).
 */
function until<T>(promise: Promise<T>, signal: AbortSignal): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const stop = () => reject(new Cancelled());
    if (signal.aborted) stop();
    else signal.addEventListener('abort', stop, { once: true });
    promise.then(
      (value) => {
        signal.removeEventListener('abort', stop);
        resolve(value);
      },
      (error: unknown) => {
        signal.removeEventListener('abort', stop);
        reject(error instanceof Error ? error : new Error(String(error)));
      },
    );
  });
}

/** Where the pages of one import go. */
interface Place {
  course: DocId;
  section: SectionId;
  newLecture: boolean;
}

/** Whether the screen behind `target` shows what an import into `place` changed. */
function shows(target: PdfTarget, place: Place): target is Exclude<PdfTarget, { kind: 'library' }> {
  if (target.kind === 'library' || target.course !== place.course) return false;
  return target.kind === 'course' || target.section === place.section;
}

/** What a finished reading gave: the sizes and the text of every page. */
interface Read {
  sizes: PdfPageSize[];
  text: PdfTextLine[][];
}

/** The window's PDF import. */
class PdfImports {
  /** The card at the bottom: progress, the chooser or an error. */
  card: PdfCard | undefined = $state();
  /** Files are dragged over the window: the drop hint shows. */
  hover = $state(false);
  #target: PdfTarget | undefined = $state.raw();
  /** An import ended while no screen showed its lecture or course; see {@link target}. */
  #unseen: Place | undefined;
  /** Where focus goes when the card closes (the control the import started from). */
  #returnFocus: HTMLElement | undefined;
  #abort: AbortController | undefined;
  #retry: (() => void) | undefined;
  /** Where the pages of the failed import would have gone: the next chosen file goes there. */
  #failed: PdfTarget | undefined;
  #choose: ((course: DocId | undefined) => void) | undefined;

  /** The drop target of the screen in front; none where a drop is not taken. */
  get target(): PdfTarget | undefined {
    return this.#target;
  }

  /**
   * A screen that comes to the front right after an import ended there is told of it: it may
   * have read its pages a moment before the slides were written, and no event tells a window
   * of its own changes.
   */
  set target(next: PdfTarget | undefined) {
    this.#target = next;
    const unseen = this.#unseen;
    if (next && unseen && shows(next, unseen)) {
      this.#unseen = undefined;
      next.imported?.();
    }
  }

  /** Whether an import runs now (reading, choosing or saving). */
  get running(): boolean {
    return this.#abort !== undefined;
  }

  /** Writes the card with the pen up (P5). */
  async #show(card: PdfCard | undefined): Promise<void> {
    await app.pen.up();
    this.card = card;
  }

  /**
   * Listens to the window's file events: a drop the core granted (`file_dropped`) and files
   * dragged over the window (`file_hover`). Answers the function that stops listening.
   */
  attach(): () => void {
    return app.core.events([{ topic: 'files' }], (event) => this.#onFileEvent(event));
  }

  #onFileEvent(event: ApiEvent): void {
    if (event.type === 'file_hover') {
      void app.pen.up().then(() => {
        this.hover = event.over && this.target !== undefined;
      });
      if (event.dropped > 1) this.droppedSeveral();
      return;
    }
    if (event.type !== 'file_dropped') return;
    const target = this.target;
    // Einstellungen and the trash take no file; the grant is left to expire.
    if (!target) return;
    if (this.running) this.#busy();
    else void this.start(event.token, event.name, target);
  }

  /**
   * A second PDF while one is on its way: nothing starts, and a toast says why (design round of
   * 23 December 2026: the drop and "PDF importieren…" did nothing). The card keeps showing the
   * import that runs.
   */
  #busy(): void {
    toasts.show({ message: m.error_pdf_busy(), detail: m.error_pdf_busy_way() });
  }

  /** A file dragged over the window in a browser (the app's native side reports its own). */
  setHover(over: boolean): void {
    if (app.pen.down) return;
    this.hover = over && this.target !== undefined;
  }

  /**
   * Several files dropped at once in a browser: none is imported, one at a time
   * (`drop.rejected`). The app's native side says so through `file_hover`.
   */
  droppedSeveral(): void {
    if (!this.target) return;
    if (this.running) this.#busy();
    else void this.#fail('', { kind: 'multiple' }, this.target);
  }

  /**
   * "Datei wählen": the system file dialog through the core, then the import into `target`.
   * Cancelling the dialog changes nothing and returns focus to `from`.
   */
  async choose(target: PdfTarget, from?: HTMLElement): Promise<void> {
    if (this.running) {
      this.#busy();
      return;
    }
    this.#returnFocus = from;
    let chosen;
    try {
      chosen = await app.core.call('pdf.choose', {});
    } catch (error) {
      // A second dialog while one is open: that one decides.
      if (error instanceof BackendError && error.msgKey === 'error.dialog_open') return;
      // No file was chosen, so no message about a file: what went wrong with the dialog.
      await app.pen.up();
      toasts.show({ message: errorText(error), error: true });
      return;
    }
    if (chosen.chosen === 'cancelled') {
      from?.focus();
      return;
    }
    // A file dropped while the dialog was open is on its way.
    if (this.running) {
      this.#busy();
      return;
    }
    await this.start(chosen.token, chosen.name, target);
  }

  /** Imports the granted file `token` into `target`. */
  async start(token: string, name: string, target: PdfTarget): Promise<void> {
    if (this.running) return;
    const abort = new AbortController();
    this.#abort = abort;
    this.#retry = undefined;
    const signal = abort.signal;
    let doc: PdfDocument | undefined;
    try {
      await this.#show({ kind: 'reading', name, done: 0, total: undefined });
      const info = await until(app.core.call('pdf.file', { token }), signal);
      // Abbrechen ends pdf.js's work on the file too, also while it waits for a read. While the
      // pen is down no read of the file goes to the core: it waits for the lift.
      const opening = PdfDocument.open(this.#source(token, info.size), {
        signal,
        ready: () => app.pen.up(),
      });
      opening.then(
        (opened) => (signal.aborted ? void opened.close() : undefined),
        () => {},
      );
      doc = await until(opening, signal);
      if (doc.pages > LIMITS.pdfPagesMax) {
        throw new Failure({
          kind: 'too_large_pages',
          pages: doc.pages,
          limit: LIMITS.pdfPagesMax,
        });
      }
      const read = await this.#read(doc, name, signal);
      const place = await this.#place(target, name, read.sizes.length, signal);
      await this.#save(token, place, read, signal);
    } catch (error) {
      // The import is over, whatever follows: the next one may start.
      if (this.#abort === abort) this.#abort = undefined;
      if (!(error instanceof Cancelled) && !signal.aborted) {
        const failure = failureOf(error);
        await this.#fail(name, failure, target);
        if (wayOut(failure) === 'retry') {
          this.#retry = () => void this.start(token, name, target);
        }
      } else {
        await this.#show(undefined);
        this.#returnFocus?.focus();
      }
    } finally {
      if (this.#abort === abort) this.#abort = undefined;
      void doc?.close().catch(() => {});
    }
  }

  /** The file through `pdf.read`, in the ranges pdf.js asks for. */
  #source(token: string, size: number): PdfSource {
    return {
      size,
      read: (offset, len) =>
        app.core.call('pdf.read', { token, offset, len: Math.min(len, LIMITS.blobReadMax) }),
    };
  }

  /** Reads every page's size and text, page by page, with the card following. */
  async #read(doc: PdfDocument, name: string, signal: AbortSignal): Promise<Read> {
    const total = doc.pages;
    const sizes: PdfPageSize[] = [];
    const text: PdfTextLine[][] = [];
    await this.#show({ kind: 'reading', name, done: 0, total });
    for (let page = 1; page <= total; page++) {
      sizes.push(await until(doc.pageSize(page), signal));
      text.push(
        await until(
          doc.text(page).catch(() => []),
          signal,
        ),
      );
      await until(this.#show({ kind: 'reading', name, done: page, total }), signal);
    }
    return { sizes, text };
  }

  /** Where the pages go: the target's lecture, a new lecture, or a course the student picks. */
  async #place(
    target: PdfTarget,
    name: string,
    pages: number,
    signal: AbortSignal,
  ): Promise<Place> {
    if (target.kind === 'lecture') {
      return { course: target.course, section: target.section, newLecture: false };
    }
    if (target.kind === 'course') {
      return { course: target.course, section: app.ids.next() as SectionId, newLecture: true };
    }
    const list = await until(app.core.call('library.list', {}), signal);
    const courses = list.courses.map((c) => ({ id: c.id, title: c.title }));
    if (courses.length === 0) throw new Failure({ kind: 'no_course' });
    const course = await new Promise<DocId | undefined>((resolve) => {
      this.#choose = resolve;
      signal.addEventListener('abort', () => resolve(undefined), { once: true });
      void this.#show({ kind: 'choosing', name, pages, courses });
    });
    this.#choose = undefined;
    if (!course) throw new Cancelled();
    await until(this.#show({ kind: 'reading', name, done: pages, total: pages }), signal);
    return { course, section: app.ids.next() as SectionId, newLecture: true };
  }

  /**
   * The screen in front shows what the import changed: the editor of that lecture, or the
   * course. Asked when the import ends, since the person may have left and come back meanwhile
   * (review of PR 100, finding 6: the editor the import started in was gone, and the one that
   * showed the lecture was never told).
   */
  #changed(place: Place): void {
    const target = this.target;
    if (target && shows(target, place)) target.imported?.();
    else this.#unseen = place;
  }

  /** Öffnen: the editor that shows the lecture scrolls there, any other screen goes there. */
  #open(place: Place, page: DocId): void {
    const target = this.target;
    if (target?.kind === 'lecture' && shows(target, place) && target.open) {
      target.open(page);
      return;
    }
    router.go({ name: 'editor', course: place.course, section: place.section, page });
  }

  /**
   * Stores the file and writes the pages. The copy runs outside the save queue: strokes go to
   * the core while it lasts (review of PR 100, finding 1). The write of the pages is short and
   * takes its turn behind the strokes written so far. Abbrechen before the write adds nothing.
   */
  async #save(token: string, place: Place, read: Read, signal: AbortSignal): Promise<void> {
    await until(app.core.call('pdf.store', { token }), signal);
    let sent = false;
    const turn = app.inTurn(async () => {
      if (signal.aborted) return undefined;
      sent = true;
      const done = await app.core.call('pdf.import', {
        session: app.session,
        course: place.course,
        section: place.section,
        new_lecture: place.newLecture,
        token,
        pages: read.sizes,
      });
      return { done, mark: app.journalMark };
    });
    // The turn may wait long (a save that is tried again): Abbrechen does not wait with it.
    // Once the pages are on their way to the core, their answer decides.
    const stopped = new Promise<void>((resolve) => {
      if (signal.aborted) resolve();
      else signal.addEventListener('abort', () => resolve(), { once: true });
    });
    turn.catch(() => {});
    const written = await Promise.race([turn, stopped.then(() => (sent ? turn : undefined))]);
    if (!written) throw new Cancelled();
    const { done, mark } = written;
    await app.pen.up();
    app.noteUndo(done.undo);
    // Abbrechen came while the pages were written: they go again. A page that was there
    // before, or that got ink meanwhile, stays (`pdf.remove`).
    if (signal.aborted && !done.already) {
      await app.undoStep(mark, () => this.#takeBack(place, done));
      this.card = undefined;
      this.#changed(place);
      return;
    }
    this.card = undefined;
    this.#changed(place);
    if (!done.already) void this.#index(done, read.text);
    this.#announce(place, done, read.text, mark);
  }

  /** The text of every page for the search, once the pages are there. */
  async #index(done: PdfImported, text: PdfTextLine[][]): Promise<void> {
    const pages: PdfTextLine[][] = [];
    let bytes = 0;
    for (const lines of text) {
      const kept: PdfTextLine[] = [];
      for (const line of lines) {
        bytes += new TextEncoder().encode(line.text).length + 16;
        if (bytes > LIMITS.pdfTextMax) break;
        kept.push(line);
      }
      pages.push(kept);
    }
    await app.core
      .call('search.set_pdf_text', { session: app.session, pdf: done.blob, pages })
      .catch(() => {});
  }

  /** The result toast: how many pages went where, Öffnen and Rückgängig. */
  #announce(place: Place, done: PdfImported, text: PdfTextLine[][], mark: number): void {
    void (async () => {
      const lecture = await app.core
        .call('page.list', { course: place.course, section: place.section })
        .catch(() => undefined);
      const number = lecture?.section.number ?? 0;
      const first = done.pages[0];
      const noText = !done.already && text.every((lines) => lines.length === 0);
      toasts.show({
        // The same PDF in the same lecture again adds nothing, and the toast says so.
        message: done.already
          ? m.toast_pdf_already({ number })
          : m.toast_pdf_imported({ count: done.pdf_pages, number }),
        ...(noText ? { detail: m.pdf_no_text() } : {}),
        ...(first
          ? {
              secondary: {
                label: m.action_pdf_open(),
                run: () => this.#open(place, first),
              },
            }
          : {}),
        // Nothing was added: nothing to take back.
        ...(!done.already
          ? {
              action: {
                label: m.action_edit_undo(),
                // Where a newer step came since, the slides are taken out instead of an undo,
                // and the editor reads its pages again itself (its own change sends it no event).
                run: () =>
                  app
                    .undoStep(mark, async () => {
                      await this.#takeBack(place, done);
                      await app.pen.up();
                      this.#changed(place);
                    })
                    .catch((error: unknown) => {
                      toasts.show({ message: errorText(error), error: true });
                    }),
              },
            }
          : {}),
      });
    })();
  }

  /**
   * Takes the import back where an undo cannot (a newer step joined the journal): the slides
   * leave the lecture in one step (`pdf.remove`). The pages the import made go to the trash
   * (E1: reversible), and so does a lecture it made, while they are empty. A page that was
   * there before the import, and every page with ink on it, stays and only loses the slide
   * behind it (review of PR 100, finding 2: the person's own page went to the trash, with
   * the strokes written during the import).
   */
  async #takeBack(place: Place, done: PdfImported): Promise<void> {
    const removed = await app.core.call('pdf.remove', {
      session: app.session,
      course: place.course,
      section: place.section,
      blob: done.blob,
      lecture: place.newLecture,
    });
    app.noteUndo(removed.undo);
  }

  async #fail(name: string, failure: PdfFailure, target: PdfTarget): Promise<void> {
    this.#failed = target;
    await this.#show({ kind: 'failed', name, failure, way: wayOut(failure) });
  }

  /** The chooser's answer (Bibliothek drop): a course, or none to cancel. */
  pick(course: DocId | undefined): void {
    this.#choose?.(course);
  }

  /** Abbrechen: the import stops, and nothing it would have added stays. */
  cancel(): void {
    this.#abort?.abort();
    this.#choose?.(undefined);
  }

  /** Erneut versuchen on the error card. */
  retry(): void {
    const retry = this.#retry;
    this.#retry = undefined;
    this.card = undefined;
    retry?.();
  }

  /**
   * PDF wählen… on the error card (round of 23 December 2026, loop 2: five of the six errors
   * ended at the ✕). The card stays until a file is chosen, so a cancelled dialog loses nothing.
   */
  other(): void {
    if (this.#failed) void this.choose(this.#failed, this.#returnFocus);
  }

  /** Schließen on the error card: focus goes back to where the import started. */
  dismiss(): void {
    this.card = undefined;
    this.#retry = undefined;
    this.#returnFocus?.focus();
  }
}

/** A failure the import names itself. */
class Failure extends Error {
  readonly failure: PdfFailure;
  constructor(failure: PdfFailure) {
    super(failure.kind);
    this.failure = failure;
  }
}

/** The error card for what went wrong. */
export function failureOf(error: unknown): PdfFailure {
  if (error instanceof Failure) return error.failure;
  if (error instanceof PdfOpenError) {
    return error.reason === 'encrypted' ? { kind: 'encrypted' } : { kind: 'unreadable' };
  }
  if (error instanceof BackendError) {
    const number = (key: string) => Number(error.params[key] ?? 0);
    switch (error.msgKey) {
      case 'error.pdf_invalid':
        return { kind: 'not_pdf' };
      case 'error.pdf_too_large':
        return { kind: 'too_large_size', size: number('size'), limit: number('max') };
      case 'error.pdf_pages':
        return { kind: 'too_large_pages', pages: number('pages'), limit: number('max') };
      case 'error.storage_full':
        return { kind: 'save' };
      case 'error.pdf_import_running':
      case 'error.file_busy':
        return { kind: 'busy' };
      // The grant is used up or pushed out, or the file went away since it was dropped: the
      // PDF itself may be fine, and saving it again in a PDF program would not help.
      case 'error.file_token':
      case 'error.pdf_unreadable':
        return { kind: 'expired' };
      // What pdf.js reported did not pass the core's limits: this PDF cannot become pages.
      case 'error.pdf_page_size':
      case 'error.pdf_empty':
        return { kind: 'unreadable' };
      default:
        // Only a full disk is helped by freeing space.
        if (error.code === 'storage_full') return { kind: 'save' };
        return { kind: 'failed' };
    }
  }
  return { kind: 'failed' };
}

export const pdfImports = new PdfImports();
