<!--
  An older lecture on the Kurs screen (docs/screens/course.md): its page 1 as a sheet with up to
  two stack edges behind it, the title and the meta line under it. The whole tile is one link
  whose accessible name is its visible text ("Vorlesung 7, 29.11.2026, 5 Seiten").
-->
<script lang="ts">
  import PageThumb, { type Painter, type PaperTone, type ThumbPage } from './PageThumb.svelte';

  interface Props {
    title: string;
    meta: string;
    /** Pages of the lecture: 2 give one stack edge, 3 or more two. */
    pages: number;
    href: string;
    /** The grid's roving tab stop (spec AC6). */
    tabindex: 0 | -1;
    /** Key of the item in the grid's keyboard order. */
    key: string;
    page?: ThumbPage | undefined;
    ink?: () => Promise<Uint8Array>;
    painter?: Painter | undefined;
    tone?: PaperTone;
    theme?: string;
    priority?: number;
    signal?: AbortSignal | undefined;
    onopen?: (key: string) => void;
  }

  let {
    title,
    meta,
    pages,
    href,
    tabindex,
    key,
    page,
    ink,
    painter,
    tone,
    theme,
    priority,
    signal,
    onopen,
  }: Props = $props();
</script>

<a
  class="tile grid-item"
  {href}
  {tabindex}
  data-key={key}
  data-place="content"
  aria-label="{title}, {meta}"
  onclick={() => onopen?.(key)}
>
  <PageThumb
    {page}
    {ink}
    {painter}
    {tone}
    {theme}
    {priority}
    {signal}
    edges={Math.min(2, Math.max(0, pages - 1))}
  />
  <span class="label" aria-hidden="true">
    <span class="title">{title}</span>
    <span class="meta">{meta}</span>
  </span>
</a>

<style>
  .tile {
    display: block;
    border-radius: var(--radius-control);
    color: var(--text);
    text-decoration: none;
  }

  /* The ring sits --space-4 outside the stack and its title, never on the ink. */
  .tile:focus-visible {
    outline: var(--focus-width) solid var(--focus);
    outline-offset: var(--space-4);
  }

  @media (hover: hover) {
    .tile:hover :global(.sheet) {
      border-color: var(--border-strong);
    }
  }

  .tile:active :global(canvas) {
    opacity: 0.85;
  }

  /* --space-16 under every sheet: room for the stack edges, so the titles of a row line up. */
  .label {
    display: grid;
    margin-top: var(--space-16);
  }

  .title {
    color: var(--text);
    font: var(--type-label);
    overflow-wrap: anywhere;
  }

  .meta {
    color: var(--text-muted);
    font: var(--type-secondary);
    overflow-wrap: anywhere;
  }
</style>
