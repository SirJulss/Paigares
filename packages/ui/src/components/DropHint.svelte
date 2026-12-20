<!--
  The drop hint (docs/screens/pdf-import.md): while files are dragged over a window whose screen
  takes a PDF, a 2 px inset outline in the accent around the window and one line in the middle
  that says where the slides go. Event-driven, no timer; it fades in through opacity, and with
  reduced motion it simply appears. It takes no pointer events, so the drop lands on the window.
-->
<script lang="ts">
  import { m } from '@paigares/i18n/messages';
  import { pdfImports } from '../lib/pdf-import.svelte';

  const target = $derived(pdfImports.target);
  const text = $derived(
    target?.kind === 'lecture'
      ? m.pdf_drop_lecture({ number: target.number })
      : target?.kind === 'course'
        ? m.pdf_drop_course()
        : m.pdf_drop_library(),
  );
</script>

{#if pdfImports.hover && target}
  <div class="drop-hint" aria-hidden="true">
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
    box-shadow: inset 0 0 0 var(--focus-width) var(--accent);
    pointer-events: none;
    animation: appear var(--motion-100) var(--ease-out);
  }

  p {
    border: 1px solid var(--border);
    border-radius: var(--radius-float);
    padding: var(--space-12) var(--space-24);
    background: var(--surface);
    color: var(--text);
    font: var(--type-label);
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
