<!--
  The status card of a job of the window: the PDF import and the export (docs/screens/
  pdf-import.md, "Anatomy of the surfaces"; export.md, "Progress"). One component, so both have the
  same width, the same places and the same keys: the title on top with Schließen at its end once
  the job is over, the lines, the bar, and the buttons in a row at the end. It is a status, never
  a dialog: the page behind stays usable. Esc inside the card is Abbrechen while the job runs and
  Schließen afterwards. Where it stands is the notices' matter (Notices.svelte).
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import type { Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    /** The card's name for assistive technology: "PDF-Import", "Vorlesung 8 exportieren". */
    label: string;
    title: string;
    lines?: string[];
    /**
     * The job runs: how far it is, 0 to 1, and what a screen reader hears, which changes more
     * rarely than the line on screen. Without it the job failed, and the card is an alert.
     */
    progress?: { part: number; spoken: string } | undefined;
    /** Schließen, on a card whose job is over, with its registry action. */
    close?: { action: string; run: () => void } | undefined;
    /** Esc inside the card. */
    onescape: () => void;
    buttons?: Snippet | undefined;
  }

  let { label, title, lines = [], progress, close, onescape, buttons }: Props = $props();

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    onescape();
  }
</script>

{#snippet body()}
  {#each lines as line (line)}
    <p class="line" aria-hidden={progress ? 'true' : undefined}>{line}</p>
  {/each}
{/snippet}

<div
  class={['card', { failed: !progress }]}
  role={progress ? 'group' : 'alert'}
  aria-label={label}
  onkeydown={keydown}
>
  <div class="head">
    <div class="text">
      <p class="title">{title}</p>
      {#if progress}{@render body()}{/if}
    </div>
    <!-- While the job runs its one button stands beside the text, so the card stays low over the
         paper (round of 23 December 2026, loop 2: 141 px with a row of its own). -->
    {#if progress && buttons}<div class="buttons">{@render buttons()}</div>{/if}
    {#if close}
      <span class="close">
        <IconButton
          label={m.action_close()}
          icon="x"
          action={close.action}
          place="context"
          tooltip="none"
          onclick={close.run}
        />
      </span>
    {/if}
  </div>
  {#if progress}
    <span class="visually-hidden" role="status">{progress.spoken}</span>
    <div class="track" aria-hidden="true">
      <div class="fill" style:transform="scaleX({progress.part})"></div>
    </div>
  {:else}
    {@render body()}
    {#if buttons}<div class="buttons">{@render buttons()}</div>{/if}
  {/if}
</div>

<style>
  .card {
    position: relative;
    display: grid;
    gap: var(--space-4);
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-12) var(--space-16);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-2);
    pointer-events: auto;
  }

  /* The dark themes' top highlight on its own layer: light themes set --edge-highlight to none,
     dark themes --shadow-2, and none cannot stand in a shadow list (elevation.test.ts). */
  .card::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
    pointer-events: none;
  }

  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-8);
  }

  .text {
    display: grid;
    flex: 1;
    gap: var(--space-4);
    align-self: center;
    min-width: 0;
  }

  .title {
    font: var(--type-label);
    overflow-wrap: anywhere;
  }

  /* The target reaches into the card's padding, so the ✕ lines up with the title's first line and
     the card's end, and the card is no taller for it. */
  .close {
    margin: calc((var(--size-target) - var(--type-body-line)) / -2) calc(var(--space-8) * -1);
  }

  .line {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
    text-wrap: pretty;
  }

  .track {
    height: var(--space-4);
    margin-top: var(--space-4);
    border-radius: var(--radius-round);
    background: var(--skeleton);
    overflow: hidden;
  }

  .fill {
    height: 100%;
    background: var(--accent);
    transform-origin: 0 50%;
    transition: transform var(--motion-150) var(--ease-out);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-8);
  }

  /* Abbrechen has no frame, so its text ends where the lines above it do. */
  .buttons > :global(.ghost:last-child) {
    margin-inline-end: calc(var(--space-8) * -1);
    padding-inline: var(--space-8);
  }

  .failed .buttons {
    margin-top: var(--space-8);
  }

  @media (prefers-reduced-motion: reduce) {
    .fill {
      transition: none;
    }
  }
</style>
