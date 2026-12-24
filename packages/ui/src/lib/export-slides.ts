// Slide pictures for an export (docs/api/test3.md §3, "Slides in exports"). The core reads no
// PDF (plan, 19.12.2026), so a job that has slides names them in `export_slides`, and the window
// that started it renders each page with pdf.js and hands the picture over with `export.slide`: a
// PNG, or a JPEG for a scan or a photo.
//
// This is the thin layer between the event and the renderer: one slide after the other, each
// only while the pen is up (CLAUDE.md §3), and an empty answer for a slide that cannot be drawn,
// so the core draws its frame at once instead of waiting. Three limits hold here:
// - the bytes of one call and of all slides of one export: a picture above its share goes down in
//   quality first and is drawn narrower then;
// - the time for one slide: the core stops waiting for every slide that is left once none came
//   for 120 s, so a slide that hangs is given up before that and costs only itself. The time the
//   pen is down does not count, as nothing is drawn then.
// The renderer itself (pdf.js, `lib/slides.ts`) is set from outside with `useSlideRenderer`;
// without one every slide is answered empty and the export shows frames.

import {
  BackendError,
  FRAME_PAYLOAD_MAX,
  type Hash,
  type JobId,
  type SlideWanted,
} from '@paigares/api';

/** Draws the slides of one export. */
export interface SlideRenderer {
  /** Loads what drawing needs, before the core begins to wait for the first slide. */
  ready(): Promise<void>;
  /**
   * Page `page` (from 1) of the PDF `blob` as the editor shows it, `width` pixels wide, as the
   * bytes of a PNG or a JPEG; `undefined` when it cannot. `signal` gives the picture up. `bytes`
   * is what the picture should take; when it cannot at this width, it is as small as it gets.
   */
  render(
    blob: Hash,
    page: number,
    width: number,
    signal: AbortSignal,
    bytes: number,
  ): Promise<Uint8Array | undefined>;
  /** The export needs no further slide: frees what is open. */
  close(): Promise<void>;
}

/** What answering needs: the core's `export.slide`, the pen's lift, and who draws. */
export interface SlideAnswerDeps {
  /** `export.slide` with the picture as the payload; empty for a slide that cannot be drawn. */
  answer: (job: JobId, blob: Hash, page: number, picture: Uint8Array) => Promise<void>;
  /** Resolves when the pen is up (at once when it is). */
  penUp: () => Promise<void>;
  /** Who draws; closed after the last slide. Without one every slide becomes its frame. */
  renderer?: SlideRenderer | undefined;
  /** Abbrechen, the end of the job or of the window: no further slide and no further call. */
  signal?: AbortSignal | undefined;
}

/** Room for the call's arguments beside the picture in one frame. */
const ARGS_ROOM = 4096;

/** The largest picture one `export.slide` carries. */
export const SLIDE_PICTURE_MAX = FRAME_PAYLOAD_MAX - ARGS_ROOM;

/**
 * The bytes of all slides of one export together. An A4 page of text has 0.7 to 0.9 MB as PNG, a
 * scanned one 0.75 to 1.2 MB as JPEG, so a scan of 130 pages keeps its 200 dpi.
 */
export const SLIDES_BYTES_MAX = 96 * 1024 * 1024;

/**
 * How long one slide may take with the pen up, in ms: less than the core waits for the next one
 * (120 s). It is counted in steps, each after the pen lifted.
 */
export const SLIDE_TIME_MAX = 30_000;
const TIME_STEP = 1000;

/** How often a slide is drawn when its picture is too large. */
const TRIES = 4;

/**
 * How often drawing one slide may fail, as in the editor (`lib/slides.ts`): a busy core or a
 * worker of pdf.js that went away passes, a page pdf.js cannot draw does not.
 */
const DRAW_TRIES = 3;

/** Whether asking again cannot help: the file itself is at fault (`PdfOpenError`). */
function permanent(error: unknown): boolean {
  return error instanceof Error && 'permanent' in error && error.permanent === true;
}

