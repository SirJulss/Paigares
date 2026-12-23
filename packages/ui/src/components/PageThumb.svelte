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
  import {
    createThumbnailPainter,
    wasmBytes,
    type InkTheme,
    type PaperTone,
    type ThumbnailPainter,
    type ThumbPage,
  } from '@paigares/ink';

  import { slidePictures } from '../lib/slides';

  export type { PaperTone, ThumbPage };
  export type Painter = ThumbnailPainter;

  let painter: Promise<Painter> | undefined;
  let painterThemes: string | undefined;
  /**
   * The slides under the previews, drawn by pdf.js one at a time for the page being painted.
   * It lives with the painter and keeps at most three PDFs open (lib/slides.ts).
   */
  const slides = slidePictures();

  /**
   * The app's one painter (packages/ink/src/thumbs). `key` names the theme the colours come
   * from: a different key repaints every preview (a theme change clears the cache), the same key
   * keeps the cache, so the way back from the editor shows cached previews at once. `?thumbs=hold`
   * holds every paint (the thumbnails-pending state of tests and screenshots).
   */
  export function thumbPainter(themes: () => Record<PaperTone, InkTheme>, key: string) {
    if (!painter) {
      painterThemes = key;
      const hold = new URLSearchParams(location.search).get('thumbs') === 'hold';
      const start = themes();
      painter = wasmBytes().then((wasm) =>
        createThumbnailPainter({
          themes: start,
          wasm,
          pictures: slides.source,
          ...(hold ? { hold } : {}),
        }),
      );
    } else if (painterThemes !== key) {
      painterThemes = key;
      const next = themes();
      void painter.then((p) => p.setThemes(next));
    }
    return painter;
  }

  /** How close to the viewport a sheet or tile counts as near: 200 CSS px (spec). */
  const NEAR_PX = 200;

  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- bookkeeping, never rendered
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
      { rootMargin: `${NEAR_PX}px` },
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
    ink?: (() => Promise<Uint8Array>) | undefined;
    painter?: Painter | undefined;
    tone?: PaperTone | undefined;
    /** Changes when the theme's colours change, so the sheet asks for its preview again. */
    theme?: string | undefined;
    /** Lower paints first. */
    priority?: number | undefined;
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
    draw
      .paint(
        p,
        untrack(() => ink),
        w,
        t,
        options,
      )
      .then(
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
  <span
    class={['sheet', { ready }]}
    bind:this={sheet}
    data-thumb={loading ? 'loading' : ready ? 'ready' : 'pending'}
  >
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
    border-radius: var(--radius-paper);
    background: var(--paper);
  }

  .sheet {
    position: relative;
    display: block;
    aspect-ratio: 210 / 297;
    overflow: hidden;
  }

  /* One frame, before and after the picture arrives: the picture brings the page's own edge as
     its outermost line, and the sheet's lies exactly on it (round of 23 December 2026: a border
     around the picture made two). */
  .sheet::after,
  .edge {
    border: 1px solid var(--sheet-edge, var(--paper-edge));
  }

  .sheet::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    content: '';
    pointer-events: none;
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

  /* Loading: a skeleton, not paper; no pattern, no edges, no shimmer. */
  .loading .sheet {
    background: var(--skeleton);
    /* A whole sheet of it outshone the page in the dark themes. */
    opacity: 0.5;
  }

  .loading .sheet::after {
    content: none;
  }
</style>
