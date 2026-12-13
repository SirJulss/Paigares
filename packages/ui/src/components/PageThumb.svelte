<!--
  One sheet of the Kurs screen (docs/screens/course.md): a page preview on paper, with up to two
  stack edges behind it. States: loading (surface, no paper), pending (plain paper, no pattern),
  ready (the painter's bitmap: paper pattern and ink as the editor paints them). The bitmap
  belongs to the painter's cache; the sheet copies it with one drawImage and never closes it.

  The module part holds what lives as long as the app: the one thumbnail painter (so going back
  from the editor finds its previews cached) and one IntersectionObserver for every sheet and
  tile near the viewport. Nothing here runs a timer or an animation frame.
-->
<script lang="ts" module>
  import type { DocId, Paper } from '@paigares/api';
  import type { InkTheme } from '@paigares/ink';

  /** The paper tone a preview is painted for. */
  export type PaperTone = InkTheme['tone'];

  /** A page to preview: `PageSummary` and the course's paper (ink/src/thumbs/types.ts). */
  export interface ThumbPage {
    id: DocId;
    rev: number;
    strokes: number;
    paper: Paper;
  }

  /**
   * What the screen needs of the thumbnail painter (packages/ink/src/thumbs/types.ts,
   * `ThumbnailPainter`).
   */
  export interface Painter {
    paint(
      page: ThumbPage,
      ink: () => Promise<Uint8Array>,
      width: number,
      tone: PaperTone,
      options?: { signal?: AbortSignal; priority?: number; dpr?: number },
    ): Promise<ImageBitmap>;
    peek(page: ThumbPage, width: number, tone: PaperTone, dpr?: number): ImageBitmap | undefined;
    invalidate(page: DocId, rev?: number): void;
    setThemes(themes: Record<PaperTone, InkTheme>): void;
    release(): void;
  }

  let painter: Promise<Painter> | undefined;
  let painterThemes: string | undefined;

  /**
   * The app's one painter. `key` names the theme the colours come from: a different key repaints
   * every preview (a theme change clears the cache), the same key keeps the cache.
   */
  export function thumbPainter(themes: () => Record<PaperTone, InkTheme>, key: string) {
    if (!painter) {
      painterThemes = key;
      const hold = new URLSearchParams(location.search).get('thumbs') === 'hold';
      painter = createPainter(themes(), hold);
    } else if (painterThemes !== key) {
      painterThemes = key;
      const next = themes();
      void painter.then((p) => p.setThemes(next));
    }
    return painter;
  }

  async function createPainter(
    themes: Record<PaperTone, InkTheme>,
    hold: boolean,
  ): Promise<Painter> {
    return stubPainter(themes, hold);
  }

  /**
   * Stand-in until the painter of packages/ink/src/thumbs lands: paper and its pattern only.
   * Same contract: cache by page, rev, width bucket, tone and paper; `hold` until `release()`.
   */
  function stubPainter(start: Record<PaperTone, InkTheme>, hold: boolean): Painter {
    let themes = start;
    let held: (() => void)[] | undefined = hold ? [] : undefined;
    const cache = new Map<string, ImageBitmap>();
    const bucket = (px: number) => [160, 240, 320, 400, 480, 640].find((b) => px <= b) ?? 640;
    const keyOf = (page: ThumbPage, width: number, tone: PaperTone, dpr = 1) =>
      `${page.id}|${page.rev}|${bucket(width * dpr)}|${tone}|${page.paper.pattern}|${page.paper.format}`;
    return {
      async paint(page, _ink, width, tone, options = {}) {
        const key = keyOf(page, width, tone, options.dpr);
        const hit = cache.get(key);
        if (hit) return hit;
        if (held) await new Promise<void>((resolve) => held?.push(resolve));
        if (options.signal?.aborted) throw new DOMException('aborted', 'AbortError');
        const theme = themes[tone];
        const w = bucket(width * (options.dpr ?? 1));
        const h = Math.round((w * 297) / 210);
        const canvas = new OffscreenCanvas(w, h);
        const ctx = canvas.getContext('2d');
        if (!ctx) throw new Error('no 2d context');
        ctx.fillStyle = theme.paper;
        ctx.fillRect(0, 0, w, h);
        const mm = w / 210;
        ctx.strokeStyle = theme.ruleMinor;
        ctx.fillStyle = theme.ruleDot;
        ctx.lineWidth = Math.max(1, 0.12 * mm);
        const pattern = page.paper.pattern;
        ctx.beginPath();
        if (pattern === 'grid') {
          for (let x = 5; x < 210; x += 5) ctx.rect(Math.round(x * mm), 0, 0, h);
          for (let y = 5; y < 297; y += 5) ctx.rect(0, Math.round(y * mm), w, 0);
        } else if (pattern === 'lined') {
          for (let y = 16; y < 297; y += 8) ctx.rect(0, Math.round(y * mm), w, 0);
        }
        ctx.stroke();
        if (pattern === 'dotted') {
          for (let x = 5; x < 210; x += 5)
            for (let y = 5; y < 297; y += 5) ctx.fillRect(x * mm, y * mm, 1, 1);
        }
        const bitmap = canvas.transferToImageBitmap();
        cache.set(key, bitmap);
        return bitmap;
      },
      peek: (page, width, tone, dpr) => cache.get(keyOf(page, width, tone, dpr)),
      invalidate(page) {
        for (const [key, bitmap] of cache) {
          if (key.startsWith(`${page}|`)) {
            bitmap.close();
            cache.delete(key);
          }
        }
      },
      setThemes(next) {
        themes = next;
        for (const bitmap of cache.values()) bitmap.close();
        cache.clear();
      },
      release() {
        const waiting = held ?? [];
        held = undefined;
        waiting.forEach((go) => go());
      },
    };
  }

  const watchers = new Map<Element, (near: boolean) => void>();
  let observer: IntersectionObserver | undefined;

  /**
   * Calls `change` when `node` comes within 200 px of the viewport and when it leaves (spec:
   * "How the screen gets its data"); returns the function that stops watching.
   */
  export function nearby(node: Element, change: (near: boolean) => void): () => void {
    observer ??= new IntersectionObserver(
      (entries) => {
        for (const entry of entries) watchers.get(entry.target)?.(entry.isIntersecting);
      },
      { rootMargin: '200px' },
    );
    watchers.set(node, change);
    observer.observe(node);
    return () => {
      observer?.unobserve(node);
      watchers.delete(node);
    };
  }
</script>

<script lang="ts">
  import { untrack } from 'svelte';

  interface Props {
    /** The page; undefined while its summary is not loaded (the sheet stays pending). */
    page?: ThumbPage | undefined;
    /** Fetches the page's ink batch; called by the painter on a cache miss only. */
    ink?: () => Promise<Uint8Array>;
    painter?: Painter | undefined;
    tone?: PaperTone;
    /** Changes when the theme's colours change, so the sheet asks for its preview again. */
    theme?: string;
    /** Lower paints first. */
    priority?: number;
    /** Aborts the waiting paint when the screen goes. */
    signal?: AbortSignal | undefined;
    /** Stack edges behind the sheet: 0, 1 or 2. */
    edges?: number;
    /** The course is loading: surface, no paper, no preview. */
    loading?: boolean;
  }

  let {
    page,
    ink = () => Promise.reject(new Error('no ink source')),
    painter,
    tone = 'light',
    theme = '',
    priority = 0,
    signal,
    edges = 0,
    loading = false,
  }: Props = $props();

  let sheet: HTMLSpanElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let near = $state(false);
  let ready = $state(false);

  $effect(() => {
    if (!sheet || loading) return;
    const node = sheet;
    const resize = new ResizeObserver(() => {
      width = node.clientWidth;
    });
    resize.observe(node);
    const stop = nearby(node, (value) => {
      // Once painted, a sheet keeps its preview; it only needs to be near to be painted.
      if (value) near = true;
    });
    return () => {
      resize.disconnect();
      stop();
    };
  });

  $effect(() => {
    const p = page;
    const w = width;
    const draw = painter;
    const t = tone;
    void theme;
    if (!p || !draw || w <= 0 || !near || loading) return;
    const dpr = globalThis.devicePixelRatio || 1;
    const cached = draw.peek(p, w, t, dpr);
    if (cached) {
      show(cached, w, dpr);
      return;
    }
    let live = true;
    const options = untrack(() => ({
      ...(signal ? { signal } : {}),
      priority,
      dpr,
    }));
    draw.paint(p, untrack(() => ink), w, t, options).then(
      (bitmap) => {
        if (live) show(bitmap, w, dpr);
      },
      // thumb.failed: the sheet stays pending; the page still opens.
      () => {},
    );
    return () => {
      live = false;
    };
  });

  function show(bitmap: ImageBitmap, w: number, dpr: number) {
    if (!canvas || !sheet) return;
    const cw = Math.max(1, Math.round(w * dpr));
    const ch = Math.max(1, Math.round(sheet.clientHeight * dpr));
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bitmap, 0, 0, cw, ch);
    ready = true;
  }
