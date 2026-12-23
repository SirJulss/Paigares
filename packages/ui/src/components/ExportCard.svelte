<!--
  The export's card at the bottom end of the window (export.md, "Progress"; the same card as
  pdf-import.md): the section, "Seite 4 von 12", a 4 px bar and Abbrechen while the file is
  written; in its place, when the export failed, what happened, what is safe and one way out,
  until it is closed. It is a status, never a dialog: the page behind stays usable, and the card
  changes only with the pen up (lib/export.svelte.ts holds what arrives under the pen).
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { actionById } from '../actions/registry';
  import { labelOf } from '../actions/run';
  import { exports } from '../lib/export.svelte';
  import type { Locale } from '../lib/locale';
  import Button from './Button.svelte';
  import IconButton from './IconButton.svelte';

  let { locale }: { locale: Locale } = $props();

  const phase = $derived(exports.phase);
  /** Screen readers hear the progress every 10 pages, not every page (pdf-import.md, 10). */
  const spoken = $derived(
    phase?.kind === 'running'
      ? m.export_progress({ done: phase.done - (phase.done % 10), total: phase.total })
      : '',
  );

  function failure(): { title: string; way: string; action?: string } {
    if (phase?.kind !== 'failed') return { title: '', way: '' };
    if (phase.reason === 'write') {
      return {
        title: m.error_export_write(),
        way: m.error_export_write_way(),
        action: 'export.retry',
      };
    }
    if (phase.reason === 'typeset') {
      return {
        title:
          phase.request.format === 'tex_zip'
            ? m.error_export_typeset_latex()
            : m.error_export_typeset(),
        way: m.error_export_typeset_way(),
        action: 'export.inkInstead',
      };
    }
    return {
      title: m.error_export_other(),
      way: m.error_export_other_way(),
      action: 'export.retry',
    };
  }

  async function act(id: string) {
    if (id === 'export.inkInstead') await exports.inkInstead();
    else await exports.retry();
  }
</script>

{#if phase?.kind === 'running'}
  <div
    class="card"
    role="status"
    aria-label={m.export_progress_title({ section: phase.request.section_name })}
  >
    <div class="text">
      <p class="title">{m.export_progress_title({ section: phase.request.section_name })}</p>
      <p class="line" aria-hidden="true">
        {m.export_progress({ done: phase.done, total: phase.total })}
      </p>
      <span class="visually-hidden">{spoken}</span>
      <span class="bar" aria-hidden="true">
        <span
          class="fill"
          style:transform="scaleX({phase.total > 0 ? phase.done / phase.total : 0})"
        ></span>
      </span>
    </div>
    <Button
      variant="ghost"
      data-action="export.cancel"
      data-place="context"
      onclick={() => void exports.cancel()}
    >
      {labelOf(actionById('export.cancel'), locale)}
    </Button>
  </div>
{:else if phase?.kind === 'failed'}
  {@const f = failure()}
  <div class="card failed" role="alert">
    <div class="text">
      <p class="title">{f.title}</p>
      <p class="line">{f.way}</p>
      {#if f.action}
        {@const action = actionById(f.action)}
        <Button
          variant="secondary"
          data-action={action.id}
          data-place="context"
          onclick={() => void act(action.id)}
        >
          {labelOf(action, locale)}
        </Button>
      {/if}
    </div>
    <IconButton
      label={m.action_close()}
      icon="x"
      action="export.close"
      place="context"
      tooltip="none"
      onclick={() => exports.dismiss()}
    />
  </div>
{/if}

<style>
  .card {
    position: fixed;
    right: max(var(--space-16), env(safe-area-inset-right));
    bottom: calc(var(--space-16) + env(safe-area-inset-bottom));
    z-index: var(--z-toast);
    display: flex;
    align-items: flex-start;
    gap: var(--space-12);
    width: min(calc(100vw - 2 * var(--space-16)), calc(var(--space-64) * 6));
    border: 1px solid var(--border);
    /* On a dark theme the edge is the strong border, as on every floating surface (Floating). */
    border-color: light-dark(var(--border), var(--border-strong));
    border-radius: var(--radius-float);
    padding: var(--space-12) var(--space-12) var(--space-12) var(--space-16);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-2);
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

  /* Phones: full width above the bottom bar, clear of the editor's tools. */
  @media (max-width: 599px), (max-height: 479px) {
    .card {
      right: var(--space-8);
      bottom: calc(var(--bar-bottom) + var(--space-8) + env(safe-area-inset-bottom));
      left: var(--space-8);
      width: auto;
    }
  }

  .text {
    display: grid;
    flex: 1;
    gap: var(--space-4);
    min-width: 0;
  }

  .title {
    font: var(--type-label);
  }

  .line {
    color: var(--text-muted);
    font: var(--type-secondary);
    font-variant-numeric: tabular-nums;
  }

  .failed .text {
    gap: var(--space-8);
    justify-items: start;
  }

  .bar {
    display: block;
    height: var(--space-4);
    margin-top: var(--space-4);
    border-radius: var(--radius-round);
    overflow: hidden;
    background: var(--surface);
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transform-origin: left;
    transition: transform var(--motion-150) var(--ease-out);
  }

  @media (prefers-reduced-motion: reduce) {
    .fill {
      transition: none;
    }
  }
</style>
