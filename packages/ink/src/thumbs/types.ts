// The thumbnail painter: page previews for the Kurs screen (docs/screens/course.md). Types and
// their contract only; the implementation follows in this directory.
//
// Why here: the Kurs screen mounts no InkEngine (no input, live layer or tiles), but its previews
// must look exactly like the editor's pages. So the painter runs the editor's renderer
// (render/worker.ts with RenderCore, the same WASM core, theme, paper and outline code) headless:
// one page box at y = 0, its strokes, one `paint` job with `page` set, then `drop`, through the
// protocol in render/protocol.ts. Core thumbnails (architecture.md, "Thumbnails": tiny-skia,
// `pg://`) replace it only when a measurement asks for them (plan, "Entscheidungen beim Bau",
// 13 December 2026); the screen then keeps this interface and only the factory changes.
//
// Data, from the Test 1 contract (docs/api/test1.md), no new core query:
//   1. `course.get` gives the lectures with `pages`, `first_page` and `created_at`; the screen
//      paints titles and pending sheets from it.
//   2. `page.list {course, section}` per lecture near the viewport (newest first) gives each
//      page's `rev`, `strokes` and `ink_bottom`: the cache key and the blank test.
//   3. `ink.page {page}` per visible page, only on a cache miss and only when `strokes > 0`; its
//      answer is the ink batch the painter takes as it is.
//   Events: `ink_changed` for a visible page marks it stale (see `invalidate`); the repaint waits
//   until that writing session ends, so a preview never shows live strokes.

import type { DocId, PageRect, Paper } from '@paigares/api';
import type { InkTheme } from '../render/theme';
import type { BackdropSource } from '../types';

/** The paper tone a thumbnail is painted for: it decides the paper colour and the highlighter mode. */
export type PaperTone = InkTheme['tone'];

/** The page to paint, from `page.list` (`PageSummary`) and the course's paper. */
export interface ThumbPage {
  /** The page id; first part of the cache key. */
  id: DocId;
  /** `PageSummary.rev`. A newer rev misses the cache; an older one is never painted over a newer. */
  rev: number;
  /** `PageSummary.strokes`. With 0 the painter paints paper only and never calls the ink source. */
  strokes: number;
  /**
   * The course's paper. The pattern is part of the cache key. With `format: 'endless'` the
   * thumbnail shows the top of the page in A4 proportions; `inkBottom` is not needed for that.
   * Its pattern starts at the top of the sheet, as on the first page of a strip; on a later page
   * the editor continues the strip's pattern, which can sit up to one grid step differently.
   */
  paper: Paper;
  /**
   * The picture under the page's ink (`PageSummary.background`, a PDF slide): `key` names it
   * for the painter's `pictures`, `rect` is where it lies on the page. Such a page is light
   * paper with the light inks in every theme, as in the editor. The key is part of the cache
   * key.
   */
  background?: { key: string; rect: PageRect };
}

/**
 * Where the ink comes from: the ink batch of `ink.page` (docs/api/test1.md §3), or a loader
 * that fetches it. The painter calls a loader only on a cache miss of a page with strokes, so a
 * cached thumbnail costs no IPC call.
 */
export type ThumbInk = Uint8Array | (() => Promise<Uint8Array>);

/**
 * The width a thumbnail is painted at, in device px: the sheet's CSS width times
 * `devicePixelRatio`, rounded up to the next bucket. Buckets keep the cache small across close
 * widths (a resize by a few px hits the same entry); the screen scales the bitmap down to the
 * sheet. Buckets: 160, 240, 320, 400, 480, 640; wider requests are painted at 640.
 */
export type WidthBucket = 160 | 240 | 320 | 400 | 480 | 640;

/**
 * One cache entry's key. Two paints with equal keys return the same bitmap. The cache keeps one
 * bitmap per key without `rev`, the newest rev painted (cache.ts).
 */
export interface ThumbKey {
  page: DocId;
  /**
   * The rev of the ink that was painted: the rev in the header of the ink batch, which is the
   * page's change counter like `PageSummary.rev`; `ThumbPage.rev` for a page without strokes.
   */
  rev: number;
  width: WidthBucket;
  tone: PaperTone;
  pattern: Paper['pattern'];
  /** A4 and endless paper draw different edges and start ruled lines differently (paper.ts). */
  format: Paper['format'];
  /** The key of the picture under the ink, for a page that has one. */
  background?: string;
}