</script>

<span class={['stack', { loading }]} data-edges={edges}>
  {#if !loading}
    {#if edges >= 2}<span class="edge two"></span>{/if}
    {#if edges >= 1}<span class="edge one"></span>{/if}
  {/if}
  <span class={['sheet', { ready }]} bind:this={sheet} data-thumb={loading ? 'loading' : ready ? 'ready' : 'pending'}>
    {#if !loading}<canvas bind:this={canvas} aria-hidden="true"></canvas>{/if}
  </span>
</span>

<style>
  /* One sheet size on the screen: the cell's width less the room of two stack edges, A4. */
  .stack {
    position: relative;
    display: block;
    width: calc(100% - var(--space-8));
  }

  .sheet,
  .edge {
    border: 1px solid var(--paper-edge);
    border-radius: var(--radius-paper);
    background: var(--paper);
  }

  .sheet {
    position: relative;
    display: block;
    aspect-ratio: 210 / 297;
    overflow: hidden;
  }

  /* Each edge is the sheet's outline, --space-4 further right and down; nothing else marks it. */
  .edge {
    position: absolute;
    inset: 0;
  }

  .edge.one {
    translate: var(--space-4) var(--space-4);
  }

  .edge.two {
    translate: var(--space-8) var(--space-8);
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    visibility: hidden;
  }

  .ready canvas {
    visibility: visible;
  }

  /* Loading: surface, not paper; no pattern, no edges, no shimmer. */
  .loading .sheet {
    border-color: var(--border);
    background: var(--surface);
  }
</style>
