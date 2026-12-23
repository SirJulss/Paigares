<!--
  The drop hint (docs/screens/pdf-import.md): while files are dragged over a window whose screen
  takes a PDF, the page is dimmed, a 2 px outline in the accent, set off from it, runs around the window and
  one line in the middle says where the slides go. While another import runs the line says that
  instead and the window has no outline: a drop now would only be refused. Event-driven, no
  timer; it fades in through opacity, and with reduced motion it simply appears. It takes no
  pointer events, so the drop lands on the window.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { pdfImports } from '../lib/pdf-import.svelte';

  const target = $derived(pdfImports.target);
  const busy = $derived(pdfImports.card !== undefined && pdfImports.card.kind !== 'failed');
  const text = $derived(
    busy
      ? m.error_pdf_busy()
      : target?.kind === 'lecture'
        ? m.pdf_drop_lecture({ number: target.number })
        : target?.kind === 'course'
          ? m.pdf_drop_course()
          : m.pdf_drop_library(),
  );
</script>

{#if pdfImports.hover && target}
  <div class={['drop-hint', { busy }]} aria-hidden="true">
    <p>{text}</p>
  </div>
{/if}

<style>
  .drop-hint {
    position: fixed;
    inset: 0;
    z-index: var(--z-dialog);
    display: grid;
    place-items: center;
    background: var(--scrim);
    /* The accent alone is lost on the dimmed page of a light theme, so it runs on the window's
       own ground: a second line inside it (round of 23 December 2026, loop 2: 1.3:1). */
    box-shadow:
      inset 0 0 0 var(--focus-width) var(--accent),
      inset 0 0 0 calc(var(--focus-width) * 2) var(--bg);
    pointer-events: none;
    animation: appear var(--motion-100) var(--ease-out);
  }

  .busy {
    box-shadow: none;
  }

  /* It floats, so it has the elevation of every floating surface: the edge, the shadow of light
     themes and, on its own layer, the highlight of dark ones (elevation.test.ts). */
  p {
    position: relative;
    max-width: calc(100vw - 2 * var(--space-16));
    border: 1px solid var(--float-edge);
    border-radius: var(--radius-float);
    padding: var(--space-12) var(--space-24);
    background: var(--surface-raised);
    color: var(--text);
    font: var(--type-label);
    text-align: center;
    box-shadow: var(--shadow-2);
  }

  p::after {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: var(--edge-highlight);
    content: '';
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .drop-hint {
      animation: none;
    }
  }
</style>
