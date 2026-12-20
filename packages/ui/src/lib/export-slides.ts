// Slide pictures for an export (docs/api/test3.md §3, "Slides in exports"). The core reads no
// PDF (plan, 19.12.2026), so a job that has slides names them in `export_slides`, and the window
// that started it renders each page with pdf.js and hands the PNG over with `export.slide`.
//
// This is the thin layer between the event and the renderer: one slide after the other, each
// only while the pen is up (CLAUDE.md §3), a PNG too large for one call rendered narrower, and an
// empty answer for a slide that cannot be drawn, so the core draws its frame at once instead of
// waiting. The renderer itself (pdf.js) is set from outside with `useSlideRenderer`; without one
// every slide is answered empty and the export shows frames.

import {
  BackendError,
  FRAME_PAYLOAD_MAX,
  type Hash,
  type JobId,
  type SlideWanted,
} from '@paigares/api';

/**
 * Renders page `page` (from 1) of the PDF `blob` as the editor shows it, `width` pixels wide, as
 * PNG bytes; `undefined` when it cannot.
 */
export type SlideRenderer = (
  blob: Hash,
  page: number,
  width: number,
) => Promise<Uint8Array | undefined>;

/** What answering needs: the core's `export.slide`, and the pen's lift. */
export interface SlideAnswerDeps {
  /** `export.slide` with the picture as the payload; empty for a slide that cannot be drawn. */
  answer: (job: JobId, blob: Hash, page: number, png: Uint8Array) => Promise<void>;
  /** Resolves when the pen is up (at once when it is). */
  penUp: () => Promise<void>;
  /** The renderer; the one set with `useSlideRenderer` when absent. */
  render?: SlideRenderer | undefined;
}

/** Room for the call's arguments beside the picture in one frame. */
const ARGS_ROOM = 4096;

/** The largest PNG one `export.slide` carries. */
export const SLIDE_PNG_MAX = FRAME_PAYLOAD_MAX - ARGS_ROOM;

/** How much narrower each next try is when a PNG is too large, and how many tries there are. */
const NARROWER = 0.7;
const TRIES = 4;

let current: SlideRenderer | undefined;

/** Sets the renderer every export uses from now on (pdf.js, once it is loaded). */
export function useSlideRenderer(render: SlideRenderer | undefined): void {
  current = render;
}

/** The picture of one slide that fits one call, or an empty one. */
async function picture(render: SlideRenderer | undefined, slide: SlideWanted): Promise<Uint8Array> {
  if (!render) return new Uint8Array(0);
  let width = slide.width;
  for (let i = 0; i < TRIES && width >= 1; i++) {
    let png: Uint8Array | undefined;
    try {
      png = await render(slide.blob, slide.page, width);
    } catch {
      return new Uint8Array(0);
    }
    if (!png || png.length === 0) return new Uint8Array(0);
    if (png.length <= SLIDE_PNG_MAX) return png;
    width = Math.floor(width * NARROWER);
  }
  return new Uint8Array(0);
}

/**
 * Answers the slides of `job`, one after the other, each rendered and sent while the pen is up.
 * Stops at the first answer the core refuses as not its job (it ended or was cancelled); a
 * refused picture only costs that slide its picture.
 */
export async function answerSlides(
  deps: SlideAnswerDeps,
  job: JobId,
  slides: readonly SlideWanted[],
): Promise<void> {
  const render = deps.render ?? current;
  for (const slide of slides) {
    await deps.penUp();
    const png = await picture(render, slide);
    await deps.penUp();
    try {
      await deps.answer(job, slide.blob, slide.page, png);
    } catch (error) {
      // The job ended or was cancelled: nothing more to answer.
      if (BackendError.from(error).code === 'not_found') return;
    }
  }
}
