// The PDF import of one window (docs/screens/pdf-import.md): a file dropped on the window or
// chosen with "Datei wählen" (`pdf.choose`, ADR-0049) becomes pages of a lecture. The screen in
// front decides where they go (owner's decision of 19 December 2026): in the editor after the
// last page of its lecture, in Kurs a new lecture, in the Bibliothek the student chooses the
// course first. Einstellungen and the trash take no file.
//
// pdf.js reads the file through the core (`pdf.read`, never a path) and reports the page sizes;
// the core copies the file and writes the pages in one step (ADR-0041). The progress card, the
// error card and the course chooser are this controller's state; the result is a toast with
// Öffnen and Rückgängig. While the pen is down nothing here changes on screen (P5): every write
// of the state waits for the lift.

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
      /** The editor reads its page list again; called with the pen up, on that screen only. */
      imported?: (done: PdfImported) => void;
      /** Öffnen of the result toast: the editor shows the first new page itself. */
      open?: (page: DocId) => void;
    }
  | { kind: 'course'; course: DocId; imported?: (done: PdfImported) => void }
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
  | { kind: 'failed'; name: string; failure: PdfFailure; retry: boolean };

/** Thrown to end an import that was cancelled. */
class Cancelled extends Error {}

/** Where the pages of one import go. */
interface Place {
  course: DocId;
  section: SectionId;
  newLecture: boolean;
  imported?: (done: PdfImported) => void;
  open?: (page: DocId) => void;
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
  /** The drop target of the screen in front; none where a drop is not taken. */
  target: PdfTarget | undefined = $state.raw();
  /** Where focus goes when the card closes (the control the import started from). */
  #returnFocus: HTMLElement | undefined;
  #abort: AbortController | undefined;
  #retry: (() => void) | undefined;
  #choose: ((course: DocId | undefined) => void) | undefined;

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
    else void this.#fail('', { kind: 'multiple' }, false);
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
    let doc: PdfDocument | undefined;
    try {
      await this.#show({ kind: 'reading', name, done: 0, total: undefined });
      const info = await app.core.call('pdf.file', { token });
      doc = await PdfDocument.open(this.#source(token, info.size));
      if (doc.pages > LIMITS.pdfPagesMax) {
        throw new Failure({
          kind: 'too_large_pages',
          pages: doc.pages,
          limit: LIMITS.pdfPagesMax,
        });
      }
      const read = await this.#read(doc, name, abort.signal);
      const place = await this.#place(target, name, read.sizes.length, abort.signal);
      await this.#save(token, place, read);
    } catch (error) {
      if (!(error instanceof Cancelled) && !abort.signal.aborted) {
        const failure = failureOf(error);
        const retry = failure.kind === 'save' || failure.kind === 'busy';
        await this.#fail(name, failure, retry);
        if (retry) this.#retry = () => void this.start(token, name, target);
      } else {
        await this.#show(undefined);
        this.#returnFocus?.focus();
      }
    } finally {
      if (this.#abort === abort) this.#abort = undefined;
      void doc?.close();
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
      if (signal.aborted) throw new Cancelled();
      sizes.push(await doc.pageSize(page));
      text.push(await doc.text(page).catch(() => []));
      if (signal.aborted) throw new Cancelled();
      await this.#show({ kind: 'reading', name, done: page, total });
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
      return {
        course: target.course,
        section: target.section,
        newLecture: false,
        ...(target.imported ? { imported: target.imported } : {}),
        ...(target.open ? { open: target.open } : {}),
      };
    }
    if (target.kind === 'course') {
      return {
        course: target.course,
        section: app.ids.next() as SectionId,
        newLecture: true,
        ...(target.imported ? { imported: target.imported } : {}),
      };
    }
    const list = await app.core.call('library.list', {});
    const courses = list.courses.map((c) => ({ id: c.id, title: c.title }));
    if (courses.length === 0) throw new Failure({ kind: 'no_course' });
    const course = await new Promise<DocId | undefined>((resolve) => {
      this.#choose = resolve;
      signal.addEventListener('abort', () => resolve(undefined), { once: true });
      void this.#show({ kind: 'choosing', name, pages, courses });
    });
    this.#choose = undefined;
    if (!course) throw new Cancelled();
    await this.#show({ kind: 'reading', name, done: pages, total: pages });
    return { course, section: app.ids.next() as SectionId, newLecture: true };
  }

  /** Writes the pages: one step of the journal, in its turn behind the strokes written so far. */
  async #save(token: string, place: Place, read: Read): Promise<void> {
    const { done, mark } = await app.inTurn(async () => {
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
    // Abbrechen came while the pages were written: they go again, and nothing stays.
    const cancelled = this.#abort?.signal.aborted ?? false;
    await app.pen.up();
    app.noteUndo(done.undo);
    if (cancelled && done.created > 0) {
      await app.undoStep(mark, () => this.#takeBack(place, done));
      this.card = undefined;
      place.imported?.(done);
      return;
    }
    this.card = undefined;
    place.imported?.(done);
    void this.#index(done, read.text);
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
      const noText = text.every((lines) => lines.length === 0);
      toasts.show({
        message: m.toast_pdf_imported({ count: done.pdf_pages, number }),
        ...(noText ? { detail: m.pdf_no_text() } : {}),
        ...(first
          ? {
              secondary: {
                label: m.action_pdf_open(),
                run: () =>
                  place.open
                    ? place.open(first)
                    : router.go({
                        name: 'editor',
                        course: place.course,
                        section: place.section,
                        page: first,
                      }),
              },
            }
          : {}),
        // The same PDF in the same lecture again adds nothing: nothing to take back.
        ...(done.created > 0
          ? {
              action: {
                label: m.action_edit_undo(),
                // Where a newer step came since, the pages go to the trash instead of an undo,
                // and the editor reads its pages again itself (its own change sends it no event).
                run: () =>
                  app
                    .undoStep(mark, async () => {
                      await this.#takeBack(place, done);
                      place.imported?.(done);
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
   * Takes the import back where an undo cannot (a newer step joined the journal): the new
   * lecture, or the new pages, go to the trash (E1: reversible).
   */
  async #takeBack(place: Place, done: PdfImported): Promise<void> {
    if (place.newLecture) {
      const trashed = await app.core.call('section.trash', {
        session: app.session,
        course: place.course,
        section: place.section,
      });
      app.noteUndo(trashed.undo);
      return;
    }
    // Every page that shows the slides: also a blank first page the first slide went onto.
    for (const page of done.pages) {
      const trashed = await app.core.call('page.trash', { session: app.session, page });
      app.noteUndo(trashed.undo);
    }
  }

  async #fail(name: string, failure: PdfFailure, retry: boolean): Promise<void> {
    await this.#show({ kind: 'failed', name, failure, retry });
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
        return { kind: 'busy' };
      default:
        if (error.code === 'storage_full' || error.code === 'internal') return { kind: 'save' };
        return { kind: 'unreadable' };
    }
  }
  return { kind: 'unreadable' };
}

export const pdfImports = new PdfImports();
