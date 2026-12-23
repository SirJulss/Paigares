<!--
  Seitenübersicht: every page of the lecture as a thumbnail the ink engine paints. A modal sheet:
  full screen on phones, a slide-over from the trailing edge on medium and expanded (vectorlab
  surfaces). Choosing a page scrolls there and closes the sheet; Esc closes it and focus returns
  to where it was. It slides in with transform only, 200 ms, and appears at once with reduced
  motion.
-->
<script lang="ts">
  import type { DocId } from '@paigares/api';
  import { m } from '@paigares/i18n/messages';
  import { onMount } from 'svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    pages: { id: DocId; number: number; ratio: number }[];
    current: DocId | undefined;
    thumbnail: (page: DocId, width: number) => Promise<ImageBitmap | HTMLCanvasElement>;
    onpick: (page: DocId) => void;
    onclose: () => void;
  }

  let { pages, current, thumbnail, onpick, onclose }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  const uid = $props.id();
  /** Thumbnails are this many CSS px wide. */
  const THUMB = 144;

  onMount(() => {
    const trigger = document.activeElement as HTMLElement | null;
    dialog?.showModal();
    dialog?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();
    return () => trigger?.focus();
  });

  /** Paints the page into its canvas once the engine has drawn it. */
  function paint(canvas: HTMLCanvasElement, page: DocId) {
    const dpr = devicePixelRatio || 1;
    let alive = true;
    void thumbnail(page, THUMB * dpr).then(
      (image) => {
        if (!alive) return;
        canvas.width = image.width;
        canvas.height = image.height;
        canvas.getContext('2d')?.drawImage(image, 0, 0);
        // The canvas has the picture now: the bitmap's memory goes at once, not with the
        // next garbage collection (a lecture of a hundred slides).
        if ('close' in image) image.close();
      },
      () => {},
    );
    return {
      destroy() {
        alive = false;
      },
    };
  }
</script>

<dialog
  bind:this={dialog}
  class="sheet"
  aria-labelledby="{uid}-title"
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
>
  <header class="head">
    <h2 id="{uid}-title">{m.action_pages_overview()}</h2>
    <IconButton label={m.action_close()} icon="x" tooltip="none" onclick={onclose} />
  </header>
  <ul class="grid">
    {#each pages as page (page.id)}
      <li>
        <button
          type="button"
          class={['page', page.number === 0 && 'blank']}
          aria-current={page.id === current ? 'page' : undefined}
          onclick={() => onpick(page.id)}
        >
          <canvas
            use:paint={page.id}
            class="thumb"
            style:aspect-ratio="1 / {page.ratio}"
            aria-hidden="true"
          ></canvas>
          <span class="label">
            {page.number > 0 ? m.page_number({ number: page.number }) : m.editor_blank_page()}
          </span>
        </button>
      </li>
    {/each}
  </ul>
</dialog>

<style>
  .sheet {
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    border: 0;
    padding: 0;
    background: var(--surface-raised);
    color: var(--text);
    overflow: auto;
    animation: enter var(--motion-200) var(--ease-out);
  }

  .sheet::backdrop {
    background: var(--scrim);
  }

  @media (min-width: 600px) and (min-height: 480px) {
    .sheet {
      width: clamp(var(--slideover-min), 40vw, var(--slideover-max));
      margin-inline-start: auto;
      border-inline-start: 1px solid var(--float-edge);
      box-shadow: var(--shadow-3);
    }

    /* The dark themes' top highlight sits on the sticky head, not in the sheet's shadow list:
     * light themes set --edge-highlight to none, dark themes --shadow-3, and none cannot stand
     * in a list. The head stays at the sheet's top edge while the pages scroll, where a layer
     * over the scrolling sheet would scroll away. */
    .head {
      box-shadow: var(--edge-highlight);
    }
  }

  .head {
    position: sticky;
    top: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--bar-top);
    padding: 0 var(--space-8) 0 var(--space-16);
    border-bottom: 1px solid var(--border);
    background: var(--surface-raised);
  }

  h2 {
    font: var(--type-h3);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(calc(var(--space-64) * 2), 1fr));
    gap: var(--space-16);
    margin: 0;
    padding: var(--space-16);
    list-style: none;
  }

  .page {
    display: grid;
    gap: var(--space-8);
    width: 100%;
    margin: 0;
    border: 0;
    border-radius: var(--radius-control);
    padding: var(--space-4);
    background: none;
    color: var(--text);
    text-align: center;
    cursor: pointer;
  }

  .thumb {
    width: 100%;
    border: 1px solid var(--paper-edge);
    border-radius: var(--radius-paper);
    background: var(--paper);
  }

  /* The blank page after the last one becomes real with its first stroke: a dashed edge marks it
     as not yet there, unlike the numbered pages. */
  .blank .thumb {
    border-style: dashed;
    border-color: var(--border-strong);
  }

  .blank .label {
    color: var(--text-muted);
  }

  .page[aria-current='page'] .thumb {
    outline: var(--focus-width) solid var(--accent);
    outline-offset: var(--focus-offset);
  }

  .label {
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  @keyframes enter {
    from {
      transform: translateX(var(--space-24));
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .sheet {
      animation: none;
    }
  }
</style>