/** Options for {@link CreateThumbnailPainter}. */
export interface ThumbnailPainterOptions {
  /**
   * The ink theme per paper tone, as the editor resolves it (`themeFromCss` on the page
   * container, or themes.json). Both tones, because a course's paper tone may differ from the
   * app's (plan, "Papierton pro Kurs").
   */
  themes: Record<PaperTone, InkTheme>;
  /** The compiled WASM core, shared with the editor (`wasmBytes()`); compiled once per worker. */
  wasm: Uint8Array<ArrayBuffer>;
  /**
   * Draws the picture of a page with a `background` (a PDF slide through pdf.js), as wide as
   * the thumbnail shows it. The painter asks for one picture at a time, for the page it paints,
   * and closes it when the page is painted: it never holds more than one. Without this, and
   * when a picture can never be drawn (an error with `permanent`), such a page is painted as
   * light paper with its ink. Any other failure fails the paint, so the sheet stays pending
   * and the next visit asks again.
   */
  pictures?: BackdropSource;
  /**
   * The light paper and inks of pages with a picture, where the theme of the tone asked for is
   * dark. Default: the house light set of themes.json.
   */
  lightTheme?: InkTheme;
  /**
   * Starts the renderer. Default: a worker from render/worker.ts, the editor's renderer module;
   * where workers cannot draw (no OffscreenCanvas) the main-thread renderer of render/renderer.ts
   * in idle slices, whose canvas the painter turns into an ImageBitmap. Tests pass a fake.
   */
  renderer?: () => Worker;
  /**
   * Cache limits; evicted bitmaps are closed. Defaults: 64 entries and 32 MiB (row 8). The
   * bitmap painted last always stays, also when it alone is over the byte limit.
   */
  cache?: { entries?: number; bytes?: number };
  /**
   * Holds every paint until `release()` (state `course-thumbs-pending` in screenshots and
   * tests). Never set in production.
   */
  hold?: boolean;
}

/** What one paint call may add. */
export interface PaintOptions {
  /**
   * Aborts a waiting job: the promise rejects with an `AbortError` and the worker skips the job.
   * The screen aborts every waiting job when it navigates (row 7). The one job the renderer
   * already has cannot stop: it is finished off the main thread and cached, and only its
   * promise rejects.
   */
  signal?: AbortSignal;
  /**
   * Lower runs first; the screen passes the item's index, so the newest lecture paints first.
   * Default 0. Jobs of equal priority run in the order they were asked for.
   */
  priority?: number;
}

/** Counters for tests and the budget runs (docs/screens/course.md, "Performance"). */
export interface ThumbStats {
  /** Paints the renderer finished since creation, those thrown away as stale included. */
  painted: number;
  /** Calls of `paint` and `peek` answered from the cache. */
  hits: number;
  /** Jobs waiting or being painted now; 0 means the painter has nothing to do. */
  queued: number;
  /** Bitmaps in the cache and their size in bytes (width × height × 4). */
  entries: number;
  bytes: number;
}

/**
 * Paints page previews with the editor's renderer and keeps them in an LRU cache keyed by
 * {@link ThumbKey}. One painter lives in a module of the UI for the app's lifetime, so going
 * back from the editor shows cached previews at once.
 *
 * Idle rule: the painter starts no timer, interval or animation frame. Its worker sleeps when the
 * queue is empty and is started lazily on the first miss. While the pen is down the Kurs screen
 * is not mounted, so the painter is never called then.
 */
export interface ThumbnailPainter {
  /**
   * The thumbnail of `page` painted for `width` CSS px × `dpr` on paper of `tone`. Resolves from
   * the cache without calling `ink` when the key is cached; else queues one job (a newer call for
   * the same page and bucket replaces a waiting one, whose promise then resolves with the newer
   * result) and calls `ink` once. The bitmap belongs to the cache: callers draw it (for example
   * with `drawImage`) and never close or transfer it.
   *
   * Rejects with `AbortError` when aborted, and with an Error when the ink batch is invalid or
   * the renderer failed; the screen then keeps the pending sheet (`thumb.failed`).
   */
  paint(
    page: ThumbPage,
    ink: ThumbInk,
    width: number,
    tone: PaperTone,
    options?: PaintOptions & { dpr?: number },
  ): Promise<ImageBitmap>;

  /**
   * The cached bitmap for these arguments, or undefined; synchronous, so the screen can put a
   * cached preview into its first paint (a cached thumbnail within 100 ms).
   */
  peek(page: ThumbPage, width: number, tone: PaperTone, dpr?: number): ImageBitmap | undefined;

  /**
   * Forgets every cached bitmap of `page` older than `rev` (all of them without `rev`) and aborts
   * its waiting jobs. Called when the screen learns a newer `rev` and repaints; on an
   * `ink_changed` from another session the screen only notes the page as stale and calls this
   * when that session ends, so the old preview stays on screen until then.
   */
  invalidate(page: DocId, rev?: number): void;

  /**
   * New colours (a theme or appearance change): clears the cache, since every bitmap was painted
   * with the old ones. Waiting jobs are painted with the new theme.
   */
  setThemes(themes: Record<PaperTone, InkTheme>): void;

  /** Releases held paints (see `ThumbnailPainterOptions.hold`). */
  release(): void;

  /** Counters for tests and budget runs. */
  stats(): ThumbStats;

  /** Aborts waiting jobs, closes every cached bitmap and terminates the worker. */
  dispose(): void;
}

/** The factory the implementation exports as `createThumbnailPainter`. */
export type CreateThumbnailPainter = (options: ThumbnailPainterOptions) => ThumbnailPainter;