let make: (() => SlideRenderer) | undefined;

/** Sets who draws the slides of every export from now on. */
export function useSlideRenderer(renderer: (() => SlideRenderer) | undefined): void {
  make = renderer;
}

/** A renderer for one export, if there is one. */
export function slideRenderer(): SlideRenderer | undefined {
  return make?.();
}

/** Calls `stop` after `SLIDE_TIME_MAX` with the pen up. The answer ends the count. */
function countTime(penUp: () => Promise<void>, stop: () => void): () => void {
  let left = SLIDE_TIME_MAX;
  let over = false;
  let timer: ReturnType<typeof setTimeout>;
  const step = () => {
    timer = setTimeout(() => {
      left -= TIME_STEP;
      if (left <= 0) stop();
      else
        void penUp().then(() => {
          if (!over) step();
        });
    }, TIME_STEP);
  };
  step();
  return () => {
    over = true;
    clearTimeout(timer);
  };
}

/**
 * The picture of one slide, or an empty one. It should take at most `share` bytes, and never
 * takes more than `most`: a slide that stays above its share in every try is sent as narrow as
 * it got.
 */
async function picture(
  renderer: SlideRenderer,
  slide: SlideWanted,
  penUp: () => Promise<void>,
  share: number,
  most: number,
  given: AbortSignal | undefined,
): Promise<Uint8Array> {
  const own = new AbortController();
  const stop = () => own.abort();
  const stopped = new Promise<undefined>((resolve) =>
    own.signal.addEventListener('abort', () => resolve(undefined), { once: true }),
  );
  given?.addEventListener('abort', stop, { once: true });
  let end: (() => void) | undefined;
  let best: Uint8Array = new Uint8Array(0);
  let width = slide.width;
  let failures = 0;
  try {
    for (let sizes = 0; sizes < TRIES && width >= 1;) {
      await Promise.race([penUp(), stopped]);
      if (own.signal.aborted) break;
      end ??= countTime(penUp, stop);
      let drawn: Uint8Array | undefined;
      try {
        drawn = await Promise.race([
          renderer.render(slide.blob, slide.page, width, own.signal, share),
          stopped,
        ]);
      } catch (error) {
        // A wider picture that came before still counts when it stays that way.
        if (permanent(error) || ++failures >= DRAW_TRIES) break;
        continue;
      }
      sizes++;
      if (!drawn || drawn.length === 0) break;
      if (drawn.length <= most) best = drawn;
      if (drawn.length <= share) break;
      // The bytes go with the pixels, so the width that fits is known after one try.
      width = Math.floor(width * Math.sqrt(share / drawn.length) * 0.95);
    }
  } finally {
    end?.();
    given?.removeEventListener('abort', stop);
  }
  return best;
}

/**
 * Answers `export_slides` of a job this window started: every slide once, in order. Never fails
 * on a slide; it stops when the core no longer wants the pictures (`not_found`: the job ended,
 * was cancelled, or its wait ran out) and when `signal` says so, and goes on after any other
 * refusal, which costs only that slide its picture.
 */
export async function answerSlides(
  deps: SlideAnswerDeps,
  job: JobId,
  slides: SlideWanted[],
): Promise<void> {
  const { answer, penUp, renderer, signal } = deps;
  let room = SLIDES_BYTES_MAX;
  try {
    for (const [i, slide] of slides.entries()) {
      if (signal?.aborted) return;
      const most = Math.min(SLIDE_PICTURE_MAX, room);
      const share = Math.min(most, room / (slides.length - i));
      const bytes = renderer
        ? await picture(renderer, slide, penUp, share, most, signal)
        : new Uint8Array(0);
      await penUp();
      if (signal?.aborted) return;
      try {
        await answer(job, slide.blob, slide.page, bytes);
        room -= bytes.length;
      } catch (error) {
        if (BackendError.from(error).code === 'not_found') return;
      }
    }
  } finally {
    await renderer?.close().catch(() => {});
  }
}
